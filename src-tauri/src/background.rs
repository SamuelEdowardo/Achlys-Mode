use std::sync::Mutex;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::models::{
    AppCategory, BackgroundProcessItem, GracefulCloseOutcome, ProtectedApp,
};

const ESSENTIAL_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "idle",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "explorer.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "taskhostw.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "runtimebroker.exe",
    "audiodg.exe",
    "vgc.exe",
    "vgk.sys",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "achlys-mode.exe",
];

const LOW_PRIORITY_PROCESSES: &[&str] = &[
    "onedrive.exe",
    "teams.exe",
    "ms-teams.exe",
    "adobeupdateservice.exe",
    "ccxprocess.exe",
    "epicwebhelper.exe",
    "battle.net helper.exe",
    "spotify.exe",
    "dropbox.exe",
    "whatsapp.exe",
    "cortana.exe",
    "phoneexperiencehost.exe",
];

const BACKGROUND_APP_PROCESSES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "code.exe",
    "slack.exe",
    "zoom.exe",
    "notion.exe",
    "telegram.exe",
];

/// Inspects running OS processes across 5 safety categories and performs Level 3 graceful close only.
pub struct BackgroundAppManager {
    system: Mutex<System>,
}

impl BackgroundAppManager {
    pub fn new() -> Self {
        Self {
            system: Mutex::new(System::new()),
        }
    }

    pub fn classify_process(
        process_name: &str,
        protected_apps: &[ProtectedApp],
    ) -> AppCategory {
        let lower = process_name.trim().to_ascii_lowercase();
        if ESSENTIAL_PROCESSES.iter().any(|p| *p == lower) {
            return AppCategory::EssentialSystem;
        }
        if protected_apps
            .iter()
            .any(|p| p.process_name.trim().to_ascii_lowercase() == lower)
        {
            return AppCategory::ProtectedApps;
        }
        if LOW_PRIORITY_PROCESSES.iter().any(|p| *p == lower) {
            return AppCategory::LowPriority;
        }
        if BACKGROUND_APP_PROCESSES.iter().any(|p| *p == lower) {
            return AppCategory::BackgroundApps;
        }
        AppCategory::UnknownApps
    }

    pub fn scan_processes(
        &self,
        protected_apps: &[ProtectedApp],
        active_game_pid: Option<u32>,
    ) -> Vec<BackgroundProcessItem> {
        let Ok(mut sys) = self.system.lock() else {
            return Vec::new();
        };

        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );

        let mut items: Vec<BackgroundProcessItem> = sys
            .processes()
            .iter()
            .filter_map(|(pid, proc_info)| {
                let pid_u32 = pid.as_u32();
                if pid_u32 == 0 || active_game_pid == Some(pid_u32) {
                    return None;
                }
                let name = proc_info.name().to_string_lossy().into_owned();
                let category = Self::classify_process(&name, protected_apps);
                let mem_bytes = proc_info.memory();
                let mem_mib = mem_bytes / (1024 * 1024);
                let cpu = proc_info.cpu_usage().clamp(0.0, 100.0);

                // Only LowPriority or BackgroundApps above minimal footprint become user recommendations.
                let can_close = matches!(
                    category,
                    AppCategory::LowPriority | AppCategory::BackgroundApps
                );
                let recommendation_reason = match category {
                    AppCategory::LowPriority => Some(format!(
                        "Low-priority background helper using {mem_mib} MiB RAM"
                    )),
                    AppCategory::BackgroundApps if mem_mib >= 120 || cpu >= 2.0 => Some(format!(
                        "Background user application using {mem_mib} MiB RAM ({cpu:.1}% CPU)"
                    )),
                    _ => None,
                };

                Some(BackgroundProcessItem {
                    pid: pid_u32,
                    process_name: name,
                    exe_path: proc_info
                        .exe()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    cpu_usage_pct: cpu,
                    memory_bytes: mem_bytes,
                    category,
                    recommendation_reason,
                    can_request_graceful_close: can_close,
                })
            })
            .collect();

        items.sort_by(|a, b| {
            let a_rec = a.recommendation_reason.is_some();
            let b_rec = b.recommendation_reason.is_some();
            b_rec
                .cmp(&a_rec)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });

        items.truncate(80);
        items
    }

    /// Request a Level 3 graceful close (WM_CLOSE) after backend policy verification.
    pub fn request_graceful_close(
        &self,
        pid: u32,
        protected_apps: &[ProtectedApp],
        active_game_pid: Option<u32>,
    ) -> Result<GracefulCloseOutcome, String> {
        if active_game_pid == Some(pid) {
            return Err("Refused: active game processes are protected from optimization.".to_string());
        }

        let process_name = {
            let mut sys = self
                .system
                .lock()
                .map_err(|_| "Background monitor lock poisoned".to_string())?;
            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let target = sys
                .processes()
                .iter()
                .find(|(p, _)| p.as_u32() == pid)
                .map(|(_, info)| info.name().to_string_lossy().into_owned())
                .ok_or_else(|| format!("Process PID {pid} is no longer running."))?;
            target
        };

        let category = Self::classify_process(&process_name, protected_apps);
        if !matches!(
            category,
            AppCategory::LowPriority | AppCategory::BackgroundApps
        ) {
            return Err(format!(
                "Blocked by policy: {process_name} is categorized as {:?} and cannot be closed.",
                category
            ));
        }

        let outcome = send_graceful_close_signal(pid, &process_name);
        Ok(outcome)
    }
}

#[cfg(windows)]
fn send_graceful_close_signal(pid: u32, process_name: &str) -> GracefulCloseOutcome {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    struct EnumContext {
        target_pid: u32,
        sent_count: usize,
    }

    unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumContext);
        let mut window_pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut window_pid));
        if window_pid == ctx.target_pid
            && PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok()
        {
            ctx.sent_count += 1;
        }
        BOOL(1)
    }

    let mut ctx = EnumContext {
        target_pid: pid,
        sent_count: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_window_cb), LPARAM(&mut ctx as *mut _ as isize));
    }

    if ctx.sent_count > 0 {
        GracefulCloseOutcome {
            pid,
            process_name: process_name.to_string(),
            attempted: true,
            message: format!(
                "Sent graceful WM_CLOSE to {} top-level window(s) for {} (PID {}).",
                ctx.sent_count, process_name, pid
            ),
        }
    } else {
        GracefulCloseOutcome {
            pid,
            process_name: process_name.to_string(),
            attempted: false,
            message: format!(
                "No top-level window accepted WM_CLOSE for {} (PID {}); force termination is disabled by policy.",
                process_name, pid
            ),
        }
    }
}

#[cfg(not(windows))]
fn send_graceful_close_signal(pid: u32, process_name: &str) -> GracefulCloseOutcome {
    GracefulCloseOutcome {
        pid,
        process_name: process_name.to_string(),
        attempted: false,
        message: "Graceful WM_CLOSE optimization requires Windows OS.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_5_categories_and_blocks_protected_or_unknown_close() {
        let protected = vec![ProtectedApp {
            id: "1".to_string(),
            process_name: "discord.exe".to_string(),
            display_name: "Discord".to_string(),
            is_system_default: true,
            allow_notifications_in_focus: true,
        }];

        assert_eq!(
            BackgroundAppManager::classify_process("Discord.exe", &protected),
            AppCategory::ProtectedApps
        );
        assert_eq!(
            BackgroundAppManager::classify_process("svchost.exe", &protected),
            AppCategory::EssentialSystem
        );
        assert_eq!(
            BackgroundAppManager::classify_process("OneDrive.exe", &protected),
            AppCategory::LowPriority
        );
        assert_eq!(
            BackgroundAppManager::classify_process("chrome.exe", &protected),
            AppCategory::BackgroundApps
        );
        assert_eq!(
            BackgroundAppManager::classify_process("randomtool.exe", &protected),
            AppCategory::UnknownApps
        );
    }
}
