mod background;
mod db;
mod detection;
mod foreground;
mod models;
mod monitor;
mod optimizer;
mod overlay;
mod recovery;
mod safety;
mod session;

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, State};
use tracing_subscriber::EnvFilter;

use crate::background::BackgroundAppManager;
use crate::db::DatabaseManager;
use crate::detection::GameDetectionEngine;
use crate::foreground::ForegroundFocusEngine;
use crate::models::{
    ActivationMode, AppSettings, AuditLogEntry, BackgroundProcessItem, CockpitStatusPayload,
    DatabaseHealthReport, DetectedGameInfo, ExecutableInspection, ForegroundFocusInfo, GameEntry,
    GamingModeState, GracefulCloseOutcome, NewGameInput, OverlaySettings, OverlayWindowPayload,
    PerformanceProfile, ProtectedApp, RecoveryReportItem, SafetyPolicySummary, SafetyTier,
    SessionLogEntry, SystemMetricsSample, UpdateGameProfileInput,
};
use crate::monitor::PerformanceMonitoringEngine;
use crate::optimizer::OptimizationExecutionEngine;
use crate::safety::AdaptiveSafetyEngine;
use crate::session::GameSessionManager;

struct RuntimeCoordinator {
    session: GameSessionManager,
    saw_active_game_process: bool,
    last_detected_game: Option<DetectedGameInfo>,
    foreground_app: Option<ForegroundFocusInfo>,
}

struct AppState {
    db: DatabaseManager,
    monitor: PerformanceMonitoringEngine,
    safety: AdaptiveSafetyEngine,
    detector: GameDetectionEngine,
    background: BackgroundAppManager,
    foreground: ForegroundFocusEngine,
    runtime: Mutex<RuntimeCoordinator>,
}

fn apply_validated_optimizations(
    state: &AppState,
    session_id: &str,
    tier: SafetyTier,
    perf_profile: PerformanceProfile,
    focus_enabled: bool,
) -> String {
    if tier != SafetyTier::Standard {
        return format!(
            "{} policy active: read-only monitoring; OS power/Focus settings unchanged.",
            tier.as_str()
        );
    }

    let result = OptimizationExecutionEngine::apply_session_optimizations(
        session_id,
        focus_enabled,
        perf_profile,
    );
    for snap in &result.snapshots {
        let _ = state.db.save_system_snapshot(snap);
    }
    if result.notes.is_empty() {
        "Standard policy active; no OS changes needed.".to_string()
    } else {
        result.notes.join(" ")
    }
}

fn restore_session_snapshots(state: &AppState, session_id: Option<&str>) -> Vec<RecoveryReportItem> {
    let snapshots = match session_id {
        Some(sid) => state.db.list_snapshots_for_session(sid).unwrap_or_default(),
        None => state.db.list_pending_snapshots().unwrap_or_default(),
    };
    if snapshots.is_empty() {
        return Vec::new();
    }
    let reports = OptimizationExecutionEngine::restore_snapshots(&snapshots);
    for item in &reports {
        let _ = state
            .db
            .update_snapshot_status(&item.snapshot_id, &item.outcome);
        let _ = state.db.record_audit(
            "RecoveryManager",
            "ConditionalRollback",
            &item.target_setting,
            Some("Active"),
            Some(&item.outcome),
            &item.detail,
        );
    }
    reports
}

fn sync_foreground_priority(state: &AppState) -> bool {
    let (session_state, active_game_id, prev_pid, prev_status) = {
        let Ok(runtime) = state.runtime.lock() else {
            return false;
        };
        (
            runtime.session.state,
            runtime.session.active_game_id.clone(),
            runtime.foreground_app.as_ref().map(|f| f.pid),
            runtime.foreground_app.as_ref().map(|f| f.priority_status.clone()),
        )
    };

    let games = state.db.list_games().unwrap_or_default();
    let app_settings = match state.db.get_app_settings() {
        Ok(s) => s,
        Err(_) => return false,
    };
    let protected_apps = state.db.list_protected_apps().unwrap_or_default();

    let session_active = session_state == GamingModeState::Active;
    let session_safety_tier = active_game_id
        .as_ref()
        .and_then(|id| games.iter().find(|g| &g.id == id))
        .map(|g| g.safety_tier)
        .unwrap_or(SafetyTier::Standard);

    let (fg_info, events) = state.foreground.sync_focus(
        session_active,
        app_settings.prioritize_foreground_app,
        session_safety_tier,
        &games,
        &protected_apps,
    );

    for ev in &events {
        let _ = state.db.record_audit(
            "ForegroundFocusEngine",
            &ev.action,
            &ev.target,
            ev.before_state.as_deref(),
            ev.after_state.as_deref(),
            &ev.outcome,
        );
    }

    let next_pid = fg_info.as_ref().map(|f| f.pid);
    let next_status = fg_info.as_ref().map(|f| f.priority_status.clone());

    if let Ok(mut runtime) = state.runtime.lock() {
        runtime.foreground_app = fg_info;
    }

    prev_pid != next_pid || prev_status != next_status || !events.is_empty()
}

fn release_foreground_priority(state: &AppState) {
    let events = state.foreground.restore_active_lease();
    for ev in &events {
        let _ = state.db.record_audit(
            "ForegroundFocusEngine",
            &ev.action,
            &ev.target,
            ev.before_state.as_deref(),
            ev.after_state.as_deref(),
            &ev.outcome,
        );
    }
    if let Ok(mut runtime) = state.runtime.lock() {
        runtime.foreground_app = None;
    }
}

fn build_overlay_payload(state: &AppState) -> Result<OverlayWindowPayload, String> {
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

    let tier = active_game
        .as_ref()
        .map(|g| g.safety_tier)
        .unwrap_or(SafetyTier::Standard);
    let settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;
    let status = state.safety.resolve_overlay_status(
        tier,
        &settings,
        active_game.as_ref().map(|g| g.overlay_override.as_str()),
        runtime.session.state,
    );
    let metrics = state.monitor.latest_or_sample();

    Ok(OverlayWindowPayload {
        status,
        settings,
        metrics,
        active_game_name: active_game.map(|g| g.display_name),
        foreground_app_name: runtime.foreground_app.as_ref().map(|f| f.display_name.clone()),
        safety_tier: tier,
    })
}

fn sync_overlay_from_state(app: &AppHandle, state: &AppState) {
    if let Ok(payload) = build_overlay_payload(state) {
        overlay::sync_overlay_window(app, payload.status, &payload.settings, &payload);
    }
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
        runtime.session.state,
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
    let protected_apps = state
        .db
        .list_protected_apps()
        .map_err(|e| e.to_string())?;
    let background_candidates_count = state
        .background
        .scan_processes(&protected_apps, runtime.session.tracked_pid)
        .into_iter()
        .filter(|p| p.recommendation_reason.is_some())
        .count();
    let latest_metrics = state.monitor.latest_or_sample();

    Ok(CockpitStatusPayload {
        gaming_mode_state: runtime.session.state,
        active_game,
        detected_game: runtime.last_detected_game.clone(),
        foreground_app: runtime.foreground_app.clone(),
        pending_hybrid_game,
        active_safety_tier,
        overlay_status,
        pending_recovery_snapshots,
        latest_metrics,
        protected_apps_count: protected_apps.len(),
        background_candidates_count,
        focus_dnd_enabled: app_settings.focus_dnd_enabled,
        prioritize_foreground_app: app_settings.prioritize_foreground_app,
        activation_mode: app_settings.default_activation_mode,
        session_id: runtime.session.session_id.clone(),
        session_started_at: runtime.session.started_at.map(|t| t.to_rfc3339()),
        active_pid: runtime.session.tracked_pid,
        last_error_message: runtime.session.last_error_message.clone(),
    })
}

#[tauri::command]
fn get_cockpit_status(state: State<'_, AppState>) -> Result<CockpitStatusPayload, String> {
    let _ = state.monitor.sample_now();
    build_cockpit_payload(&state)
}

#[tauri::command]
fn get_overlay_window_state(state: State<'_, AppState>) -> Result<OverlayWindowPayload, String> {
    build_overlay_payload(&state)
}

#[tauri::command]
fn poll_runtime_tick(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CockpitStatusPayload, String> {
    let sample = state.monitor.sample_now();
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
    let overlay_settings = state.db.get_overlay_settings().map_err(|e| e.to_string())?;

    let tracked_pid = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        runtime.session.record_sample(&sample);
        runtime.session.tracked_pid
    };

    let running = state.detector.scan_running_games(&games, tracked_pid);
    let primary_detected = running.into_iter().next();

    let mut auto_started: Option<(String, String, SafetyTier, PerformanceProfile, bool)> = None;
    let mut completed_session: Option<(String, SessionLogEntry)> = None;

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
                            if let Ok(sid) = runtime.session.begin_session(
                                Some(game.id.clone()),
                                game.display_name.clone(),
                                profile_label,
                                Some(detected.pid),
                            ) {
                                runtime.saw_active_game_process = true;
                                auto_started = Some((
                                    sid,
                                    game.display_name.clone(),
                                    game.safety_tier,
                                    game.performance_profile,
                                    app_settings.focus_dnd_enabled && game.focus_enabled,
                                ));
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
                    let finishing_sid = runtime.session.session_id.clone();
                    if let Ok(Some(log)) = runtime.session.finish_session() {
                        completed_session = Some((finishing_sid.unwrap_or_default(), log));
                    }
                    runtime.saw_active_game_process = false;
                }
            }
        }
    }

    if let Some((sid, name, tier, perf, focus_on)) = auto_started {
        let opt_note = apply_validated_optimizations(&state, &sid, tier, perf, focus_on);
        let _ = state.db.record_audit(
            "GameDetectionEngine",
            "AutoActivate",
            &name,
            Some("Inactive"),
            Some("Active"),
            &opt_note,
        );
    }

    if let Some((sid, log)) = completed_session {
        release_foreground_priority(&state);
        let _ = restore_session_snapshots(&state, Some(&sid));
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

    let _ = sync_foreground_priority(&state);
    sync_overlay_from_state(&app, &state);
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
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let saved = state
        .db
        .update_app_settings(&settings)
        .map_err(|e| e.to_string())?;
    let _ = sync_foreground_priority(&state);
    sync_overlay_from_state(&app, &state);
    Ok(saved)
}

#[tauri::command]
fn get_overlay_settings(state: State<'_, AppState>) -> Result<OverlaySettings, String> {
    state.db.get_overlay_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_overlay_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: OverlaySettings,
) -> Result<OverlaySettings, String> {
    let saved = state
        .db
        .update_overlay_settings(&settings)
        .map_err(|e| e.to_string())?;
    sync_overlay_from_state(&app, &state);
    Ok(saved)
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
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateGameProfileInput,
) -> Result<GameEntry, String> {
    let updated = state
        .db
        .update_game_profile(&input)
        .map_err(|e| e.to_string())?;
    sync_overlay_from_state(&app, &state);
    Ok(updated)
}

#[tauri::command]
fn remove_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<(), String> {
    state.db.remove_game(&game_id).map_err(|e| e.to_string())?;
    sync_overlay_from_state(&app, &state);
    Ok(())
}

#[tauri::command]
fn launch_game_and_activate(
    app: AppHandle,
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
    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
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
            sync_overlay_from_state(&app, &state);
            return Err(err_msg);
        }
    };

    let pid = child.id();
    let profile_label = format!(
        "{} / {}",
        game.safety_tier.as_str(),
        game.performance_profile.as_str()
    );
    let session_id = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Runtime lock poisoned".to_string())?;
        if runtime.session.state != GamingModeState::Inactive {
            let prev_sid = runtime.session.session_id.clone();
            let _ = runtime.session.finish_session();
            drop(runtime);
            let _ = restore_session_snapshots(&state, prev_sid.as_deref());
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            let sid = runtime.session.begin_session(
                Some(game.id.clone()),
                game.display_name.clone(),
                profile_label,
                Some(pid),
            )?;
            runtime.saw_active_game_process = true;
            sid
        } else {
            let sid = runtime.session.begin_session(
                Some(game.id.clone()),
                game.display_name.clone(),
                profile_label,
                Some(pid),
            )?;
            runtime.saw_active_game_process = true;
            sid
        }
    };

    let opt_note = apply_validated_optimizations(
        &state,
        &session_id,
        game.safety_tier,
        game.performance_profile,
        app_settings.focus_dnd_enabled && game.focus_enabled,
    );

    state
        .db
        .record_audit(
            "GameLauncher",
            "LaunchAndActivate",
            &game.exe_path,
            Some("Inactive"),
            Some(&format!("Active (PID {pid})")),
            &format!("{} {}", policy.reason, opt_note),
        )
        .map_err(|e| e.to_string())?;

    sync_overlay_from_state(&app, &state);
    build_cockpit_payload(&state)
}

#[tauri::command]
fn set_gaming_mode_manual(
    app: AppHandle,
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
    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
    let perf = selected
        .map(|g| g.performance_profile)
        .unwrap_or(app_settings.default_performance_profile);
    let focus_on = app_settings.focus_dnd_enabled
        && selected.map(|g| g.focus_enabled).unwrap_or(true);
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
        let profile_label = format!("{} / {}", tier.as_str(), perf.as_str());

        let prev_sid = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            if runtime.session.state != GamingModeState::Inactive {
                let sid = runtime.session.session_id.clone();
                let _ = runtime.session.finish_session();
                sid
            } else {
                None
            }
        };
        if let Some(psid) = prev_sid {
            let _ = restore_session_snapshots(&state, Some(&psid));
        }

        let session_id = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            let sid = runtime.session.begin_session(
                selected.map(|g| g.id.clone()),
                target_name.clone(),
                profile_label,
                None,
            )?;
            runtime.saw_active_game_process = false;
            sid
        };

        let opt_note = apply_validated_optimizations(&state, &session_id, tier, perf, focus_on);

        state
            .db
            .record_audit(
                "GamingMode",
                "ActivateManual",
                &target_name,
                Some("Inactive"),
                Some("Active"),
                &format!("{} {}", policy.reason, opt_note),
            )
            .map_err(|e| e.to_string())?;
        let _ = sync_foreground_priority(&state);
    } else {
        release_foreground_priority(&state);
        let (ending_sid, maybe_log) = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Runtime lock poisoned".to_string())?;
            runtime.saw_active_game_process = false;
            let sid = runtime.session.session_id.clone();
            let log = runtime.session.finish_session()?;
            (sid, log)
        };
        let reports = restore_session_snapshots(&state, ending_sid.as_deref());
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
                &format!("Restored session state ({} snapshot(s) evaluated)", reports.len()),
            )
            .map_err(|e| e.to_string())?;
    }

    sync_overlay_from_state(&app, &state);
    build_cockpit_payload(&state)
}

#[tauri::command]
fn suspend_gaming_mode(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CockpitStatusPayload, String> {
    release_foreground_priority(&state);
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
    sync_overlay_from_state(&app, &state);
    build_cockpit_payload(&state)
}

#[tauri::command]
fn resume_gaming_mode(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CockpitStatusPayload, String> {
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
    let _ = sync_foreground_priority(&state);
    sync_overlay_from_state(&app, &state);
    build_cockpit_payload(&state)
}

#[tauri::command]
fn respond_hybrid_detection(
    app: AppHandle,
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

    set_gaming_mode_manual(app, state, true, Some(game_id))
}

#[tauri::command]
fn scan_background_processes(state: State<'_, AppState>) -> Result<Vec<BackgroundProcessItem>, String> {
    let protected_apps = state.db.list_protected_apps().map_err(|e| e.to_string())?;
    let active_pid = state
        .runtime
        .lock()
        .map_err(|_| "Runtime lock poisoned".to_string())?
        .session
        .tracked_pid;
    Ok(state.background.scan_processes(&protected_apps, active_pid))
}

#[tauri::command]
fn request_graceful_close_app(
    state: State<'_, AppState>,
    pid: u32,
) -> Result<GracefulCloseOutcome, String> {
    let protected_apps = state.db.list_protected_apps().map_err(|e| e.to_string())?;
    let active_pid = state
        .runtime
        .lock()
        .map_err(|_| "Runtime lock poisoned".to_string())?
        .session
        .tracked_pid;
    let outcome = state
        .background
        .request_graceful_close(pid, &protected_apps, active_pid)?;
    state
        .db
        .record_audit(
            "BackgroundAppManager",
            "RequestGracefulClose",
            &outcome.process_name,
            Some(&format!("PID {pid}")),
            None,
            &outcome.message,
        )
        .map_err(|e| e.to_string())?;
    Ok(outcome)
}

#[tauri::command]
fn restore_pending_snapshots(state: State<'_, AppState>) -> Result<Vec<RecoveryReportItem>, String> {
    let reports = restore_session_snapshots(&state, None);
    Ok(reports)
}

#[tauri::command]
fn dismiss_pending_snapshots(state: State<'_, AppState>) -> Result<(), String> {
    let snapshots = state.db.list_pending_snapshots().map_err(|e| e.to_string())?;
    for snap in snapshots {
        state
            .db
            .update_snapshot_status(&snap.id, "SkippedUserModified")
            .map_err(|e| e.to_string())?;
        state
            .db
            .record_audit(
                "RecoveryManager",
                "DismissPendingSnapshot",
                &snap.target_setting,
                Some("Active"),
                Some("SkippedUserModified"),
                "User chose to keep current Windows configuration",
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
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
fn reset_configuration(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.db.reset_configuration().map_err(|e| e.to_string())?;
    sync_overlay_from_state(&app, &state);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();

    let db = DatabaseManager::open_default().expect("failed to initialize local SQLite database");
    let app_state = AppState {
        db,
        monitor: PerformanceMonitoringEngine::new(),
        safety: AdaptiveSafetyEngine,
        detector: GameDetectionEngine::new(),
        background: BackgroundAppManager::new(),
        foreground: ForegroundFocusEngine::new(),
        runtime: Mutex::new(RuntimeCoordinator {
            session: GameSessionManager::new(),
            saw_active_game_process: false,
            last_detected_game: None,
            foreground_app: None,
        }),
    };

    let app = tauri::Builder::default()
        .setup(|app| {
            let state = app.state::<AppState>();
            sync_overlay_from_state(app.handle(), &state);

            // Background 1 Hz foreground tracker keeps priority shifting active even when minimized.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(1000));
                let Some(state) = handle.try_state::<AppState>() else {
                    break;
                };
                let is_active = state
                    .runtime
                    .lock()
                    .map(|r| r.session.state == GamingModeState::Active)
                    .unwrap_or(false);
                if is_active && sync_foreground_priority(&state) {
                    sync_overlay_from_state(&handle, &state);
                }
            });

            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_cockpit_status,
            get_overlay_window_state,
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
            scan_background_processes,
            request_graceful_close_app,
            restore_pending_snapshots,
            dismiss_pending_snapshots,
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
        .build(tauri::generate_context!())
        .expect("error while building Achlys Mode");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                release_foreground_priority(&state);
            }
        }
    });
}
