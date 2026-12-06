use crate::error::AppResult;
use crate::models::MonitorCapabilities;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveWindow {
    pub process_id: u32,
    pub process_name: String,
    pub app_name: String,
    pub title: String,
    pub executable_path: Option<String>,
    pub captured_at: i64,
}

/// OS-specific observation source. Implementations never write to the database.
pub trait ActivityMonitor: Send {
    fn start(&mut self) -> AppResult<()>;
    fn stop(&mut self) -> AppResult<()>;
    fn capabilities(&self) -> MonitorCapabilities;
    fn poll(&self) -> AppResult<Option<ActiveWindow>>;
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::WindowsMonitor;

#[cfg(not(windows))]
mod linux;
#[cfg(not(windows))]
pub use linux::LinuxMonitor;

pub fn create_monitor() -> Box<dyn ActivityMonitor> {
    #[cfg(windows)]
    {
        Box::new(WindowsMonitor::new())
    }
    #[cfg(not(windows))]
    {
        Box::new(LinuxMonitor::new())
    }
}
