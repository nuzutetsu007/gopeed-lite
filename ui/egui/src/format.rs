pub fn byte_size(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut index = 0usize;
    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{} {}", value.round() as i64, units[index])
    } else {
        format!("{} {}", trim_fraction(value), units[index])
    }
}

pub fn transfer_rate_parts(bytes_per_second: i64) -> (String, &'static str) {
    let units = ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"];
    let mut value = if bytes_per_second < 0 {
        0.0
    } else {
        bytes_per_second as f64
    };
    let mut index = 0usize;
    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    let rendered = if index == 0 {
        format!("{}", value.round() as i64)
    } else {
        trim_fraction(value)
    };
    (rendered, units[index])
}

pub fn transfer_rate(bytes_per_second: i64) -> String {
    let (v, u) = transfer_rate_parts(bytes_per_second);
    format!("{v} {u}")
}

fn trim_fraction(value: f64) -> String {
    let s = format!("{value:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

pub fn format_timestamp(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    raw.replace('T', " ").replace('Z', "")
}

pub fn format_remaining(seconds: i64, i18n: &crate::i18n::I18n) -> String {
    if seconds < 60 {
        remaining_unit(seconds, i18n, "secondsRemaining")
    } else if seconds < 3600 {
        let minutes = (seconds + 59) / 60;
        remaining_unit(minutes, i18n, "minutesRemaining")
    } else {
        let hours = (seconds + 3599) / 3600;
        remaining_unit(hours, i18n, "hoursRemaining")
    }
}

fn remaining_unit(count: i64, i18n: &crate::i18n::I18n, key: &str) -> String {
    render_count_template(&i18n.t(key), count)
}

/// Render the small subset of ICU plural templates used by the l10n assets:
/// `{count, plural, =1{...} other{...}}` for English-like locales and the
/// simple `{count}` placeholder used by most other translations.
fn render_count_template(template: &str, count: i64) -> String {
    const PREFIX: &str = "{count, plural,";
    if let Some(start) = template.find(PREFIX) {
        let rest = &template[start + PREFIX.len()..];
        let branch = if count == 1 {
            plural_branch(rest, "=1").or_else(|| plural_branch(rest, "other"))
        } else {
            plural_branch(rest, "other")
        };
        if let Some(branch) = branch {
            return branch.replace("{count}", &count.to_string());
        }
    }
    template.replace("{count}", &count.to_string())
}

fn plural_branch<'a>(rest: &'a str, selector: &str) -> Option<&'a str> {
    let needle = format!("{selector}{{");
    let start = rest.find(&needle)? + needle.len();
    let mut depth = 1usize;
    for (offset, ch) in rest[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[start..start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}
