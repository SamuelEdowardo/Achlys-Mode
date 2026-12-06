use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::models::{
    DetectedGameInfo, DiscoveredGameCandidate, ExecutableInspection, GameEntry, PerformanceProfile,
    SafetyTier,
};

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

    /// Scans local Steam, Epic Games, and Roblox manifests read-only for registered `.exe` game candidates.
    pub fn scan_installed_games(&self, existing_games: &[GameEntry]) -> Vec<DiscoveredGameCandidate> {
        let existing_paths: HashSet<String> = existing_games
            .iter()
            .map(|g| Self::normalize_windows_path(&g.exe_path))
            .collect();

        let mut seen_paths: HashSet<String> = HashSet::new();
        let mut results: Vec<DiscoveredGameCandidate> = Vec::new();

        for (source, name, exe) in discover_local_game_executables() {
            let exe_str = exe.to_string_lossy().into_owned();
            let norm = Self::normalize_windows_path(&exe_str);
            if norm.is_empty() || !seen_paths.insert(norm.clone()) {
                continue;
            }
            let inspection = Self::inspect_executable(&exe_str);
            if !inspection.path_exists {
                continue;
            }
            let suggested_profile = match inspection.suggested_safety_tier {
                SafetyTier::Competitive => PerformanceProfile::Balanced,
                SafetyTier::Standard => PerformanceProfile::Balanced,
                SafetyTier::Unknown => PerformanceProfile::Balanced,
            };
            let display_name = if name.trim().is_empty() {
                inspection.suggested_name.clone()
            } else {
                name
            };
            results.push(DiscoveredGameCandidate {
                display_name,
                exe_path: exe_str,
                source,
                suggested_safety_tier: inspection.suggested_safety_tier,
                suggested_performance_profile: suggested_profile,
                signals: inspection.signals,
                already_registered: existing_paths.contains(&norm),
            });
        }

        results.sort_by(|a, b| {
            a.already_registered
                .cmp(&b.already_registered)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
        });
        results
    }
}

fn discover_local_game_executables() -> Vec<(String, String, PathBuf)> {
    let mut found = Vec::new();

    // 1. Steam libraryfolders.vdf + appmanifest_*.acf
    let mut steam_roots: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
        PathBuf::from(r"D:\SteamLibrary"),
        PathBuf::from(r"E:\SteamLibrary"),
    ];
    for root in steam_roots.clone() {
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for lib in parse_vdf_library_paths(&content) {
                if !steam_roots.contains(&lib) {
                    steam_roots.push(lib);
                }
            }
        }
    }

    for lib_root in steam_roots {
        let steamapps = lib_root.join("steamapps");
        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let p = entry.path();
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if fname.starts_with("appmanifest_") && fname.ends_with(".acf") {
                    if let Ok(content) = fs::read_to_string(&p) {
                        if let Some((name, installdir)) = parse_steam_acf(&content) {
                            let game_dir = steamapps.join("common").join(installdir);
                            if let Some(exe) = pick_main_game_exe(&game_dir, &name) {
                                found.push(("Steam".to_string(), name, exe));
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Epic Games Launcher local manifests
    let epic_manifests = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if let Ok(entries) = fs::read_dir(epic_manifests) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("item") {
                if let Ok(text) = fs::read_to_string(&p) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                        let name = val.get("DisplayName").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                        let loc = val.get("InstallLocation").and_then(|v| v.as_str()).unwrap_or("").trim();
                        let launch = val.get("LaunchExecutable").and_then(|v| v.as_str()).unwrap_or("").trim();
                        if !loc.is_empty() && !launch.is_empty() {
                            let exe = Path::new(loc).join(launch);
                            if exe.is_file() {
                                found.push(("Epic Games".to_string(), name, exe));
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Roblox current version binary
    if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
        let versions_dir = PathBuf::from(local_app).join("Roblox").join("Versions");
        if let Ok(entries) = fs::read_dir(versions_dir) {
            let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
            for entry in entries.flatten() {
                let exe = entry.path().join("RobloxPlayerBeta.exe");
                if exe.is_file() {
                    let mod_time = fs::metadata(&exe)
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    if newest.as_ref().is_none_or(|(t, _)| mod_time > *t) {
                        newest = Some((mod_time, exe));
                    }
                }
            }
            if let Some((_, exe)) = newest {
                found.push(("Roblox".to_string(), "Roblox".to_string(), exe));
            }
        }
    }

    found
}

fn extract_vdf_kv(line: &str) -> Option<(String, String)> {
    let mut parts = Vec::new();
    let mut in_quotes = false;
    let mut cur = String::new();
    for ch in line.chars() {
        if ch == '"' {
            if in_quotes {
                parts.push(cur.clone());
                cur.clear();
            }
            in_quotes = !in_quotes;
        } else if in_quotes {
            cur.push(ch);
        }
    }
    if parts.len() >= 2 {
        Some((parts[0].clone(), parts[1].clone()))
    } else {
        None
    }
}

fn parse_vdf_library_paths(content: &str) -> Vec<PathBuf> {
    content
        .lines()
        .filter_map(extract_vdf_kv)
        .filter(|(k, _)| k.eq_ignore_ascii_case("path"))
        .map(|(_, v)| PathBuf::from(v.replace("\\\\", "\\")))
        .filter(|p| p.is_dir())
        .collect()
}

fn parse_steam_acf(content: &str) -> Option<(String, String)> {
    let mut name: Option<String> = None;
    let mut installdir: Option<String> = None;
    for line in content.lines() {
        if let Some((k, v)) = extract_vdf_kv(line) {
            if k.eq_ignore_ascii_case("name") {
                name = Some(v);
            } else if k.eq_ignore_ascii_case("installdir") {
                installdir = Some(v);
            }
        }
    }
    match (name, installdir) {
        (Some(n), Some(dir)) if !dir.trim().is_empty() => Some((n, dir)),
        _ => None,
    }
}

fn is_ignored_helper_exe(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    [
        "unins",
        "uninstall",
        "crash",
        "redist",
        "vcredist",
        "dxsetup",
        "dotnet",
        "easyanticheat",
        "battleye",
        "launcher",
        "updater",
        "helper",
        "vc_redist",
        "unitycrashhandler",
    ]
    .iter()
    .any(|m| lower.contains(m))
}

fn pick_main_game_exe(dir: &Path, expected_name: &str) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let mut candidates: Vec<(i32, PathBuf)> = Vec::new();
    let expected_lower: String = expected_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();

    let mut queue = vec![(dir.to_path_buf(), 0usize)];
    while let Some((cur, depth)) = queue.pop() {
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && depth < 2 {
                queue.push((p, depth + 1));
            } else if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if is_ignored_helper_exe(fname) {
                    continue;
                }
                let stem_alpha: String = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_ascii_lowercase();
                let mut score = 10 - (depth as i32 * 2);
                if !expected_lower.is_empty() && stem_alpha.contains(&expected_lower) {
                    score += 20;
                }
                if let Ok(meta) = fs::metadata(&p) {
                    if meta.len() > 500_000 {
                        score += 5;
                    }
                }
                candidates.push((score, p));
            }
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, p)| p)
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

    #[test]
    fn parses_steam_acf_manifest_and_detects_name_and_dir() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\"123\"\n\t\"name\"\t\"Cyber Test\"\n\t\"installdir\"\t\"CyberTest\"\n}\n";
        let parsed = parse_steam_acf(acf);
        assert_eq!(parsed, Some(("Cyber Test".to_string(), "CyberTest".to_string())));
    }
}
