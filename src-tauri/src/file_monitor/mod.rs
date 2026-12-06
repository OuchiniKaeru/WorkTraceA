use crate::config::AppSettings;
use crate::error::{AppError, AppResult};
use crate::util::now_ms;
use notify::{Config, Event as NotifyEvent, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileObservation {
    pub event_type: String,
    pub path: String,
    pub extension: Option<String>,
    pub size_bytes: Option<u64>,
    pub timestamp: i64,
    pub source: String,
}

pub struct FileMonitor {
    watcher: RecommendedWatcher,
    rx: mpsc::UnboundedReceiver<FileObservation>,
}

impl FileMonitor {
    pub fn start(settings: &AppSettings) -> AppResult<Self> {
        let (tx, rx) = mpsc::unbounded_channel::<FileObservation>();
        let extensions = settings.excluded_extensions.clone();
        let max_size = settings.max_file_size_bytes;
        let exclude_temp = settings.exclude_temp_files;
        let excluded_folders: Vec<PathBuf> = settings
            .excluded_folders
            .iter()
            .map(|p| PathBuf::from(p.replace('\\', "/")))
            .collect();

        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<NotifyEvent>| {
                if let Ok(event) = res {
                    for observation in translate_event(event, &extensions, exclude_temp, max_size, &excluded_folders) {
                        let _ = tx.send(observation);
                    }
                }
            },
            Config::default(),
        )
        .map_err(|e| AppError::Monitor(format!("file watcher init failed: {e}")))?;

        for folder in settings.watched_folders.iter().filter(|f| f.enabled) {
            let path = Path::new(&folder.path);
            if !path.exists() {
                tracing::warn!("watched folder does not exist: {}", folder.path);
                continue;
            }
            let mode = if folder.recursive {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            watcher
                .watch(path, mode)
                .map_err(|e| AppError::Monitor(format!("watch {} failed: {e}", folder.path)))?;
        }

        Ok(Self { watcher, rx })
    }

    pub async fn recv(&mut self) -> Option<FileObservation> {
        self.rx.recv().await
    }

    pub fn is_active(&self) -> bool {
        true
    }
}

fn translate_event(
    event: NotifyEvent,
    excluded_extensions: &[String],
    exclude_temp: bool,
    max_size: u64,
    excluded_folders: &[PathBuf],
) -> Vec<FileObservation> {
    let timestamp = now_ms();
    let mut observations = Vec::new();
    let paths: Vec<PathBuf> = event.paths.clone();
    for path in &paths {
        if is_excluded(path, excluded_extensions, exclude_temp, excluded_folders) {
            continue;
        }
        let extension = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()));
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len());
        if let Some(size) = size {
            if size > max_size {
                continue;
            }
        }
        let event_type = match event.kind {
            EventKind::Create(_) => "file.created",
            EventKind::Modify(_) => "file.modified",
            EventKind::Remove(_) => "file.deleted",
            _ => continue,
        };
        observations.push(FileObservation {
            event_type: event_type.to_string(),
            path: normalize(path),
            extension,
            size_bytes: size,
            timestamp,
            source: "notify".to_string(),
        });
    }

    // notify reports renames as a From/To pair; emit a single rename event.
    if matches!(event.kind, EventKind::Modify(notify::event::ModifyKind::Name(_))) && paths.len() >= 2 {
        let from = normalize(&paths[0]);
        let to = normalize(&paths[1]);
        if from != to
            && !is_excluded(Path::new(&from), excluded_extensions, exclude_temp, excluded_folders)
            && !is_excluded(Path::new(&to), excluded_extensions, exclude_temp, excluded_folders)
        {
            observations.retain(|o| o.path != from && o.path != to);
            observations.push(FileObservation {
                event_type: "file.renamed".to_string(),
                path: to,
                extension: paths[1].extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())),
                size_bytes: None,
                timestamp,
                source: "notify".to_string(),
            });
        }
    }
    observations
}

fn is_excluded(
    path: &Path,
    excluded_extensions: &[String],
    exclude_temp: bool,
    excluded_folders: &[PathBuf],
) -> bool {
    let normalized = normalize(path);
    let lower = normalized.to_lowercase();
    if excluded_extensions.iter().any(|ext| lower.ends_with(&ext.to_lowercase())) {
        return true;
    }
    if exclude_temp {
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if name.starts_with('~') || name.starts_with('.') || name.contains(".tmp") {
            return true;
        }
    }
    excluded_folders.iter().any(|folder| {
        let f = normalize(folder).to_lowercase();
        lower.starts_with(&f)
    })
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excluded_extensions_and_temp_files() {
        let exts = vec![".tmp".to_string()];
        assert!(is_excluded(Path::new("C:/Work/a.TMP"), &exts, true, &[]));
        assert!(is_excluded(Path::new("C:/Work/~$report.xlsx"), &exts, true, &[]));
        assert!(!is_excluded(Path::new("C:/Work/report.xlsx"), &exts, true, &[]));
    }
}
