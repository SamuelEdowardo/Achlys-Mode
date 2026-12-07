pub mod schema;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;
use uuid::Uuid;

use crate::models::{
    ActivationMode, AppSettings, AuditLogEntry, DatabaseHealthReport, GameEntry, NewGameInput,
    OperatingMode, OverlaySettings, PerformanceProfile, ProtectedApp, SafetyPolicySummary,
    SafetyTier, SystemSnapshot, UpdateGameProfileInput,
};

use self::schema::{CURRENT_SCHEMA_VERSION, SCHEMA_V1_SQL};

const MAX_ROTATED_BACKUPS: usize = 1;
const MAX_DISK_AUDIT_ROWS: usize = 10;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database lock poisoned")]
    LockPoisoned,
    #[error("Invalid input: {0}")]
    Validation(String),
}

pub struct DatabaseManager {
    db_path: PathBuf,
    conn: Mutex<Connection>,
    initial_health: DatabaseHealthReport,
}

impl DatabaseManager {
    /// Resolve `%LOCALAPPDATA%/AchlysMode/data/achlys.db` as the offline-first storage path.
    pub fn default_db_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("AchlysMode").join("data").join("achlys.db")
    }

    pub fn open_default() -> Result<Self, DbError> {
        Self::open_at(Self::default_db_path())
    }

    pub fn open_at(db_path: PathBuf) -> Result<Self, DbError> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut corruption_recovered = false;
        let mut recovery_notice: Option<String> = None;
        let mut last_backup_path: Option<String> = None;

        if db_path.exists() {
            match Self::check_file_integrity(&db_path) {
                Ok(true) => {}
                Ok(false) | Err(_) => {
                    let recovered_from = Self::recover_corrupted_db(&db_path)?;
                    corruption_recovered = true;
                    last_backup_path = recovered_from.clone();
                    recovery_notice = Some(match recovered_from {
                        Some(ref backup) => format!(
                            "Database integrity check failed on startup. Corrupted file was archived and restored from {}.",
                            backup
                        ),
                        None => "Database integrity check failed on startup. Corrupted file was archived and a clean database was initialized.".to_string(),
                    });
                }
            }
        }

        let conn = Connection::open(&db_path)?;
        // Switch away from multi-file WAL journaling to compact single-file DELETE mode for minimal storage footprint.
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = DELETE;")?;

        let existing_version = Self::read_schema_version(&conn)?;
        if existing_version < CURRENT_SCHEMA_VERSION {
            if db_path.exists() && existing_version > 0 {
                let backup = Self::create_backup_file(&db_path)?;
                last_backup_path = Some(backup.to_string_lossy().into_owned());
            }
            Self::apply_migrations(&conn, existing_version)?;
        } else {
            Self::seed_defaults(&conn)?;
        }

        Self::prune_transient_logs(&conn, existing_version < CURRENT_SCHEMA_VERSION)?;
        let _ = Self::rotate_backups(&db_path);

        let (integrity_ok, integrity_message) = Self::run_integrity_pragma(&conn)?;
        if last_backup_path.is_none() {
            last_backup_path = Self::find_latest_backup(&db_path)
                .map(|p| p.to_string_lossy().into_owned());
        }

        let initial_health = DatabaseHealthReport {
            db_path: db_path.to_string_lossy().into_owned(),
            schema_version: CURRENT_SCHEMA_VERSION,
            db_size_bytes: Self::db_file_size_bytes(&db_path),
            integrity_ok,
            integrity_message,
            corruption_recovered,
            recovery_notice,
            last_backup_path,
        };

        Ok(Self {
            db_path,
            conn: Mutex::new(conn),
            initial_health,
        })
    }

    fn check_file_integrity(path: &Path) -> Result<bool, DbError> {
        let conn = Connection::open(path)?;
        let (ok, _) = Self::run_integrity_pragma(&conn)?;
        Ok(ok)
    }

    fn run_integrity_pragma(conn: &Connection) -> Result<(bool, String), DbError> {
        let result: String = conn.query_row("PRAGMA integrity_check;", [], |row| row.get(0))?;
        let ok = result.eq_ignore_ascii_case("ok");
        Ok((ok, result))
    }

    fn read_schema_version(conn: &Connection) -> Result<u32, DbError> {
        let has_table: Option<String> = conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if has_table.is_none() {
            return Ok(0);
        }
        let version: Option<u32> = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .optional()?
            .flatten();
        Ok(version.unwrap_or(0))
    }

    fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, DbError> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let names = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(names)
    }

    fn apply_migrations(conn: &Connection, existing_version: u32) -> Result<(), DbError> {
        conn.execute_batch(SCHEMA_V1_SQL)?;

        let app_cols = Self::table_columns(conn, "app_settings")?;
        if !app_cols.iter().any(|n| n == "ui_theme") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN ui_theme TEXT NOT NULL DEFAULT 'demon'",
                [],
            )?;
        }
        if !app_cols.iter().any(|n| n == "prioritize_foreground_app") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN prioritize_foreground_app INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }
        if !app_cols.iter().any(|n| n == "minimize_to_tray") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN minimize_to_tray INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }
        if !app_cols.iter().any(|n| n == "global_hotkey_enabled") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN global_hotkey_enabled INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }
        if !app_cols.iter().any(|n| n == "focus_excluded_processes") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN focus_excluded_processes TEXT NOT NULL DEFAULT ''",
                [],
            )?;
        }
        if !app_cols.iter().any(|n| n == "operating_mode") {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN operating_mode TEXT NOT NULL DEFAULT 'Gaming'",
                [],
            )?;
        }

        let overlay_cols = Self::table_columns(conn, "overlay_settings")?;
        if !overlay_cols.iter().any(|n| n == "monitor_index") {
            conn.execute(
                "ALTER TABLE overlay_settings ADD COLUMN monitor_index INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }
        if !overlay_cols.iter().any(|n| n == "hud_scale") {
            conn.execute(
                "ALTER TABLE overlay_settings ADD COLUMN hud_scale TEXT NOT NULL DEFAULT 'compact'",
                [],
            )?;
        }
        if existing_version > 0 && existing_version < 6 {
            // Enable live FPS channel once upon upgrading from pre-FPS builds so overlay users see DXGI FPS out of the box.
            conn.execute(
                "UPDATE overlay_settings SET show_fps = 1 WHERE id = 1",
                [],
            )?;
        }

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![CURRENT_SCHEMA_VERSION, now],
        )?;
        Self::seed_defaults(conn)?;
        Ok(())
    }

    fn seed_defaults(conn: &Connection) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (
                id, theme, ui_theme, launch_on_startup, operating_mode,
                default_performance_profile, default_activation_mode, refresh_interval_ms, log_level,
                confirm_before_close_apps, focus_dnd_enabled, prioritize_foreground_app,
                minimize_to_tray, global_hotkey_enabled, focus_excluded_processes, updated_at
            ) VALUES (1, 'dark', 'demon', 0, 'Gaming', 'Balanced', 'Manual', 1000, 'info', 1, 1, 1, 1, 1, '', ?1)",
            params![now],
        )?;

        // Overlay starts OFF by default and opacity is bounded to 85-100% for WCAG AA contrast.
        conn.execute(
            "INSERT OR IGNORE INTO overlay_settings (
                id, global_enabled, position, opacity_pct,
                show_cpu, show_ram, show_gpu, show_vram, show_temp, show_fps,
                monitor_index, hud_scale, updated_at
            ) VALUES (1, 0, 'top-right', 90, 1, 1, 1, 0, 0, 1, 0, 'compact', ?1)",
            params![now],
        )?;

        let policies = [
            (
                "Competitive",
                0,
                0,
                1,
                "Read-only monitoring; zero game process or anti-cheat interaction; overlay blocked by default.",
            ),
            (
                "Standard",
                1,
                1,
                1,
                "Allows validated Windows Focus/power optimizations and optional external overlay when compatible.",
            ),
            (
                "Unknown",
                0,
                0,
                1,
                "Monitoring only until verified; automatic optimizations and overlay remain disabled.",
            ),
        ];
        for (tier, os_opt, overlay, bg_rec, desc) in policies {
            conn.execute(
                "INSERT OR IGNORE INTO safety_policies (
                    tier, allows_os_optimizations, allows_overlay, allows_background_recommendations, description
                ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![tier, os_opt, overlay, bg_rec, desc],
            )?;
        }

        let default_protected = [
            ("prot-discord", "discord.exe", "Discord"),
            ("prot-obs", "obs64.exe", "OBS Studio"),
            ("prot-steam", "steam.exe", "Steam"),
            ("prot-riot", "RiotClientServices.exe", "Riot Client"),
        ];
        for (id, proc_name, display_name) in default_protected {
            conn.execute(
                "INSERT OR IGNORE INTO protected_apps (
                    id, process_name, display_name, is_system_default, allow_notifications_in_focus, created_at
                ) VALUES (?1, ?2, ?3, 1, 1, ?4)",
                params![id, proc_name, display_name, now],
            )?;
        }

        let rules = [
            (
                "rule-protected",
                "protect_whitelist",
                "ProtectedApps",
                1,
                "Protected apps remain untouched and keep notification exemptions.",
            ),
            (
                "rule-essential",
                "protect_essential",
                "EssentialSystem",
                1,
                "Essential Windows and anti-cheat processes remain read-only.",
            ),
            (
                "rule-low-prio",
                "graceful_low_priority",
                "LowPriority",
                3,
                "Low-priority helpers may be closed gracefully via WM_CLOSE upon user approval.",
            ),
            (
                "rule-background",
                "recommend_background",
                "BackgroundApps",
                2,
                "Background user apps require explicit user confirmation before graceful close.",
            ),
            (
                "rule-unknown",
                "monitor_unknown",
                "UnknownApps",
                1,
                "Unknown processes are monitored only and never modified automatically.",
            ),
        ];
        for (id, key, cat, lvl, desc) in rules {
            conn.execute(
                "INSERT OR IGNORE INTO optimization_rules (id, rule_key, category, action_level, enabled, description)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![id, key, cat, lvl, desc],
            )?;
        }

        Ok(())
    }

    fn create_backup_file(db_path: &Path) -> Result<PathBuf, DbError> {
        let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let file_name = db_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("achlys.db");
        let backup_path = db_path.with_file_name(format!("{file_name}.bak.{stamp}"));
        fs::copy(db_path, &backup_path)?;
        Self::rotate_backups(db_path)?;
        Ok(backup_path)
    }

    fn rotate_backups(db_path: &Path) -> Result<(), DbError> {
        let Some(parent) = db_path.parent() else {
            return Ok(());
        };
        let prefix = format!(
            "{}.bak.",
            db_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("achlys.db")
        );
        let mut backups: Vec<PathBuf> = fs::read_dir(parent)?
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with(&prefix))
            })
            .collect();
        backups.sort();
        if backups.len() > MAX_ROTATED_BACKUPS {
            let remove_count = backups.len() - MAX_ROTATED_BACKUPS;
            for old in backups.into_iter().take(remove_count) {
                let _ = fs::remove_file(old);
            }
        }
        Ok(())
    }

    fn find_latest_backup(db_path: &Path) -> Option<PathBuf> {
        let parent = db_path.parent()?;
        let prefix = format!(
            "{}.bak.",
            db_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("achlys.db")
        );
        let mut backups: Vec<PathBuf> = fs::read_dir(parent)
            .ok()?
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with(&prefix))
            })
            .collect();
        backups.sort();
        backups.pop()
    }

    fn recover_corrupted_db(db_path: &Path) -> Result<Option<String>, DbError> {
        let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let file_name = db_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("achlys.db");
        let corrupt_archive = db_path.with_file_name(format!("{file_name}.corrupt.{stamp}"));
        fs::rename(db_path, &corrupt_archive)?;

        // Check backups from newest to oldest before initializing a clean database.
        if let Some(parent) = db_path.parent() {
            let prefix = format!("{file_name}.bak.");
            let mut backups: Vec<PathBuf> = fs::read_dir(parent)?
                .filter_map(|e| e.ok().map(|entry| entry.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|name| name.starts_with(&prefix))
                })
                .collect();
            backups.sort();
            for candidate in backups.into_iter().rev() {
                if Self::check_file_integrity(&candidate).unwrap_or(false) {
                    fs::copy(&candidate, db_path)?;
                    return Ok(Some(candidate.to_string_lossy().into_owned()));
                }
            }
        }
        Ok(None)
    }

    fn db_file_size_bytes(db_path: &Path) -> u64 {
        fs::metadata(db_path).map(|m| m.len()).unwrap_or(0)
    }

    /// Removes transient session history, resolved snapshots, and audit bloat beyond MAX_DISK_AUDIT_ROWS.
    fn prune_transient_logs(conn: &Connection, force_vacuum: bool) -> Result<(), DbError> {
        let mut purged_rows = 0usize;
        purged_rows += conn.execute("DELETE FROM session_logs", [])?;
        purged_rows += conn.execute("DELETE FROM system_snapshots WHERE status != 'Active'", [])?;
        purged_rows += conn.execute(
            "DELETE FROM audit_logs WHERE id NOT IN (
                SELECT id FROM audit_logs ORDER BY timestamp DESC LIMIT ?1
            )",
            params![MAX_DISK_AUDIT_ROWS as i64],
        )?;
        if purged_rows > 0 || force_vacuum {
            conn.execute_batch("VACUUM;")?;
        }
        Ok(())
    }

    pub fn health_report(&self) -> Result<DatabaseHealthReport, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let (integrity_ok, integrity_message) = Self::run_integrity_pragma(&conn)?;
        let last_backup_path = Self::find_latest_backup(&self.db_path)
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(|| self.initial_health.last_backup_path.clone());
        Ok(DatabaseHealthReport {
            db_path: self.db_path.to_string_lossy().into_owned(),
            schema_version: CURRENT_SCHEMA_VERSION,
            db_size_bytes: Self::db_file_size_bytes(&self.db_path),
            integrity_ok,
            integrity_message,
            corruption_recovered: self.initial_health.corruption_recovered,
            recovery_notice: self.initial_health.recovery_notice.clone(),
            last_backup_path,
        })
    }

    pub fn compact_database(&self) -> Result<DatabaseHealthReport, DbError> {
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            Self::prune_transient_logs(&conn, true)?;
        }
        let _ = Self::rotate_backups(&self.db_path);
        self.health_report()
    }

    pub fn create_manual_backup(&self) -> Result<String, DbError> {
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            Self::prune_transient_logs(&conn, false)?;
        }
        let backup = Self::create_backup_file(&self.db_path)?;
        let backup_str = backup.to_string_lossy().into_owned();
        self.record_audit(
            "DatabaseManager",
            "BackupDatabase",
            &self.db_path.to_string_lossy(),
            None,
            Some(&backup_str),
            "Success",
        )?;
        Ok(backup_str)
    }

    pub fn get_app_settings(&self) -> Result<AppSettings, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.query_row(
            "SELECT theme, ui_theme, launch_on_startup, operating_mode,
                    default_performance_profile, default_activation_mode, refresh_interval_ms,
                    log_level, confirm_before_close_apps, focus_dnd_enabled,
                    prioritize_foreground_app, minimize_to_tray, global_hotkey_enabled,
                    focus_excluded_processes
             FROM app_settings WHERE id = 1",
            [],
            |row| {
                let raw_skin: String = row.get(1)?;
                let ui_theme = match raw_skin.as_str() {
                    "demon" | "futuristic" | "ghost" | "pink" => raw_skin,
                    _ => "demon".to_string(),
                };
                let op_mode_str: String = row.get(3)?;
                let profile_str: String = row.get(4)?;
                let mode_str: String = row.get(5)?;
                let excluded_raw: String = row.get(13)?;
                let focus_excluded_processes = excluded_raw
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                Ok(AppSettings {
                    theme: row.get(0)?,
                    ui_theme,
                    launch_on_startup: row.get::<_, i64>(2)? != 0,
                    operating_mode: OperatingMode::from_str_lossy(&op_mode_str),
                    default_performance_profile: PerformanceProfile::from_str_lossy(&profile_str),
                    default_activation_mode: ActivationMode::from_str_lossy(&mode_str),
                    refresh_interval_ms: row.get(6)?,
                    log_level: row.get(7)?,
                    confirm_before_close_apps: row.get::<_, i64>(8)? != 0,
                    focus_dnd_enabled: row.get::<_, i64>(9)? != 0,
                    prioritize_foreground_app: row.get::<_, i64>(10)? != 0,
                    minimize_to_tray: row.get::<_, i64>(11)? != 0,
                    global_hotkey_enabled: row.get::<_, i64>(12)? != 0,
                    focus_excluded_processes,
                })
            },
        )
        .map_err(DbError::from)
    }

    pub fn update_app_settings(&self, settings: &AppSettings) -> Result<AppSettings, DbError> {
        if settings.theme != "dark" && settings.theme != "light" {
            return Err(DbError::Validation("Theme must be 'dark' or 'light'.".into()));
        }
        if !matches!(
            settings.ui_theme.as_str(),
            "demon" | "futuristic" | "ghost" | "pink"
        ) {
            return Err(DbError::Validation(
                "UI theme must be one of: demon, futuristic, ghost, pink.".into(),
            ));
        }
        if settings.refresh_interval_ms < 500 || settings.refresh_interval_ms > 10000 {
            return Err(DbError::Validation(
                "Refresh interval must stay between 500ms and 10000ms.".into(),
            ));
        }

        let mut normalized_excluded: Vec<String> = settings
            .focus_excluded_processes
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        normalized_excluded.sort();
        normalized_excluded.dedup();
        let excluded_csv = normalized_excluded.join(",");

        let before = self.get_app_settings().ok();
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            conn.execute(
                "UPDATE app_settings SET
                    theme = ?1,
                    ui_theme = ?2,
                    launch_on_startup = ?3,
                    operating_mode = ?4,
                    default_performance_profile = ?5,
                    default_activation_mode = ?6,
                    refresh_interval_ms = ?7,
                    log_level = ?8,
                    confirm_before_close_apps = ?9,
                    focus_dnd_enabled = ?10,
                    prioritize_foreground_app = ?11,
                    minimize_to_tray = ?12,
                    global_hotkey_enabled = ?13,
                    focus_excluded_processes = ?14,
                    updated_at = ?15
                 WHERE id = 1",
                params![
                    settings.theme,
                    settings.ui_theme,
                    settings.launch_on_startup as i64,
                    settings.operating_mode.as_str(),
                    settings.default_performance_profile.as_str(),
                    settings.default_activation_mode.as_str(),
                    settings.refresh_interval_ms,
                    settings.log_level,
                    settings.confirm_before_close_apps as i64,
                    settings.focus_dnd_enabled as i64,
                    settings.prioritize_foreground_app as i64,
                    settings.minimize_to_tray as i64,
                    settings.global_hotkey_enabled as i64,
                    excluded_csv,
                    now
                ],
            )?;
        }

        self.record_audit(
            "Settings",
            "UpdateAppSettings",
            "app_settings",
            before.as_ref().and_then(|v| serde_json::to_string(v).ok()).as_deref(),
            serde_json::to_string(settings).ok().as_deref(),
            "Success",
        )?;

        self.get_app_settings()
    }

    pub fn get_overlay_settings(&self) -> Result<OverlaySettings, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.query_row(
            "SELECT global_enabled, position, opacity_pct,
                    show_cpu, show_ram, show_gpu, show_vram, show_temp, show_fps,
                    monitor_index, hud_scale
             FROM overlay_settings WHERE id = 1",
            [],
            |row| {
                let scale: String = row.get(10)?;
                let hud_scale = if scale == "standard" {
                    "standard".to_string()
                } else {
                    "compact".to_string()
                };
                Ok(OverlaySettings {
                    global_enabled: row.get::<_, i64>(0)? != 0,
                    position: row.get(1)?,
                    opacity_pct: row.get(2)?,
                    show_cpu: row.get::<_, i64>(3)? != 0,
                    show_ram: row.get::<_, i64>(4)? != 0,
                    show_gpu: row.get::<_, i64>(5)? != 0,
                    show_vram: row.get::<_, i64>(6)? != 0,
                    show_temp: row.get::<_, i64>(7)? != 0,
                    show_fps: row.get::<_, i64>(8)? != 0,
                    monitor_index: row.get::<_, i64>(9)?.max(0) as usize,
                    hud_scale,
                })
            },
        )
        .map_err(DbError::from)
    }

    pub fn update_overlay_settings(
        &self,
        settings: &OverlaySettings,
    ) -> Result<OverlaySettings, DbError> {
        if settings.opacity_pct < 85 || settings.opacity_pct > 100 {
            return Err(DbError::Validation(
                "Overlay opacity must stay between 85% and 100% for WCAG AA legibility.".into(),
            ));
        }

        let normalized_scale = if settings.hud_scale == "standard" {
            "standard"
        } else {
            "compact"
        };

        let now = Utc::now().to_rfc3339();
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            conn.execute(
                "UPDATE overlay_settings SET
                    global_enabled = ?1,
                    position = ?2,
                    opacity_pct = ?3,
                    show_cpu = ?4,
                    show_ram = ?5,
                    show_gpu = ?6,
                    show_vram = ?7,
                    show_temp = ?8,
                    show_fps = ?9,
                    monitor_index = ?10,
                    hud_scale = ?11,
                    updated_at = ?12
                 WHERE id = 1",
                params![
                    settings.global_enabled as i64,
                    settings.position,
                    settings.opacity_pct,
                    settings.show_cpu as i64,
                    settings.show_ram as i64,
                    settings.show_gpu as i64,
                    settings.show_vram as i64,
                    settings.show_temp as i64,
                    settings.show_fps as i64,
                    settings.monitor_index as i64,
                    normalized_scale,
                    now
                ],
            )?;
        }

        self.record_audit(
            "OverlaySettings",
            "UpdateOverlaySettings",
            "overlay_settings",
            None,
            serde_json::to_string(settings).ok().as_deref(),
            "Success",
        )?;

        self.get_overlay_settings()
    }

    pub fn list_games(&self) -> Result<Vec<GameEntry>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT g.id, g.display_name, g.exe_path, g.install_dir, g.publisher_signature,
                    g.created_at, p.safety_tier, p.performance_profile,
                    p.overlay_override, p.focus_enabled, p.background_policy
             FROM games g
             JOIN game_profiles p ON p.game_id = g.id
             ORDER BY g.display_name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let exe_path: String = row.get(2)?;
            let exists_on_disk = Path::new(&exe_path).is_file();
            let safety_str: String = row.get(6)?;
            let perf_str: String = row.get(7)?;
            Ok(GameEntry {
                id: row.get(0)?,
                display_name: row.get(1)?,
                exe_path,
                install_dir: row.get(3)?,
                publisher_signature: row.get(4)?,
                path_exists: exists_on_disk,
                created_at: row.get(5)?,
                safety_tier: SafetyTier::from_str_lossy(&safety_str),
                performance_profile: PerformanceProfile::from_str_lossy(&perf_str),
                overlay_override: row.get(8)?,
                focus_enabled: row.get::<_, i64>(9)? != 0,
                background_policy: row.get(10)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn get_game_by_id(&self, game_id: &str) -> Result<Option<GameEntry>, DbError> {
        let games = self.list_games()?;
        Ok(games.into_iter().find(|g| g.id == game_id))
    }

    pub fn add_game(&self, input: &NewGameInput) -> Result<GameEntry, DbError> {
        let name = input.display_name.trim();
        let exe_path = input.exe_path.trim();
        if name.is_empty() || exe_path.is_empty() {
            return Err(DbError::Validation(
                "Game display name and executable path are required.".into(),
            ));
        }

        let install_dir = Path::new(exe_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path_exists = Path::new(exe_path).is_file();
        let game_id = Uuid::new_v4().to_string();
        let profile_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO games (id, display_name, exe_path, install_dir, publisher_signature, path_exists, created_at)
                 VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6)",
                params![game_id, name, exe_path, install_dir, path_exists as i64, now],
            )?;
            tx.execute(
                "INSERT INTO game_profiles (id, game_id, safety_tier, performance_profile, overlay_override, focus_enabled, background_policy, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'Default', 1, 'RecommendOnly', ?5)",
                params![
                    profile_id,
                    game_id,
                    input.safety_tier.as_str(),
                    input.performance_profile.as_str(),
                    now
                ],
            )?;
            tx.commit()?;
        }

        self.record_audit(
            "GameLibrary",
            "AddGame",
            exe_path,
            None,
            Some(name),
            "Success",
        )?;

        Ok(GameEntry {
            id: game_id,
            display_name: name.to_string(),
            exe_path: exe_path.to_string(),
            install_dir,
            publisher_signature: None,
            path_exists,
            safety_tier: input.safety_tier,
            performance_profile: input.performance_profile,
            overlay_override: "Default".to_string(),
            focus_enabled: true,
            background_policy: "RecommendOnly".to_string(),
            created_at: now,
        })
    }

    pub fn update_game_profile(&self, input: &UpdateGameProfileInput) -> Result<GameEntry, DbError> {
        let name = input.display_name.trim();
        let exe_path = input.exe_path.trim();
        if name.is_empty() || exe_path.is_empty() {
            return Err(DbError::Validation(
                "Game display name and executable path are required.".into(),
            ));
        }
        if !matches!(
            input.overlay_override.as_str(),
            "Default" | "ForceOff" | "Allow"
        ) {
            return Err(DbError::Validation(
                "Overlay override must be Default, ForceOff, or Allow.".into(),
            ));
        }
        if !matches!(
            input.background_policy.as_str(),
            "MonitorOnly" | "RecommendOnly" | "SafeCloseApproved"
        ) {
            return Err(DbError::Validation(
                "Background policy must be MonitorOnly, RecommendOnly, or SafeCloseApproved."
                    .into(),
            ));
        }

        let install_dir = Path::new(exe_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path_exists = Path::new(exe_path).is_file();
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            let tx = conn.transaction()?;
            let updated = tx.execute(
                "UPDATE games SET display_name = ?1, exe_path = ?2, install_dir = ?3, path_exists = ?4
                 WHERE id = ?5",
                params![name, exe_path, install_dir, path_exists as i64, input.game_id],
            )?;
            if updated == 0 {
                return Err(DbError::Validation("Game entry not found.".into()));
            }
            tx.execute(
                "UPDATE game_profiles SET
                    safety_tier = ?1,
                    performance_profile = ?2,
                    overlay_override = ?3,
                    focus_enabled = ?4,
                    background_policy = ?5,
                    updated_at = ?6
                 WHERE game_id = ?7",
                params![
                    input.safety_tier.as_str(),
                    input.performance_profile.as_str(),
                    input.overlay_override,
                    input.focus_enabled as i64,
                    input.background_policy,
                    now,
                    input.game_id
                ],
            )?;
            tx.commit()?;
        }

        self.record_audit(
            "GameProfiles",
            "UpdateGameProfile",
            name,
            None,
            Some(&format!(
                "{} / {} / Overlay={}",
                input.safety_tier.as_str(),
                input.performance_profile.as_str(),
                input.overlay_override
            )),
            "Success",
        )?;

        self.get_game_by_id(&input.game_id)?
            .ok_or_else(|| DbError::Validation("Updated game not found.".into()))
    }

    pub fn remove_game(&self, game_id: &str) -> Result<(), DbError> {
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            conn.execute("DELETE FROM games WHERE id = ?1", params![game_id])?;
        }
        self.record_audit("GameLibrary", "RemoveGame", game_id, None, None, "Success")?;
        Ok(())
    }

    pub fn list_protected_apps(&self) -> Result<Vec<ProtectedApp>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, process_name, display_name, is_system_default, allow_notifications_in_focus
             FROM protected_apps
             ORDER BY is_system_default DESC, display_name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ProtectedApp {
                id: row.get(0)?,
                process_name: row.get(1)?,
                display_name: row.get(2)?,
                is_system_default: row.get::<_, i64>(3)? != 0,
                allow_notifications_in_focus: row.get::<_, i64>(4)? != 0,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn add_protected_app(
        &self,
        process_name: &str,
        display_name: &str,
    ) -> Result<ProtectedApp, DbError> {
        let proc_trimmed = process_name.trim();
        let name_trimmed = display_name.trim();
        if proc_trimmed.is_empty() || name_trimmed.is_empty() {
            return Err(DbError::Validation(
                "Process name and display name are required.".into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            conn.execute(
                "INSERT INTO protected_apps (id, process_name, display_name, is_system_default, allow_notifications_in_focus, created_at)
                 VALUES (?1, ?2, ?3, 0, 1, ?4)",
                params![id, proc_trimmed, name_trimmed, now],
            )?;
        }
        self.record_audit(
            "ProtectedApps",
            "AddProtectedApp",
            proc_trimmed,
            None,
            Some(name_trimmed),
            "Success",
        )?;
        Ok(ProtectedApp {
            id,
            process_name: proc_trimmed.to_string(),
            display_name: name_trimmed.to_string(),
            is_system_default: false,
            allow_notifications_in_focus: true,
        })
    }

    pub fn remove_protected_app(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let deleted = conn.execute(
            "DELETE FROM protected_apps WHERE id = ?1 AND is_system_default = 0",
            params![id],
        )?;
        if deleted == 0 {
            return Err(DbError::Validation(
                "System default protected apps cannot be deleted.".into(),
            ));
        }
        drop(conn);
        self.record_audit(
            "ProtectedApps",
            "RemoveProtectedApp",
            id,
            None,
            None,
            "Success",
        )?;
        Ok(())
    }

    pub fn list_safety_policies(&self) -> Result<Vec<SafetyPolicySummary>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT tier, allows_os_optimizations, allows_overlay, allows_background_recommendations, description
             FROM safety_policies",
        )?;
        let rows = stmt.query_map([], |row| {
            let tier_str: String = row.get(0)?;
            Ok(SafetyPolicySummary {
                tier: SafetyTier::from_str_lossy(&tier_str),
                allows_os_optimizations: row.get::<_, i64>(1)? != 0,
                allows_overlay: row.get::<_, i64>(2)? != 0,
                allows_background_recommendations: row.get::<_, i64>(3)? != 0,
                description: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn list_pending_snapshots(&self) -> Result<Vec<SystemSnapshot>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, target_setting, original_value, applied_value, status, created_at
             FROM system_snapshots
             WHERE status = 'Active'
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SystemSnapshot {
                id: row.get(0)?,
                session_id: row.get(1)?,
                target_setting: row.get(2)?,
                original_value: row.get(3)?,
                applied_value: row.get(4)?,
                status: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn list_snapshots_for_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<SystemSnapshot>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, target_setting, original_value, applied_value, status, created_at
             FROM system_snapshots
             WHERE session_id = ?1 AND status = 'Active'
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(SystemSnapshot {
                id: row.get(0)?,
                session_id: row.get(1)?,
                target_setting: row.get(2)?,
                original_value: row.get(3)?,
                applied_value: row.get(4)?,
                status: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn save_system_snapshot(&self, snapshot: &SystemSnapshot) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO system_snapshots (id, session_id, target_setting, original_value, applied_value, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                snapshot.id,
                snapshot.session_id,
                snapshot.target_setting,
                snapshot.original_value,
                snapshot.applied_value,
                snapshot.status,
                snapshot.created_at
            ],
        )?;
        Ok(())
    }

    pub fn update_snapshot_status(&self, snapshot_id: &str, status: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        if status == "Active" {
            conn.execute(
                "UPDATE system_snapshots SET status = ?1 WHERE id = ?2",
                params![status, snapshot_id],
            )?;
        } else {
            // Once reverted or resolved, remove the snapshot instead of retaining historical disk bloat.
            conn.execute(
                "DELETE FROM system_snapshots WHERE id = ?1",
                params![snapshot_id],
            )?;
        }
        Ok(())
    }

    pub fn list_audit_logs(&self, limit: usize) -> Result<Vec<AuditLogEntry>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, module, action, target, before_state, after_state, outcome
             FROM audit_logs
             ORDER BY timestamp DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(AuditLogEntry {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                module: row.get(2)?,
                action: row.get(3)?,
                target: row.get(4)?,
                before_state: row.get(5)?,
                after_state: row.get(6)?,
                outcome: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn record_audit(
        &self,
        module: &str,
        action: &str,
        target: &str,
        before_state: Option<&str>,
        after_state: Option<&str>,
        outcome: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO audit_logs (id, timestamp, module, action, target, before_state, after_state, outcome)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                Uuid::new_v4().to_string(),
                Utc::now().to_rfc3339(),
                module,
                action,
                target,
                before_state,
                after_state,
                outcome
            ],
        )?;
        conn.execute(
            "DELETE FROM audit_logs WHERE id NOT IN (
                SELECT id FROM audit_logs ORDER BY timestamp DESC LIMIT ?1
            )",
            params![MAX_DISK_AUDIT_ROWS as i64],
        )?;
        Ok(())
    }

    pub fn reset_configuration(&self) -> Result<(), DbError> {
        let _ = Self::create_backup_file(&self.db_path)?;
        {
            let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM app_settings", [])?;
            tx.execute("DELETE FROM overlay_settings", [])?;
            tx.execute("DELETE FROM protected_apps WHERE is_system_default = 0", [])?;
            tx.commit()?;
            Self::seed_defaults(&conn)?;
            Self::prune_transient_logs(&conn, true)?;
        }
        self.record_audit(
            "DatabaseManager",
            "ResetConfiguration",
            "app_settings,overlay_settings,protected_apps",
            None,
            Some("Restored factory defaults with pre-reset backup"),
            "Success",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock valid")
            .as_nanos();
        std::env::temp_dir()
            .join(format!("achlys_test_{name}_{nanos}"))
            .join("achlys.db")
    }

    #[test]
    fn initializes_all_tables_and_defaults() {
        let path = temp_db_path("init");
        let db = DatabaseManager::open_at(path.clone()).expect("open db");
        let health = db.health_report().expect("health");
        assert!(health.integrity_ok);
        assert_eq!(health.schema_version, 6);
        assert!(health.db_size_bytes > 0);

        let settings = db.get_app_settings().expect("app settings");
        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.ui_theme, "demon");
        assert_eq!(settings.operating_mode, OperatingMode::Gaming);
        assert!(settings.prioritize_foreground_app);
        assert!(settings.minimize_to_tray);
        assert!(settings.global_hotkey_enabled);
        assert!(settings.focus_excluded_processes.is_empty());

        let overlay = db.get_overlay_settings().expect("overlay settings");
        assert!(!overlay.global_enabled);
        assert!(overlay.opacity_pct >= 85);
        assert!(overlay.show_fps);
        assert_eq!(overlay.monitor_index, 0);
        assert_eq!(overlay.hud_scale, "compact");

        let protected = db.list_protected_apps().expect("protected");
        assert!(protected.iter().any(|p| p.display_name == "Discord"));
        assert!(protected.iter().any(|p| p.display_name == "Riot Client"));

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn rejects_unsafe_overlay_opacity_and_default_protected_deletion() {
        let path = temp_db_path("validation");
        let db = DatabaseManager::open_at(path.clone()).expect("open db");

        let mut overlay = db.get_overlay_settings().expect("overlay");
        overlay.opacity_pct = 40;
        assert!(db.update_overlay_settings(&overlay).is_err());

        assert!(db.remove_protected_app("prot-discord").is_err());

        let mut bad_skin = db.get_app_settings().expect("settings");
        bad_skin.ui_theme = "invalid_skin".to_string();
        assert!(db.update_app_settings(&bad_skin).is_err());

        for valid_skin in ["demon", "futuristic", "ghost", "pink"] {
            let mut next = db.get_app_settings().expect("settings");
            next.ui_theme = valid_skin.to_string();
            let saved = db.update_app_settings(&next).expect("save skin");
            assert_eq!(saved.ui_theme, valid_skin);
        }

        let mut eff_settings = db.get_app_settings().expect("settings");
        eff_settings.operating_mode = OperatingMode::Efficiency;
        let saved_eff = db.update_app_settings(&eff_settings).expect("save efficiency");
        assert_eq!(saved_eff.operating_mode, OperatingMode::Efficiency);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn storage_compaction_caps_audit_and_purges_resolved_snapshots() {
        let path = temp_db_path("compact");
        let db = DatabaseManager::open_at(path.clone()).expect("open db");

        for idx in 0..16 {
            db.record_audit(
                "Test",
                "CapAudit",
                &format!("item-{idx}"),
                None,
                None,
                "Success",
            )
            .expect("record audit");
        }
        let audits = db.list_audit_logs(50).expect("list audits");
        assert!(audits.len() <= MAX_DISK_AUDIT_ROWS);

        let snap = SystemSnapshot {
            id: "snap-1".to_string(),
            session_id: "sess-1".to_string(),
            target_setting: "PowerPlan".to_string(),
            original_value: "Balanced".to_string(),
            applied_value: "Eco".to_string(),
            status: "Active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        db.save_system_snapshot(&snap).expect("save snapshot");
        assert_eq!(db.list_pending_snapshots().expect("pending").len(), 1);

        db.update_snapshot_status(&snap.id, "Reverted")
            .expect("revert removes snapshot");
        assert!(db.list_pending_snapshots().expect("pending after revert").is_empty());

        let report = db.compact_database().expect("compact db");
        assert!(report.integrity_ok);
        assert!(report.db_size_bytes > 0);
        assert!(!path.with_extension("db-wal").exists());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
