import { invoke } from '@tauri-apps/api/core';
import { open as openNativeDialog } from '@tauri-apps/plugin-dialog';
import type {
  AppSettings,
  AuditLogEntry,
  BackgroundProcessItem,
  CockpitStatusPayload,
  DatabaseHealthReport,
  DiscoveredGameCandidate,
  ExecutableInspection,
  GameEntry,
  GamingModeState,
  GracefulCloseOutcome,
  MonitorDescriptor,
  NewGameInput,
  OverlaySettings,
  OverlayStatus,
  OverlayWindowPayload,
  ProtectedApp,
  RecoveryReportItem,
  SafetyPolicySummary,
  SafetyTier,
  SessionLogEntry,
  SystemMetricsSample,
  UpdateGameProfileInput,
} from '../types/achlys';

const PREVIEW_STORAGE_KEY = 'achlys_preview_state_v1';

interface PreviewStore {
  games: GameEntry[];
  appSettings: AppSettings;
  overlaySettings: OverlaySettings;
  protectedApps: ProtectedApp[];
  auditLogs: AuditLogEntry[];
  sessionLogs: SessionLogEntry[];
  gamingModeState: GamingModeState;
  activeGameId: string | null;
  sessionId: string | null;
  sessionStartedAt: string | null;
  lastBackupPath: string | null;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function defaultPreviewStore(): PreviewStore {
  return {
    games: [],
    appSettings: {
      theme: 'dark',
      uiTheme: 'demon',
      launchOnStartup: false,
      operatingMode: 'Gaming',
      defaultPerformanceProfile: 'Balanced',
      defaultActivationMode: 'Manual',
      refreshIntervalMs: 1000,
      logLevel: 'info',
      confirmBeforeCloseApps: true,
      focusDndEnabled: true,
      prioritizeForegroundApp: true,
      minimizeToTray: true,
      globalHotkeyEnabled: true,
      focusExcludedProcesses: [],
    },
    overlaySettings: {
      globalEnabled: false,
      position: 'top-right',
      opacityPct: 90,
      showCpu: true,
      showRam: true,
      showGpu: true,
      showVram: false,
      showTemp: false,
      showFps: true,
      monitorIndex: 0,
      hudScale: 'compact',
    },
    protectedApps: [
      {
        id: 'prot-discord',
        processName: 'discord.exe',
        displayName: 'Discord',
        isSystemDefault: true,
        allowNotificationsInFocus: true,
      },
      {
        id: 'prot-obs',
        processName: 'obs64.exe',
        displayName: 'OBS Studio',
        isSystemDefault: true,
        allowNotificationsInFocus: true,
      },
      {
        id: 'prot-steam',
        processName: 'steam.exe',
        displayName: 'Steam',
        isSystemDefault: true,
        allowNotificationsInFocus: true,
      },
      {
        id: 'prot-riot',
        processName: 'RiotClientServices.exe',
        displayName: 'Riot Client',
        isSystemDefault: true,
        allowNotificationsInFocus: true,
      },
    ],
    auditLogs: [],
    sessionLogs: [],
    gamingModeState: 'Inactive',
    activeGameId: null,
    sessionId: null,
    sessionStartedAt: null,
    lastBackupPath: null,
  };
}

function readPreviewStore(): PreviewStore {
  try {
    const raw = localStorage.getItem(PREVIEW_STORAGE_KEY);
    if (!raw) return defaultPreviewStore();
    const parsed = JSON.parse(raw) as Partial<PreviewStore>;
    const defaults = defaultPreviewStore();
    return {
      ...defaults,
      ...parsed,
      appSettings: { ...defaults.appSettings, ...parsed.appSettings },
      overlaySettings: { ...defaults.overlaySettings, ...parsed.overlaySettings },
      protectedApps: parsed.protectedApps ?? defaults.protectedApps,
      games: parsed.games ?? defaults.games,
      auditLogs: parsed.auditLogs ?? defaults.auditLogs,
      sessionLogs: parsed.sessionLogs ?? defaults.sessionLogs,
    };
  } catch {
    return defaultPreviewStore();
  }
}

function writePreviewStore(store: PreviewStore): void {
  try {
    localStorage.setItem(PREVIEW_STORAGE_KEY, JSON.stringify(store));
  } catch {
    // Browser storage can fail in strict privacy modes; keep in-memory interaction working.
  }
}

function appendPreviewAudit(
  store: PreviewStore,
  module: string,
  action: string,
  target: string,
  outcome: string
): void {
  store.auditLogs.unshift({
    id: crypto.randomUUID ? crypto.randomUUID() : String(Date.now()),
    timestamp: new Date().toISOString(),
    module,
    action,
    target,
    beforeState: null,
    afterState: null,
    outcome,
  });
  store.auditLogs = store.auditLogs.slice(0, 100);
}

function resolvePreviewOverlayStatus(
  tier: SafetyTier,
  overlay: OverlaySettings,
  override?: string,
  gamingState: GamingModeState = 'Inactive'
): OverlayStatus {
  if (!overlay.globalEnabled) return 'Disabled';
  if (override === 'ForceOff') return 'Disabled';
  if (tier === 'Competitive' || tier === 'Unknown') return 'BlockedBySafety';
  if (
    gamingState === 'Suspended' ||
    gamingState === 'Preparing' ||
    gamingState === 'Restoring'
  ) {
    return 'TemporarilySuspended';
  }
  return 'Enabled';
}

function unavailableMetricsSample(): SystemMetricsSample {
  return {
    timestampMs: Date.now(),
    cpuUsagePct: null,
    ramUsedBytes: null,
    ramTotalBytes: null,
    ramUsagePct: null,
    gpuUsagePct: null,
    vramUsedBytes: null,
    vramTotalBytes: null,
    cpuTempC: null,
    gpuTempC: null,
    fps: null,
    fpsSource: null,
    desktopRuntimeAvailable: false,
    sensorNotes: [
      'Running in browser preview: Windows hardware telemetry requires the Tauri desktop runtime.',
      'Live DXGI display FPS telemetry runs inside the Tauri Windows desktop runtime.',
    ],
  };
}

function previewInspectExecutable(exePath: string): ExecutableInspection {
  const cleaned = exePath.trim();
  const file = cleaned.split(/[\\/]/).pop() ?? 'Unknown Game';
  const stem = file.replace(/\.exe$/i, '').replace(/-Win64-Shipping$/i, '').replace(/[_-]/g, ' ');
  const lower = cleaned.toLowerCase();
  const competitiveMarkers = ['valorant', 'cs2', 'csgo', 'fortnite', 'r5apex', 'league', 'pubg'];
  const isCompetitive = competitiveMarkers.some((m) => lower.includes(m));
  let suggestedSafetyTier: SafetyTier = 'Unknown';
  const signals: string[] = [];

  if (isCompetitive) {
    suggestedSafetyTier = 'Competitive';
    signals.push('Known competitive game pattern matched in executable path.');
  } else if (lower.includes('\\steamapps\\') || lower.includes('\\games\\') || lower.includes('\\xboxgames\\')) {
    suggestedSafetyTier = 'Standard';
    signals.push('Standard desktop game library directory detected.');
  } else {
    signals.push('Unverified executable location; defaulting to cautious Unknown tier.');
  }

  return {
    suggestedName: stem || 'Unknown Game',
    suggestedSafetyTier,
    publisherSignature: null,
    signals,
    pathExists: true,
  };
}

function buildPreviewCockpit(store: PreviewStore): CockpitStatusPayload {
  const activeGame = store.games.find((g) => g.id === store.activeGameId) ?? null;
  const tier: SafetyTier = activeGame?.safetyTier ?? 'Standard';
  const efficiencyCount =
    store.gamingModeState === 'Active' && store.appSettings.operatingMode === 'Efficiency' ? 4 : 0;
  return {
    gamingModeState: store.gamingModeState,
    operatingMode: store.appSettings.operatingMode,
    efficiencyActiveCount: efficiencyCount,
    activeGame,
    detectedGame: null,
    foregroundApp: null,
    pendingHybridGame: null,
    activeSafetyTier: tier,
    overlayStatus: resolvePreviewOverlayStatus(
      tier,
      store.overlaySettings,
      activeGame?.overlayOverride,
      store.gamingModeState
    ),
    pendingRecoverySnapshots: [],
    latestMetrics: unavailableMetricsSample(),
    protectedAppsCount: store.protectedApps.length,
    backgroundCandidatesCount: 0,
    focusDndEnabled: store.appSettings.focusDndEnabled,
    prioritizeForegroundApp: store.appSettings.prioritizeForegroundApp,
    trayEnabled: store.appSettings.minimizeToTray,
    globalHotkeyLabel: store.appSettings.globalHotkeyEnabled ? 'Alt+Shift+A' : 'Disabled',
    activationMode: store.appSettings.defaultActivationMode,
    sessionId: store.sessionId,
    sessionStartedAt: store.sessionStartedAt,
    activePid: null,
    lastErrorMessage: null,
  };
}

export async function pickGameExecutable(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await openNativeDialog({
    multiple: false,
    directory: false,
    filters: [{ name: 'Windows Executable', extensions: ['exe'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export const achlysApi = {
  async getCockpitStatus(): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('get_cockpit_status');
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    return buildPreviewCockpit(readPreviewStore());
  },

  async pollRuntimeTick(): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('poll_runtime_tick');
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    return buildPreviewCockpit(readPreviewStore());
  },

  async sampleSystemMetrics(): Promise<SystemMetricsSample> {
    if (isTauriRuntime()) {
      const sample = await invoke<SystemMetricsSample>('sample_system_metrics');
      return { ...sample, desktopRuntimeAvailable: true };
    }
    return unavailableMetricsSample();
  },

  async getMetricsHistory(limit = 60): Promise<SystemMetricsSample[]> {
    if (isTauriRuntime()) {
      const items = await invoke<SystemMetricsSample[]>('get_metrics_history', { limit });
      return items.map((s) => ({ ...s, desktopRuntimeAvailable: true }));
    }
    return [];
  },

  async getAppSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>('get_app_settings');
    }
    return readPreviewStore().appSettings;
  },

  async updateAppSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>('update_app_settings', { settings });
    }
    const store = readPreviewStore();
    store.appSettings = settings;
    appendPreviewAudit(store, 'Settings', 'UpdateAppSettings', 'app_settings', 'Saved in preview');
    writePreviewStore(store);
    return settings;
  },

  async getOverlaySettings(): Promise<OverlaySettings> {
    if (isTauriRuntime()) {
      return invoke<OverlaySettings>('get_overlay_settings');
    }
    return readPreviewStore().overlaySettings;
  },

  async updateOverlaySettings(settings: OverlaySettings): Promise<OverlaySettings> {
    if (settings.opacityPct < 85 || settings.opacityPct > 100) {
      throw new Error('Overlay opacity must remain between 85% and 100%.');
    }
    if (isTauriRuntime()) {
      return invoke<OverlaySettings>('update_overlay_settings', { settings });
    }
    const store = readPreviewStore();
    store.overlaySettings = settings;
    appendPreviewAudit(
      store,
      'OverlaySettings',
      'UpdateOverlaySettings',
      'overlay_settings',
      'Saved in preview'
    );
    writePreviewStore(store);
    return settings;
  },

  async inspectExecutable(exePath: string): Promise<ExecutableInspection> {
    if (isTauriRuntime()) {
      return invoke<ExecutableInspection>('inspect_executable', { exePath });
    }
    return previewInspectExecutable(exePath);
  },

  async scanInstalledGames(): Promise<DiscoveredGameCandidate[]> {
    if (isTauriRuntime()) {
      return invoke<DiscoveredGameCandidate[]>('scan_installed_games');
    }
    return [];
  },

  async listMonitors(): Promise<MonitorDescriptor[]> {
    if (isTauriRuntime()) {
      return invoke<MonitorDescriptor[]>('list_monitors');
    }
    return [
      {
        index: 1,
        name: 'Primary Display (1920x1080)',
        width: 1920,
        height: 1080,
        isPrimary: true,
      },
    ];
  },

  async listGames(): Promise<GameEntry[]> {
    if (isTauriRuntime()) {
      return invoke<GameEntry[]>('list_games');
    }
    return readPreviewStore().games;
  },

  async addGame(input: NewGameInput): Promise<GameEntry> {
    if (!input.displayName.trim() || !input.exePath.trim()) {
      throw new Error('Game name and executable path are required.');
    }
    if (isTauriRuntime()) {
      return invoke<GameEntry>('add_game', { input });
    }
    const store = readPreviewStore();
    const parts = input.exePath.trim().split(/[\\/]/);
    parts.pop();
    const entry: GameEntry = {
      id: crypto.randomUUID ? crypto.randomUUID() : String(Date.now()),
      displayName: input.displayName.trim(),
      exePath: input.exePath.trim(),
      installDir: parts.join('\\'),
      publisherSignature: null,
      pathExists: true,
      safetyTier: input.safetyTier,
      performanceProfile: input.performanceProfile,
      overlayOverride: 'Default',
      focusEnabled: true,
      backgroundPolicy: 'RecommendOnly',
      createdAt: new Date().toISOString(),
    };
    store.games.push(entry);
    appendPreviewAudit(store, 'GameLibrary', 'AddGame', entry.exePath, 'Saved in preview');
    writePreviewStore(store);
    return entry;
  },

  async updateGameProfile(input: UpdateGameProfileInput): Promise<GameEntry> {
    if (!input.displayName.trim() || !input.exePath.trim()) {
      throw new Error('Game name and executable path are required.');
    }
    if (isTauriRuntime()) {
      return invoke<GameEntry>('update_game_profile', { input });
    }
    const store = readPreviewStore();
    const idx = store.games.findIndex((g) => g.id === input.gameId);
    if (idx === -1) {
      throw new Error('Game entry not found.');
    }
    const parts = input.exePath.trim().split(/[\\/]/);
    parts.pop();
    const updated: GameEntry = {
      ...store.games[idx],
      displayName: input.displayName.trim(),
      exePath: input.exePath.trim(),
      installDir: parts.join('\\'),
      safetyTier: input.safetyTier,
      performanceProfile: input.performanceProfile,
      overlayOverride: input.overlayOverride,
      focusEnabled: input.focusEnabled,
      backgroundPolicy: input.backgroundPolicy,
    };
    store.games[idx] = updated;
    appendPreviewAudit(
      store,
      'GameProfiles',
      'UpdateGameProfile',
      updated.displayName,
      `${updated.safetyTier} / ${updated.performanceProfile} / Overlay=${updated.overlayOverride}`
    );
    writePreviewStore(store);
    return updated;
  },

  async removeGame(gameId: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke<void>('remove_game', { gameId });
    }
    const store = readPreviewStore();
    store.games = store.games.filter((g) => g.id !== gameId);
    if (store.activeGameId === gameId) {
      store.activeGameId = null;
      store.gamingModeState = 'Inactive';
      store.sessionId = null;
      store.sessionStartedAt = null;
    }
    appendPreviewAudit(store, 'GameLibrary', 'RemoveGame', gameId, 'Removed in preview');
    writePreviewStore(store);
  },

  async launchGameAndActivate(gameId: string): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('launch_game_and_activate', { gameId });
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    const store = readPreviewStore();
    const game = store.games.find((g) => g.id === gameId);
    if (!game) {
      throw new Error('Selected game was not found in library.');
    }
    store.gamingModeState = 'Active';
    store.activeGameId = game.id;
    store.sessionId = crypto.randomUUID ? crypto.randomUUID() : String(Date.now());
    store.sessionStartedAt = new Date().toISOString();
    appendPreviewAudit(
      store,
      'GameLauncher',
      'ActivateProfilePreview',
      game.exePath,
      'Profile activated (OS process launch runs inside Tauri desktop)'
    );
    writePreviewStore(store);
    return buildPreviewCockpit(store);
  },

  async listProtectedApps(): Promise<ProtectedApp[]> {
    if (isTauriRuntime()) {
      return invoke<ProtectedApp[]>('list_protected_apps');
    }
    return readPreviewStore().protectedApps;
  },

  async addProtectedApp(processName: string, displayName: string): Promise<ProtectedApp> {
    if (!processName.trim() || !displayName.trim()) {
      throw new Error('Process name and display name are required.');
    }
    if (isTauriRuntime()) {
      return invoke<ProtectedApp>('add_protected_app', { processName, displayName });
    }
    const store = readPreviewStore();
    const item: ProtectedApp = {
      id: crypto.randomUUID ? crypto.randomUUID() : String(Date.now()),
      processName: processName.trim(),
      displayName: displayName.trim(),
      isSystemDefault: false,
      allowNotificationsInFocus: true,
    };
    store.protectedApps.push(item);
    appendPreviewAudit(
      store,
      'ProtectedApps',
      'AddProtectedApp',
      item.processName,
      'Added in preview'
    );
    writePreviewStore(store);
    return item;
  },

  async removeProtectedApp(id: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke<void>('remove_protected_app', { id });
    }
    const store = readPreviewStore();
    const target = store.protectedApps.find((p) => p.id === id);
    if (target?.isSystemDefault) {
      throw new Error('System default protected apps cannot be deleted.');
    }
    store.protectedApps = store.protectedApps.filter((p) => p.id !== id);
    appendPreviewAudit(store, 'ProtectedApps', 'RemoveProtectedApp', id, 'Removed in preview');
    writePreviewStore(store);
  },

  async listSafetyPolicies(): Promise<SafetyPolicySummary[]> {
    if (isTauriRuntime()) {
      return invoke<SafetyPolicySummary[]>('list_safety_policies');
    }
    return [
      {
        tier: 'Competitive',
        allowsOsOptimizations: false,
        allowsOverlay: false,
        allowsBackgroundRecommendations: true,
        description:
          'Read-only monitoring; zero game process or anti-cheat interaction; overlay blocked by default.',
      },
      {
        tier: 'Standard',
        allowsOsOptimizations: true,
        allowsOverlay: true,
        allowsBackgroundRecommendations: true,
        description:
          'Allows validated Windows Focus/power optimizations and optional external overlay when compatible.',
      },
      {
        tier: 'Unknown',
        allowsOsOptimizations: false,
        allowsOverlay: false,
        allowsBackgroundRecommendations: true,
        description:
          'Monitoring only until verified; automatic optimizations and overlay remain disabled.',
      },
    ];
  },

  async listAuditLogs(limit = 50): Promise<AuditLogEntry[]> {
    if (isTauriRuntime()) {
      return invoke<AuditLogEntry[]>('list_audit_logs', { limit });
    }
    return readPreviewStore().auditLogs.slice(0, limit);
  },

  async listSessionLogs(limit = 50): Promise<SessionLogEntry[]> {
    if (isTauriRuntime()) {
      return invoke<SessionLogEntry[]>('list_session_logs', { limit });
    }
    return readPreviewStore().sessionLogs.slice(0, limit);
  },

  async getDatabaseHealth(): Promise<DatabaseHealthReport> {
    if (isTauriRuntime()) {
      return invoke<DatabaseHealthReport>('get_database_health');
    }
    const store = readPreviewStore();
    return {
      dbPath: '%LOCALAPPDATA%\\AchlysMode\\data\\achlys.db',
      schemaVersion: 6,
      dbSizeBytes: 36864,
      integrityOk: true,
      integrityMessage: 'Settings-only preview store (SQLite runs in Tauri desktop backend)',
      corruptionRecovered: false,
      recoveryNotice: null,
      lastBackupPath: store.lastBackupPath,
    };
  },

  async compactDatabase(): Promise<DatabaseHealthReport> {
    if (isTauriRuntime()) {
      return invoke<DatabaseHealthReport>('compact_database');
    }
    const store = readPreviewStore();
    store.auditLogs = store.auditLogs.slice(0, 10);
    store.sessionLogs = [];
    writePreviewStore(store);
    return {
      dbPath: '%LOCALAPPDATA%\\AchlysMode\\data\\achlys.db',
      schemaVersion: 6,
      dbSizeBytes: 28672,
      integrityOk: true,
      integrityMessage: 'Settings-only preview store compacted cleanly',
      corruptionRecovered: false,
      recoveryNotice: null,
      lastBackupPath: store.lastBackupPath,
    };
  },

  async backupDatabase(): Promise<string> {
    if (isTauriRuntime()) {
      return invoke<string>('backup_database');
    }
    const store = readPreviewStore();
    const stamp = new Date().toISOString().replace(/[:.]/g, '-');
    const path = `%LOCALAPPDATA%\\AchlysMode\\data\\achlys.db.bak.${stamp}`;
    store.lastBackupPath = path;
    appendPreviewAudit(store, 'DatabaseManager', 'BackupDatabase', path, 'Preview snapshot');
    writePreviewStore(store);
    return path;
  },

  async resetConfiguration(): Promise<void> {
    if (isTauriRuntime()) {
      return invoke<void>('reset_configuration');
    }
    const defaults = defaultPreviewStore();
    appendPreviewAudit(
      defaults,
      'DatabaseManager',
      'ResetConfiguration',
      'app_settings,overlay_settings,protected_apps',
      'Restored defaults in preview'
    );
    writePreviewStore(defaults);
  },

  async setGamingModeManual(
    activate: boolean,
    gameId: string | null
  ): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('set_gaming_mode_manual', {
        activate,
        gameId,
      });
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    const store = readPreviewStore();
    const game = store.games.find((g) => g.id === gameId);
    if (activate) {
      store.gamingModeState = 'Active';
      store.activeGameId = gameId;
      store.sessionId = crypto.randomUUID ? crypto.randomUUID() : String(Date.now());
      store.sessionStartedAt = new Date().toISOString();
      appendPreviewAudit(
        store,
        'GamingMode',
        'ActivateManual',
        game?.displayName ?? 'System Profile',
        'Active (preview)'
      );
    } else {
      const started = store.sessionStartedAt ? new Date(store.sessionStartedAt) : null;
      const ended = new Date();
      const durationSeconds = started
        ? Math.max(0, Math.floor((ended.getTime() - started.getTime()) / 1000))
        : 0;
      store.sessionLogs.unshift({
        id: store.sessionId ?? String(Date.now()),
        gameId: store.activeGameId,
        gameName: game?.displayName ?? 'System Profile',
        startedAt: store.sessionStartedAt ?? ended.toISOString(),
        endedAt: ended.toISOString(),
        durationSeconds,
        profileUsed:
          store.appSettings.operatingMode === 'Efficiency'
            ? 'Efficiency / Standard / Eco'
            : game
              ? `${game.safetyTier} / ${game.performanceProfile}`
              : `Standard / ${store.appSettings.defaultPerformanceProfile}`,
        resourceSummary:
          store.appSettings.operatingMode === 'Efficiency'
            ? 'Light Mode (Efficiency) preview session recorded in memory'
            : 'Manual/preview session; no Windows sensor samples recorded',
      });
      store.sessionLogs = store.sessionLogs.slice(0, 25);
      store.gamingModeState = 'Inactive';
      store.activeGameId = null;
      store.sessionId = null;
      store.sessionStartedAt = null;
      appendPreviewAudit(store, 'GamingMode', 'RestoreManual', 'System', 'Restored (preview)');
    }
    writePreviewStore(store);
    return buildPreviewCockpit(store);
  },

  async suspendGamingMode(): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('suspend_gaming_mode');
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    const store = readPreviewStore();
    if (store.gamingModeState !== 'Active') {
      throw new Error('Only an Active session can be suspended.');
    }
    store.gamingModeState = 'Suspended';
    appendPreviewAudit(store, 'GamingMode', 'SuspendSession', 'System', 'Suspended (preview)');
    writePreviewStore(store);
    return buildPreviewCockpit(store);
  },

  async resumeGamingMode(): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('resume_gaming_mode');
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    const store = readPreviewStore();
    if (store.gamingModeState !== 'Suspended') {
      throw new Error('Only a Suspended session can be resumed.');
    }
    store.gamingModeState = 'Active';
    appendPreviewAudit(store, 'GamingMode', 'ResumeSession', 'System', 'Active (preview)');
    writePreviewStore(store);
    return buildPreviewCockpit(store);
  },

  async respondHybridDetection(gameId: string, approve: boolean): Promise<CockpitStatusPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<CockpitStatusPayload>('respond_hybrid_detection', {
        gameId,
        approve,
      });
      return {
        ...payload,
        latestMetrics: { ...payload.latestMetrics, desktopRuntimeAvailable: true },
      };
    }
    if (approve) {
      return this.setGamingModeManual(true, gameId);
    }
    return this.getCockpitStatus();
  },

  async scanBackgroundProcesses(): Promise<BackgroundProcessItem[]> {
    if (isTauriRuntime()) {
      return invoke<BackgroundProcessItem[]>('scan_background_processes');
    }
    return [];
  },

  async requestGracefulCloseApp(pid: number): Promise<GracefulCloseOutcome> {
    if (isTauriRuntime()) {
      return invoke<GracefulCloseOutcome>('request_graceful_close_app', { pid });
    }
    throw new Error('Graceful close optimization requires the Windows Tauri desktop runtime.');
  },

  async restorePendingSnapshots(): Promise<RecoveryReportItem[]> {
    if (isTauriRuntime()) {
      return invoke<RecoveryReportItem[]>('restore_pending_snapshots');
    }
    return [];
  },

  async getOverlayWindowState(): Promise<OverlayWindowPayload> {
    if (isTauriRuntime()) {
      const payload = await invoke<OverlayWindowPayload>('get_overlay_window_state');
      return {
        ...payload,
        metrics: { ...payload.metrics, desktopRuntimeAvailable: true },
      };
    }
    const store = readPreviewStore();
    const cockpit = buildPreviewCockpit(store);
    return {
      status: cockpit.overlayStatus,
      operatingMode: store.appSettings.operatingMode,
      efficiencyActiveCount: cockpit.efficiencyActiveCount,
      settings: store.overlaySettings,
      metrics: cockpit.latestMetrics,
      activeGameName: cockpit.activeGame?.displayName ?? null,
      foregroundAppName: cockpit.foregroundApp?.displayName ?? null,
      safetyTier: cockpit.activeSafetyTier,
      uiTheme: store.appSettings.uiTheme,
    };
  },

  async dismissPendingSnapshots(): Promise<void> {
    if (isTauriRuntime()) {
      return invoke<void>('dismiss_pending_snapshots');
    }
  },
};
