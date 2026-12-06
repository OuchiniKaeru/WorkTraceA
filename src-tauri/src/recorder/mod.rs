use crate::config::AppSettings;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::event_pipeline::EventPipeline;
use crate::file_monitor::FileMonitor;
use crate::models::{ApplicationInfo, MonitorCapabilities, RecordingStatus, TargetInfo, WorkEvent};
use crate::os::{create_monitor, ActivityMonitor};
use crate::privacy::PrivacyFilter;
use crate::session;
use crate::util::{new_id, now_ms};
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Mutex, RwLock};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Serialize)]
pub struct RecorderStatus {
    pub status: String,
    pub session_id: Option<String>,
    pub started_at: Option<i64>,
    pub last_event_at: Option<i64>,
    pub dropped_events: u64,
    pub watched_folders: usize,
}

struct RecorderInner {
    status: RecordingStatus,
    session_id: Option<String>,
    started_at: Option<i64>,
    last_event_at: Option<i64>,
    monitor: Arc<Mutex<Box<dyn ActivityMonitor>>>,
    stop_signal: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    pipeline: Option<Arc<EventPipeline>>,
    capabilities: MonitorCapabilities,
}

pub struct Recorder {
    db: Database,
    settings: Arc<RwLock<AppSettings>>,
    inner: Mutex<RecorderInner>,
}

impl Recorder {
    pub fn new(db: Database, settings: Arc<RwLock<AppSettings>>) -> Self {
        let monitor = create_monitor();
        let capabilities = monitor.capabilities();
        let (stop_signal, _) = watch::channel(false);
        Self {
            db,
            settings,
            inner: Mutex::new(RecorderInner {
                status: RecordingStatus::Stopped,
                session_id: None,
                started_at: None,
                last_event_at: None,
                monitor: Arc::new(Mutex::new(monitor)),
                stop_signal,
                tasks: Vec::new(),
                pipeline: None,
                capabilities,
            }),
        }
    }

    pub async fn start(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().await;
        if !matches!(inner.status, RecordingStatus::Stopped) {
            return Err(AppError::Monitor(format!(
                "recorder is already {}",
                inner.status.as_str()
            )));
        }
        let settings = self.settings.read().await.clone();
        settings.validate()?;

        let pipeline = Arc::new(EventPipeline::start(self.db.clone(), &settings).await);
        let session_id = session::start_session(&self.db, "desktop").await?;
        let now = now_ms();

        inner.monitor.lock().await.start()?;
        let (stop_signal, _) = watch::channel(false);
        inner.stop_signal = stop_signal;
        inner.session_id = Some(session_id.clone());
        inner.started_at = Some(now);
        inner.pipeline = Some(pipeline.clone());
        let capabilities = inner.monitor.lock().await.capabilities();
        inner.capabilities = capabilities;

        emit(
            &pipeline,
            &settings,
            &session_id,
            "system",
            "session.started",
            now,
            None,
            None,
            serde_json::json!({"source": "desktop"}),
        )
        .await;

        // Active window polling task: emits only state changes.
        let monitor = inner.monitor.clone();
        let mut stop_rx = inner.stop_signal.subscribe();
        let session_for_task = session_id.clone();
        let settings_for_task = settings.clone();
        let pipeline_for_task = pipeline.clone();
        inner.tasks.push(tokio::spawn(async move {
            let mut last: Option<(u32, String)> = None;
            let mut last_change = now_ms();
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => break,
                    _ = tokio::time::sleep(Duration::from_millis(700)) => {}
                }
                let observation = monitor.lock().await.poll();
                match observation {
                    Ok(Some(window)) => {
                        let key = (window.process_id, window.title.clone());
                        if last.as_ref() != Some(&key) {
                            let ts = now_ms();
                            let duration = ts.saturating_sub(last_change);
                            let application = ApplicationInfo {
                                name: window.app_name.clone(),
                                process_name: window.process_name.clone(),
                                process_id: Some(window.process_id),
                                executable_path: window.executable_path.clone(),
                            };
                            let target = TargetInfo {
                                target_type: "window".to_string(),
                                path: None,
                                extension: None,
                                title: if settings_for_task.privacy.store_window_titles {
                                    Some(window.title.clone())
                                } else {
                                    None
                                },
                                url: None,
                            };
                            emit(
                                &pipeline_for_task,
                                &settings_for_task,
                                &session_for_task,
                                "windows",
                                "app.activated",
                                ts,
                                Some(application),
                                Some(target.clone()),
                                serde_json::json!({"pid": window.process_id}),
                            )
                            .await;
                            emit(
                                &pipeline_for_task,
                                &settings_for_task,
                                &session_for_task,
                                "windows",
                                "window.activated",
                                ts,
                                None,
                                Some(target),
                                serde_json::json!({"duration_ms": duration}),
                            )
                            .await;
                            last = Some(key);
                            last_change = ts;
                        }
                    }
                    Ok(None) => {}
                    Err(err) => tracing::warn!("activity monitor poll failed: {err}"),
                }
            }
        }));

        // File monitoring task.
        match FileMonitor::start(&settings) {
            Ok(mut file_monitor) => {
                let mut stop_rx = inner.stop_signal.subscribe();
                let session_for_task = session_id.clone();
                let settings_for_task = settings.clone();
                let pipeline_for_task = pipeline.clone();
                inner.tasks.push(tokio::spawn(async move {
                    loop {
                        tokio::select! {
                            _ = stop_rx.changed() => break,
                            observation = file_monitor.recv() => {
                                match observation {
                                    Some(obs) => {
                                        let target = TargetInfo {
                                            target_type: "file".to_string(),
                                            path: Some(obs.path),
                                            extension: obs.extension,
                                            title: None,
                                            url: None,
                                        };
                                        emit(
                                            &pipeline_for_task,
                                            &settings_for_task,
                                            &session_for_task,
                                            &obs.source,
                                            &obs.event_type,
                                            obs.timestamp,
                                            None,
                                            Some(target),
                                            serde_json::json!({"size_bytes": obs.size_bytes}),
                                        ).await;
                                    }
                                    None => break,
                                }
                            }
                        }
                    }
                }));
            }
            Err(err) => tracing::error!("file monitor could not start: {err}"),
        }

        inner.status = RecordingStatus::Recording;
        Ok(())
    }

    pub async fn pause(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().await;
        if !matches!(inner.status, RecordingStatus::Recording) {
            return Err(AppError::Monitor("recorder is not recording".into()));
        }
        let _ = inner.stop_signal.send(true);
        for task in inner.tasks.drain(..) {
            task.abort();
        }
        inner.monitor.lock().await.stop()?;
        if let Some(session_id) = &inner.session_id {
            session::set_status(&self.db, session_id, "paused").await?;
        }
        inner.status = RecordingStatus::Paused;
        Ok(())
    }

    pub async fn resume(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().await;
        if !matches!(inner.status, RecordingStatus::Paused) {
            return Err(AppError::Monitor("recorder is not paused".into()));
        }
        let pipeline = inner
            .pipeline
            .clone()
            .ok_or_else(|| AppError::Monitor("event pipeline missing".into()))?;
        let session_id = inner
            .session_id
            .clone()
            .ok_or_else(|| AppError::Monitor("session missing".into()))?;
        let settings = self.settings.read().await.clone();
        inner.monitor.lock().await.start()?;
        let (stop_signal, _) = watch::channel(false);
        inner.stop_signal = stop_signal;
        session::set_status(&self.db, &session_id, "recording").await?;

        let monitor = inner.monitor.clone();
        let mut stop_rx = inner.stop_signal.subscribe();
        let pipeline_for_task = pipeline.clone();
        let session_for_task = session_id.clone();
        let settings_for_task = settings.clone();
        inner.tasks.push(tokio::spawn(async move {
            let mut last: Option<(u32, String)> = None;
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => break,
                    _ = tokio::time::sleep(Duration::from_millis(700)) => {}
                }
                if let Ok(Some(window)) = monitor.lock().await.poll() {
                    let key = (window.process_id, window.title.clone());
                    if last.as_ref() != Some(&key) {
                        let application = ApplicationInfo {
                            name: window.app_name.clone(),
                            process_name: window.process_name.clone(),
                            process_id: Some(window.process_id),
                            executable_path: window.executable_path.clone(),
                        };
                        let target = TargetInfo {
                            target_type: "window".to_string(),
                            path: None,
                            extension: None,
                            title: Some(window.title.clone()),
                            url: None,
                        };
                        emit(
                            &pipeline_for_task,
                            &settings_for_task,
                            &session_for_task,
                            "windows",
                            "app.activated",
                            now_ms(),
                            Some(application),
                            Some(target),
                            serde_json::json!({}),
                        )
                        .await;
                        last = Some(key);
                    }
                }
            }
        }));

        match FileMonitor::start(&settings) {
            Ok(mut file_monitor) => {
                let mut stop_rx = inner.stop_signal.subscribe();
                let pipeline_for_task = pipeline.clone();
                let session_for_task = session_id.clone();
                let settings_for_task = settings.clone();
                inner.tasks.push(tokio::spawn(async move {
                    loop {
                        tokio::select! {
                            _ = stop_rx.changed() => break,
                            observation = file_monitor.recv() => {
                                if let Some(obs) = observation {
                                    let target = TargetInfo {
                                        target_type: "file".to_string(),
                                        path: Some(obs.path),
                                        extension: obs.extension,
                                        title: None,
                                        url: None,
                                    };
                                    emit(
                                        &pipeline_for_task,
                                        &settings_for_task,
                                        &session_for_task,
                                        &obs.source,
                                        &obs.event_type,
                                        obs.timestamp,
                                        None,
                                        Some(target),
                                        serde_json::json!({}),
                                    ).await;
                                } else { break; }
                            }
                        }
                    }
                }));
            }
            Err(err) => tracing::error!("file monitor could not restart: {err}"),
        }

        inner.status = RecordingStatus::Recording;
        Ok(())
    }

    pub async fn stop(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().await;
        if matches!(inner.status, RecordingStatus::Stopped) {
            return Ok(());
        }
        let _ = inner.stop_signal.send(true);
        for task in inner.tasks.drain(..) {
            task.abort();
        }
        inner.monitor.lock().await.stop()?;
        let settings = self.settings.read().await.clone();
        let pipeline = inner.pipeline.take();
        let session_id = inner.session_id.clone();
        if let (Some(pipeline), Some(session_id)) = (&pipeline, &session_id) {
            emit(
                pipeline,
                &settings,
                session_id,
                "system",
                "session.ended",
                now_ms(),
                None,
                None,
                serde_json::json!({}),
            )
            .await;
            pipeline.flush().await?;
            pipeline.stop().await?;
            session::end_session(&self.db, session_id).await?;
        }
        inner.status = RecordingStatus::Stopped;
        inner.session_id = None;
        Ok(())
    }

    pub async fn status(&self) -> RecorderStatus {
        let inner = self.inner.lock().await;
        let dropped = match &inner.pipeline {
            Some(p) => p.lost_count(),
            None => 0,
        };
        RecorderStatus {
            status: inner.status.as_str().to_string(),
            session_id: inner.session_id.clone(),
            started_at: inner.started_at,
            last_event_at: inner.last_event_at,
            dropped_events: dropped,
            watched_folders: self.settings.read().await.watched_folders.len(),
        }
    }

    pub async fn capabilities(&self) -> MonitorCapabilities {
        let inner = self.inner.lock().await;
        inner.capabilities.clone()
    }
}

async fn emit(
    pipeline: &Arc<EventPipeline>,
    settings: &AppSettings,
    session_id: &str,
    source: &str,
    event_type: &str,
    timestamp: i64,
    application: Option<ApplicationInfo>,
    target: Option<TargetInfo>,
    attributes: serde_json::Value,
) {
    let mut event = WorkEvent::new(
        new_id("evt"),
        session_id.to_string(),
        source,
        event_type,
        timestamp,
    );
    event.application = application;
    event.target = target;
    event.attributes = attributes;
    let filter = PrivacyFilter::new(settings);
    if filter.apply(&mut event) {
        if let Err(err) = pipeline.submit(event).await {
            tracing::warn!("event submission failed: {err}");
        }
    }
}

