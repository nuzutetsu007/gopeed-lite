use std::time::{Duration, Instant};

/// Broad category of a tray registration failure, used to pick a backoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayFailureKind {
    /// The desktop's StatusNotifierWatcher is not ready yet (common at login).
    Watcher,
    /// The session D-Bus connection itself failed.
    Dbus,
    /// Anything else, including a tray service that closed after registration.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayFailure {
    pub kind: TrayFailureKind,
    pub message: String,
}

impl TrayFailure {
    pub fn new(kind: TrayFailureKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn closed() -> Self {
        Self::new(TrayFailureKind::Other, "tray service closed")
    }
}

/// Operations the tray lifecycle needs from its handle.
///
/// Kept as a trait so the state machine can be tested without D-Bus.
pub trait TrayHandleLike: Sized {
    type Labels;

    fn is_closed(&self) -> bool;
    fn update_labels(&self, labels: Self::Labels) -> bool;
    fn shutdown(self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayLabelsKey {
    pub locale: String,
    pub version: String,
}

impl TrayLabelsKey {
    pub fn new(locale: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
            version: version.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TrayPolicy {
    pub watcher_backoff_base: Duration,
    pub watcher_backoff_max: Duration,
    pub dbus_backoff_base: Duration,
    pub dbus_backoff_max: Duration,
    pub error_log_interval: Duration,
}

impl Default for TrayPolicy {
    fn default() -> Self {
        Self {
            watcher_backoff_base: Duration::from_secs(1),
            watcher_backoff_max: Duration::from_secs(30),
            dbus_backoff_base: Duration::from_secs(5),
            dbus_backoff_max: Duration::from_secs(60),
            error_log_interval: Duration::from_secs(30),
        }
    }
}

pub enum TrayEffect<H: TrayHandleLike> {
    Spawn { attempt: u64, labels: TrayLabelsKey },
    UpdateLabels { labels: TrayLabelsKey },
    LogRegistered,
    LogFailure { message: String },
    Dispose(H),
}

enum TrayState<H: TrayHandleLike> {
    Unstarted,
    Registering {
        attempt: u64,
        spawned_key: TrayLabelsKey,
    },
    Active {
        handle: H,
        labels_key: TrayLabelsKey,
    },
    Retrying {
        next_attempt_at: Instant,
    },
    Stopping,
}

/// Explicit tray lifecycle:
///
/// ```text
/// Unstarted --Start--> Registering --Ok--> Active
///                            |                |
///                            Err              closed
///                            v                v
///                         Retrying <----------+
///                            |
///                            +--Tick(now >= next)--> Registering
/// ```
pub struct TrayMachine<H: TrayHandleLike> {
    state: TrayState<H>,
    version: String,
    locale: String,
    policy: TrayPolicy,
    next_attempt: u64,
    failures: u32,
    last_error: Option<String>,
    last_error_logged_at: Option<Instant>,
}

impl<H: TrayHandleLike> TrayMachine<H> {
    pub fn new(version: impl Into<String>, locale: impl Into<String>, policy: TrayPolicy) -> Self {
        Self {
            state: TrayState::Unstarted,
            version: version.into(),
            locale: locale.into(),
            policy,
            next_attempt: 0,
            failures: 0,
            last_error: None,
            last_error_logged_at: None,
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(&self.state, TrayState::Active { .. })
    }

    pub fn active_handle(&self) -> Option<&H> {
        match &self.state {
            TrayState::Active { handle, .. } => Some(handle),
            _ => None,
        }
    }

    pub fn current_key(&self) -> TrayLabelsKey {
        TrayLabelsKey::new(self.locale.clone(), self.version.clone())
    }

    pub fn start(&mut self, _now: Instant) -> Vec<TrayEffect<H>> {
        if !matches!(&self.state, TrayState::Unstarted) {
            return Vec::new();
        }
        self.begin_attempt()
    }

    pub fn tick(&mut self, now: Instant) -> Vec<TrayEffect<H>> {
        let active_closed = match &self.state {
            TrayState::Active { handle, .. } => handle.is_closed(),
            _ => false,
        };
        if active_closed {
            return self.close_active(now);
        }
        let retry_due = matches!(
            &self.state,
            TrayState::Retrying { next_attempt_at } if now >= *next_attempt_at
        );
        if retry_due {
            return self.begin_attempt();
        }
        Vec::new()
    }

    pub fn set_locale(&mut self, locale: String) -> Vec<TrayEffect<H>> {
        if self.locale == locale {
            return Vec::new();
        }
        self.locale = locale;
        let desired = self.current_key();
        if let TrayState::Active { labels_key, .. } = &mut self.state
            && *labels_key != desired
        {
            *labels_key = desired.clone();
            return vec![TrayEffect::UpdateLabels { labels: desired }];
        }
        Vec::new()
    }

    pub fn on_attempt_finished(
        &mut self,
        attempt: u64,
        result: Result<H, TrayFailure>,
        now: Instant,
    ) -> Vec<TrayEffect<H>> {
        let current = match &self.state {
            TrayState::Registering {
                attempt: current,
                spawned_key,
            } => Some((*current, spawned_key.clone())),
            _ => None,
        };
        let Some((current_attempt, spawned_key)) = current else {
            return dispose_stale(result);
        };
        if current_attempt != attempt {
            return dispose_stale(result);
        }
        match result {
            Ok(handle) => {
                if handle.is_closed() {
                    let mut effects = vec![TrayEffect::Dispose(handle)];
                    effects.extend(self.enter_retry(TrayFailure::closed(), now));
                    return effects;
                }
                self.failures = 0;
                self.last_error = None;
                self.last_error_logged_at = None;
                let desired = self.current_key();
                let mut labels_key = spawned_key;
                let mut effects = Vec::new();
                if labels_key != desired {
                    labels_key = desired.clone();
                    effects.push(TrayEffect::UpdateLabels { labels: desired });
                }
                self.state = TrayState::Active { handle, labels_key };
                effects.push(TrayEffect::LogRegistered);
                effects
            }
            Err(failure) => self.enter_retry(failure, now),
        }
    }

    /// Report that an active handle could not be updated or has gone away.
    pub fn handle_closed(&mut self, now: Instant) -> Vec<TrayEffect<H>> {
        if !self.is_active() {
            return Vec::new();
        }
        self.close_active(now)
    }

    pub fn shutdown(&mut self) -> Vec<TrayEffect<H>> {
        let old = std::mem::replace(&mut self.state, TrayState::Stopping);
        match old {
            TrayState::Active { handle, .. } => vec![TrayEffect::Dispose(handle)],
            _ => Vec::new(),
        }
    }

    fn begin_attempt(&mut self) -> Vec<TrayEffect<H>> {
        self.next_attempt = self.next_attempt.saturating_add(1);
        let attempt = self.next_attempt;
        let labels = self.current_key();
        self.state = TrayState::Registering {
            attempt,
            spawned_key: labels.clone(),
        };
        vec![TrayEffect::Spawn { attempt, labels }]
    }

    fn close_active(&mut self, now: Instant) -> Vec<TrayEffect<H>> {
        let old = std::mem::replace(&mut self.state, TrayState::Stopping);
        let mut effects = Vec::new();
        if let TrayState::Active { handle, .. } = old {
            effects.push(TrayEffect::Dispose(handle));
        }
        effects.extend(self.enter_retry(TrayFailure::closed(), now));
        effects
    }

    fn enter_retry(&mut self, failure: TrayFailure, now: Instant) -> Vec<TrayEffect<H>> {
        self.failures = self.failures.saturating_add(1);
        let delay = self.retry_delay(failure.kind, self.failures);
        self.state = TrayState::Retrying {
            next_attempt_at: now + delay,
        };
        let mut effects = Vec::new();
        if should_log_tray_error(
            self.last_error.as_deref(),
            self.last_error_logged_at,
            &failure.message,
            now,
            self.policy.error_log_interval,
        ) {
            self.last_error_logged_at = Some(now);
            effects.push(TrayEffect::LogFailure {
                message: failure.message.clone(),
            });
        }
        self.last_error = Some(failure.message);
        effects
    }

    fn retry_delay(&self, kind: TrayFailureKind, failures: u32) -> Duration {
        let (base, max) = match kind {
            TrayFailureKind::Dbus => (self.policy.dbus_backoff_base, self.policy.dbus_backoff_max),
            TrayFailureKind::Watcher | TrayFailureKind::Other => (
                self.policy.watcher_backoff_base,
                self.policy.watcher_backoff_max,
            ),
        };
        let exponent = failures.saturating_sub(1).min(10);
        base.saturating_mul(1u32 << exponent).min(max)
    }
}

fn dispose_stale<H: TrayHandleLike>(result: Result<H, TrayFailure>) -> Vec<TrayEffect<H>> {
    match result {
        Ok(handle) => vec![TrayEffect::Dispose(handle)],
        Err(_) => Vec::new(),
    }
}

/// Whether a tray spawn failure should be logged now: always for the first
/// error, immediately when the error text changes, and otherwise at most once
/// per `log_interval` to avoid flooding the journal on every retry.
fn should_log_tray_error(
    last_error: Option<&str>,
    last_logged_at: Option<Instant>,
    error: &str,
    now: Instant,
    log_interval: Duration,
) -> bool {
    match last_error {
        None => true,
        Some(previous) if previous != error => true,
        Some(_) => last_logged_at.is_none_or(|at| now.duration_since(at) >= log_interval),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupMode {
    Normal,
    Minimized,
    Tray,
}

impl StartupMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "minimized" => Self::Minimized,
            "tray" => Self::Tray,
            _ => Self::Normal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupWindowAction {
    Show,
    ShowMinimized,
}

#[derive(Clone, Debug)]
enum StartupGateState {
    WaitingFirstLaunch,
    AwaitingTray {
        deadline: Instant,
        fallback: StartupWindowAction,
    },
    Resolved,
}

/// Decides whether the first launch opens a window, and waits briefly for the
/// tray to finish registering before falling back to a window.
pub struct StartupGate {
    state: StartupGateState,
    tray_wait: Duration,
}

impl StartupGate {
    pub fn new(tray_wait: Duration) -> Self {
        Self {
            state: StartupGateState::WaitingFirstLaunch,
            tray_wait,
        }
    }

    #[cfg(test)]
    pub fn is_waiting_for_tray(&self) -> bool {
        matches!(&self.state, StartupGateState::AwaitingTray { .. })
    }

    pub fn handle_normal_launch(
        &mut self,
        now: Instant,
        mode: StartupMode,
        tray_active: bool,
    ) -> Option<StartupWindowAction> {
        match &self.state {
            StartupGateState::WaitingFirstLaunch => match mode {
                StartupMode::Normal => {
                    self.state = StartupGateState::Resolved;
                    Some(StartupWindowAction::Show)
                }
                StartupMode::Minimized => {
                    self.state = StartupGateState::Resolved;
                    Some(StartupWindowAction::ShowMinimized)
                }
                StartupMode::Tray if tray_active => {
                    self.state = StartupGateState::Resolved;
                    None
                }
                StartupMode::Tray => {
                    self.state = StartupGateState::AwaitingTray {
                        deadline: now + self.tray_wait,
                        fallback: StartupWindowAction::Show,
                    };
                    None
                }
            },
            StartupGateState::AwaitingTray { fallback, .. } => {
                let action = *fallback;
                self.state = StartupGateState::Resolved;
                Some(action)
            }
            StartupGateState::Resolved => Some(StartupWindowAction::Show),
        }
    }

    pub fn poll(&mut self, now: Instant, tray_active: bool) -> Option<StartupWindowAction> {
        match &self.state {
            StartupGateState::AwaitingTray { deadline, fallback } => {
                if tray_active {
                    self.state = StartupGateState::Resolved;
                    None
                } else if now >= *deadline {
                    let action = *fallback;
                    self.state = StartupGateState::Resolved;
                    Some(action)
                } else {
                    None
                }
            }
            StartupGateState::WaitingFirstLaunch | StartupGateState::Resolved => None,
        }
    }

    /// Hidden launches and URL launches resolve the gate without using tray
    /// detection to decide whether a startup window should appear.
    pub fn resolve_silently(&mut self) {
        self.state = StartupGateState::Resolved;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    #[derive(Clone, Default)]
    struct FakeShared {
        closed: Rc<Cell<bool>>,
        updates: Rc<RefCell<Vec<String>>>,
        shutdown: Rc<Cell<bool>>,
    }

    struct FakeHandle {
        shared: FakeShared,
    }

    impl FakeHandle {
        fn new() -> (Self, FakeShared) {
            let shared = FakeShared::default();
            (
                Self {
                    shared: shared.clone(),
                },
                shared,
            )
        }
    }

    impl TrayHandleLike for FakeHandle {
        type Labels = String;

        fn is_closed(&self) -> bool {
            self.shared.closed.get()
        }

        fn update_labels(&self, labels: Self::Labels) -> bool {
            if self.is_closed() {
                return false;
            }
            self.shared.updates.borrow_mut().push(labels);
            true
        }

        fn shutdown(self) {
            self.shared.shutdown.set(true);
        }
    }

    fn policy() -> TrayPolicy {
        TrayPolicy {
            watcher_backoff_base: Duration::from_secs(1),
            watcher_backoff_max: Duration::from_secs(8),
            dbus_backoff_base: Duration::from_secs(5),
            dbus_backoff_max: Duration::from_secs(20),
            error_log_interval: Duration::from_secs(30),
        }
    }

    fn machine() -> TrayMachine<FakeHandle> {
        TrayMachine::new("2.0", "en", policy())
    }

    fn take_spawn<H: TrayHandleLike>(effects: &[TrayEffect<H>]) -> Option<(u64, TrayLabelsKey)> {
        effects.iter().find_map(|effect| match effect {
            TrayEffect::Spawn { attempt, labels } => Some((*attempt, labels.clone())),
            _ => None,
        })
    }

    #[test]
    fn startup_gate_waits_for_tray_then_suppresses_window() {
        let t0 = Instant::now();
        let mut gate = StartupGate::new(Duration::from_secs(2));
        assert_eq!(
            gate.handle_normal_launch(t0, StartupMode::Tray, false),
            None
        );
        assert!(gate.is_waiting_for_tray());

        let mut tray = machine();
        let effects = tray.start(t0);
        assert_eq!(take_spawn(&effects).unwrap().0, 1);

        let (handle, _shared) = FakeHandle::new();
        let effects = tray.on_attempt_finished(1, Ok(handle), t0 + Duration::from_millis(200));
        assert!(tray.is_active());
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, TrayEffect::LogRegistered))
        );

        assert_eq!(
            gate.poll(t0 + Duration::from_millis(300), tray.is_active()),
            None
        );
        assert!(!gate.is_waiting_for_tray());
    }

    #[test]
    fn startup_gate_falls_back_after_deadline_and_tray_retries() {
        let t0 = Instant::now();
        let mut gate = StartupGate::new(Duration::from_secs(2));
        let mut tray = machine();
        tray.start(t0);
        assert_eq!(
            gate.handle_normal_launch(t0, StartupMode::Tray, false),
            None
        );

        let failure = TrayFailure::new(TrayFailureKind::Watcher, "ServiceUnknown");
        let effects = tray.on_attempt_finished(1, Err(failure), t0 + Duration::from_millis(100));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, TrayEffect::LogFailure { .. }))
        );
        assert!(!tray.is_active());

        assert_eq!(
            gate.poll(t0 + Duration::from_secs(1), tray.is_active()),
            None
        );
        let retry_at = t0 + Duration::from_millis(100) + Duration::from_secs(1);
        let effects = tray.tick(retry_at);
        assert_eq!(take_spawn(&effects).unwrap().0, 2);

        assert_eq!(
            gate.poll(t0 + Duration::from_secs(2), tray.is_active()),
            Some(StartupWindowAction::Show)
        );
    }

    #[test]
    fn closed_active_handle_is_disposed_and_rebuilt() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        let (handle, shared) = FakeHandle::new();
        tray.on_attempt_finished(1, Ok(handle), t0);
        assert!(tray.is_active());

        shared.closed.set(true);
        let effects = tray.tick(t0 + Duration::from_secs(1));
        assert!(!tray.is_active());
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, TrayEffect::Dispose(_)))
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, TrayEffect::LogFailure { .. }))
        );
        for effect in effects {
            if let TrayEffect::Dispose(handle) = effect {
                handle.shutdown();
            }
        }
        assert!(shared.shutdown.get());

        let effects = tray.tick(t0 + Duration::from_secs(2));
        assert_eq!(take_spawn(&effects).unwrap().0, 2);
    }

    #[test]
    fn locale_changes_update_active_labels_and_retrying_spawns() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        let (handle, shared) = FakeHandle::new();
        tray.on_attempt_finished(1, Ok(handle), t0);

        let effects = tray.set_locale("zh".to_string());
        let key = match effects.first() {
            Some(TrayEffect::UpdateLabels { labels }) => labels.clone(),
            _ => panic!("expected update labels effect"),
        };
        assert_eq!(key, TrayLabelsKey::new("zh", "2.0"));
        tray.active_handle()
            .unwrap()
            .update_labels("zh".to_string());
        assert_eq!(shared.updates.borrow().as_slice(), ["zh".to_string()]);

        let mut retrying = machine();
        retrying.start(t0);
        retrying.on_attempt_finished(
            1,
            Err(TrayFailure::new(TrayFailureKind::Watcher, "not ready")),
            t0,
        );
        assert!(retrying.set_locale("ja".to_string()).is_empty());
        let effects = retrying.tick(t0 + Duration::from_secs(1));
        let (_, labels) = take_spawn(&effects).unwrap();
        assert_eq!(labels, TrayLabelsKey::new("ja", "2.0"));
    }

    #[test]
    fn dbus_failures_use_longer_backoff() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        tray.on_attempt_finished(
            1,
            Err(TrayFailure::new(TrayFailureKind::Dbus, "no session bus")),
            t0,
        );
        assert!(tray.tick(t0 + Duration::from_secs(4)).is_empty());
        let effects = tray.tick(t0 + Duration::from_secs(5));
        assert_eq!(take_spawn(&effects).unwrap().0, 2);
    }

    #[test]
    fn repeated_watcher_failures_back_off_exponentially() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        tray.on_attempt_finished(
            1,
            Err(TrayFailure::new(TrayFailureKind::Watcher, "not ready")),
            t0,
        );
        assert_eq!(
            take_spawn(&tray.tick(t0 + Duration::from_secs(1)))
                .unwrap()
                .0,
            2
        );
        tray.on_attempt_finished(
            2,
            Err(TrayFailure::new(TrayFailureKind::Watcher, "not ready")),
            t0 + Duration::from_secs(1),
        );
        assert!(tray.tick(t0 + Duration::from_secs(2)).is_empty());
        assert_eq!(
            take_spawn(&tray.tick(t0 + Duration::from_secs(3)))
                .unwrap()
                .0,
            3
        );
    }

    #[test]
    fn stale_attempt_results_are_disposed() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        let (handle, shared) = FakeHandle::new();
        let effects = tray.on_attempt_finished(99, Ok(handle), t0);
        assert!(!tray.is_active());
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, TrayEffect::Dispose(_)))
        );
        for effect in effects {
            if let TrayEffect::Dispose(handle) = effect {
                handle.shutdown();
            }
        }
        assert!(shared.shutdown.get());
    }

    #[test]
    fn shutdown_disposes_active_handle() {
        let t0 = Instant::now();
        let mut tray = machine();
        tray.start(t0);
        let (handle, shared) = FakeHandle::new();
        tray.on_attempt_finished(1, Ok(handle), t0);
        let effects = tray.shutdown();
        for effect in effects {
            if let TrayEffect::Dispose(handle) = effect {
                handle.shutdown();
            }
        }
        assert!(shared.shutdown.get());
        assert!(!tray.is_active());
    }

    #[test]
    fn startup_gate_handles_hidden_minimized_and_subsequent_launches() {
        let t0 = Instant::now();

        let mut hidden = StartupGate::new(Duration::from_secs(2));
        hidden.resolve_silently();
        assert_eq!(
            hidden.handle_normal_launch(t0, StartupMode::Tray, true),
            Some(StartupWindowAction::Show)
        );

        let mut minimized = StartupGate::new(Duration::from_secs(2));
        assert_eq!(
            minimized.handle_normal_launch(t0, StartupMode::Minimized, false),
            Some(StartupWindowAction::ShowMinimized)
        );

        let mut normal = StartupGate::new(Duration::from_secs(2));
        assert_eq!(
            normal.handle_normal_launch(t0, StartupMode::Normal, false),
            Some(StartupWindowAction::Show)
        );

        let mut active = StartupGate::new(Duration::from_secs(2));
        assert_eq!(
            active.handle_normal_launch(t0, StartupMode::Tray, true),
            None
        );
        assert!(!active.is_waiting_for_tray());

        let mut second_launch = StartupGate::new(Duration::from_secs(2));
        assert_eq!(
            second_launch.handle_normal_launch(t0, StartupMode::Tray, false),
            None
        );
        assert_eq!(
            second_launch.handle_normal_launch(t0, StartupMode::Tray, false),
            Some(StartupWindowAction::Show)
        );
    }

    #[test]
    fn tray_error_logging_logs_first_and_changed_errors_immediately() {
        let start = Instant::now();
        let interval = Duration::from_secs(30);

        assert!(should_log_tray_error(
            None,
            None,
            "ServiceUnknown",
            start,
            interval
        ));
        assert!(should_log_tray_error(
            Some("ServiceUnknown"),
            Some(start),
            "NoReply",
            start + Duration::from_millis(500),
            interval,
        ));
        assert!(should_log_tray_error(
            Some("NoReply"),
            None,
            "NoReply",
            start + Duration::from_millis(500),
            interval,
        ));
    }

    #[test]
    fn tray_error_logging_throttles_repeated_errors() {
        let start = Instant::now();
        let interval = Duration::from_secs(30);
        let error = "ServiceUnknown";

        assert!(!should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(29),
            interval,
        ));
        assert!(should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(30),
            interval,
        ));
        assert!(should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(60),
            interval,
        ));
    }
}
