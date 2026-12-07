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

use std::collections::VecDeque;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use chrono::Utc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

use crate::background::BackgroundAppManager;
use crate::db::DatabaseManager;
use crate::detection::GameDetectionEngine;
use crate::foreground::ForegroundFocusEngine;
use crate::models::{
    ActivationMode, AppSettings, AuditLogEntry, BackgroundProcessItem, CockpitStatusPayload,
    DatabaseHealthReport, DetectedGameInfo, DiscoveredGameCandidate, ExecutableInspection,
    ForegroundFocusInfo, GameEntry, GamingModeState, GracefulCloseOutcome, MonitorDescriptor,
    NewGameInput, OperatingMode, OverlaySettings, OverlayWindowPayload, PerformanceProfile,
    ProtectedApp, RecoveryReportItem, SafetyPolicySummary, SafetyTier, SessionLogEntry,
    SystemMetricsSample, UpdateGameProfileInput,
};
use crate::monitor::PerformanceMonitoringEngine;
use crate::optimizer::OptimizationExecutionEngine;
use crate::safety::AdaptiveSafetyEngine;
use crate::session::GameSessionManager;

const MAX_IN_MEMORY_SESSIONS: usize = 25;
const MAX_IN_MEMORY_AUDIT_EVENTS: usize = 60;

static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(true);
static HOTKEY_ENABLED: AtomicBool = AtomicBool::new(true);
static EXITING_APP: AtomicBool = AtomicBool::new(false);

struct RuntimeCoordinator {
    session: GameSessionManager,
    saw_active_game_process: bool,
    last_detected_game: Option<DetectedGameInfo>,
    foreground_app: Option<ForegroundFocusInfo>,
    efficiency_active_count: usize,
    session_history: VecDeque<SessionLogEntry>,
    audit_history: VecDeque<AuditLogEntry>,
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

fn record_runtime_session(state: &AppState, entry: SessionLogEntry) {
    if let Ok(mut runtime) = state.runtime.lock() {
        runtime.session_history.push_front(entry);
        while runtime.session_history.len() > MAX_IN_MEMORY_SESSIONS {
            runtime.session_history.pop_back();
        }
    }
}

fn record_runtime_audit(
    state: &AppState,
    module: &str,
    action: &str,
    target: &str,
    before_state: Option<&str>,
    after_state: Option<&str>,
    outcome: &str,
) {
    if let Ok(mut runtime) = state.runtime.lock() {
        runtime.audit_history.push_front(AuditLogEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now().to_rfc3339(),
            module: module.to_string(),
            action: action.to_string(),
            target: target.to_string(),
            before_state: before_state.map(str::to_string),
            after_state: after_state.map(str::to_string),
            outcome: outcome.to_string(),
        });
        while runtime.audit_history.len() > MAX_IN_MEMORY_AUDIT_EVENTS {
            runtime.audit_history.pop_back();
        }
    }
}

fn effective_performance_profile(
    app_settings: &AppSettings,
    game: Option<&GameEntry>,
) -> PerformanceProfile {
    if app_settings.operating_mode == OperatingMode::Efficiency {
        PerformanceProfile::Eco
    } else {
        game.map(|g| g.performance_profile)
            .unwrap_or(app_settings.default_performance_profile)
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
        record_runtime_audit(
            state,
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
    let (session_state, active_game_id, prev_pid, prev_status, prev_eff_count) = {
        let Ok(runtime) = state.runtime.lock() else {
            return false;
        };
        (
            runtime.session.state,
            runtime.session.active_game_id.clone(),
            runtime.foreground_app.as_ref().map(|f| f.pid),
            runtime.foreground_app.as_ref().map(|f| f.priority_status.clone()),
            runtime.efficiency_active_count,
        )
    };

    let games = state.db.list_games().unwrap_or_default();
    let app_settings = match state.db.get_app_settings() {
        Ok(s) => s,
        Err(_) => return false,
    };
    let protected_apps = state.db.list_protected_apps().unwrap_or_default();

    let session_active = session_state == GamingModeState::Active;
    let is_efficiency = app_settings.operating_mode == OperatingMode::Efficiency;
    let session_safety_tier = active_game_id
        .as_ref()
        .and_then(|id| games.iter().find(|g| &g.id == id))
        .map(|g| g.safety_tier)
        .unwrap_or(SafetyTier::Standard);

    let (eff_count, eff_events) = if session_active && is_efficiency {
        state.foreground.sync_efficiency_sweep(
            true,
            &games,
            &protected_apps,
            &app_settings.focus_excluded_processes,
        )
    } else {
        state.foreground.sync_efficiency_sweep(false, &[], &[], &[])
    };

    let (fg_info, fg_events) = state.foreground.sync_focus(
        session_active,
        app_settings.prioritize_foreground_app,
        is_efficiency,
        session_safety_tier,
        &games,
        &protected_apps,
        &app_settings.focus_excluded_processes,
    );

    let mut had_events = false;
    for ev in eff_events.iter().chain(fg_events.iter()) {
        had_events = true;
        record_runtime_audit(
            state,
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
        runtime.efficiency_active_count = eff_count;
    }

    prev_pid != next_pid
        || prev_status != next_status
        || prev_eff_count != eff_count
        || had_events
}

fn release_foreground_priority(state: &AppState) {
    let mut events = state.foreground.restore_active_lease();
    events.extend(state.foreground.restore_efficiency_leases());
    for ev in &events {
        record_runtime_audit(
            state,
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
        runtime.efficiency_active_count = 0;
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
    let app_settings = state.db.get_app_settings().map_err(|e| e.to_string())?;
    let metrics = state.monitor.latest_or_refresh(850);

    Ok(OverlayWindowPayload {
        status,
        operating_mode: app_settings.operating_mode,
        efficiency_active_count: runtime.efficiency_active_count,
        settings,
        metrics,
        active_game_name: active_game.map(|g| g.display_name),
        foreground_app_name: runtime.foreground_app.as_ref().map(|f| f.display_name.clone()),
        safety_tier: tier,
        ui_theme: app_settings.ui_theme,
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
        operating_mode: app_settings.operating_mode,
        efficiency_active_count: runtime.efficiency_active_count,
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
        tray_enabled: app_settings.minimize_to_tray,
        global_hotkey_label: if app_settings.global_hotkey_enabled {
            "Alt+Shift+A".to_string()
        } else {
            "Disabled".to_string()
        },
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
                                    effective_performance_profile(&app_settings, Some(game)),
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
        record_runtime_audit(
            &state,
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
        let summary = log.resource_summary.clone();
        let game_name = log.game_name.clone();
        record_runtime_session(&state, log);
        record_runtime_audit(
            &state,
            "GameSessionManager",
            "AutoRestoreOnGameExit",
            &game_name,
            Some("Active"),
            Some("Inactive"),
            &summary,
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
    let prev = state.db.get_app_settings().ok();
    let saved = state
        .db
        .update_app_settings(&settings)
        .map_err(|e| e.to_string())?;
    MINIMIZE_TO_TRAY.store(saved.minimize_to_tray, Ordering::SeqCst);
    HOTKEY_ENABLED.store(saved.global_hotkey_enabled, Ordering::SeqCst);

    if prev.as_ref().is_none_or(|p| p.launch_on_startup != saved.launch_on_startup) {
        match OptimizationExecutionEngine::sync_windows_startup(saved.launch_on_startup) {
            Ok(msg) => {
                record_runtime_audit(
                    &state,
                    "Settings",
                    "SyncWindowsStartup",
                    "HKCU\\...\\Run\\AchlysMode",
                    prev.as_ref().map(|p| if p.launch_on_startup { "true" } else { "false" }),
                    Some(if saved.launch_on_startup { "true" } else { "false" }),
                    &msg,
                );
            }
            Err(err) => {
                record_runtime_audit(
                    &state,
                    "Settings",
                    "SyncWindowsStartup",
                    "HKCU\\...\\Run\\AchlysMode",
                    None,
                    None,
                    &format!("Skipped startup sync: {err}"),
                );
            }
        }
    }

    // Reconfigure active session optimizations live if user switches between Gaming and Light Mode (Efficiency).
    if prev
        .as_ref()
        .is_some_and(|p| p.operating_mode != saved.operating_mode)
    {
        let active_session = {
            let Ok(runtime) = state.runtime.lock() else {
                return Err("Runtime lock poisoned".to_string());
            };
            if runtime.session.state == GamingModeState::Active {
                runtime
                    .session
                    .session_id
                    .clone()
                    .map(|sid| (sid, runtime.session.active_game_id.clone()))
            } else {
                None
            }
        };

        if let Some((sid, active_gid)) = active_session {
            release_foreground_priority(&state);
            let _ = restore_session_snapshots(&state, Some(&sid));
            let games = state.db.list_games().unwrap_or_default();
            let selected = active_gid
                .as_ref()
                .and_then(|id| games.iter().find(|g| &g.id == id));
            let tier = selected
                .map(|g| g.safety_tier)
                .unwrap_or(SafetyTier::Standard);
            let perf = effective_performance_profile(&saved, selected);
            let focus_on =
                saved.focus_dnd_enabled && selected.map(|g| g.focus_enabled).unwrap_or(true);
            let opt_note = apply_validated_optimizations(&state, &sid, tier, perf, focus_on);
            record_runtime_audit(
                &state,
                "OperatingMode",
                "SwitchLiveMode",
                saved.operating_mode.as_str(),
                prev.as_ref().map(|p| p.operating_mode.as_str()),
                Some(saved.operating_mode.as_str()),
                &opt_note,
            );
        }
    }

    let _ = sync_foreground_priority(&state);
    sync_overlay_from_state(&app, &state);
    Ok(saved)
}

#[tauri::command]
fn scan_installed_games(state: State<'_, AppState>) -> Result<Vec<DiscoveredGameCandidate>, String> {
    let existing = state.db.list_games().map_err(|e| e.to_string())?;
    Ok(state.detector.scan_installed_games(&existing))
}

#[tauri::command]
fn list_monitors(app: AppHandle) -> Vec<MonitorDescriptor> {
    overlay::list_available_monitors(&app)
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
            record_runtime_audit(
                &state,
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
    let effective_perf = effective_performance_profile(&app_settings, Some(&game));
    let profile_label = format!(
        "{} / {} / {}",
        app_settings.operating_mode.as_str(),
        game.safety_tier.as_str(),
        effective_perf.as_str()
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
        effective_perf,
        app_settings.focus_dnd_enabled && game.focus_enabled,
    );

    record_runtime_audit(
        &state,
        "GameLauncher",
        "LaunchAndActivate",
        &game.exe_path,
        Some("Inactive"),
        Some(&format!("Active (PID {pid})")),
        &format!("{} {}", policy.reason, opt_note),
    );

    let _ = sync_foreground_priority(&state);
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
    let perf = effective_performance_profile(&app_settings, selected);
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
            .unwrap_or_else(|| {
                if app_settings.operating_mode == OperatingMode::Efficiency {
                    "Light Mode (Efficiency)".to_string()
                } else {
                    "System Profile".to_string()
                }
            });
        let profile_label = format!(
            "{} / {} / {}",
            app_settings.operating_mode.as_str(),
            tier.as_str(),
            perf.as_str()
        );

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

        record_runtime_audit(
            &state,
            "OperatingMode",
            "ActivateManual",
            &target_name,
            Some("Inactive"),
            Some("Active"),
            &format!("{} {}", policy.reason, opt_note),
        );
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
            record_runtime_session(&state, log);
        }
        record_runtime_audit(
            &state,
            "OperatingMode",
            "RestoreManual",
            "System",
            Some("Active"),
            Some("Inactive"),
            &format!("Restored session state ({} snapshot(s) evaluated)", reports.len()),
        );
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
    record_runtime_audit(
        &state,
        "OperatingMode",
        "SuspendSession",
        "System",
        Some("Active"),
        Some("Suspended"),
        "Session paused by user",
    );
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
    record_runtime_audit(
        &state,
        "OperatingMode",
        "ResumeSession",
        "System",
        Some("Suspended"),
        Some("Active"),
        "Session resumed by user",
    );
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
        record_runtime_audit(
            &state,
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
    record_runtime_audit(
        &state,
        "BackgroundAppManager",
        "RequestGracefulClose",
        &outcome.process_name,
        Some(&format!("PID {pid}")),
        None,
        &outcome.message,
    );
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
        record_runtime_audit(
            &state,
            "RecoveryManager",
            "DismissPendingSnapshot",
            &snap.target_setting,
            Some("Active"),
            Some("SkippedUserModified"),
            "User chose to keep current Windows configuration",
        );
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
    let max = limit.unwrap_or(50);
    let mut combined = state.db.list_audit_logs(20).map_err(|e| e.to_string())?;
    if let Ok(runtime) = state.runtime.lock() {
        combined.extend(runtime.audit_history.iter().cloned());
    }
    combined.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    combined.truncate(max);
    Ok(combined)
}

#[tauri::command]
fn list_session_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<SessionLogEntry>, String> {
    let max = limit.unwrap_or(25);
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Runtime lock poisoned".to_string())?;
    Ok(runtime.session_history.iter().take(max).cloned().collect())
}

#[tauri::command]
fn get_database_health(state: State<'_, AppState>) -> Result<DatabaseHealthReport, String> {
    state.db.health_report().map_err(|e| e.to_string())
}

#[tauri::command]
fn compact_database(state: State<'_, AppState>) -> Result<DatabaseHealthReport, String> {
    state.db.compact_database().map_err(|e| e.to_string())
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

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn toggle_gaming_mode_background(app: &AppHandle, source: &str) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let is_active = state
        .runtime
        .lock()
        .map(|r| matches!(r.session.state, GamingModeState::Active | GamingModeState::Suspended))
        .unwrap_or(false);

    if is_active {
        release_foreground_priority(&state);
        let (ending_sid, maybe_log) = {
            let Ok(mut runtime) = state.runtime.lock() else {
                return;
            };
            runtime.saw_active_game_process = false;
            let sid = runtime.session.session_id.clone();
            let log = runtime.session.finish_session().ok().flatten();
            (sid, log)
        };
        let reports = restore_session_snapshots(&state, ending_sid.as_deref());
        if let Some(log) = maybe_log {
            record_runtime_session(&state, log);
        }
        record_runtime_audit(
            &state,
            source,
            "RestoreManual",
            "System",
            Some("Active"),
            Some("Inactive"),
            &format!("Restored session via {source} ({} snapshot(s) evaluated)", reports.len()),
        );
    } else {
        let Ok(app_settings) = state.db.get_app_settings() else {
            return;
        };
        let Ok(overlay_settings) = state.db.get_overlay_settings() else {
            return;
        };
        let policy = state.safety.evaluate_gaming_activation(
            SafetyTier::Standard,
            &overlay_settings,
            None,
        );
        if !policy.allowed {
            return;
        }
        let eff_perf = effective_performance_profile(&app_settings, None);
        let target_name = if app_settings.operating_mode == OperatingMode::Efficiency {
            "Light Mode (Efficiency)".to_string()
        } else {
            "System Profile".to_string()
        };
        let profile_label = format!(
            "{} / Standard / {}",
            app_settings.operating_mode.as_str(),
            eff_perf.as_str()
        );
        let sid = {
            let Ok(mut runtime) = state.runtime.lock() else {
                return;
            };
            let Ok(id) = runtime.session.begin_session(
                None,
                target_name.clone(),
                profile_label,
                None,
            ) else {
                return;
            };
            runtime.saw_active_game_process = false;
            id
        };
        let opt_note = apply_validated_optimizations(
            &state,
            &sid,
            SafetyTier::Standard,
            eff_perf,
            app_settings.focus_dnd_enabled,
        );
        record_runtime_audit(
            &state,
            source,
            "ActivateManual",
            &target_name,
            Some("Inactive"),
            Some("Active"),
            &format!("{} {}", policy.reason, opt_note),
        );
        let _ = sync_foreground_priority(&state);
    }

    sync_overlay_from_state(app, &state);
    let _ = app.emit("achlys-state-changed", ());
}

fn toggle_operating_mode_background(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Ok(mut settings) = state.db.get_app_settings() else {
        return;
    };
    let prev_mode = settings.operating_mode;
    settings.operating_mode = match settings.operating_mode {
        OperatingMode::Gaming => OperatingMode::Efficiency,
        OperatingMode::Efficiency => OperatingMode::Gaming,
    };
    if let Ok(saved) = state.db.update_app_settings(&settings) {
        let active_session = state
            .runtime
            .lock()
            .ok()
            .and_then(|r| {
                if r.session.state == GamingModeState::Active {
                    r.session
                        .session_id
                        .clone()
                        .map(|sid| (sid, r.session.active_game_id.clone()))
                } else {
                    None
                }
            });
        if let Some((sid, active_gid)) = active_session {
            release_foreground_priority(&state);
            let _ = restore_session_snapshots(&state, Some(&sid));
            let games = state.db.list_games().unwrap_or_default();
            let selected = active_gid
                .as_ref()
                .and_then(|id| games.iter().find(|g| &g.id == id));
            let tier = selected
                .map(|g| g.safety_tier)
                .unwrap_or(SafetyTier::Standard);
            let perf = effective_performance_profile(&saved, selected);
            let focus_on =
                saved.focus_dnd_enabled && selected.map(|g| g.focus_enabled).unwrap_or(true);
            let note = apply_validated_optimizations(&state, &sid, tier, perf, focus_on);
            record_runtime_audit(
                &state,
                "OperatingMode",
                "TraySwitchMode",
                saved.operating_mode.as_str(),
                Some(prev_mode.as_str()),
                Some(saved.operating_mode.as_str()),
                &note,
            );
        }
        let _ = sync_foreground_priority(&state);
        sync_overlay_from_state(app, &state);
        let _ = app.emit("achlys-state-changed", ());
    }
}

fn toggle_focus_boost_background(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if let Ok(mut settings) = state.db.get_app_settings() {
        settings.prioritize_foreground_app = !settings.prioritize_foreground_app;
        if state.db.update_app_settings(&settings).is_ok() {
            let _ = sync_foreground_priority(&state);
            sync_overlay_from_state(app, &state);
            let _ = app.emit("achlys-state-changed", ());
        }
    }
}

fn toggle_overlay_background(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if let Ok(mut overlay) = state.db.get_overlay_settings() {
        overlay.global_enabled = !overlay.global_enabled;
        if state.db.update_overlay_settings(&overlay).is_ok() {
            sync_overlay_from_state(app, &state);
            let _ = app.emit("achlys-state-changed", ());
        }
    }
}

fn shutdown_and_restore_all(app: &AppHandle) {
    EXITING_APP.store(true, Ordering::SeqCst);
    if let Some(state) = app.try_state::<AppState>() {
        release_foreground_priority(&state);
        let (sid, maybe_log) = {
            if let Ok(mut runtime) = state.runtime.lock() {
                if runtime.session.state != GamingModeState::Inactive {
                    let s = runtime.session.session_id.clone();
                    let l = runtime.session.finish_session().ok().flatten();
                    (s, l)
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        };
        if let Some(active_sid) = sid {
            let _ = restore_session_snapshots(&state, Some(&active_sid));
        }
        if let Some(log) = maybe_log {
            record_runtime_session(&state, log);
        }
    }
}

#[cfg(windows)]
fn spawn_global_hotkey_listener(app: AppHandle) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    std::thread::spawn(move || {
        // Alt+Shift+A ('A' = 0x41) toggles manual Achlys focus mode cleanly from any app.
        let registered = unsafe {
            RegisterHotKey(
                None,
                1,
                MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                0x41,
            )
        }
        .is_ok();
        if !registered {
            tracing::warn!("Could not bind Alt+Shift+A global hotkey (already claimed by another app).");
            return;
        }

        let mut msg = MSG::default();
        loop {
            let ok = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if ok.0 <= 0 {
                break;
            }
            if msg.message == WM_HOTKEY && msg.wParam.0 == 1 && HOTKEY_ENABLED.load(Ordering::SeqCst)
            {
                toggle_gaming_mode_background(&app, "GlobalHotkey");
            }
        }

        unsafe {
            let _ = UnregisterHotKey(None, 1);
        }
    });
}

#[cfg(not(windows))]
fn spawn_global_hotkey_listener(_app: AppHandle) {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();

    let db = DatabaseManager::open_default().expect("failed to initialize local SQLite database");
    if let Ok(initial_settings) = db.get_app_settings() {
        MINIMIZE_TO_TRAY.store(initial_settings.minimize_to_tray, Ordering::SeqCst);
        HOTKEY_ENABLED.store(initial_settings.global_hotkey_enabled, Ordering::SeqCst);
    }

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
            efficiency_active_count: 0,
            session_history: VecDeque::new(),
            audit_history: VecDeque::new(),
        }),
    };

    let app = tauri::Builder::default()
        .setup(|app| {
            let state = app.state::<AppState>();
            sync_overlay_from_state(app.handle(), &state);

            if std::env::args().any(|a| a == "--minimized") {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.hide();
                }
            }

            // Build Windows System Tray menu for instant background access without keeping the main window open.
            if let (Ok(open_item), Ok(mode_item), Ok(switch_item), Ok(focus_item), Ok(overlay_item), Ok(quit_item)) = (
                MenuItem::with_id(app, "open", "Open Achlys Cockpit", true, None::<&str>),
                MenuItem::with_id(app, "toggle_mode", "Toggle Achlys Session (Alt+Shift+A)", true, None::<&str>),
                MenuItem::with_id(app, "switch_op_mode", "Switch Mode: Gaming / Light (Efficiency)", true, None::<&str>),
                MenuItem::with_id(app, "toggle_focus", "Toggle Foreground Focus Boost", true, None::<&str>),
                MenuItem::with_id(app, "toggle_overlay", "Toggle Transparent Overlay HUD", true, None::<&str>),
                MenuItem::with_id(app, "quit", "Exit & Restore System State", true, None::<&str>),
            ) {
                if let Ok(menu) = Menu::with_items(
                    app,
                    &[&open_item, &mode_item, &switch_item, &focus_item, &overlay_item, &quit_item],
                ) {
                    let mut tray_builder = TrayIconBuilder::new()
                        .menu(&menu)
                        .tooltip("Achlys Mode (Alt+Shift+A)")
                        .show_menu_on_left_click(false)
                        .on_menu_event(|app_handle, event| match event.id.as_ref() {
                            "open" => show_main_window(app_handle),
                            "toggle_mode" => toggle_gaming_mode_background(app_handle, "SystemTray"),
                            "switch_op_mode" => toggle_operating_mode_background(app_handle),
                            "toggle_focus" => toggle_focus_boost_background(app_handle),
                            "toggle_overlay" => toggle_overlay_background(app_handle),
                            "quit" => {
                                shutdown_and_restore_all(app_handle);
                                app_handle.exit(0);
                            }
                            _ => {}
                        })
                        .on_tray_icon_event(|tray, event| {
                            if let TrayIconEvent::Click {
                                button: MouseButton::Left,
                                button_state: MouseButtonState::Up,
                                ..
                            } = event
                            {
                                show_main_window(tray.app_handle());
                            }
                        });
                    if let Some(icon) = app.default_window_icon().cloned() {
                        tray_builder = tray_builder.icon(icon);
                    }
                    let _ = tray_builder.build(app);
                }
            }

            spawn_global_hotkey_listener(app.handle().clone());

            // Background 1 Hz foreground tracker keeps priority shifting active even when minimized to tray.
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
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if MINIMIZE_TO_TRAY.load(Ordering::SeqCst)
                        && !EXITING_APP.load(Ordering::SeqCst)
                    {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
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
            scan_installed_games,
            list_monitors,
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
            compact_database,
            backup_database,
            reset_configuration,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Achlys Mode");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if MINIMIZE_TO_TRAY.load(Ordering::SeqCst) && !EXITING_APP.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        } else if let RunEvent::Exit = event {
            shutdown_and_restore_all(app_handle);
        }
    });
}
