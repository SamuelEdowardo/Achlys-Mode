use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyTier {
    Competitive,
    Standard,
    Unknown,
}

impl SafetyTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            SafetyTier::Competitive => "Competitive",
            SafetyTier::Standard => "Standard",
            SafetyTier::Unknown => "Unknown",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "Competitive" => SafetyTier::Competitive,
            "Standard" => SafetyTier::Standard,
            _ => SafetyTier::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceProfile {
    Eco,
    Balanced,
    Performance,
}

impl PerformanceProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            PerformanceProfile::Eco => "Eco",
            PerformanceProfile::Balanced => "Balanced",
            PerformanceProfile::Performance => "Performance",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "Eco" => PerformanceProfile::Eco,
            "Performance" => PerformanceProfile::Performance,
            _ => PerformanceProfile::Balanced,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamingModeState {
    Inactive,
    Preparing,
    Active,
    Suspended,
    Restoring,
    Error,
}

impl GamingModeState {
    pub fn as_str(&self) -> &'static str {
        match self {
            GamingModeState::Inactive => "Inactive",
            GamingModeState::Preparing => "Preparing",
            GamingModeState::Active => "Active",
            GamingModeState::Suspended => "Suspended",
            GamingModeState::Restoring => "Restoring",
            GamingModeState::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayStatus {
    Disabled,
    Enabled,
    BlockedBySafety,
    TemporarilySuspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivationMode {
    Manual,
    Automatic,
    Hybrid,
}

impl ActivationMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActivationMode::Manual => "Manual",
            ActivationMode::Automatic => "Automatic",
            ActivationMode::Hybrid => "Hybrid",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "Automatic" => ActivationMode::Automatic,
            "Hybrid" => ActivationMode::Hybrid,
            _ => ActivationMode::Manual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperatingMode {
    Gaming,
    Efficiency,
}

impl OperatingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            OperatingMode::Gaming => "Gaming",
            OperatingMode::Efficiency => "Efficiency",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "Efficiency" => OperatingMode::Efficiency,
            _ => OperatingMode::Gaming,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppCategory {
    ProtectedApps,
    EssentialSystem,
    LowPriority,
    BackgroundApps,
    UnknownApps,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEntry {
    pub id: String,
    pub display_name: String,
    pub exe_path: String,
    pub install_dir: String,
    pub publisher_signature: Option<String>,
    pub path_exists: bool,
    pub safety_tier: SafetyTier,
    pub performance_profile: PerformanceProfile,
    pub overlay_override: String,
    pub focus_enabled: bool,
    pub background_policy: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGameInput {
    pub display_name: String,
    pub exe_path: String,
    pub safety_tier: SafetyTier,
    pub performance_profile: PerformanceProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGameProfileInput {
    pub game_id: String,
    pub display_name: String,
    pub exe_path: String,
    pub safety_tier: SafetyTier,
    pub performance_profile: PerformanceProfile,
    pub overlay_override: String,
    pub focus_enabled: bool,
    pub background_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGameInfo {
    pub game_id: String,
    pub display_name: String,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub safety_tier: SafetyTier,
    pub matched_by_full_path: bool,
    pub identity_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredGameCandidate {
    pub display_name: String,
    pub exe_path: String,
    pub source: String,
    pub suggested_safety_tier: SafetyTier,
    pub suggested_performance_profile: PerformanceProfile,
    pub signals: Vec<String>,
    pub already_registered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorDescriptor {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutableInspection {
    pub suggested_name: String,
    pub suggested_safety_tier: SafetyTier,
    pub publisher_signature: Option<String>,
    pub signals: Vec<String>,
    pub path_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub ui_theme: String,
    pub launch_on_startup: bool,
    pub operating_mode: OperatingMode,
    pub default_performance_profile: PerformanceProfile,
    pub default_activation_mode: ActivationMode,
    pub refresh_interval_ms: u32,
    pub log_level: String,
    pub confirm_before_close_apps: bool,
    pub focus_dnd_enabled: bool,
    pub prioritize_foreground_app: bool,
    pub minimize_to_tray: bool,
    pub global_hotkey_enabled: bool,
    pub focus_excluded_processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySettings {
    pub global_enabled: bool,
    pub position: String,
    pub opacity_pct: u8,
    pub show_cpu: bool,
    pub show_ram: bool,
    pub show_gpu: bool,
    pub show_vram: bool,
    pub show_temp: bool,
    pub show_fps: bool,
    pub monitor_index: usize,
    pub hud_scale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedApp {
    pub id: String,
    pub process_name: String,
    pub display_name: String,
    pub is_system_default: bool,
    pub allow_notifications_in_focus: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyPolicySummary {
    pub tier: SafetyTier,
    pub allows_os_optimizations: bool,
    pub allows_overlay: bool,
    pub allows_background_recommendations: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub id: String,
    pub session_id: String,
    pub target_setting: String,
    pub original_value: String,
    pub applied_value: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub id: String,
    pub timestamp: String,
    pub module: String,
    pub action: String,
    pub target: String,
    pub before_state: Option<String>,
    pub after_state: Option<String>,
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionLogEntry {
    pub id: String,
    pub game_id: Option<String>,
    pub game_name: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_seconds: i64,
    pub profile_used: String,
    pub resource_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetricsSample {
    pub timestamp_ms: i64,
    pub cpu_usage_pct: f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_usage_pct: f32,
    pub gpu_usage_pct: Option<f32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub fps: Option<f32>,
    pub fps_source: Option<String>,
    pub sensor_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseHealthReport {
    pub db_path: String,
    pub schema_version: u32,
    pub db_size_bytes: u64,
    pub integrity_ok: bool,
    pub integrity_message: String,
    pub corruption_recovered: bool,
    pub recovery_notice: Option<String>,
    pub last_backup_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyCheckResult {
    pub allowed: bool,
    pub overlay_status: OverlayStatus,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundProcessItem {
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub cpu_usage_pct: f32,
    pub memory_bytes: u64,
    pub category: AppCategory,
    pub recommendation_reason: Option<String>,
    pub can_request_graceful_close: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GracefulCloseOutcome {
    pub pid: u32,
    pub process_name: String,
    pub attempted: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReportItem {
    pub snapshot_id: String,
    pub target_setting: String,
    pub outcome: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundFocusInfo {
    pub pid: u32,
    pub process_name: String,
    pub display_name: String,
    pub exe_path: String,
    pub category: AppCategory,
    pub safety_tier: SafetyTier,
    pub priority_status: String,
    pub priority_applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayWindowPayload {
    pub status: OverlayStatus,
    pub operating_mode: OperatingMode,
    pub efficiency_active_count: usize,
    pub settings: OverlaySettings,
    pub metrics: SystemMetricsSample,
    pub active_game_name: Option<String>,
    pub foreground_app_name: Option<String>,
    pub safety_tier: SafetyTier,
    pub ui_theme: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CockpitStatusPayload {
    pub gaming_mode_state: GamingModeState,
    pub operating_mode: OperatingMode,
    pub efficiency_active_count: usize,
    pub active_game: Option<GameEntry>,
    pub detected_game: Option<DetectedGameInfo>,
    pub foreground_app: Option<ForegroundFocusInfo>,
    pub pending_hybrid_game: Option<DetectedGameInfo>,
    pub active_safety_tier: SafetyTier,
    pub overlay_status: OverlayStatus,
    pub pending_recovery_snapshots: Vec<SystemSnapshot>,
    pub latest_metrics: SystemMetricsSample,
    pub protected_apps_count: usize,
    pub background_candidates_count: usize,
    pub focus_dnd_enabled: bool,
    pub prioritize_foreground_app: bool,
    pub tray_enabled: bool,
    pub global_hotkey_label: String,
    pub activation_mode: ActivationMode,
    pub session_id: Option<String>,
    pub session_started_at: Option<String>,
    pub active_pid: Option<u32>,
    pub last_error_message: Option<String>,
}
