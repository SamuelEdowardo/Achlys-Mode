mod db;
mod detection;
mod models;
mod monitor;
mod recovery;
mod safety;
mod session;

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use tauri::State;
use tracing_subscriber::EnvFilter;

use crate::db::DatabaseManager;
use crate::detection::GameDetectionEngine;
use crate::models::{
    ActivationMode, AppSettings, AuditLogEntry, CockpitStatusPayload, DatabaseHealthReport,
    DetectedGameInfo, ExecutableInspection, GameEntry, GamingModeState, NewGameInput,
    OverlaySettings, ProtectedApp, SafetyPolicySummary, SafetyTier, SessionLogEntry,
    SystemMetricsSample, UpdateGameProfileInput,
};
use crate::monitor::PerformanceMonitoringEngine;
use crate::safety::AdaptiveSafetyEngine;
use crate::session::GameSessionManager;

struct RuntimeCoordinator {
    session: GameSessionManager,
    saw_active_game_process: bool,
    last_detected_game: Option<DetectedGameInfo>,
}

struct AppState {
    db: DatabaseManager,
    monitor: PerformanceMonitoringEngine,
    safety: AdaptiveSafetyEngine,
    detector: GameDetectionEngine,
    runtime: Mutex<RuntimeCoordinator>,
}

fn build_cockpit_payload(state: &AppState) -> Result<CockpitStatusPayload, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Runtime lock poisoned".to_string())?;
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let active_game = runtime
        .session
        .active_game_id
        .as_ref()
        .and_then(|id| games.iter().find(|g| &g.id == id).cloned());

    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
    let active_safety_tier = active_game
        .as_ref()
        .map(|g| g.safety_tier)
        .unwrap_or(SafetyTier::Standard);
    let overlay_settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;
    let overlay_override = active_game.as_ref().map(|g| g.overlay_override.as_str());
    let overlay_status = state.safety.resolve_overlay_status(
        active_safety_tier,
        &overlay_settings,
        overlay_override,
    );

    let pending_hybrid_game = if runtime.session.state == GamingModeState::Inactive
        && app_settings.default_activation_mode == ActivationMode::Hybrid
    {
        runtime.last_detected_game.as_ref().and_then(|detected| {
            if runtime
                .session
                .dismissed_hybrid_games
                .contains(&detected.game_id)
            {
                None
            } else {
                Some(detected.clone())
            }
        })
    } else {
        None
    };

    let pending_recovery_snapshots = state
        .db
        .list_pending_snapshots()
        .map_err(|e| e.to_string())?;
    let protected_apps_count = state
        .db
        .list_protected_apps()
        .map_err(|e| e.to_string())?
        .len();
    let latest_metrics = state.monitor.sample_now();

    Ok(CockpitStatusPayload {
        gaming_mode_state: runtime.session.state,
        active_game,
        detected_game: runtime.last_detected_game.clone(),
        pending_hybrid_game,
        active_safety_tier,
        overlay_status,
        pending_recovery_snapshots,
        latest_metrics,
        protected_apps_count,
        focus_dnd_enabled: app_settings.focus_dnd_enabled,
        activation_mode: app_settings.default_activation_mode,
        session_id: runtime.session.session_id.clone(),
        session_started_at: runtime.session.started_at.map(|t| t.to_rfc3339()),
        active_pid: runtime.session.tracked_pid,
        last_error_message: runtime.session.last_error_message.clone(),
    })
}

#[tauri::command]
fn get_cockpit_status(state: State<'_, AppState>) -> Result<CockpitStatusPayload, String> {
    build_cockpit_payload(&state)
}

#[tauri::command]
fn poll_runtime_tick(state: State<'_, AppState>) -> Result<CockpitStatusPayload, String> {
    let sample = state.monitor.sample_now();
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
    let overlay_settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;

    let tracked_pid = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        runtime
            .session
            .record_metric_sample(sample.cpu_usage_pct, sample.ram_usage_pct);
        runtime.session.tracked_pid
    };

    let running = state.detector.scan_running_games(&games, tracked_pid);
    let primary_detected = running.into_iter().next();

    let mut auto_started_audit: Option<(String, String)> = None;
    let mut completed_session_log: Option<SessionLogEntry> = None;

    {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;

        runtime.last_detected_game = primary_detected.clone();

        if runtime.session.state == GamingModeState::Inactive {
            runtime.saw_active_game_process = false;
            if let Some(ref detected) = primary_detected {
                if app_settings.default_activation_mode == ActivationMode::Automatic {
                    if let Some(game) = games.iter().find(|g| g.id == detected.game_id) {
                        let policy = state.safety.evaluate_gaming_activation(
                            game.safety_tier,
                            &overlay_settings,
                            Some(game.overlay_override.as_str()),
                        );
                        if policy.allowed {
                            let profile_label = format!(
                                "{} / {}",
                                game.safety_tier.as_str(),
                                game.performance_profile.as_str()
                            );
                            if runtime
                                .session
                                .begin_session(
                                    Some(game.id.clone()),
                                    game.display_name.clone(),
                                    profile_label,
                                    Some(detected.pid),
                                )
                                .is_ok()
                            {
                                runtime.saw_active_game_process = true;
                                auto_started_audit =
                                    Some((game.display_name.clone(), policy.reason));
                            }
                        }
                    }
                }
            } else {
                runtime.session.dismissed_hybrid_games.clear();
            }
        } else if matches!(
            runtime.session.state,
            GamingModeState::Active | GamingModeState::Suspended
        ) {
            if let Some(active_id) = runtime.session.active_game_id.clone() {
                let is_still_running = primary_detected
                    .as_ref()
                    .is_some_and(|d| d.game_id == active_id);
                if is_still_running {
                    runtime.saw_active_game_process = true;
                    if let Some(ref d) = primary_detected {
                        runtime.session.tracked_pid = Some(d.pid);
                    }
                } else if runtime.saw_active_game_process {
                    if let Ok(maybe_log) = runtime.session.finish_session() {
                        completed_session_log = maybe_log;
                    }
                    runtime.saw_active_game_process = false;
                }
            }
        }
    }

    if let Some((name, reason)) = auto_started_audit {
        let _ = state.db.record_audit(
            "GameDetectionEngine",
            "AutoActivate",
            &name,
            Some("Inactive"),
            Some("Active"),
            &reason,
        );
    }

    if let Some(log) = completed_session_log {
        let _ = state.db.record_session_log(&log);
        let _ = state.db.record_audit(
            "GameSessionManager",
            "AutoRestoreOnGameExit",
            &log.game_name,
            Some("Active"),
            Some("Inactive"),
            &log.resource_summary,
        );
    }

    build_cockpit_payload(&state)
}

#[tauri::command]
fn sample_system_metrics(state: State<'_, AppState>) -> SystemMetricsSample {
    state.monitor.sample_now()
}

#[tauri::command]
fn get_metrics_history(state: State<'_, AppState>, limit: Option<usize>) -> Vec<SystemMetricsSample> {
    state.monitor.recent_samples(limit.unwrap_or(60))
}

#[tauri::command]
fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_app_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_app_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .db
        .update_app_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_overlay_settings(state: State<'_, AppState>) -> Result<OverlaySettings, String> {
    state.db.get_overlay_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_overlay_settings(
    state: State<'_, AppState>,
    settings: OverlaySettings,
) -> Result<OverlaySettings, String> {
    state
        .db
        .update_overlay_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn inspect_executable(exe_path: String) -> ExecutableInspection {
    GameDetectionEngine::inspect_executable(&exe_path)
}

#[tauri::command]
fn list_games(state: State<'_, AppState>) -> Result<Vec<GameEntry>, String> {
    state.db.list_games().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_game(state: State<'_, AppState>, input: NewGameInput) -> Result<GameEntry, String> {
    state.db.add_game(&input).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_game_profile(
    state: State<'_, AppState>,
    input: UpdateGameProfileInput,
) -> Result<GameEntry, String> {
    state
        .db
        .update_game_profile(&input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_game(state: State<'_, AppState>, game_id: String) -> Result<(), String> {
    state.db.remove_game(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_game_and_activate(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<CockpitStatusPayload, String> {
    let game = state
        .db
        .get_game_by_id(&game_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Selected game was not found in library.".to_string())?;

    let exe_path = GameDetectionEngine::is_valid_game_executable(&game.exe_path)?;
    let overlay_settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;
    let policy = state.safety.evaluate_gaming_activation(
        game.safety_tier,
        &overlay_settings,
        Some(game.overlay_override.as_str()),
    );
    if !policy.allowed {
        return Err(policy.reason);
    }

    let mut cmd = Command::new(&exe_path);
    if !game.install_dir.is_empty() && Path::new(&game.install_dir).is_dir() {
        cmd.current_dir(&game.install_dir);
    }

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            let err_msg = format!("Failed to launch {}: {}", game.display_name, err);
            {
                let mut runtime = state
                    .runtime
                    .lock()
                    .map_err(|_| "Runtime lock poisoned".to_string())?;
                runtime.session.fail_session(err_msg.clone());
            }
            let _ = state.db.record_audit(
                "GameLauncher",
                "LaunchGameFailed",
                &game.exe_path,
                Some("Inactive"),
                Some("Error"),
                &err_msg,
            );
            return Err(err_msg);
        }
    };

    let pid = child.id();
    let profile_label = format!(
        "{} / {}",
        game.safety_tier.as_str(),
        game.performance_profile.as_str()
    );
    {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        if runtime.session.state != GamingModeState::Inactive {
            let _ = runtime.session.finish_session();
        }
        runtime.session.begin_session(
            Some(game.id.clone()),
            game.display_name.clone(),
            profile_label,
            Some(pid),
        )?;
        runtime.saw_active_game_process = true;
    }

    state
        .db
        .record_audit(
            "GameLauncher",
            "LaunchAndActivate",
            &game.exe_path,
            Some("Inactive"),
            Some(&format!("Active (PID {pid})")),
            &policy.reason,
        )
        .map_err(|e| e.to_string())?;

    build_cockpit_payload(&state)
}

#[tauri::command]
fn set_gaming_mode_manual(
    state: State<'_, AppState>,
    activate: bool,
    game_id: Option<String>,
) -> Result<CockpitStatusPayload, String> {
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let selected = game_id
        .as_ref()
        .and_then(|id| games.iter().find(|g| &g.id == id));
    let tier = selected
        .map(|g| g.safety_tier)
        .unwrap_or(SafetyTier::Standard);
    let overlay_settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;

    if activate {
        let policy = state.safety.evaluate_gaming_activation(
            tier,
            &overlay_settings,
            selected.map(|g| g.overlay_override.as_str()),
        );
        if !policy.allowed {
            return Err(policy.reason);
        }
        let target_name = selected
            .map(|g| g.display_name.clone())
            .unwrap_or_else(|| "System Profile".to_string());
        let profile_label = selected
            .map(|g| {
                format!(
                    "{} / {}",
                    g.safety_tier.as_str(),
                    g.performance_profile.as_str()
                )
            })
            .unwrap_or_else(|| "Standard / Balanced".to_string());

        {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            if runtime.session.state != GamingModeState::Inactive {
                let _ = runtime.session.finish_session();
            }
            runtime.session.begin_session(
                selected.map(|g| g.id.clone()),
                target_name.clone(),
                profile_label,
                None,
            )?;
            runtime.saw_active_game_process = false;
        }

        state
            .db
            .record_audit(
                "GamingMode",
                "ActivateManual",
                &target_name,
                Some("Inactive"),
                Some("Active"),
                &policy.reason,
            )
            .map_err(|e| e.to_string())?;
    } else {
        let maybe_log = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            runtime.saw_active_game_process = false;
            runtime.session.finish_session()?
        };
        if let Some(log) = maybe_log {
            state
                .db
                .record_session_log(&log)
                .map_err(|e| e.to_string())?;
        }
        state
            .db
            .record_audit(
                "GamingMode",
                "RestoreManual",
                "System",
                Some("Active"),
                Some("Inactive"),
                "Restored session state",
            )
            .map_err(|e| e.to_string())?;
    }

    build_cockpit_payload(&state)
}

#[tauri::command]
fn suspend_gaming_mode(state: State<'_, AppState>) -> Result<CockpitStatusPayload, String> {
    {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        runtime.session.suspend_session()?;
    }
    state
        .db
        .record_audit(
            "GamingMode",
            "SuspendSession",
            "System",
            Some("Active"),
            Some("Suspended"),
            "Session paused by user",
        )
        .map_err(|e| e.to_string())?;
    build_cockpit_payload(&state)
}

#[tauri::command]
fn resume_gaming_mode(state: State<'_, AppState>) -> Result<CockpitStatusPayload, String> {
    {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        runtime.session.resume_session()?;
    }
    state
        .db
        .record_audit(
            "GamingMode",
            "ResumeSession",
            "System",
            Some("Suspended"),
            Some("Active"),
            "Session resumed by user",
        )
        .map_err(|e| e.to_string())?;
    build_cockpit_payload(&state)
}

#[tauri::command]
fn respond_hybrid_detection(
    state: State<'_, AppState>,
    game_id: String,
    approve: bool,
) -> Result<CockpitStatusPayload, String> {
    if !approve {
        {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            runtime.session.dismissed_hybrid_games.insert(game_id.clone());
        }
        let _ = state.db.record_audit(
            "GameDetectionEngine",
            "HybridDismissed",
            &game_id,
            None,
            None,
            "User declined activation for detected game",
        );
        return build_cockpit_payload(&state);
    }

    set_gaming_mode_manual(state, true, Some(game_id))
}

#[tauri::command]
fn list_protected_apps(state: State<'_, AppState>) -> Result<Vec<ProtectedApp>, String> {
    state.db.list_protected_apps().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_protected_app(
    state: State<'_, AppState>,
    process_name: String,
    display_name: String,
) -> Result<ProtectedApp, String> {
    state
        .db
        .add_protected_app(&process_name, &display_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_protected_app(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.remove_protected_app(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_safety_policies(state: State<'_, AppState>) -> Result<Vec<SafetyPolicySummary>, String> {
    state.db.list_safety_policies().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_audit_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<AuditLogEntry>, String> {
    state
        .db
        .list_audit_logs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_session_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<SessionLogEntry>, String> {
    state
        .db
        .list_session_logs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_database_health(state: State<'_, AppState>) -> Result<DatabaseHealthReport, String> {
    state.db.health_report().map_err(|e| e.to_string())
}

#[tauri::command]
fn backup_database(state: State<'_, AppState>) -> Result<String, String> {
    state.db.create_manual_backup().map_err(|e| e.to_string())
}

#[tauri::command]
fn reset_configuration(state: State<'_, AppState>) -> Result<(), String> {
    state.db.reset_configuration().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let db = DatabaseManager::open_default().expect("failed to initialize local SQLite database");
    let app_state = AppState {
        db,
        monitor: PerformanceMonitoringEngine::new(),
        safety: AdaptiveSafetyEngine,
        detector: GameDetectionEngine::new(),
        runtime: Mutex::new(RuntimeCoordinator {
            session: GameSessionManager::new(),
            saw_active_game_process: false,
            last_detected_game: None,
        }),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_cockpit_status,
            poll_runtime_tick,
            sample_system_metrics,
            get_metrics_history,
            get_app_settings,
            update_app_settings,
            get_overlay_settings,
            update_overlay_settings,
            inspect_executable,
            list_games,
            add_game,
            update_game_profile,
            remove_game,
            launch_game_and_activate,
            set_gaming_mode_manual,
            suspend_gaming_mode,
            resume_gaming_mode,
            respond_hybrid_detection,
            list_protected_apps,
            add_protected_app,
            remove_protected_app,
            list_safety_policies,
            list_audit_logs,
            list_session_logs,
            get_database_health,
            backup_database,
            reset_configuration,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Achlys Mode");
}
