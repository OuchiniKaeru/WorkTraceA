use crate::config::{AppSettings, PrivacySettings};
use crate::models::WorkEvent;
use regex::Regex;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct PrivacyFilter {
    settings: PrivacySettings,
    excluded_apps: Vec<String>,
    excluded_folders: Vec<String>,
    email_re: Regex,
    windows_path_re: Regex,
    unix_path_re: Regex,
    sensitive_re: Regex,
    digit_re: Regex,
}

impl PrivacyFilter {
    pub fn new(settings: &AppSettings) -> Self {
        let mut patterns = settings.privacy.sensitive_title_patterns.clone();
        patterns.extend(settings.privacy.sensitive_apps.clone());
        let sensitive_re = Regex::new(&patterns
            .iter()
            .map(|p| regex::escape(p))
            .collect::<Vec<_>>()
            .join("|"))
            .unwrap_or_else(|_| Regex::new("(?!)").unwrap());

        Self {
            settings: settings.privacy.clone(),
            excluded_apps: settings
                .excluded_apps
                .iter()
                .chain(settings.privacy.sensitive_apps.iter())
                .map(|s| s.to_lowercase())
                .collect(),
            excluded_folders: settings
                .excluded_folders
                .iter()
                .map(|s| normalize_path(s).to_lowercase())
                .collect(),
            email_re: Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap(),
            windows_path_re: Regex::new(r"(?i)(?:[a-z]:\\|\\\\)[^\s]+").unwrap(),
            unix_path_re: Regex::new(r"(?:/Users/|/home/)[^/\s]+").unwrap(),
            sensitive_re,
            digit_re: Regex::new(r"\b\d{6,}\b").unwrap(),
        }
    }

    /// Returns false when the event must be dropped before persistence.
    pub fn apply(&self, event: &mut WorkEvent) -> bool {
        if let Some(app) = &event.application {
            if self.is_app_excluded(&app.name) || self.is_app_excluded(&app.process_name) {
                return false;
            }
            if self.settings.sensitive_apps.iter().any(|s| {
                app.name.to_lowercase().contains(&s.to_lowercase())
                    || app.process_name.to_lowercase().contains(&s.to_lowercase())
            }) {
                return false;
            }
        }

        if let Some(target) = &mut event.target {
            if let Some(path) = &target.path {
                if self.is_folder_excluded(path) {
                    return false;
                }
                if self.settings.mask_paths {
                    let ext = target.extension.clone().unwrap_or_default();
                    target.path = Some(format!("<masked-path>{}", ext));
                }
            }
            if let Some(title) = &mut target.title {
                if !self.settings.store_window_titles {
                    *title = String::new();
                } else {
                    *title = self.mask_text(title);
                }
            }
            if let Some(url) = &mut target.url {
                *url = self.mask_text(url);
            }
        }

        // Never allow unbounded attributes to reach storage.
        let mut attrs = event.attributes.clone();
        truncate_values(&mut attrs, 256, 32);
        event.attributes = attrs;
        event.privacy.classification = "internal".to_string();
        event.privacy.masked = self.settings.mask_paths || self.settings.mask_window_titles;
        true
    }

    pub fn is_app_excluded(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        self.excluded_apps.iter().any(|ex| lower.contains(ex))
    }

    pub fn is_folder_excluded(&self, path: &str) -> bool {
        let normalized = normalize_path(path).to_lowercase();
        self.excluded_folders
            .iter()
            .any(|ex| normalized.starts_with(ex))
    }

    pub fn mask_text(&self, text: &str) -> String {
        let mut result = text.to_string();
        if self.settings.mask_emails {
            result = self.email_re.replace_all(&result, "<email>").to_string();
        }
        if self.settings.mask_paths {
            result = self.windows_path_re.replace_all(&result, "<path>").to_string();
            result = self.unix_path_re.replace_all(&result, "<path>").to_string();
        }
        result = self.sensitive_re.replace_all(&result, "***").to_string();
        result = self.digit_re.replace_all(&result, "<number>").to_string();
        if result.chars().count() > 200 {
            result = result.chars().take(200).collect::<String>() + "…";
        }
        result
    }

    /// Sanitizes arbitrary JSON before it is sent to an external AI agent.
    pub fn sanitize_for_ai(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.mask_text(s)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.sanitize_for_ai(v)).collect()),
            Value::Object(map) => {
                let mut out = serde_json::Map::new();
                for (key, val) in map {
                    let lower = key.to_lowercase();
                    if ["password", "token", "secret", "api_key", "apikey", "authorization", "credential"]
                        .iter()
                        .any(|k| lower.contains(k))
                    {
                        out.insert(key.clone(), Value::String("<redacted>".to_string()));
                    } else {
                        out.insert(key.clone(), self.sanitize_for_ai(val));
                    }
                }
                Value::Object(out)
            }
            other => other.clone(),
        }
    }
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_string()
}

fn truncate_values(value: &mut Value, max_chars: usize, max_keys: usize) {
    match value {
        Value::String(s) => {
            if s.chars().count() > max_chars {
                *s = s.chars().take(max_chars).collect::<String>() + "…";
            }
        }
        Value::Array(items) => {
            items.truncate(max_keys);
            for item in items.iter_mut() {
                truncate_values(item, max_chars, max_keys);
            }
        }
        Value::Object(map) => {
            if map.len() > max_keys {
                let keys: Vec<String> = map.keys().take(max_keys).cloned().collect();
                map.retain(|k, _| keys.contains(k));
            }
            for val in map.values_mut() {
                truncate_values(val, max_chars, max_keys);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ApplicationInfo, TargetInfo};

    fn filter() -> PrivacyFilter {
        let mut settings = AppSettings::default();
        settings.excluded_apps.push("PasswordVault".to_string());
        settings.excluded_folders.push("C:/Secret".to_string());
        PrivacyFilter::new(&settings)
    }

    #[test]
    fn excludes_apps_and_folders() {
        let f = filter();
        assert!(f.is_app_excluded("passwordvault.exe"));
        assert!(f.is_folder_excluded("c:\\secret\\sub\\a.xlsx"));
        assert!(!f.is_app_excluded("EXCEL.EXE"));
    }

    #[test]
    fn masks_event_target() {
        let f = filter();
        let mut e = WorkEvent::new("e".into(), "s".into(), "windows", "file.created", 0);
        e.target = Some(TargetInfo {
            target_type: "file".into(),
            path: Some("C:/Users/taro/ report.xlsx".into()),
            extension: Some(".xlsx".into()),
            title: Some("Password input - taro@example.com".into()),
            url: None,
        });
        assert!(f.apply(&mut e));
        let t = e.target.unwrap();
        assert_eq!(t.path.as_deref(), Some("<masked-path>.xlsx"));
        assert!(!t.title.unwrap().contains("example.com"));
        assert!(e.privacy.masked);
    }

    #[test]
    fn drops_excluded_app_event() {
        let f = filter();
        let mut e = WorkEvent::new("e".into(), "s".into(), "windows", "app.activated", 0);
        e.application = Some(ApplicationInfo {
            name: "PasswordVault".into(),
            process_name: "vault.exe".into(),
            ..Default::default()
        });
        assert!(!f.apply(&mut e));
    }

    #[test]
    fn sanitizes_ai_payload() {
        let f = filter();
        let input = serde_json::json!({"api_key": "abc", "path": "C:\\Users\\taro\\x.xlsx", "name": "taro@example.com"});
        let out = f.sanitize_for_ai(&input);
        assert_eq!(out["api_key"], "<redacted>");
        assert!(!out["name"].as_str().unwrap().contains("example.com"));
    }
}
