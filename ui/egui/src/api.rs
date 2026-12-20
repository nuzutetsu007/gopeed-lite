use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

fn null_to_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone)]
pub struct ApiClient {
    base_url: String,
    agent: ureq::Agent,
}

impl ApiClient {
    pub fn new(base_url: String) -> Self {
        let config = ureq::config::Config::builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build();
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            agent: ureq::Agent::new_with_config(config),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn decode<T: serde::de::DeserializeOwned>(
        result: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<T, String> {
        let mut response = result.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let value: Value = response
            .body_mut()
            .read_json()
            .map_err(|e| format!("invalid response: {e}"))?;
        if status >= 400 {
            let msg = value
                .get("msg")
                .and_then(Value::as_str)
                .unwrap_or("request failed");
            return Err(msg.to_string());
        }
        let code = value.get("code").and_then(Value::as_i64).unwrap_or(0);
        if code != 0 {
            let msg = value
                .get("msg")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("API error");
            return Err(msg.to_string());
        }
        let data = value.get("data").cloned().unwrap_or(Value::Null);
        serde_json::from_value::<T>(data).map_err(|e| format!("decode error: {e}"))
    }

    pub fn info(&self) -> Result<Info, String> {
        Self::decode(self.agent.get(self.url("/api/v1/info")).call())
    }

    pub fn get_tasks(&self) -> Result<Vec<Task>, String> {
        let mut request = self.agent.get(self.url("/api/v1/tasks"));
        for status in ["ready", "running", "pause", "wait", "error", "done"] {
            request = request.query("status", status);
        }
        Self::decode(request.call())
    }

    pub fn get_task_status(&self, id: &str) -> Result<TaskRuntimeStatus, String> {
        Self::decode(
            self.agent
                .get(self.url(&format!("/api/v1/tasks/{id}/status")))
                .call(),
        )
    }

    pub fn get_task_stats(&self, id: &str) -> Result<Value, String> {
        Self::decode(
            self.agent
                .get(self.url(&format!("/api/v1/tasks/{id}/stats")))
                .call(),
        )
    }

    pub fn resolve(&self, req: &Request) -> Result<ResolveResult, String> {
        let body = json!({ "req": req });
        Self::decode(
            self.agent
                .post(self.url("/api/v1/resolve"))
                .send_json(&body),
        )
    }

    pub fn create_task(&self, rid: &str, req: &Request, opts: &Options) -> Result<String, String> {
        let body = if rid.is_empty() {
            json!({ "req": req, "opts": opts })
        } else {
            json!({ "rid": rid, "opts": opts })
        };
        Self::decode(self.agent.post(self.url("/api/v1/tasks")).send_json(&body))
    }

    pub fn get_config(&self) -> Result<Config, String> {
        Self::decode(self.agent.get(self.url("/api/v1/config")).call())
    }

    pub fn put_config(&self, config: &Config) -> Result<(), String> {
        Self::decode::<Value>(self.agent.put(self.url("/api/v1/config")).send_json(config))
            .map(|_| ())
    }

    pub fn pause_task(&self, id: &str) -> Result<(), String> {
        Self::decode::<Value>(
            self.agent
                .put(self.url(&format!("/api/v1/tasks/{id}/pause")))
                .send_empty(),
        )
        .map(|_| ())
    }

    pub fn continue_task(&self, id: &str) -> Result<(), String> {
        Self::decode::<Value>(
            self.agent
                .put(self.url(&format!("/api/v1/tasks/{id}/continue")))
                .send_empty(),
        )
        .map(|_| ())
    }

    pub fn pause_tasks(&self, ids: &[String]) -> Result<(), String> {
        let mut request = self.agent.put(self.url("/api/v1/tasks/pause"));
        for id in ids {
            request = request.query("id", id);
        }
        Self::decode::<Value>(request.send_empty()).map(|_| ())
    }

    pub fn continue_tasks(&self, ids: &[String]) -> Result<(), String> {
        let mut request = self.agent.put(self.url("/api/v1/tasks/continue"));
        for id in ids {
            request = request.query("id", id);
        }
        Self::decode::<Value>(request.send_empty()).map(|_| ())
    }

    pub fn delete_task(&self, id: &str, force: bool) -> Result<(), String> {
        let request = self
            .agent
            .delete(self.url(&format!("/api/v1/tasks/{id}")))
            .query("force", if force { "true" } else { "false" });
        Self::decode::<Value>(request.call()).map(|_| ())
    }

    pub fn delete_tasks(&self, ids: &[String], force: bool) -> Result<(), String> {
        let mut request = self
            .agent
            .delete(self.url("/api/v1/tasks"))
            .query("force", if force { "true" } else { "false" });
        for id in ids {
            request = request.query("id", id);
        }
        Self::decode::<Value>(request.call()).map(|_| ())
    }

    pub fn patch_task(&self, id: &str, req: &Request) -> Result<(), String> {
        let body = json!({ "req": req });
        Self::decode::<Value>(
            self.agent
                .patch(self.url(&format!("/api/v1/tasks/{id}")))
                .send_json(&body),
        )
        .map(|_| ())
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    #[serde(default)]
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Request {
    pub raw_url: String,
    pub url: String,
    pub extra: Option<Value>,
    pub labels: Option<HashMap<String, String>>,
    pub proxy: Option<Value>,
    pub skip_verify_cert: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub size: i64,
    pub name: String,
    pub path: String,
    pub as_default_path: bool,
    pub skip_auto_categorize: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub select_files: Vec<i64>,
    pub extra: Option<Value>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Resource {
    pub name: String,
    pub size: i64,
    pub range: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub files: Vec<FileInfo>,
    pub hash: String,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub size: i64,
    pub req: Option<Request>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    pub req: Request,
    pub res: Option<Resource>,
    pub opts: Options,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskError {
    pub code: String,
    pub detail: String,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub used: i64,
    pub speed: i64,
    pub downloaded: i64,
    pub upload_speed: i64,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskGroup {
    pub id: String,
    pub name: String,
    pub path: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub meta: Meta,
    pub parent_id: String,
    pub group: Option<TaskGroup>,
    pub status: String,
    pub error: Option<TaskError>,
    pub uploading: bool,
    pub progress: Progress,
    pub created_at: String,
    pub updated_at: String,
    pub done_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ResolveResult {
    pub id: String,
    pub res: Option<Resource>,
    pub suggested_download_dir: String,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskRuntimeStatus {
    pub id: String,
    pub status: String,
    pub downloaded: i64,
    pub total: i64,
    pub speed: i64,
    pub upload_speed: i64,
    pub uploaded: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    #[serde(default, deserialize_with = "null_to_default")]
    pub download_dir: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub max_running: i64,
    #[serde(default, deserialize_with = "null_to_default")]
    pub protocol_config: ProtocolConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub github_mirror: GithubMirrorConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub extra: ExtraConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub proxy: ProxyConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub webhook: WebhookConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub script: ScriptConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub auto_torrent: AutoTorrentConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub archive: ArchiveConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub categories: Vec<DownloadCategory>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub auto_categorize: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub api: ApiServerConfig,
    pub auto_start_tasks: bool,
    pub auto_delete_missing_file_tasks: bool,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Default for ExtraConfig {
    fn default() -> Self {
        Self {
            theme_mode: String::new(),
            theme_color: "green".to_string(),
            ui_scale_percent: 100,
            locale: String::new(),
            last_delete_task_keep: true,
            default_direct_download: false,
            default_bt_client: true,
            notify_when_new_version: true,
            desktop_notification: true,
            show_download_progress_window: true,
            background_location_keep_alive: false,
            background_continued_processing: false,
            run_as_menubar_app: false,
            startup_window_mode: None,
            window_state: WindowStateConfig::default(),
            analytics_enabled: true,
            create_history: Vec::new(),
            rest: Map::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowStateConfig {
    pub is_maximized: bool,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtraConfig {
    pub theme_mode: String,
    pub theme_color: String,
    pub ui_scale_percent: i64,
    pub locale: String,
    pub last_delete_task_keep: bool,
    pub default_direct_download: bool,
    pub default_bt_client: bool,
    pub notify_when_new_version: bool,
    pub desktop_notification: bool,
    pub show_download_progress_window: bool,
    pub background_location_keep_alive: bool,
    pub background_continued_processing: bool,
    pub run_as_menubar_app: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub startup_window_mode: Option<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub window_state: WindowStateConfig,
    pub analytics_enabled: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub create_history: Vec<String>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl ExtraConfig {
    pub fn startup_mode(&self) -> &str {
        match self.startup_window_mode.as_deref() {
            Some("minimized") => "minimized",
            Some("tray") => "tray",
            Some("normal") => "normal",
            _ if self.run_as_menubar_app => "tray",
            _ => "normal",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProtocolConfig {
    #[serde(default, deserialize_with = "null_to_default")]
    pub http: HttpConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub bt: BtConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub ed2k: Ed2kConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub hls: HlsConfig,
    #[serde(default, deserialize_with = "null_to_default")]
    pub ftp: FtpConfig,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HttpConfig {
    pub user_agent: String,
    pub connections: i64,
    pub use_server_ctime: bool,
    pub max_retries: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BtConfig {
    #[serde(default, deserialize_with = "null_to_default")]
    pub tracker_subscribe_urls: Vec<String>,
    pub auto_update_trackers: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub custom_trackers: Vec<String>,
    pub listen_port: i64,
    pub seed_keep: bool,
    pub seed_ratio: f64,
    pub seed_time: i64,
    pub disable_dht: bool,
    pub disable_pex: bool,
    #[serde(default = "default_bt_state")]
    pub state: Value,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

fn default_bt_state() -> Value {
    json!({ "trackerSources": {}, "trackerSubscriptionStatuses": {} })
}

impl Default for BtConfig {
    fn default() -> Self {
        Self {
            tracker_subscribe_urls: Vec::new(),
            auto_update_trackers: true,
            custom_trackers: Vec::new(),
            listen_port: 0,
            seed_keep: false,
            seed_ratio: 0.0,
            seed_time: 0,
            disable_dht: false,
            disable_pex: false,
            state: default_bt_state(),
            rest: Map::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Ed2kConfig {
    pub listen_port: i64,
    pub udp_port: i64,
    pub server_addr: String,
    pub server_met: String,
    pub nodes_dat: String,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HlsConfig {
    pub segment_connections: i64,
    pub max_retries: i64,
    pub timeout_seconds: i64,
    pub prefetch_content_length: bool,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FtpConfig {
    pub connections: i64,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GithubMirrorConfig {
    pub enabled: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub mirrors: Vec<GithubMirror>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GithubMirror {
    #[serde(rename = "type")]
    pub mirror_type: String,
    pub url: String,
    pub is_built_in: bool,
    pub is_deleted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyConfig {
    pub enable: bool,
    pub system: bool,
    pub scheme: String,
    pub host: String,
    pub usr: String,
    pub pwd: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WebhookConfig {
    pub enable: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub urls: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScriptConfig {
    pub enable: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoTorrentConfig {
    pub enable: bool,
    pub delete_after_download: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ArchiveConfig {
    pub auto_extract: bool,
    pub delete_after_extract: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ApiServerConfig {
    pub enable: bool,
    pub mcp_enable: bool,
    pub network: String,
    pub address: String,
    pub token: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadCategory {
    pub name: String,
    pub path: String,
    pub name_key: String,
    pub is_built_in: bool,
    pub is_deleted: bool,
    #[serde(default, deserialize_with = "null_to_default")]
    pub extensions: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    Downloading,
    Completed,
    Paused,
    Failed,
}

#[derive(Clone, Debug)]
pub struct TaskFileNode {
    pub path: String,
    pub name: String,
    pub size_bytes: i64,
}

#[derive(Clone, Debug)]
pub struct TaskRecord {
    pub id: String,
    pub name: String,
    pub status: TaskStatus,
    pub url: String,
    pub storage_path: String,
    pub downloaded_bytes: i64,
    pub total_bytes: Option<i64>,
    pub speed_bytes: i64,
    pub upload_speed_bytes: i64,
    pub remaining_seconds: Option<i64>,
    pub progress: Option<f32>,
    pub is_folder: bool,
    pub is_group: bool,
    pub members: Vec<TaskRecord>,
    pub uploading: bool,
    pub waiting: bool,
    pub protocol: String,
    pub error: Option<TaskError>,
    pub created_at: String,
    pub updated_at: String,
    pub done_at: Option<String>,
    pub files: Vec<TaskFileNode>,
    pub request_headers: HashMap<String, String>,
    pub used_ms: i64,
}

impl TaskRecord {
    pub fn from_api(task: &Task) -> Self {
        let total_bytes = task
            .meta
            .res
            .as_ref()
            .map(|r| r.size)
            .unwrap_or(task.meta.opts.size);
        let total_bytes = if total_bytes > 0 {
            Some(total_bytes)
        } else {
            None
        };
        let downloaded_bytes = task.progress.downloaded;
        let status = match task.status.as_str() {
            "running" | "wait" => TaskStatus::Downloading,
            "done" => TaskStatus::Completed,
            "error" => TaskStatus::Failed,
            "pause" | "ready" => TaskStatus::Paused,
            _ => TaskStatus::Paused,
        };
        let file_name = if !task.name.is_empty() {
            task.name.clone()
        } else if let Some(res) = &task.meta.res {
            if !res.name.is_empty() {
                res.name.clone()
            } else if let Some(first) = res.files.first() {
                first.name.clone()
            } else if !task.meta.req.url.is_empty() {
                task.meta.req.url.clone()
            } else {
                task.id.clone()
            }
        } else if !task.meta.req.url.is_empty() {
            task.meta.req.url.clone()
        } else {
            task.id.clone()
        };
        let display_url = if !task.meta.req.raw_url.is_empty() {
            task.meta.req.raw_url.clone()
        } else {
            task.meta.req.url.clone()
        };
        let storage_path = if task.meta.opts.path.is_empty() {
            file_name.clone()
        } else {
            format!(
                "{}/{}",
                task.meta.opts.path.trim_end_matches('/'),
                file_name
            )
        };
        let progress = task_progress(
            downloaded_bytes,
            total_bytes,
            status == TaskStatus::Completed,
        );
        let remaining_seconds = if status == TaskStatus::Downloading
            && task.progress.speed > 0
            && total_bytes.map(|t| t > downloaded_bytes).unwrap_or(false)
        {
            Some(
                ((total_bytes.unwrap() - downloaded_bytes) as f64 / task.progress.speed as f64)
                    .ceil() as i64,
            )
        } else {
            None
        };
        let mut files = Vec::new();
        if let Some(res) = &task.meta.res {
            let selected: HashSet<i64> = task.meta.opts.select_files.iter().copied().collect();
            for (index, file) in res.files.iter().enumerate() {
                if selected.is_empty() || selected.contains(&(index as i64)) {
                    files.push(TaskFileNode {
                        path: file.path.clone(),
                        name: file.name.clone(),
                        size_bytes: file.size,
                    });
                }
            }
        }
        let mut request_headers = HashMap::new();
        if let Some(Value::Object(map)) = &task.meta.req.extra
            && let Some(Value::Object(headers)) = map.get("header")
        {
            for (k, v) in headers {
                if let Some(v) = v.as_str() {
                    request_headers.insert(k.clone(), v.to_string());
                }
            }
        }
        let slow = self::byte_speed(task);
        Self {
            id: task.id.clone(),
            name: file_name,
            status,
            url: display_url,
            storage_path,
            downloaded_bytes,
            total_bytes,
            speed_bytes: slow,
            upload_speed_bytes: task.progress.upload_speed,
            remaining_seconds,
            progress,
            is_folder: task
                .meta
                .res
                .as_ref()
                .map(|r| !r.name.is_empty())
                .unwrap_or(false),
            is_group: false,
            members: Vec::new(),
            uploading: task.uploading,
            waiting: task.status == "wait",
            protocol: task.protocol.clone(),
            error: task.error.clone(),
            created_at: task.created_at.clone(),
            updated_at: task.updated_at.clone(),
            done_at: task.done_at.clone(),
            files,
            request_headers,
            used_ms: task.progress.used / 1_000_000,
        }
    }

    pub fn can_pause(&self) -> bool {
        if self.is_group {
            self.members.iter().any(|m| m.can_pause())
        } else {
            self.status == TaskStatus::Downloading && !self.waiting
        }
    }

    pub fn can_resume(&self) -> bool {
        if self.is_group {
            self.members.iter().any(|m| m.can_resume())
        } else {
            self.status == TaskStatus::Paused || self.status == TaskStatus::Failed
        }
    }

    pub fn can_update_url(&self) -> bool {
        !self.is_group
            && self.protocol == "http"
            && (self.status == TaskStatus::Paused || self.status == TaskStatus::Failed)
    }

    pub fn is_indeterminate(&self) -> bool {
        self.status == TaskStatus::Downloading && !self.waiting && self.progress.is_none()
    }

    pub fn matches_search(&self, query: &str) -> bool {
        query.is_empty()
            || self.name.to_lowercase().contains(query)
            || self.url.to_lowercase().contains(query)
            || self.files.iter().any(|f| {
                format!("{}/{}", f.path, f.name)
                    .to_lowercase()
                    .contains(query)
            })
            || self.members.iter().any(|m| m.matches_search(query))
    }
}

fn byte_speed(task: &Task) -> i64 {
    if task.status == "running" {
        task.progress.speed
    } else {
        0
    }
}

pub fn task_progress(downloaded: i64, total: Option<i64>, completed: bool) -> Option<f32> {
    if completed {
        return Some(1.0);
    }
    match total {
        Some(total) if total > 0 => Some((downloaded as f32 / total as f32).clamp(0.0, 0.99)),
        _ => None,
    }
}

pub fn task_records_from_api(tasks: &[Task]) -> Vec<TaskRecord> {
    let records: HashMap<String, TaskRecord> = tasks
        .iter()
        .map(|t| (t.id.clone(), TaskRecord::from_api(t)))
        .collect();
    let mut members: HashMap<String, Vec<TaskRecord>> = HashMap::new();
    let mut metadata: HashMap<String, TaskGroup> = HashMap::new();
    for task in tasks {
        if !task.parent_id.is_empty() {
            if let Some(record) = records.get(&task.id) {
                members
                    .entry(task.parent_id.clone())
                    .or_default()
                    .push(record.clone());
            }
            if let Some(group) = &task.group {
                metadata.insert(task.parent_id.clone(), group.clone());
            }
        }
    }
    let mut emitted = HashSet::new();
    let mut result = Vec::new();
    for task in tasks {
        if task.parent_id.is_empty() || !metadata.contains_key(&task.parent_id) {
            if let Some(record) = records.get(&task.id) {
                result.push(record.clone());
            }
        } else if emitted.insert(task.parent_id.clone())
            && let (Some(group), Some(group_members)) =
                (metadata.get(&task.parent_id), members.get(&task.parent_id))
        {
            result.push(group_record(group, group_members));
        }
    }
    result.sort_by(|a, b| {
        let a_running = a.status == TaskStatus::Downloading && !a.waiting;
        let b_running = b.status == TaskStatus::Downloading && !b.waiting;
        match (a_running, b_running) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => {
                let a_time = if a.updated_at.is_empty() {
                    &a.created_at
                } else {
                    &a.updated_at
                };
                let b_time = if b.updated_at.is_empty() {
                    &b.created_at
                } else {
                    &b.updated_at
                };
                b_time.cmp(a_time)
            }
        }
    });
    result
}

fn group_record(group: &TaskGroup, members: &[TaskRecord]) -> TaskRecord {
    let running = members
        .iter()
        .any(|m| m.status == TaskStatus::Downloading && !m.waiting);
    let failed = members.iter().any(|m| m.status == TaskStatus::Failed);
    let paused = members.is_empty() || members.iter().any(|m| m.status == TaskStatus::Paused);
    let completed =
        !members.is_empty() && members.iter().all(|m| m.status == TaskStatus::Completed);
    let status = if running {
        TaskStatus::Downloading
    } else if failed {
        TaskStatus::Failed
    } else if paused {
        TaskStatus::Paused
    } else if completed {
        TaskStatus::Completed
    } else {
        TaskStatus::Downloading
    };
    let downloaded: i64 = members.iter().map(|m| m.downloaded_bytes).sum();
    let total = if members
        .iter()
        .all(|m| m.total_bytes.is_some() || m.status == TaskStatus::Completed)
    {
        Some(
            members
                .iter()
                .map(|m| m.total_bytes.unwrap_or(0))
                .sum::<i64>(),
        )
    } else {
        None
    };
    let speed: i64 = members
        .iter()
        .filter(|m| m.status == TaskStatus::Downloading && !m.waiting)
        .map(|m| m.speed_bytes)
        .sum();
    let upload_speed: i64 = members.iter().map(|m| m.upload_speed_bytes).sum();
    let progress = task_progress(downloaded, total, status == TaskStatus::Completed);
    let remaining_seconds = if status == TaskStatus::Downloading
        && speed > 0
        && total.map(|t| t > downloaded).unwrap_or(false)
    {
        Some(((total.unwrap() - downloaded) as f64 / speed as f64).ceil() as i64)
    } else {
        None
    };
    TaskRecord {
        id: group.id.clone(),
        name: group.name.clone(),
        status,
        url: String::new(),
        storage_path: group.path.clone(),
        downloaded_bytes: downloaded,
        total_bytes: total,
        speed_bytes: speed,
        upload_speed_bytes: upload_speed,
        remaining_seconds,
        progress,
        is_folder: true,
        is_group: true,
        members: members.to_vec(),
        uploading: false,
        waiting: false,
        protocol: String::new(),
        error: None,
        created_at: group.created_at.clone(),
        updated_at: members
            .iter()
            .map(|m| m.updated_at.clone())
            .max()
            .unwrap_or_default(),
        done_at: None,
        files: Vec::new(),
        request_headers: HashMap::new(),
        used_ms: 0,
    }
}

pub fn aggregate_speeds(tasks: &[Task]) -> (i64, i64) {
    let mut download = 0i64;
    let mut upload = 0i64;
    for task in tasks {
        if task.status == "running" {
            download += task.progress.speed.max(0);
        }
        if task.uploading && (task.status == "running" || task.status == "done") {
            upload += task.progress.upload_speed.max(0);
        }
    }
    (download, upload)
}

/// Owns the backend sidecar process spawned for the desktop app.
pub struct Sidecar {
    child: Child,
}

impl Sidecar {
    pub fn spawn(storage_dir: Option<PathBuf>) -> Result<(Self, String), String> {
        let binary = find_server_binary().ok_or_else(|| {
            "gopeed-server binary not found; set GOPEED_SERVER_BIN or build cmd/desktop".to_string()
        })?;
        let mut command = Command::new(&binary);
        if let Some(dir) = storage_dir {
            command.arg("--storage-dir").arg(dir);
        }
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to start {}: {e}", binary.display()))?;
        let stdout = child.stdout.take().ok_or("backend stdout unavailable")?;
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let mut address = None;
        for _ in 0..50 {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if let Some(rest) = line.trim().strip_prefix("GOPEED_LISTENING ") {
                        address = Some(rest.to_string());
                        break;
                    }
                }
                Err(e) => return Err(format!("failed to read backend address: {e}")),
            }
        }
        // Keep draining stdout so the Go server never blocks on a full pipe.
        std::thread::spawn(move || {
            let mut sink = String::new();
            while reader.read_line(&mut sink).is_ok() {
                sink.clear();
            }
        });
        let address = address.ok_or("backend exited before reporting its listen address")?;
        Ok((Self { child }, format!("http://{address}")))
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find_server_binary() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("GOPEED_SERVER_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for candidate in [dir.join("gopeed-server"), dir.join("../gopeed-server")] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let manifest_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("gopeed-server");
    if manifest_bin.is_file() {
        return Some(manifest_bin);
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("gopeed-server");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    fn start_http_fixture(payload: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(payload);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/fixture.bin")
    }

    #[test]
    fn config_roundtrip_and_download_flow() {
        let storage =
            std::env::temp_dir().join(format!("gopeed-desktop-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&storage);
        let (_sidecar, url) = Sidecar::spawn(Some(storage.clone())).expect("spawn backend");
        let api = ApiClient::new(url);

        let info = api.info().expect("info");
        assert!(!info.version.is_empty());

        // Config must deserialize despite null sections from the Go server.
        let mut config = api.get_config().expect("get config");
        assert!(config.max_running > 0);
        let output_dir = storage.join("downloads");
        std::fs::create_dir_all(&output_dir).unwrap();
        config.download_dir = output_dir.display().to_string();
        config.max_running = 3;
        config.extra.theme_mode = "dark".to_string();
        config.extra.theme_color = "blue".to_string();
        config.proxy.enable = false;
        config.protocol_config.http.connections = 4;
        api.put_config(&config).expect("put config");
        let saved = api.get_config().expect("get saved config");
        assert_eq!(saved.max_running, 3);
        assert_eq!(saved.download_dir, output_dir.display().to_string());
        assert_eq!(saved.extra.theme_color, "blue");
        assert_eq!(saved.protocol_config.http.connections, 4);

        // Resolve then create a real download through the REST sidecar.
        let payload = b"hello gopeed desktop\n";
        let fixture = start_http_fixture(payload);
        let req = Request {
            url: fixture.clone(),
            ..Request::default()
        };
        let resolved = api.resolve(&req).expect("resolve");
        assert!(!resolved.id.is_empty());
        let opts = Options {
            name: "fixture-downloaded.bin".to_string(),
            path: output_dir.display().to_string(),
            ..Options::default()
        };
        let id = api.create_task(&resolved.id, &req, &opts).expect("create");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let tasks = api.get_tasks().expect("list tasks");
            if let Some(task) = tasks.iter().find(|t| t.id == id) {
                if task.status == "done" {
                    break;
                }
                if task.status == "error" {
                    panic!("task failed: {:?}", task.error);
                }
            }
            assert!(Instant::now() < deadline, "download did not finish");
            std::thread::sleep(Duration::from_millis(100));
        }
        let file = output_dir.join("fixture-downloaded.bin");
        assert_eq!(std::fs::read(&file).unwrap(), payload);
        let status = api.get_task_status(&id).expect("status");
        assert_eq!(status.status, "done");
        let _stats = api.get_task_stats(&id).expect("stats");

        // Delete with files and verify removal.
        api.delete_task(&id, true).expect("delete");
        let deadline = Instant::now() + Duration::from_secs(5);
        while api.get_tasks().unwrap().iter().any(|t| t.id == id) {
            assert!(Instant::now() < deadline, "task was not deleted");
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&storage);
    }
}
