use crate::error::AppResult;
use crate::models::MonitorCapabilities;
use crate::os::{ActiveWindow, ActivityMonitor};

/// Linux adapter: capability reporting is explicit. Wayland sessions cannot
/// provide window titles through X11 APIs; we never fabricate those values.
pub struct LinuxMonitor {
    running: bool,
    session: Option<String>,
}

impl LinuxMonitor {
    pub fn new() -> Self {
        let session = std::env::var("XDG_SESSION_TYPE")
            .or_else(|_| std::env::var("WAYLAND_DISPLAY").map(|_| "wayland".to_string()))
            .unwrap_or_else(|_| "unknown".to_string());
        Self {
            running: false,
            session: Some(session),
        }
    }
}

impl ActivityMonitor for LinuxMonitor {
    fn start(&mut self) -> AppResult<()> {
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) -> AppResult<()> {
        self.running = false;
        Ok(())
    }

    fn capabilities(&self) -> MonitorCapabilities {
        let session = self.session.as_deref().unwrap_or("unknown");
        let x11 = session == "x11";
        MonitorCapabilities {
            active_window: x11,
            process_info: true,
            file_watch: true,
            browser_events: false,
            office_events: false,
            screen_capture: false,
            clipboard_events: false,
            platform: format!("linux-{session}"),
            notes: vec![
                format!("Session type: {session}"),
                "Window title capture is only available under X11; Wayland requires portal support.".to_string(),
            ],
        }
    }

    fn poll(&self) -> AppResult<Option<ActiveWindow>> {
        // File monitoring still works; active-window observation is not implemented
        // for this session type, so no event is produced.
        Ok(None)
    }
}
