use chrono::Utc;
use uuid::Uuid;

use crate::models::{PerformanceProfile, RecoveryReportItem, SystemSnapshot};
use crate::recovery::{RecoveryManager, RollbackDecision};

pub const TARGET_FOCUS_DND: &str = "windows.focus_dnd";
pub const TARGET_POWER_PLAN: &str = "windows.power_plan";

pub struct OptimizationResult {
    pub snapshots: Vec<SystemSnapshot>,
    pub notes: Vec<String>,
}

/// Applies and conditionally restores reversible Windows optimizations without admin-only hacks.
pub struct OptimizationExecutionEngine;

impl OptimizationExecutionEngine {
    pub fn apply_session_optimizations(
        session_id: &str,
        enable_focus_dnd: bool,
        profile: PerformanceProfile,
    ) -> OptimizationResult {
        let mut snapshots = Vec::new();
        let mut notes = Vec::new();

        if enable_focus_dnd {
            match Self::apply_focus_dnd(session_id) {
                Ok(Some(snap)) => {
                    notes.push("Focus / Windows toast suppression applied with snapshot.".to_string());
                    snapshots.push(snap);
                }
                Ok(None) => {
                    notes.push("Focus toast setting already suppressed; no snapshot needed.".to_string());
                }
                Err(err) => notes.push(format!("Focus DND skipped: {err}")),
            }
        }

        match Self::apply_power_plan(session_id, profile) {
            Ok(Some(snap)) => {
                notes.push(format!("Power plan updated for {} profile with snapshot.", profile.as_str()));
                snapshots.push(snap);
            }
            Ok(None) => {
                notes.push("Power plan already matches requested profile.".to_string());
            }
            Err(err) => notes.push(format!("Power plan skipped: {err}")),
        }

        OptimizationResult { snapshots, notes }
    }

    pub fn restore_snapshots(snapshots: &[SystemSnapshot]) -> Vec<RecoveryReportItem> {
        let recovery = RecoveryManager;
        let mut reports = Vec::with_capacity(snapshots.len());

        for snap in snapshots {
            let current = match snap.target_setting.as_str() {
                TARGET_FOCUS_DND => read_focus_toast_setting(),
                TARGET_POWER_PLAN => read_active_power_guid(),
                other => Err(format!("Unsupported snapshot target: {other}")),
            };

            let item = match current {
                Ok(current_val) => {
                    match recovery.evaluate_conditional_rollback(&snap.applied_value, &current_val) {
                        RollbackDecision::RestoreOriginal => {
                            let restore_res = match snap.target_setting.as_str() {
                                TARGET_FOCUS_DND => write_focus_toast_setting(&snap.original_value),
                                TARGET_POWER_PLAN => write_active_power_guid(&snap.original_value),
                                _ => Err("Unsupported snapshot target".to_string()),
                            };
                            match restore_res {
                                Ok(()) => RecoveryReportItem {
                                    snapshot_id: snap.id.clone(),
                                    target_setting: snap.target_setting.clone(),
                                    outcome: "Reverted".to_string(),
                                    detail: format!(
                                        "Restored baseline value ({} -> {}).",
                                        snap.applied_value, snap.original_value
                                    ),
                                },
                                Err(err) => RecoveryReportItem {
                                    snapshot_id: snap.id.clone(),
                                    target_setting: snap.target_setting.clone(),
                                    outcome: "Failed".to_string(),
                                    detail: format!("Failed to restore baseline: {err}"),
                                },
                            }
                        }
                        RollbackDecision::SkipUserModified => RecoveryReportItem {
                            snapshot_id: snap.id.clone(),
                            target_setting: snap.target_setting.clone(),
                            outcome: "SkippedUserModified".to_string(),
                            detail: format!(
                                "Skipped rollback because Windows value changed externally (expected {}, found {}).",
                                snap.applied_value, current_val
                            ),
                        },
                    }
                }
                Err(err) => RecoveryReportItem {
                    snapshot_id: snap.id.clone(),
                    target_setting: snap.target_setting.clone(),
                    outcome: "Failed".to_string(),
                    detail: format!("Unable to verify current Windows value: {err}"),
                },
            };

            reports.push(item);
        }

        reports
    }

    fn apply_focus_dnd(session_id: &str) -> Result<Option<SystemSnapshot>, String> {
        let original = read_focus_toast_setting()?;
        if original == "0" {
            return Ok(None);
        }
        write_focus_toast_setting("0")?;
        let verified = read_focus_toast_setting()?;
        if verified != "0" {
            return Err("Focus setting verification did not match expected value '0'.".to_string());
        }
        Ok(Some(SystemSnapshot {
            id: Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            target_setting: TARGET_FOCUS_DND.to_string(),
            original_value: original,
            applied_value: "0".to_string(),
            status: "Active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        }))
    }

    fn apply_power_plan(
        session_id: &str,
        profile: PerformanceProfile,
    ) -> Result<Option<SystemSnapshot>, String> {
        let original = read_active_power_guid()?;
        let target_guid = power_guid_for_profile(profile);
        if original.eq_ignore_ascii_case(target_guid) {
            return Ok(None);
        }
        write_active_power_guid(target_guid)?;
        let verified = read_active_power_guid()?;
        if !verified.eq_ignore_ascii_case(target_guid) {
            let _ = write_active_power_guid(&original);
            return Err(format!(
                "Device firmware/OS did not switch to power scheme {target_guid}; baseline kept."
            ));
        }
        Ok(Some(SystemSnapshot {
            id: Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            target_setting: TARGET_POWER_PLAN.to_string(),
            original_value: original,
            applied_value: verified,
            status: "Active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        }))
    }

    pub fn sync_windows_startup(enabled: bool) -> Result<String, String> {
        sync_windows_run_entry(enabled)
    }
}

fn power_guid_for_profile(profile: PerformanceProfile) -> &'static str {
    match profile {
        PerformanceProfile::Eco => "a1841308-3541-4fab-bc81-f71556f20b4a",
        PerformanceProfile::Balanced => "381b4222-f694-41f0-9685-ff5bb260df2e",
        PerformanceProfile::Performance => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
    }
}

#[cfg(windows)]
fn read_focus_toast_setting() -> Result<String, String> {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_DWORD, REG_VALUE_TYPE,
    };

    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status.is_err() {
        return Ok("absent".to_string());
    }

    let mut value: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let mut reg_type = REG_VALUE_TYPE::default();
    let q_status = unsafe {
        RegQueryValueExW(
            hkey,
            w!("NOC_GLOBAL_SETTING_TOASTS_ENABLED"),
            None,
            Some(&mut reg_type),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if q_status.is_err() || reg_type != REG_DWORD {
        Ok("absent".to_string())
    } else {
        Ok(value.to_string())
    }
}

#[cfg(windows)]
fn write_focus_toast_setting(val: &str) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    };

    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Registry open failed: {:?}", status));
    }

    let result = if val == "absent" {
        let del = unsafe { RegDeleteValueW(hkey, w!("NOC_GLOBAL_SETTING_TOASTS_ENABLED")) };
        if del.is_ok() {
            Ok(())
        } else {
            // If key cannot be deleted cleanly, fall back to restoring Windows enabled state (1).
            let one: u32 = 1;
            let bytes = one.to_le_bytes();
            let set = unsafe {
                RegSetValueExW(
                    hkey,
                    w!("NOC_GLOBAL_SETTING_TOASTS_ENABLED"),
                    0,
                    REG_DWORD,
                    Some(&bytes),
                )
            };
            if set.is_ok() {
                Ok(())
            } else {
                Err(format!("Registry write failed: {:?}", set))
            }
        }
    } else {
        let parsed: u32 = val.parse().unwrap_or(1);
        let bytes = parsed.to_le_bytes();
        let set = unsafe {
            RegSetValueExW(
                hkey,
                w!("NOC_GLOBAL_SETTING_TOASTS_ENABLED"),
                0,
                REG_DWORD,
                Some(&bytes),
            )
        };
        if set.is_ok() {
            Ok(())
        } else {
            Err(format!("Registry write failed: {:?}", set))
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

#[cfg(windows)]
fn read_active_power_guid() -> Result<String, String> {
    use windows::core::GUID;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::System::Power::PowerGetActiveScheme;
    use windows::Win32::System::Registry::HKEY;

    let mut guid_ptr: *mut GUID = std::ptr::null_mut();
    let res = unsafe { PowerGetActiveScheme(HKEY::default(), &mut guid_ptr) };
    if res.is_err() || guid_ptr.is_null() {
        return Err("Unable to query active Windows power scheme.".to_string());
    }
    let guid = unsafe { *guid_ptr };
    unsafe {
        let _ = LocalFree(HLOCAL(guid_ptr.cast()));
    }
    Ok(format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7]
    ))
}

#[cfg(windows)]
fn write_active_power_guid(guid_str: &str) -> Result<(), String> {
    use windows::core::GUID;
    use windows::Win32::System::Power::PowerSetActiveScheme;
    use windows::Win32::System::Registry::HKEY;

    let clean = guid_str.trim();
    let parts: Vec<&str> = clean.split('-').collect();
    if parts.len() != 5 {
        return Err(format!("Invalid power GUID format: {clean}"));
    }
    let d1 = u32::from_str_radix(parts[0], 16).map_err(|_| "Invalid GUID d1")?;
    let d2 = u16::from_str_radix(parts[1], 16).map_err(|_| "Invalid GUID d2")?;
    let d3 = u16::from_str_radix(parts[2], 16).map_err(|_| "Invalid GUID d3")?;
    let d4_hi = u16::from_str_radix(parts[3], 16).map_err(|_| "Invalid GUID d4 hi")?;
    let d4_lo = u64::from_str_radix(parts[4], 16).map_err(|_| "Invalid GUID d4 lo")?;
    let guid = GUID {
        data1: d1,
        data2: d2,
        data3: d3,
        data4: [
            (d4_hi >> 8) as u8,
            d4_hi as u8,
            (d4_lo >> 40) as u8,
            (d4_lo >> 32) as u8,
            (d4_lo >> 24) as u8,
            (d4_lo >> 16) as u8,
            (d4_lo >> 8) as u8,
            d4_lo as u8,
        ],
    };

    let res = unsafe { PowerSetActiveScheme(HKEY::default(), Some(&guid)) };
    if res.is_err() {
        Err(format!("PowerSetActiveScheme failed: {:?}", res))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn read_focus_toast_setting() -> Result<String, String> {
    Err("Windows Focus registry API requires Windows OS.".to_string())
}

#[cfg(not(windows))]
fn write_focus_toast_setting(_val: &str) -> Result<(), String> {
    Err("Windows Focus registry API requires Windows OS.".to_string())
}

#[cfg(not(windows))]
fn read_active_power_guid() -> Result<String, String> {
    Err("Windows PowrProf API requires Windows OS.".to_string())
}

#[cfg(not(windows))]
fn write_active_power_guid(_guid_str: &str) -> Result<(), String> {
    Err("Windows PowrProf API requires Windows OS.".to_string())
}

#[cfg(windows)]
fn sync_windows_run_entry(enabled: bool) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Unable to open Windows Run key: {:?}", status));
    }

    let result = if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let command = format!("\"{}\" --minimized", exe.to_string_lossy());
        let wide: Vec<u16> = std::ffi::OsStr::new(&command)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let bytes = unsafe {
            std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
        };
        let set_status = unsafe {
            RegSetValueExW(hkey, w!("AchlysMode"), 0, REG_SZ, Some(bytes))
        };
        if set_status.is_ok() {
            Ok("Startup entry registered in HKCU Run.".to_string())
        } else {
            Err(format!("Failed to write startup value: {:?}", set_status))
        }
    } else {
        let del_status = unsafe { RegDeleteValueW(hkey, w!("AchlysMode")) };
        if del_status.is_ok() || del_status == ERROR_FILE_NOT_FOUND {
            Ok("Startup entry cleared from HKCU Run.".to_string())
        } else {
            Err(format!("Failed to delete startup value: {:?}", del_status))
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

#[cfg(not(windows))]
fn sync_windows_run_entry(_enabled: bool) -> Result<String, String> {
    Err("Windows Startup registry requires Windows OS.".to_string())
}
