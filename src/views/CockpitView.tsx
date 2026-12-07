import { useEffect, useState } from 'react';
import { PlayIcon, RestoreIcon, ShieldIcon } from '../components/Icons';
import { StatusBadge, type BadgeTone } from '../components/StatusBadge';
import type {
  AppSettings,
  CockpitStatusPayload,
  GameEntry,
  GamingModeState,
  NavPageId,
  OverlayStatus,
  RecoveryReportItem,
} from '../types/achlys';

interface CockpitViewProps {
  status: CockpitStatusPayload | null;
  games: GameEntry[];
  appSettings: AppSettings;
  loading: boolean;
  error: string | null;
  onRetry: () => void;
  onToggleGamingMode: (activate: boolean, gameId: string | null) => Promise<void>;
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onSuspend: () => Promise<void>;
  onResume: () => Promise<void>;
  onRespondHybrid: (gameId: string, approve: boolean) => Promise<void>;
  onRestorePendingSnapshots: () => Promise<RecoveryReportItem[]>;
  onDismissPendingSnapshots: () => Promise<void>;
  onNavigate: (page: NavPageId) => void;
}

function stateTone(state: GamingModeState): BadgeTone {
  switch (state) {
    case 'Active':
      return 'safe';
    case 'Preparing':
    case 'Suspended':
    case 'Restoring':
      return 'warn';
    case 'Error':
      return 'danger';
    default:
      return 'neutral';
  }
}

function overlayTone(overlay: OverlayStatus): BadgeTone {
  switch (overlay) {
    case 'Enabled':
      return 'safe';
    case 'BlockedBySafety':
      return 'danger';
    case 'TemporarilySuspended':
      return 'warn';
    default:
      return 'neutral';
  }
}

function formatMemoryGiB(bytes: number | null): string {
  if (bytes === null) return 'Sensor unavailable';
  const gib = bytes / (1024 * 1024 * 1024);
  return `${gib.toFixed(1)} GiB`;
}

function formatElapsed(startedAtIso: string | null, nowMs: number): string | null {
  if (!startedAtIso) return null;
  const startedMs = Date.parse(startedAtIso);
  if (Number.isNaN(startedMs)) return null;
  const sec = Math.max(0, Math.floor((nowMs - startedMs) / 1000));
  const hrs = Math.floor(sec / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  const rem = sec % 60;
  return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
}

export function CockpitView({
  status,
  games,
  appSettings,
  loading,
  error,
  onRetry,
  onToggleGamingMode,
  onUpdateSettings,
  onSuspend,
  onResume,
  onRespondHybrid,
  onRestorePendingSnapshots,
  onDismissPendingSnapshots,
  onNavigate,
}: CockpitViewProps) {
  const [selectedGameId, setSelectedGameId] = useState<string>('');
  const [submitting, setSubmitting] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [recoveryReports, setRecoveryReports] = useState<RecoveryReportItem[]>([]);
  const [nowMs, setNowMs] = useState(() => Date.now());

  useEffect(() => {
    if (status?.gamingModeState !== 'Active' && status?.gamingModeState !== 'Suspended') {
      return;
    }
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [status?.gamingModeState, status?.sessionStartedAt]);

  const currentState = status?.gamingModeState ?? 'Inactive';
  const isActiveOrRecoverable =
    currentState === 'Active' || currentState === 'Suspended' || currentState === 'Error';

  async function runAction(fn: () => Promise<void>) {
    setSubmitting(true);
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  }

  if (loading && !status) {
    return (
      <section aria-busy="true" className="surface-panel p-6 flex flex-col gap-3">
        <h1 className="m-0 text-xl font-semibold">Cockpit</h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          Checking Windows state and hardware sensors...
        </p>
      </section>
    );
  }

  if (error && !status) {
    return (
      <section role="alert" className="surface-panel p-6 flex flex-col gap-4">
        <h1 className="m-0 text-xl font-semibold">Cockpit</h1>
        <p className="m-0 text-sm" style={{ color: 'var(--status-danger-fg)' }}>
          Unable to read local engine state: {error}
        </p>
        <div>
          <button type="button" onClick={onRetry} className="btn-secondary">
            Retry Inspection
          </button>
        </div>
      </section>
    );
  }

  const metrics = status?.latestMetrics;
  const elapsed = formatElapsed(status?.sessionStartedAt ?? null, nowMs);
  const activeOperatingMode = status?.operatingMode ?? appSettings.operatingMode;
  const isEfficiencyMode = activeOperatingMode === 'Efficiency';
  const cockpitKickerBySkin: Record<string, string> = {
    demon: 'ABYSS // SESSION CORE',
    futuristic: 'CYBER // SESSION CORE',
    ghost: 'GHOST // SESSION CORE',
    pink: 'SAKURA // SESSION CORE',
  };
  const cockpitKicker = cockpitKickerBySkin[appSettings.uiTheme] ?? 'ABYSS // SESSION CORE';
  const cpuText =
    metrics?.cpuUsagePct !== null && metrics?.cpuUsagePct !== undefined
      ? `${metrics.cpuUsagePct.toFixed(1)}%`
      : 'Sensor unavailable';
  const ramPctText =
    metrics?.ramUsagePct !== null && metrics?.ramUsagePct !== undefined
      ? `${metrics.ramUsagePct.toFixed(1)}%`
      : 'Sensor unavailable';
  const ramDetailText =
    metrics?.ramUsedBytes !== undefined && metrics?.ramTotalBytes !== undefined
      ? `${formatMemoryGiB(metrics.ramUsedBytes)} / ${formatMemoryGiB(metrics.ramTotalBytes)}`
      : null;
  const gpuText =
    metrics?.gpuUsagePct !== null && metrics?.gpuUsagePct !== undefined
      ? `${metrics.gpuUsagePct.toFixed(1)}%`
      : 'Sensor unavailable';
  const hasFps = metrics?.fps !== null && metrics?.fps !== undefined;
  const fpsText = hasFps ? `${metrics.fps!.toFixed(0)} FPS` : 'Sensor unavailable';
  const frameTimeText =
    hasFps && metrics!.fps! >= 1
      ? `${(1000 / metrics!.fps!).toFixed(1)} ms frame time`
      : hasFps
        ? 'Idle desktop (0 presents/s)'
        : metrics?.desktopRuntimeAvailable === false
          ? 'Requires desktop runtime'
          : 'Warming up DXGI capture';

  return (
    <>
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <span className="telemetry-kicker block">{cockpitKicker}</span>
          <h1
            className="m-0 font-semibold"
            style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
          >
            Cockpit
          </h1>
        </div>
        <div className="flex flex-wrap items-center gap-3 text-xs font-mono-data" style={{ color: 'var(--text-muted)' }}>
          <span>Activation: {status?.activationMode ?? 'Manual'}</span>
          <span>Hotkey: {status?.globalHotkeyLabel ?? 'Alt+Shift+A'}</span>
        </div>
      </div>

      {/* Conditional Crash Recovery Banner */}
      {status && status.pendingRecoverySnapshots.length > 0 && (
        <div
          role="alert"
          className="surface-panel p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
          style={{
            borderColor: 'var(--accent-text)',
            backgroundColor: 'var(--status-warn-badge-bg)',
            color: 'var(--status-warn-badge-fg)',
          }}
        >
          <div className="flex flex-col gap-1">
            <strong className="text-sm">Recovery needed from previous session</strong>
            <span className="text-xs">
              {status.pendingRecoverySnapshots.length} pending Windows snapshot(s) found in local SQLite.
            </span>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={submitting}
              onClick={() =>
                runAction(async () => {
                  const res = await onRestorePendingSnapshots();
                  setRecoveryReports(res);
                })
              }
              className="btn-primary text-xs"
            >
              Inspect &amp; Restore
            </button>
            <button
              type="button"
              disabled={submitting}
              onClick={() => runAction(onDismissPendingSnapshots)}
              className="btn-secondary text-xs"
            >
              Dismiss &amp; Keep Current
            </button>
          </div>
        </div>
      )}

      {recoveryReports.length > 0 && (
        <div role="status" className="surface-panel p-4 flex flex-col gap-2">
          <strong className="text-sm">Conditional Recovery Results</strong>
          <ul className="list-none m-0 p-0 flex flex-col gap-1 text-xs">
            {recoveryReports.map((rep) => (
              <li key={rep.snapshotId} style={{ color: 'var(--text-secondary)' }}>
                <span className="font-mono-data">{rep.targetSetting}</span>: {rep.outcome} ({rep.detail})
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* Hybrid Game Detection Approval Banner */}
      {status?.pendingHybridGame && (
        <div
          role="region"
          aria-label="Detected game activation prompt"
          className="surface-panel p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
          style={{ borderColor: 'var(--accent-text)' }}
        >
          <div className="flex flex-col gap-1 min-w-0">
            <strong className="text-sm">
              Detected {status.pendingHybridGame.displayName} (PID {status.pendingHybridGame.pid})
            </strong>
            <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
              Safety Tier: {status.pendingHybridGame.safetyTier}. Activate Gaming Mode for this session?
            </span>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={submitting}
              onClick={() =>
                runAction(() => onRespondHybrid(status.pendingHybridGame!.gameId, true))
              }
              className="btn-primary text-xs"
            >
              Approve &amp; Activate
            </button>
            <button
              type="button"
              disabled={submitting}
              onClick={() =>
                runAction(() => onRespondHybrid(status.pendingHybridGame!.gameId, false))
              }
              className="btn-secondary text-xs"
            >
              Ignore Session
            </button>
          </div>
        </div>
      )}

      {/* Primary Focal Point: Active Session & Gaming Mode Strip */}
      <section
        aria-labelledby="session-strip-heading"
        className="telemetry-frame p-5 sm:p-6 flex flex-col gap-5"
      >
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
          <div className="flex flex-col gap-2.5 min-w-0">
            <div className="flex flex-wrap items-center gap-2.5">
              <h2 id="session-strip-heading" className="m-0 text-base font-semibold">
                {isEfficiencyMode ? 'Light Mode Session' : 'Gaming Mode Session'}
              </h2>
              <StatusBadge tone={stateTone(currentState)} label={currentState} />
              {elapsed && (
                <span className="font-mono-data text-xs" style={{ color: 'var(--text-secondary)' }}>
                  Session {elapsed}
                </span>
              )}
            </div>
            <div
              className="flex flex-wrap items-center gap-2"
              role="group"
              aria-label="Operating Mode"
            >
              <button
                type="button"
                aria-pressed={!isEfficiencyMode}
                disabled={submitting}
                onClick={() =>
                  void runAction(() =>
                    onUpdateSettings({ ...appSettings, operatingMode: 'Gaming' })
                  )
                }
                className="min-h-[44px] px-3.5 py-2 border text-xs font-semibold transition-colors"
                style={{
                  borderRadius: 'var(--radius-sm)',
                  borderColor: !isEfficiencyMode ? 'var(--accent-text)' : 'var(--border-control)',
                  backgroundColor: !isEfficiencyMode ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                  color: !isEfficiencyMode ? 'var(--text-primary)' : 'var(--text-secondary)',
                }}
              >
                Gaming Mode
              </button>
              <button
                type="button"
                aria-pressed={isEfficiencyMode}
                disabled={submitting}
                onClick={() =>
                  void runAction(() =>
                    onUpdateSettings({ ...appSettings, operatingMode: 'Efficiency' })
                  )
                }
                className="min-h-[44px] px-3.5 py-2 border text-xs font-semibold transition-colors"
                style={{
                  borderRadius: 'var(--radius-sm)',
                  borderColor: isEfficiencyMode ? 'var(--accent-text)' : 'var(--border-control)',
                  backgroundColor: isEfficiencyMode ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                  color: isEfficiencyMode ? 'var(--text-primary)' : 'var(--text-secondary)',
                }}
              >
                Light Mode (Efficiency)
              </button>
            </div>
            <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
              {isEfficiencyMode
                ? isActiveOrRecoverable
                  ? `Efficiency Scope: ${status?.efficiencyActiveCount ?? 0} running app(s) slowed safely, including active windows. Protected Apps stay untouched.`
                  : 'Switches Windows to Eco power plan and lowers non-protected running apps (including open windows) to Efficiency Mode.'
                : status?.activeGame
                  ? `Active target: ${status.activeGame.displayName} (${status.activeGame.performanceProfile})`
                  : isActiveOrRecoverable
                    ? 'Active target: Manual Focus Session (works without a game running)'
                    : status?.detectedGame
                      ? `Running process detected: ${status.detectedGame.displayName} (PID ${status.detectedGame.pid})`
                      : 'No game required. Activate manually to prioritize any focused app window.'}
            </p>
            {isActiveOrRecoverable && (
              <div className="flex flex-wrap items-center gap-2 text-xs">
                <span style={{ color: 'var(--text-muted)' }}>Active Foreground App:</span>
                {status?.foregroundApp ? (
                  <>
                    <span className="font-mono-data font-medium" style={{ color: 'var(--text-primary)' }}>
                      {status.foregroundApp.displayName}
                    </span>
                    <StatusBadge
                      tone={status.foregroundApp.priorityApplied ? 'safe' : 'warn'}
                      label={status.foregroundApp.priorityStatus}
                    />
                    {status.foregroundApp.priorityApplied && (
                      <button
                        type="button"
                        disabled={submitting}
                        onClick={() => {
                          const proc = status.foregroundApp!.processName.toLowerCase();
                          if (!appSettings.focusExcludedProcesses.includes(proc)) {
                            void runAction(() =>
                              onUpdateSettings({
                                ...appSettings,
                                focusExcludedProcesses: [...appSettings.focusExcludedProcesses, proc],
                              })
                            );
                          }
                        }}
                        className="btn-secondary min-h-[28px] px-2 py-1 text-[11px]"
                      >
                        Exclude App
                      </button>
                    )}
                  </>
                ) : (
                  <span style={{ color: 'var(--text-secondary)' }}>
                    {appSettings.prioritizeForegroundApp
                      ? 'Standby: focus another window to prioritize it'
                      : 'Foreground prioritization paused'}
                  </span>
                )}
              </div>
            )}
            {status?.lastErrorMessage && (
              <p role="alert" className="m-0 text-xs" style={{ color: 'var(--status-danger-fg)' }}>
                {status.lastErrorMessage}
              </p>
            )}
          </div>

          <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
            {!isActiveOrRecoverable && (
              <div className="flex flex-col gap-1 min-w-[230px]">
                <label
                  htmlFor="cockpit-game-select"
                  className="text-xs font-medium"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  Target Profile (Optional Game)
                </label>
                <select
                  id="cockpit-game-select"
                  value={selectedGameId}
                  onChange={(e) => setSelectedGameId(e.target.value)}
                  className="input-control"
                >
                  <option value="">General Focus (No Game)</option>
                  {games.map((g) => (
                    <option key={g.id} value={g.id}>
                      {g.displayName} ({g.safetyTier})
                    </option>
                  ))}
                </select>
              </div>
            )}

            {currentState === 'Active' && (
              <button
                type="button"
                disabled={submitting}
                onClick={() => runAction(onSuspend)}
                className="btn-secondary"
              >
                Pause Session
              </button>
            )}

            {currentState === 'Suspended' && (
              <button
                type="button"
                disabled={submitting}
                onClick={() => runAction(onResume)}
                className="btn-secondary"
              >
                Resume Session
              </button>
            )}

            <button
              type="button"
              onClick={() =>
                runAction(() =>
                  onToggleGamingMode(!isActiveOrRecoverable, selectedGameId || null)
                )
              }
              disabled={submitting}
              className="btn-primary self-end sm:self-auto"
            >
              {isActiveOrRecoverable ? <RestoreIcon /> : <PlayIcon />}
              <span>
                {submitting
                  ? 'Validating...'
                  : isActiveOrRecoverable
                    ? 'Restore System State'
                    : isEfficiencyMode
                      ? 'Activate Light Mode'
                      : 'Activate Gaming Mode'}
              </span>
            </button>
          </div>
        </div>

        {actionError && (
          <p role="alert" className="m-0 text-sm" style={{ color: 'var(--status-danger-fg)' }}>
            {actionError}
          </p>
        )}

        <div
          className="pt-4 grid grid-cols-1 lg:grid-cols-3 gap-x-6 gap-y-3"
          style={{ borderTop: '1px solid var(--border-subtle)' }}
        >
          <div className="flex items-center justify-between gap-3">
            <span
              className="text-sm inline-flex items-center gap-2 whitespace-nowrap"
              style={{ color: 'var(--text-secondary)' }}
            >
              <ShieldIcon />
              <span>Safety Policy</span>
            </span>
            <StatusBadge
              tone={status?.activeSafetyTier === 'Standard' ? 'safe' : 'warn'}
              label={status?.activeSafetyTier ?? 'Standard'}
            />
          </div>
          <div className="flex items-center justify-between gap-3">
            <span className="text-sm whitespace-nowrap" style={{ color: 'var(--text-secondary)' }}>
              Overlay HUD
            </span>
            <StatusBadge
              tone={overlayTone(status?.overlayStatus ?? 'Disabled')}
              label={status?.overlayStatus ?? 'Disabled'}
            />
          </div>
          <div className="flex items-center justify-between gap-3">
            <span className="text-sm whitespace-nowrap" style={{ color: 'var(--text-secondary)' }}>
              Foreground Window
            </span>
            <button
              type="button"
              role="switch"
              aria-checked={appSettings.prioritizeForegroundApp}
              onClick={() =>
                void runAction(() =>
                  onUpdateSettings({
                    ...appSettings,
                    prioritizeForegroundApp: !appSettings.prioritizeForegroundApp,
                  })
                )
              }
              className="btn-secondary min-h-[36px] px-3 text-xs"
            >
              {appSettings.prioritizeForegroundApp ? 'Focus Boost: ON' : 'Focus Boost: OFF'}
            </button>
          </div>
        </div>
      </section>

      {/* Live Hardware Readiness Row */}
      <section aria-labelledby="readiness-heading" className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 id="readiness-heading" className="m-0 text-base font-semibold">
            Hardware Readiness
          </h2>
          {metrics?.desktopRuntimeAvailable === false && (
            <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
              Browser preview active: live Windows sensors run inside Tauri desktop
            </span>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
          <div className="surface-panel p-4 flex flex-col gap-2 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium" style={{ color: 'var(--text-muted)' }}>
                CPU Usage
              </span>
              <span className="telemetry-kicker">CH-01</span>
            </div>
            <span
              className={`font-semibold tabular-metric ${
                metrics?.cpuUsagePct !== null && metrics?.cpuUsagePct !== undefined
                  ? 'text-2xl font-mono-data'
                  : 'text-sm'
              }`}
            >
              {cpuText}
            </span>
            <div
              className="telemetry-meter mt-auto"
              role="progressbar"
              aria-label="CPU usage gauge"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(metrics?.cpuUsagePct ?? 0)}
            >
              <div
                className="telemetry-meter-fill"
                style={{ width: `${Math.max(0, Math.min(100, metrics?.cpuUsagePct ?? 0))}%` }}
              />
            </div>
          </div>

          <div className="surface-panel p-4 flex flex-col gap-2 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium" style={{ color: 'var(--text-muted)' }}>
                RAM Usage
              </span>
              <span className="telemetry-kicker">CH-02</span>
            </div>
            <div className="flex items-baseline gap-2 flex-wrap">
              <span
                className={`font-semibold tabular-metric ${
                  metrics?.ramUsagePct !== null && metrics?.ramUsagePct !== undefined
                    ? 'text-2xl font-mono-data'
                    : 'text-sm'
                }`}
              >
                {ramPctText}
              </span>
              {ramDetailText && (
                <span className="text-xs font-mono-data" style={{ color: 'var(--text-muted)' }}>
                  ({ramDetailText})
                </span>
              )}
            </div>
            <div
              className="telemetry-meter mt-auto"
              role="progressbar"
              aria-label="RAM usage gauge"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(metrics?.ramUsagePct ?? 0)}
            >
              <div
                className="telemetry-meter-fill"
                style={{
                  width: `${Math.max(0, Math.min(100, metrics?.ramUsagePct ?? 0))}%`,
                  backgroundColor: 'var(--status-safe-fg)',
                }}
              />
            </div>
          </div>

          <div className="surface-panel p-4 flex flex-col gap-2 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium" style={{ color: 'var(--text-muted)' }}>
                GPU Usage
              </span>
              <span className="telemetry-kicker">CH-03</span>
            </div>
            <span
              className={`font-semibold tabular-metric ${
                metrics?.gpuUsagePct !== null && metrics?.gpuUsagePct !== undefined
                  ? 'text-2xl font-mono-data'
                  : 'text-sm'
              }`}
            >
              {gpuText}
            </span>
            <div
              className="telemetry-meter mt-auto"
              role="progressbar"
              aria-label="GPU usage gauge"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(metrics?.gpuUsagePct ?? 0)}
            >
              <div
                className="telemetry-meter-fill"
                style={{ width: `${Math.max(0, Math.min(100, metrics?.gpuUsagePct ?? 0))}%` }}
              />
            </div>
          </div>

          <div className="surface-panel p-4 flex flex-col gap-2 min-w-0">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium" style={{ color: 'var(--text-muted)' }}>
                Live FPS
              </span>
              <span className="telemetry-kicker">CH-04</span>
            </div>
            <div className="flex items-baseline gap-2 flex-wrap">
              <span
                className={`font-semibold tabular-metric ${
                  hasFps ? 'text-2xl font-mono-data' : 'text-sm'
                }`}
              >
                {fpsText}
              </span>
              <span className="text-xs font-mono-data" style={{ color: 'var(--text-muted)' }}>
                {frameTimeText}
              </span>
            </div>
            <div className="mt-auto flex items-center justify-between gap-2 pt-1">
              <span className="text-[11px] truncate" style={{ color: 'var(--text-muted)' }}>
                {metrics?.fpsSource ?? 'DXGI Display Capture'}
              </span>
              <button
                type="button"
                onClick={() => onNavigate('monitor')}
                className="btn-secondary min-h-[30px] px-2.5 py-1 text-[11px] shrink-0"
              >
                FPS Graph
              </button>
            </div>
          </div>
        </div>
      </section>

      {/* Quick Operational Summary */}
      <section aria-labelledby="summary-heading" className="surface-panel p-5 flex flex-col gap-3">
        <h2 id="summary-heading" className="m-0 text-base font-semibold">
          Operational Summary
        </h2>
        <div className="flex flex-col divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
          <div className="py-2.5 flex items-center justify-between gap-3">
            <span className="text-sm" style={{ color: 'var(--text-secondary)' }}>
              Focus / Windows Do Not Disturb
            </span>
            <span className="text-sm font-medium">
              {status?.focusDndEnabled ? 'Enabled for sessions' : 'Disabled'}
            </span>
          </div>
          <div className="py-2.5 flex items-center justify-between gap-3">
            <span className="text-sm" style={{ color: 'var(--text-secondary)' }}>
              Protected Apps Whitelist
            </span>
            <span className="text-sm font-medium tabular-metric">
              {status?.protectedAppsCount ?? 4} protected
            </span>
          </div>
          <div className="py-2.5 flex items-center justify-between gap-3">
            <span className="text-sm" style={{ color: 'var(--text-secondary)' }}>
              Background App Candidates ({status?.backgroundCandidatesCount ?? 0} recommended)
            </span>
            <button
              type="button"
              onClick={() => onNavigate('gaming-mode')}
              className="btn-secondary text-xs"
            >
              Review Background Apps
            </button>
          </div>
        </div>
      </section>
    </>
  );
}
