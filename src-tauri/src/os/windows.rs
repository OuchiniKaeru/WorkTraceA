use crate::error::{AppError, AppResult};
use crate::models::MonitorCapabilities;
use crate::os::{ActiveWindow, ActivityMonitor};
use crate::util::now_ms;
use std::path::Path;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
};

pub struct WindowsMonitor {
    running: bool,
}

impl WindowsMonitor {
    pub fn new() -> Self {
        Self { running: false }
    }
}

impl ActivityMonitor for WindowsMonitor {
    fn start(&mut self) -> AppResult<()> {
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) -> AppResult<()> {
        self.running = false;
        Ok(())
    }

    fn capabilities(&self) -> MonitorCapabilities {
        MonitorCapabilities {
            active_window: true,
            process_info: true,
            file_watch: true,
            browser_events: false,
            office_events: false,
            screen_capture: false,
            clipboard_events: false,
            platform: "windows".to_string(),
            notes: vec![
                "Windows API from user session; no keyboard or clipboard content is read.".to_string(),
            ],
        }
    }

    fn poll(&self) -> AppResult<Option<ActiveWindow>> {
        if !self.running {
            return Ok(None);
        }
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() {
                return Ok(None);
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return Ok(None);
            }

            let title_len = GetWindowTextLengthW(hwnd);
            let mut title = vec![0u16; (title_len.max(0) as usize) + 1];
            let read = GetWindowTextW(hwnd, &mut title);
            let title = if read > 0 {
                String::from_utf16_lossy(&title[..read as usize])
            } else {
                String::new()
            };

            let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                .map_err(|e| AppError::Monitor(format!("OpenProcess({pid}) failed: {e}")))?;

            let mut buffer = vec![0u16; 4096];
            let mut size = buffer.len() as u32;
            let exe = match QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut size) {
                Ok(()) => {
                    let s = String::from_utf16_lossy(&buffer[..size as usize]);
                    Some(s)
                }
                Err(_) => None,
            };
            let _ = CloseHandle(handle);

            let process_name = exe
                .as_deref()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("pid_{pid}"));
            let app_name = Path::new(&process_name)
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| process_name.clone());

            Ok(Some(ActiveWindow {
                process_id: pid,
                process_name,
                app_name,
                title,
                executable_path: exe,
                captured_at: now_ms(),
            }))
        }
    }
}
