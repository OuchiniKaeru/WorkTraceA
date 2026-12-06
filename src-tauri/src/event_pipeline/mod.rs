use crate::config::AppSettings;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::WorkEvent;
use crate::repository::{insert_event_batch, record_event_loss};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio::task::JoinHandle;

const DEDUPLICATE_WINDOW_MS: i64 = 1_500;

pub struct EventPipeline {
    db: Database,
    sender: mpsc::Sender<WorkEvent>,
    flush_sender: mpsc::Sender<oneshot::Sender<()>>,
    stop_sender: mpsc::Sender<()>,
    lost: Arc<AtomicU64>,
    recent: Arc<Mutex<HashMap<String, i64>>>,
    task: Option<JoinHandle<()>>,
}

impl EventPipeline {
    pub async fn start(db: Database, settings: &AppSettings) -> Self {
        let (sender, mut receiver) = mpsc::channel::<WorkEvent>(settings.queue_capacity);
        let (flush_sender, mut flush_receiver) = mpsc::channel::<oneshot::Sender<()>>(4);
        let (stop_sender, mut stop_receiver) = mpsc::channel::<()>(1);
        let lost = Arc::new(AtomicU64::new(0));
        let batch_size = settings.event_batch_size;
        let flush_ms = settings.event_flush_ms;

        let writer_db = db.clone();
        let writer_lost = lost.clone();
        let task: JoinHandle<()> = tokio::spawn(async move {
            let mut batch: Vec<WorkEvent> = Vec::with_capacity(batch_size);
            let mut interval = tokio::time::interval(Duration::from_millis(flush_ms.max(100)));
            interval.tick().await;
            loop {
                tokio::select! {
                    event = receiver.recv() => {
                        match event {
                            Some(event) => {
                                batch.push(event);
                                if batch.len() >= batch_size {
                                    write_with_retry(&writer_db, &mut batch, &writer_lost).await;
                                }
                            }
                            None => {
                                write_with_retry(&writer_db, &mut batch, &writer_lost).await;
                                break;
                            }
                        }
                    }
                    _ = interval.tick() => {
                        write_with_retry(&writer_db, &mut batch, &writer_lost).await;
                    }
                    Some(reply) = flush_receiver.recv() => {
                        write_with_retry(&writer_db, &mut batch, &writer_lost).await;
                        let _ = reply.send(());
                    }
                    _ = stop_receiver.recv() => {
                        while let Ok(event) = receiver.try_recv() {
                            batch.push(event);
                        }
                        write_with_retry(&writer_db, &mut batch, &writer_lost).await;
                        break;
                    }
                }
            }
        });

        Self {
            db,
            sender,
            flush_sender,
            stop_sender,
            lost,
            recent: Arc::new(Mutex::new(HashMap::new())),
            task: Some(task),
        }
    }

    /// Applies debouncing and enqueues the event. Full queues are recorded as loss.
    pub async fn submit(&self, event: WorkEvent) -> AppResult<()> {
        let key = format!(
            "{}|{}|{}|{}",
            event.event_type,
            event.application.as_ref().map(|a| a.process_name.as_str()).unwrap_or(""),
            event.target.as_ref().and_then(|t| t.path.as_deref()).unwrap_or(""),
            event.target.as_ref().and_then(|t| t.title.as_deref()).unwrap_or("")
        );
        {
            let mut recent = self.recent.lock().await;
            if recent.len() > 5_000 {
                recent.clear();
            }
            if let Some(last) = recent.get(&key) {
                if event.timestamp.saturating_sub(*last) < DEDUPLICATE_WINDOW_MS {
                    return Ok(());
                }
            }
            recent.insert(key, event.timestamp);
        }
        match self.sender.try_send(event) {
            Ok(()) => Ok(()),
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.lost.fetch_add(1, Ordering::Relaxed);
                Err(AppError::Monitor("event queue full; event dropped".to_string()))
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                Err(AppError::Monitor("event pipeline is closed".to_string()))
            }
        }
    }

    pub async fn flush(&self) -> AppResult<()> {
        let (reply, wait) = oneshot::channel();
        self.flush_sender
            .send(reply)
            .await
            .map_err(|_| AppError::Monitor("event pipeline is closed".to_string()))?;
        wait.await.map_err(|_| AppError::Monitor("flush interrupted".to_string()))?;
        Ok(())
    }

    /// Signals the writer task to drain and exit without consuming the pipeline.
    pub async fn stop(&self) -> AppResult<()> {
        let _ = self.stop_sender.send(()).await;
        record_event_loss(&self.db, "queue_shutdown", self.lost.swap(0, Ordering::Relaxed)).await?;
        Ok(())
    }

    pub async fn shutdown(&mut self) -> AppResult<()> {
        if let Some(task) = self.task.take() {
            let _ = self.stop_sender.send(()).await;
            let _ = task.await;
            record_event_loss(&self.db, "queue_shutdown", self.lost.swap(0, Ordering::Relaxed)).await?;
        }
        Ok(())
    }

    pub fn lost_count(&self) -> u64 {
        self.lost.load(Ordering::Relaxed)
    }
}

async fn write_with_retry(db: &Database, batch: &mut Vec<WorkEvent>, lost: &AtomicU64) {
    if batch.is_empty() {
        return;
    }
    for attempt in 0..3 {
        match insert_event_batch(db, batch).await {
            Ok(_) => {
                batch.clear();
                return;
            }
            Err(err) => {
                tracing::warn!("batch write failed (attempt {}): {}", attempt + 1, err);
                tokio::time::sleep(Duration::from_millis(50 * (attempt + 1) as u64)).await;
            }
        }
    }
    lost.fetch_add(batch.len() as u64, Ordering::Relaxed);
    let _ = record_event_loss(db, "sqlite_write_failed", batch.len() as u64).await;
    batch.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_window_constant_is_reasonable() {
        assert!(DEDUPLICATE_WINDOW_MS >= 1_000 && DEDUPLICATE_WINDOW_MS <= 5_000);
    }
}
