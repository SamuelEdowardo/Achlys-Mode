pub const CURRENT_SCHEMA_VERSION: u32 = 5;

pub const SCHEMA_V1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS games (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    exe_path TEXT NOT NULL UNIQUE,
    install_dir TEXT NOT NULL,
    publisher_signature TEXT,
    path_exists INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS game_profiles (
    id TEXT PRIMARY KEY,
    game_id TEXT NOT NULL UNIQUE,
    safety_tier TEXT NOT NULL CHECK (safety_tier IN ('Competitive', 'Standard', 'Unknown')),
    performance_profile TEXT NOT NULL CHECK (performance_profile IN ('Eco', 'Balanced', 'Performance')),
    overlay_override TEXT NOT NULL DEFAULT 'Default' CHECK (overlay_override IN ('Default', 'ForceOff', 'Allow')),
    focus_enabled INTEGER NOT NULL DEFAULT 1,
    background_policy TEXT NOT NULL DEFAULT 'RecommendOnly',
    updated_at TEXT NOT NULL,
    FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    theme TEXT NOT NULL DEFAULT 'dark' CHECK (theme IN ('dark', 'light')),
    ui_theme TEXT NOT NULL DEFAULT 'demon' CHECK (ui_theme IN ('demon', 'futuristic', 'ghost', 'pink')),
    launch_on_startup INTEGER NOT NULL DEFAULT 0,
    operating_mode TEXT NOT NULL DEFAULT 'Gaming' CHECK (operating_mode IN ('Gaming', 'Efficiency')),
    default_performance_profile TEXT NOT NULL DEFAULT 'Balanced' CHECK (default_performance_profile IN ('Eco', 'Balanced', 'Performance')),
    default_activation_mode TEXT NOT NULL DEFAULT 'Manual' CHECK (default_activation_mode IN ('Manual', 'Automatic', 'Hybrid')),
    refresh_interval_ms INTEGER NOT NULL DEFAULT 1000 CHECK (refresh_interval_ms >= 500 AND refresh_interval_ms <= 10000),
    log_level TEXT NOT NULL DEFAULT 'info',
    confirm_before_close_apps INTEGER NOT NULL DEFAULT 1,
    focus_dnd_enabled INTEGER NOT NULL DEFAULT 1,
    prioritize_foreground_app INTEGER NOT NULL DEFAULT 1,
    minimize_to_tray INTEGER NOT NULL DEFAULT 1,
    global_hotkey_enabled INTEGER NOT NULL DEFAULT 1,
    focus_excluded_processes TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS overlay_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    global_enabled INTEGER NOT NULL DEFAULT 0,
    position TEXT NOT NULL DEFAULT 'top-right',
    opacity_pct INTEGER NOT NULL DEFAULT 90 CHECK (opacity_pct >= 85 AND opacity_pct <= 100),
    show_cpu INTEGER NOT NULL DEFAULT 1,
    show_ram INTEGER NOT NULL DEFAULT 1,
    show_gpu INTEGER NOT NULL DEFAULT 1,
    show_vram INTEGER NOT NULL DEFAULT 0,
    show_temp INTEGER NOT NULL DEFAULT 0,
    show_fps INTEGER NOT NULL DEFAULT 0,
    monitor_index INTEGER NOT NULL DEFAULT 0,
    hud_scale TEXT NOT NULL DEFAULT 'compact',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS safety_policies (
    tier TEXT PRIMARY KEY CHECK (tier IN ('Competitive', 'Standard', 'Unknown')),
    allows_os_optimizations INTEGER NOT NULL,
    allows_overlay INTEGER NOT NULL,
    allows_background_recommendations INTEGER NOT NULL,
    description TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS protected_apps (
    id TEXT PRIMARY KEY,
    process_name TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    is_system_default INTEGER NOT NULL DEFAULT 0,
    allow_notifications_in_focus INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS optimization_rules (
    id TEXT PRIMARY KEY,
    rule_key TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL CHECK (category IN ('ProtectedApps', 'EssentialSystem', 'LowPriority', 'BackgroundApps', 'UnknownApps')),
    action_level INTEGER NOT NULL CHECK (action_level >= 1 AND action_level <= 3),
    enabled INTEGER NOT NULL DEFAULT 1,
    description TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS session_logs (
    id TEXT PRIMARY KEY,
    game_id TEXT,
    game_name TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    duration_seconds INTEGER NOT NULL DEFAULT 0,
    profile_used TEXT NOT NULL,
    resource_summary TEXT NOT NULL,
    FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS system_snapshots (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    target_setting TEXT NOT NULL,
    original_value TEXT NOT NULL,
    applied_value TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('Active', 'Reverted', 'SkippedUserModified', 'Failed')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    timestamp TEXT NOT NULL,
    module TEXT NOT NULL,
    action TEXT NOT NULL,
    target TEXT NOT NULL,
    before_state TEXT,
    after_state TEXT,
    outcome TEXT NOT NULL
);
"#;
