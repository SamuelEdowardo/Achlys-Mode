import { useCallback, useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { Shell } from './components/Shell';
import { achlysApi, isTauriRuntime } from './lib/tauriBridge';
import type {
  AppSettings,
  AuditLogEntry,
  BackgroundProcessItem,
  CockpitStatusPayload,
  DatabaseHealthReport,
  GameEntry,
  MonitorDescriptor,
  NavPageId,
  NewGameInput,
  OverlaySettings,
  ProtectedApp,
  SafetyPolicySummary,
  SessionLogEntry,
  SystemMetricsSample,
  UiThemePreset,
  UpdateGameProfileInput,
} from './types/achlys';
import { CockpitView } from './views/CockpitView';
import { GameLibraryView } from './views/GameLibraryView';
import { GamingModeView } from './views/GamingModeView';
import { OverlaySettingsView } from './views/OverlaySettingsView';
import { PerformanceMonitorView } from './views/PerformanceMonitorView';
import { SettingsView } from './views/SettingsView';

const PAGE_TITLES: Record<NavPageId, string> = {
  cockpit: 'Cockpit | Achlys Mode',
  library: 'Game Library | Achlys Mode',
  'gaming-mode': 'Gaming Mode | Achlys Mode',
  monitor: 'Performance Monitor | Achlys Mode',
  overlay: 'Overlay Settings | Achlys Mode',
  settings: 'Settings | Achlys Mode',
};

const FALLBACK_SETTINGS: AppSettings = {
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
};

const FALLBACK_OVERLAY: OverlaySettings = {
  globalEnabled: false,
  position: 'top-right',
  opacityPct: 90,
  showCpu: true,
  showRam: true,
  showGpu: true,
  showVram: false,
  showTemp: false,
  showFps: false,
  monitorIndex: 0,
  hudScale: 'compact',
};

function applyThemeToDocument(theme: 'dark' | 'light', uiTheme: UiThemePreset) {
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.skin = uiTheme;
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) {
    meta.setAttribute('content', theme);
  }
  try {
    localStorage.setItem('achlys-theme', theme);
    localStorage.setItem('achlys-skin', uiTheme);
  } catch {
    // Ignore storage errors in restricted webviews.
  }
}

export function App() {
  const [activePage, setActivePage] = useState<NavPageId>('cockpit');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [cockpit, setCockpit] = useState<CockpitStatusPayload | null>(null);
  const [games, setGames] = useState<GameEntry[]>([]);
  const [appSettings, setAppSettings] = useState<AppSettings>(FALLBACK_SETTINGS);
  const [overlaySettings, setOverlaySettings] = useState<OverlaySettings>(FALLBACK_OVERLAY);
  const [protectedApps, setProtectedApps] = useState<ProtectedApp[]>([]);
  const [safetyPolicies, setSafetyPolicies] = useState<SafetyPolicySummary[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditLogEntry[]>([]);
  const [sessionLogs, setSessionLogs] = useState<SessionLogEntry[]>([]);
  const [dbHealth, setDbHealth] = useState<DatabaseHealthReport | null>(null);
  const [metricsHistory, setMetricsHistory] = useState<SystemMetricsSample[]>([]);
  const [backgroundProcesses, setBackgroundProcesses] = useState<BackgroundProcessItem[]>([]);
  const [monitors, setMonitors] = useState<MonitorDescriptor[]>([]);
  const [scanningProcesses, setScanningProcesses] = useState(false);

  const desktopRuntime = isTauriRuntime();

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [
        cockpitRes,
        gamesRes,
        settingsRes,
        overlayRes,
        protectedRes,
        policiesRes,
        auditRes,
        sessionsRes,
        healthRes,
        historyRes,
        bgRes,
        monitorsRes,
      ] = await Promise.all([
        achlysApi.getCockpitStatus(),
        achlysApi.listGames(),
        achlysApi.getAppSettings(),
        achlysApi.getOverlaySettings(),
        achlysApi.listProtectedApps(),
        achlysApi.listSafetyPolicies(),
        achlysApi.listAuditLogs(50),
        achlysApi.listSessionLogs(50),
        achlysApi.getDatabaseHealth(),
        achlysApi.getMetricsHistory(60),
        achlysApi.scanBackgroundProcesses(),
        achlysApi.listMonitors(),
      ]);

      setCockpit(cockpitRes);
      setGames(gamesRes);
      setAppSettings(settingsRes);
      applyThemeToDocument(settingsRes.theme, settingsRes.uiTheme);
      setOverlaySettings(overlayRes);
      setProtectedApps(protectedRes);
      setSafetyPolicies(policiesRes);
      setAuditLogs(auditRes);
      setSessionLogs(sessionsRes);
      setDbHealth(healthRes);
      setMetricsHistory(historyRes);
      setBackgroundProcesses(bgRes);
      setMonitors(monitorsRes);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    document.title = PAGE_TITLES[activePage];
  }, [activePage]);

  useEffect(() => {
    if (!desktopRuntime) return;
    let mounted = true;
    let unlisten: (() => void) | undefined;
    void listen('achlys-state-changed', () => {
      if (!mounted) return;
      void Promise.all([
        achlysApi.getCockpitStatus(),
        achlysApi.getAppSettings(),
        achlysApi.getOverlaySettings(),
        achlysApi.listAuditLogs(50),
      ]).then(([cRes, sRes, oRes, aRes]) => {
        if (!mounted) return;
        setCockpit(cRes);
        setAppSettings(sRes);
        applyThemeToDocument(sRes.theme, sRes.uiTheme);
        setOverlaySettings(oRes);
        setAuditLogs(aRes);
      });
    }).then((fn) => {
      unlisten = fn;
    });

    const interval = Math.max(500, appSettings.refreshIntervalMs);
    const id = window.setInterval(async () => {
      try {
        const [cockpitRes, history, sessionsRes] = await Promise.all([
          achlysApi.pollRuntimeTick(),
          achlysApi.getMetricsHistory(60),
          achlysApi.listSessionLogs(50),
        ]);
        setCockpit(cockpitRes);
        setMetricsHistory(history);
        setSessionLogs(sessionsRes);
      } catch {
        // Sensor/process polling errors stay non-fatal and surface via UI fallback text.
      }
    }, interval);
    return () => {
      mounted = false;
      window.clearInterval(id);
      if (unlisten) unlisten();
    };
  }, [desktopRuntime, appSettings.refreshIntervalMs]);

  async function refreshAuxiliaryLogs() {
    const [cockpitRes, auditRes, sessionsRes] = await Promise.all([
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
      achlysApi.listSessionLogs(50),
    ]);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
    setSessionLogs(sessionsRes);
  }

  async function handleUpdateSettings(next: AppSettings) {
    setAppSettings(next);
    applyThemeToDocument(next.theme, next.uiTheme);
    const saved = await achlysApi.updateAppSettings(next);
    setAppSettings(saved);
    applyThemeToDocument(saved.theme, saved.uiTheme);
    await refreshAuxiliaryLogs();
  }

  function handleToggleTheme() {
    const nextTheme = appSettings.theme === 'dark' ? 'light' : 'dark';
    void handleUpdateSettings({ ...appSettings, theme: nextTheme });
  }

  function handleSelectUiTheme(nextSkin: UiThemePreset) {
    const defaultPolarity: 'dark' | 'light' = nextSkin === 'pink' ? 'light' : 'dark';
    void handleUpdateSettings({
      ...appSettings,
      uiTheme: nextSkin,
      theme: defaultPolarity,
    });
  }

  async function handleToggleGamingMode(activate: boolean, gameId: string | null) {
    const updated = await achlysApi.setGamingModeManual(activate, gameId);
    setCockpit(updated);
    const [auditRes, sessionsRes] = await Promise.all([
      achlysApi.listAuditLogs(50),
      achlysApi.listSessionLogs(50),
    ]);
    setAuditLogs(auditRes);
    setSessionLogs(sessionsRes);
  }

  async function handleSuspend() {
    const updated = await achlysApi.suspendGamingMode();
    setCockpit(updated);
    setAuditLogs(await achlysApi.listAuditLogs(50));
  }

  async function handleResume() {
    const updated = await achlysApi.resumeGamingMode();
    setCockpit(updated);
    setAuditLogs(await achlysApi.listAuditLogs(50));
  }

  async function handleRespondHybrid(gameId: string, approve: boolean) {
    const updated = await achlysApi.respondHybridDetection(gameId, approve);
    setCockpit(updated);
    setAuditLogs(await achlysApi.listAuditLogs(50));
  }

  async function handleScanBackgroundProcesses() {
    setScanningProcesses(true);
    try {
      const list = await achlysApi.scanBackgroundProcesses();
      setBackgroundProcesses(list);
    } finally {
      setScanningProcesses(false);
    }
  }

  async function handleRequestGracefulClose(pid: number) {
    const outcome = await achlysApi.requestGracefulCloseApp(pid);
    await Promise.all([handleScanBackgroundProcesses(), refreshAuxiliaryLogs()]);
    return outcome;
  }

  async function handleRestorePendingSnapshots() {
    const reports = await achlysApi.restorePendingSnapshots();
    await refreshAuxiliaryLogs();
    return reports;
  }

  async function handleDismissPendingSnapshots() {
    await achlysApi.dismissPendingSnapshots();
    await refreshAuxiliaryLogs();
  }

  async function handleAddGame(input: NewGameInput) {
    await achlysApi.addGame(input);
    const [gamesRes, auditRes] = await Promise.all([
      achlysApi.listGames(),
      achlysApi.listAuditLogs(50),
    ]);
    setGames(gamesRes);
    setAuditLogs(auditRes);
  }

  async function handleUpdateGameProfile(input: UpdateGameProfileInput) {
    await achlysApi.updateGameProfile(input);
    const [gamesRes, cockpitRes, auditRes] = await Promise.all([
      achlysApi.listGames(),
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
    ]);
    setGames(gamesRes);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
  }

  async function handleRemoveGame(gameId: string) {
    await achlysApi.removeGame(gameId);
    const [gamesRes, cockpitRes, auditRes] = await Promise.all([
      achlysApi.listGames(),
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
    ]);
    setGames(gamesRes);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
  }

  async function handleLaunchAndActivate(gameId: string) {
    const updated = await achlysApi.launchGameAndActivate(gameId);
    setCockpit(updated);
    setAuditLogs(await achlysApi.listAuditLogs(50));
    setActivePage('cockpit');
  }

  async function handleAddProtectedApp(processName: string, displayName: string) {
    await achlysApi.addProtectedApp(processName, displayName);
    const [apps, cockpitRes, auditRes] = await Promise.all([
      achlysApi.listProtectedApps(),
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
    ]);
    setProtectedApps(apps);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
  }

  async function handleRemoveProtectedApp(id: string) {
    await achlysApi.removeProtectedApp(id);
    const [apps, cockpitRes, auditRes] = await Promise.all([
      achlysApi.listProtectedApps(),
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
    ]);
    setProtectedApps(apps);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
  }

  async function handleUpdateOverlay(next: OverlaySettings) {
    setOverlaySettings(next);
    const saved = await achlysApi.updateOverlaySettings(next);
    setOverlaySettings(saved);
    const [cockpitRes, auditRes] = await Promise.all([
      achlysApi.getCockpitStatus(),
      achlysApi.listAuditLogs(50),
    ]);
    setCockpit(cockpitRes);
    setAuditLogs(auditRes);
  }

  async function handleBackupDatabase() {
    const path = await achlysApi.backupDatabase();
    const [healthRes, auditRes] = await Promise.all([
      achlysApi.getDatabaseHealth(),
      achlysApi.listAuditLogs(50),
    ]);
    setDbHealth(healthRes);
    setAuditLogs(auditRes);
    return path;
  }

  async function handleCompactDatabase(): Promise<DatabaseHealthReport> {
    const report = await achlysApi.compactDatabase();
    setDbHealth(report);
    setAuditLogs(await achlysApi.listAuditLogs(50));
    return report;
  }

  async function handleResetConfiguration() {
    await achlysApi.resetConfiguration();
    await loadAll();
  }

  return (
    <Shell
      activePage={activePage}
      onNavigate={setActivePage}
      theme={appSettings.theme}
      uiTheme={appSettings.uiTheme}
      onToggleTheme={handleToggleTheme}
      onSelectUiTheme={handleSelectUiTheme}
      isDesktopRuntime={desktopRuntime}
    >
      {activePage === 'cockpit' && (
        <CockpitView
          status={cockpit}
          games={games}
          appSettings={appSettings}
          loading={loading}
          error={error}
          onRetry={loadAll}
          onToggleGamingMode={handleToggleGamingMode}
          onUpdateSettings={handleUpdateSettings}
          onSuspend={handleSuspend}
          onResume={handleResume}
          onRespondHybrid={handleRespondHybrid}
          onRestorePendingSnapshots={handleRestorePendingSnapshots}
          onDismissPendingSnapshots={handleDismissPendingSnapshots}
          onNavigate={setActivePage}
        />
      )}

      {activePage === 'library' && (
        <GameLibraryView
          games={games}
          detectedGame={cockpit?.detectedGame ?? null}
          activeGameId={cockpit?.activeGame?.id ?? null}
          loading={loading}
          onAddGame={handleAddGame}
          onUpdateGameProfile={handleUpdateGameProfile}
          onRemoveGame={handleRemoveGame}
          onLaunchAndActivate={handleLaunchAndActivate}
        />
      )}

      {activePage === 'gaming-mode' && (
        <GamingModeView
          settings={appSettings}
          protectedApps={protectedApps}
          snapshots={cockpit?.pendingRecoverySnapshots ?? []}
          backgroundProcesses={backgroundProcesses}
          scanningProcesses={scanningProcesses}
          onScanProcesses={handleScanBackgroundProcesses}
          onRequestGracefulClose={handleRequestGracefulClose}
          onRestoreSnapshots={handleRestorePendingSnapshots}
          onDismissSnapshots={handleDismissPendingSnapshots}
          onUpdateSettings={handleUpdateSettings}
          onAddProtectedApp={handleAddProtectedApp}
          onRemoveProtectedApp={handleRemoveProtectedApp}
        />
      )}

      {activePage === 'monitor' && (
        <PerformanceMonitorView
          latest={cockpit?.latestMetrics ?? null}
          history={metricsHistory}
          sessions={sessionLogs}
          games={games}
          loading={loading}
        />
      )}

      {activePage === 'overlay' && (
        <OverlaySettingsView
          settings={overlaySettings}
          games={games}
          monitors={monitors}
          uiTheme={appSettings.uiTheme}
          activeSafetyTier={cockpit?.activeSafetyTier ?? 'Standard'}
          liveStatus={cockpit?.overlayStatus ?? 'Disabled'}
          onUpdate={handleUpdateOverlay}
          onUpdateGameProfile={handleUpdateGameProfile}
        />
      )}

      {activePage === 'settings' && (
        <SettingsView
          settings={appSettings}
          dbHealth={dbHealth}
          safetyPolicies={safetyPolicies}
          auditLogs={auditLogs}
          onUpdateSettings={handleUpdateSettings}
          onToggleTheme={handleToggleTheme}
          onSelectUiTheme={handleSelectUiTheme}
          onBackupDatabase={handleBackupDatabase}
          onCompactDatabase={handleCompactDatabase}
          onRefreshHealth={async () => setDbHealth(await achlysApi.getDatabaseHealth())}
          onResetConfiguration={handleResetConfiguration}
        />
      )}
    </Shell>
  );
}

export default App;
