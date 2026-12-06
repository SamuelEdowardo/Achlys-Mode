use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::models::{DetectedGameInfo, ExecutableInspection, GameEntry, SafetyTier};

const COMPETITIVE_BINARY_MARKERS: &[&str] = &[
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
];

const ANTI_CHEAT_FOLDER_MARKERS: &[&str] = &[
    "EasyAntiCheat",
    "BattlEye",
    "Riot Vanguard",
    "vanguard",
];

pub struct GameDetectionEngine {
    system: Mutex<System>,
}

impl GameDetectionEngine {
    pub fn new() -> Self {
        Self {
            system: Mutex::new(System::new()),
        }
    }

    pub fn normalize_windows_path(raw: &str) -> String {
        raw.trim().replace('/', "\\").to_ascii_lowercase()
    }

    /// Inspect an executable path using read-only filesystem signals without probing game memory.
    pub fn inspect_executable(exe_path: &str) -> ExecutableInspection {
        let path = Path::new(exe_path.trim());
        let path_exists = path.is_file();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Game");
        let suggested_name = clean_game_display_name(stem);
        let lower_full = Self::normalize_windows_path(exe_path);

        let mut signals = Vec::new();
        let mut is_competitive = COMPETITIVE_BINARY_MARKERS
            .iter()
            .any(|marker| lower_full.contains(marker));
        if is_competitive {
            signals.push("Known competitive game pattern matched in executable path.".to_string());
        }

        if let Some(parent) = path.parent() {
            for marker in ANTI_CHEAT_FOLDER_MARKERS {
                let direct = parent.join(marker);
                let up_one = parent.parent().map(|p| p.join(marker));
                if direct.exists() || up_one.as_ref().is_some_and(|p| p.exists()) {
                    is_competitive = true;
                    signals.push(format!("Anti-cheat companion directory detected ({marker})."));
                }
            }
        }

        let suggested_safety_tier = if is_competitive {
            SafetyTier::Competitive
        } else if lower_full.contains("\\steamapps\\")
            || lower_full.contains("\\xboxgames\\")
            || lower_full.contains("\\games\\")
        {
            signals.push("Standard desktop game library directory detected.".to_string());
            SafetyTier::Standard
        } else {
            signals.push("Unverified executable location; defaulting to cautious Unknown tier.".to_string());
            SafetyTier::Unknown
        };

        if !path_exists {
            signals.push("Executable path not found on local disk during inspection.".to_string());
        }

        ExecutableInspection {
            suggested_name,
            suggested_safety_tier,
            publisher_signature: None,
            signals,
            path_exists,
        }
    }

    /// Scan live OS processes and match only against verified full paths or active launched PIDs.
    pub fn scan_running_games(
        &self,
        registered_games: &[GameEntry],
        tracked_pid: Option<u32>,
    ) -> Vec<DetectedGameInfo> {
        let Ok(mut sys) = self.system.lock() else {
            return Vec::new();
        };

        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
        );

        let normalized_games: Vec<(&GameEntry, String)> = registered_games
            .iter()
            .map(|g| (g, Self::normalize_windows_path(&g.exe_path)))
            .collect();

        let mut matches = Vec::new();
        for (pid, process) in sys.processes() {
            let pid_u32 = pid.as_u32();
            let proc_exe = process
                .exe()
                .map(|p| Self::normalize_windows_path(&p.to_string_lossy()))
                .unwrap_or_default();
            let proc_name = process.name().to_string_lossy().into_owned();

            for (game, norm_game_path) in &normalized_games {
                let full_path_match = !proc_exe.is_empty() && proc_exe == *norm_game_path;
                let tracked_pid_match = tracked_pid == Some(pid_u32);

                if full_path_match || tracked_pid_match {
                    let mut signals = Vec::new();
                    if full_path_match {
                        signals.push("Exact executable path match".to_string());
                    }
                    if tracked_pid_match {
                        signals.push(format!("Tracked session PID {pid_u32}"));
                    }
                    if let Some(ref pub_sig) = game.publisher_signature {
                        signals.push(format!("Publisher: {pub_sig}"));
                    }

                    matches.push(DetectedGameInfo {
                        game_id: game.id.clone(),
                        display_name: game.display_name.clone(),
                        pid: pid_u32,
                        process_name: proc_name.clone(),
                        exe_path: game.exe_path.clone(),
                        safety_tier: game.safety_tier,
                        matched_by_full_path: full_path_match,
                        identity_signals: signals,
                    });
                    break;
                }
            }
        }

        matches
    }

    pub fn is_valid_game_executable(path: &str) -> Result<PathBuf, String> {
        let candidate = PathBuf::from(path.trim());
        if !candidate.is_file() {
            return Err("Executable file does not exist on disk.".to_string());
        }
        let is_exe = candidate
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
        if !is_exe {
            return Err("Target file must have a .exe extension.".to_string());
        }
        Ok(candidate)
    }
}

fn clean_game_display_name(stem: &str) -> String {
    let trimmed = stem
        .trim_end_matches("-Win64-Shipping")
        .trim_end_matches("_x64")
        .replace(['_', '-'], " ");
    if trimmed.is_empty() {
        stem.to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_paths_and_detects_competitive_markers() {
        assert_eq!(
            GameDetectionEngine::normalize_windows_path("C:/Games/Test/Game.exe "),
            "c:\\games\\test\\game.exe"
        );

        let inspection = GameDetectionEngine::inspect_executable(
            "C:\\Riot Games\\VALORANT\\live\\VALORANT-Win64-Shipping.exe",
        );
        assert_eq!(inspection.suggested_safety_tier, SafetyTier::Competitive);
        assert_eq!(inspection.suggested_name, "VALORANT");
    }

    #[test]
    fn rejects_non_exe_or_missing_paths_before_launch() {
        assert!(GameDetectionEngine::is_valid_game_executable("C:\\not_found\\game.exe").is_err());
    }
}
