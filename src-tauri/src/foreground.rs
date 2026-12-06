use std::path::Path;
use std::sync::Mutex;

use crate::background::BackgroundAppManager;
use crate::models::{
    AppCategory, ForegroundFocusInfo, GameEntry, ProtectedApp, SafetyTier,
};

pub const PRIORITY_NORMAL: u32 = 0x0000_0020;
pub const PRIORITY_BELOW_NORMAL: u32 = 0x0000_4000;
pub const PRIORITY_ABOVE_NORMAL: u32 = 0x0000_8000;
pub const PRIORITY_HIGH: u32 = 0x0000_0080;
pub const PRIORITY_REALTIME: u32 = 0x0000_0100;

const COMPETITIVE_MARKERS: &[&str] = &[
    "valorant",
    "league of legends",
    "cs2",
    "csgo",
    "fortnite",
    "r5apex",
    "overwatch",
    "rainbow",
    "pubg",
    "faceit",
    "vanguard",
    "easyanticheat",
    "battleye",
];

const IGNORED_SHELL_PROCESSES: &[&str] = &[
    "achlys-mode.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "applicationframehost.exe",
    "lockapp.exe",
    "taskmgr.exe",
];

#[derive(Debug, Clone)]
struct ActivePriorityLease {
    pid: u32,
    process_name: String,
    display_name: String,
    original_priority: u32,
    applied_priority: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriorityEligibility {
    Eligible,
    MonitorOnlySystem,
    MonitorOnlyProtected,
    MonitorOnlyExcluded,
    MonitorOnlySafety,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseEvent {
    pub action: String,
    pub target: String,
    pub before_state: Option<String>,
    pub after_state: Option<String>,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackCheck {
    RestoreOriginal,
    SkippedUserModified,
}

/// Evaluates whether a foreground process can receive reversible AboveNormal scheduling priority.
pub fn evaluate_priority_eligibility(
    process_name: &str,
    exe_path: &str,
    category: AppCategory,
    matched_game: Option<&GameEntry>,
    session_safety_tier: SafetyTier,
    excluded_processes: &[String],
) -> (SafetyTier, PriorityEligibility) {
    if category == AppCategory::EssentialSystem {
        return (SafetyTier::Standard, PriorityEligibility::MonitorOnlySystem);
    }
    if category == AppCategory::ProtectedApps {
        return (SafetyTier::Standard, PriorityEligibility::MonitorOnlyProtected);
    }
    let lower_name = process_name.trim().to_ascii_lowercase();
    if excluded_processes.iter().any(|p| p == &lower_name) {
        return (SafetyTier::Standard, PriorityEligibility::MonitorOnlyExcluded);
    }
    if session_safety_tier != SafetyTier::Standard {
        return (session_safety_tier, PriorityEligibility::MonitorOnlySafety);
    }

    if let Some(game) = matched_game {
        if game.safety_tier != SafetyTier::Standard {
            return (game.safety_tier, PriorityEligibility::MonitorOnlySafety);
        }
        return (SafetyTier::Standard, PriorityEligibility::Eligible);
    }

    let lower_path = exe_path.trim().replace('/', "\\").to_ascii_lowercase();
    if COMPETITIVE_MARKERS
        .iter()
        .any(|m| lower_name.contains(m) || lower_path.contains(m))
    {
        return (SafetyTier::Competitive, PriorityEligibility::MonitorOnlySafety);
    }

    (SafetyTier::Standard, PriorityEligibility::Eligible)
}

/// Promotes Normal or BelowNormal foreground processes to AboveNormal without touching High/Realtime.
pub fn compute_promoted_priority(current_priority: u32) -> Option<u32> {
    if current_priority == PRIORITY_NORMAL || current_priority == PRIORITY_BELOW_NORMAL {
        Some(PRIORITY_ABOVE_NORMAL)
    } else {
        None
    }
}

pub fn should_restore_priority(applied_priority: u32, current_priority: u32) -> RollbackCheck {
    if current_priority == applied_priority {
        RollbackCheck::RestoreOriginal
    } else {
        RollbackCheck::SkippedUserModified
    }
}

pub fn priority_label(class_id: u32) -> &'static str {
    match class_id {
        PRIORITY_REALTIME => "Realtime",
        PRIORITY_HIGH => "High",
        PRIORITY_ABOVE_NORMAL => "AboveNormal",
        PRIORITY_NORMAL => "Normal",
        PRIORITY_BELOW_NORMAL => "BelowNormal",
        _ => "Custom",
    }
}

fn friendly_app_name(process_name: &str, window_title: &str) -> String {
    let clean_title = window_title.trim();
    if !clean_title.is_empty() && !clean_title.eq_ignore_ascii_case("Program Manager") {
        let stem = Path::new(process_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(process_name);
        if clean_title.len() <= 36 {
            return format!("{stem} ({clean_title})");
        }
        return stem.to_string();
    }
    Path::new(process_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(process_name)
        .to_string()
}

pub struct ForegroundFocusEngine {
    inner: Mutex<ForegroundInner>,
}

struct ForegroundInner {
    active_lease: Option<ActivePriorityLease>,
    last_snapshot: Option<ForegroundFocusInfo>,
}

impl ForegroundFocusEngine {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(ForegroundInner {
                active_lease: None,
                last_snapshot: None,
            }),
        }
    }

    /// Synchronizes active foreground window focus with reversible AboveNormal priority when allowed.
    pub fn sync_focus(
        &self,
        session_active: bool,
        prioritize_enabled: bool,
        session_safety_tier: SafetyTier,
        games: &[GameEntry],
        protected_apps: &[ProtectedApp],
        excluded_processes: &[String],
    ) -> (Option<ForegroundFocusInfo>, Vec<LeaseEvent>) {
        let mut events = Vec::new();
        let Ok(mut guard) = self.inner.lock() else {
            return (None, events);
        };

        if !session_active || !prioritize_enabled {
            if let Some(lease) = guard.active_lease.take() {
                if let Some(ev) = restore_lease_os(&lease) {
                    events.push(ev);
                }
            }
            if !session_active {
                guard.last_snapshot = None;
                return (None, events);
            }
        }

        let inspected = inspect_foreground_process();
        let Some((pid, process_name, exe_path, window_title)) = inspected else {
            return (guard.last_snapshot.clone(), events);
        };

        let lower_proc = process_name.to_ascii_lowercase();
        if IGNORED_SHELL_PROCESSES.iter().any(|p| *p == lower_proc) {
            return (guard.last_snapshot.clone(), events);
        }

        let category = BackgroundAppManager::classify_process(&process_name, protected_apps);
        let norm_exe = exe_path.replace('/', "\\").to_ascii_lowercase();
        let matched_game = games.iter().find(|g| {
            let norm_g = g.exe_path.trim().replace('/', "\\").to_ascii_lowercase();
            (!norm_exe.is_empty() && norm_exe == norm_g)
                || g.exe_path
                    .to_ascii_lowercase()
                    .ends_with(&format!("\\{lower_proc}"))
        });

        let (safety_tier, eligibility) = evaluate_priority_eligibility(
            &process_name,
            &exe_path,
            category,
            matched_game,
            session_safety_tier,
            excluded_processes,
        );

        let display_name = matched_game
            .map(|g| g.display_name.clone())
            .unwrap_or_else(|| friendly_app_name(&process_name, &window_title));

        if !session_active || !prioritize_enabled {
            let info = ForegroundFocusInfo {
                pid,
                process_name,
                display_name,
                exe_path,
                category,
                safety_tier,
                priority_status: if !prioritize_enabled {
                    "PriorityToggleOff".to_string()
                } else {
                    "Standby".to_string()
                },
                priority_applied: false,
            };
            guard.last_snapshot = Some(info.clone());
            return (Some(info), events);
        }

        if eligibility != PriorityEligibility::Eligible {
            if let Some(lease) = guard.active_lease.take() {
                if let Some(ev) = restore_lease_os(&lease) {
                    events.push(ev);
                }
            }
            let status_label = match eligibility {
                PriorityEligibility::MonitorOnlySystem => "MonitorOnlySystem",
                PriorityEligibility::MonitorOnlyProtected => "MonitorOnlyProtected",
                PriorityEligibility::MonitorOnlyExcluded => "MonitorOnlyExcluded",
                PriorityEligibility::MonitorOnlySafety => "MonitorOnlySafety",
                PriorityEligibility::Eligible => "Eligible",
            };
            let info = ForegroundFocusInfo {
                pid,
                process_name,
                display_name,
                exe_path,
                category,
                safety_tier,
                priority_status: status_label.to_string(),
                priority_applied: false,
            };
            guard.last_snapshot = Some(info.clone());
            return (Some(info), events);
        }

        // If already holding a lease on this exact PID, verify it stays active without re-logging.
        if let Some(ref existing) = guard.active_lease {
            if existing.pid == pid {
                let info = ForegroundFocusInfo {
                    pid,
                    process_name,
                    display_name: existing.display_name.clone(),
                    exe_path,
                    category,
                    safety_tier,
                    priority_status: "AboveNormal".to_string(),
                    priority_applied: true,
                };
                guard.last_snapshot = Some(info.clone());
                return (Some(info), events);
            }
        }

        // Focus shifted to a new eligible user app: conditionally restore prior app first.
        if let Some(prev_lease) = guard.active_lease.take() {
            if let Some(ev) = restore_lease_os(&prev_lease) {
                events.push(ev);
            }
        }

        let (priority_status, priority_applied, new_lease, apply_ev) =
            apply_above_normal_os(pid, &process_name, &display_name);

        if let Some(lease) = new_lease {
            guard.active_lease = Some(lease);
        }
        if let Some(ev) = apply_ev {
            events.push(ev);
        }

        let info = ForegroundFocusInfo {
            pid,
            process_name,
            display_name,
            exe_path,
            category,
            safety_tier,
            priority_status,
            priority_applied,
        };
        guard.last_snapshot = Some(info.clone());
        (Some(info), events)
    }

    pub fn restore_active_lease(&self) -> Vec<LeaseEvent> {
        let mut events = Vec::new();
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(lease) = guard.active_lease.take() {
                if let Some(ev) = restore_lease_os(&lease) {
                    events.push(ev);
                }
            }
            guard.last_snapshot = None;
        }
        events
    }
}

#[cfg(windows)]
fn inspect_foreground_process() -> Option<(u32, String, String, String)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }

    let mut pid: u32 = 0;
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return None;
    }

    let mut title_buf = [0u16; 256];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
    let window_title = if title_len > 0 {
        String::from_utf16_lossy(&title_buf[..title_len as usize])
    } else {
        String::new()
    };

    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut path_buf = vec![0u16; 1024];
    let mut size = path_buf.len() as u32;
    let query_ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path_buf.as_mut_ptr()),
            &mut size,
        )
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(handle);
    }

    if !query_ok || size == 0 {
        return None;
    }

    let exe_path = String::from_utf16_lossy(&path_buf[..size as usize]);
    let process_name = Path::new(&exe_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.exe")
        .to_string();

    Some((pid, process_name, exe_path, window_title))
}

#[cfg(not(windows))]
fn inspect_foreground_process() -> Option<(u32, String, String, String)> {
    None
}

#[cfg(windows)]
fn apply_above_normal_os(
    pid: u32,
    process_name: &str,
    display_name: &str,
) -> (
    String,
    bool,
    Option<ActivePriorityLease>,
    Option<LeaseEvent>,
) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, SetPriorityClass, PROCESS_CREATION_FLAGS,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };

    let Ok(handle) = (unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            pid,
        )
    }) else {
        return ("MonitorOnlyElevated".to_string(), false, None, None);
    };

    let original = unsafe { GetPriorityClass(handle) };
    if original == 0 {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return ("Unavailable".to_string(), false, None, None);
    }

    let Some(target) = compute_promoted_priority(original) else {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return ("AlreadyElevated".to_string(), false, None, None);
    };

    let set_ok = unsafe { SetPriorityClass(handle, PROCESS_CREATION_FLAGS(target)) }.is_ok();
    let verified = if set_ok {
        unsafe { GetPriorityClass(handle) }
    } else {
        original
    };
    unsafe {
        let _ = CloseHandle(handle);
    }

    if !set_ok || verified != target {
        return ("MonitorOnlyElevated".to_string(), false, None, None);
    }

    let lease = ActivePriorityLease {
        pid,
        process_name: process_name.to_string(),
        display_name: display_name.to_string(),
        original_priority: original,
        applied_priority: verified,
    };

    let event = LeaseEvent {
        action: "ForegroundPriorityBoost".to_string(),
        target: format!("{process_name} (PID {pid})"),
        before_state: Some(priority_label(original).to_string()),
        after_state: Some(priority_label(verified).to_string()),
        outcome: format!(
            "Prioritized active foreground app '{display_name}' ({} -> {}).",
            priority_label(original),
            priority_label(verified)
        ),
    };

    ("AboveNormal".to_string(), true, Some(lease), Some(event))
}

#[cfg(not(windows))]
fn apply_above_normal_os(
    _pid: u32,
    _process_name: &str,
    _display_name: &str,
) -> (
    String,
    bool,
    Option<ActivePriorityLease>,
    Option<LeaseEvent>,
) {
    ("Unavailable".to_string(), false, None, None)
}

#[cfg(windows)]
fn restore_lease_os(lease: &ActivePriorityLease) -> Option<LeaseEvent> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, SetPriorityClass, PROCESS_CREATION_FLAGS,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };

    let Ok(handle) = (unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            lease.pid,
        )
    }) else {
        return None;
    };

    let current = unsafe { GetPriorityClass(handle) };
    if current == 0 {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return None;
    }

    let event = match should_restore_priority(lease.applied_priority, current) {
        RollbackCheck::RestoreOriginal => {
            let ok = unsafe {
                SetPriorityClass(handle, PROCESS_CREATION_FLAGS(lease.original_priority))
            }
            .is_ok();
            let after = if ok {
                unsafe { GetPriorityClass(handle) }
            } else {
                current
            };
            LeaseEvent {
                action: "ForegroundPriorityRestore".to_string(),
                target: format!("{} (PID {})", lease.process_name, lease.pid),
                before_state: Some(priority_label(current).to_string()),
                after_state: Some(priority_label(after).to_string()),
                outcome: if ok && after == lease.original_priority {
                    format!(
                        "Conditionally restored foreground app '{}' priority ({} -> {}).",
                        lease.display_name,
                        priority_label(current),
                        priority_label(after)
                    )
                } else {
                    format!(
                        "Could not restore priority for '{}' (PID {}).",
                        lease.display_name, lease.pid
                    )
                },
            }
        }
        RollbackCheck::SkippedUserModified => LeaseEvent {
            action: "ForegroundPrioritySkipRestore".to_string(),
            target: format!("{} (PID {})", lease.process_name, lease.pid),
            before_state: Some(priority_label(lease.applied_priority).to_string()),
            after_state: Some(priority_label(current).to_string()),
            outcome: format!(
                "Skipped restoring '{}' because priority was altered externally ({}).",
                lease.display_name,
                priority_label(current)
            ),
        },
    };

    unsafe {
        let _ = CloseHandle(handle);
    }
    Some(event)
}

#[cfg(not(windows))]
fn restore_lease_os(_lease: &ActivePriorityLease) -> Option<LeaseEvent> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competitive_or_anticheat_apps_stay_read_only() {
        let (tier, elig) = evaluate_priority_eligibility(
            "VALORANT-Win64-Shipping.exe",
            "C:\\Riot Games\\VALORANT\\live\\VALORANT-Win64-Shipping.exe",
            AppCategory::UnknownApps,
            None,
            SafetyTier::Standard,
            &[],
        );
        assert_eq!(tier, SafetyTier::Competitive);
        assert_eq!(elig, PriorityEligibility::MonitorOnlySafety);

        let (vgc_tier, vgc_elig) = evaluate_priority_eligibility(
            "vgc.exe",
            "C:\\Program Files\\Riot Vanguard\\vgc.exe",
            AppCategory::EssentialSystem,
            None,
            SafetyTier::Standard,
            &[],
        );
        assert_eq!(vgc_tier, SafetyTier::Standard);
        assert_eq!(vgc_elig, PriorityEligibility::MonitorOnlySystem);
    }

    #[test]
    fn protected_and_excluded_apps_stay_untouched_while_normal_user_apps_qualify() {
        let (_, prot_elig) = evaluate_priority_eligibility(
            "discord.exe",
            "C:\\Users\\demo\\AppData\\Local\\Discord\\app\\Discord.exe",
            AppCategory::ProtectedApps,
            None,
            SafetyTier::Standard,
            &[],
        );
        assert_eq!(prot_elig, PriorityEligibility::MonitorOnlyProtected);

        let (_, excluded_elig) = evaluate_priority_eligibility(
            "chrome.exe",
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
            AppCategory::BackgroundApps,
            None,
            SafetyTier::Standard,
            &["chrome.exe".to_string()],
        );
        assert_eq!(excluded_elig, PriorityEligibility::MonitorOnlyExcluded);

        let (_, browser_elig) = evaluate_priority_eligibility(
            "msedge.exe",
            "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
            AppCategory::BackgroundApps,
            None,
            SafetyTier::Standard,
            &["chrome.exe".to_string()],
        );
        assert_eq!(browser_elig, PriorityEligibility::Eligible);
    }

    #[test]
    fn priority_promotion_and_conditional_rollback_preserve_external_changes() {
        assert_eq!(
            compute_promoted_priority(PRIORITY_NORMAL),
            Some(PRIORITY_ABOVE_NORMAL)
        );
        assert_eq!(
            compute_promoted_priority(PRIORITY_BELOW_NORMAL),
            Some(PRIORITY_ABOVE_NORMAL)
        );
        assert_eq!(compute_promoted_priority(PRIORITY_HIGH), None);

        assert_eq!(
            should_restore_priority(PRIORITY_ABOVE_NORMAL, PRIORITY_ABOVE_NORMAL),
            RollbackCheck::RestoreOriginal
        );
        assert_eq!(
            should_restore_priority(PRIORITY_ABOVE_NORMAL, PRIORITY_HIGH),
            RollbackCheck::SkippedUserModified
        );
    }
}
