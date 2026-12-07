import { useState } from 'react';
import { ModalDialog } from '../components/ModalDialog';
import { StatusBadge } from '../components/StatusBadge';
import type {
  ActivationMode,
  AppSettings,
  AuditLogEntry,
  DatabaseHealthReport,
  PerformanceProfile,
  SafetyPolicySummary,
  UiThemePreset,
} from '../types/achlys';

const THEME_OPTIONS: {
  id: UiThemePreset;
  name: string;
  desc: string;
  swatches: [string, string, string];
}[] = [
  {
    id: 'demon',
    name: 'Abyssal Demon',
    desc: 'Obsidian void surfaces with crimson ember accents.',
    swatches: ['#090608', '#130D11', '#C41838'],
  },
  {
    id: 'futuristic',
    name: 'Futuristic',
    desc: 'Aerospace slate telemetry with precision cyber cyan.',
    swatches: ['#0B0E14', '#121720', '#22D3EE'],
  },
  {
    id: 'ghost',
    name: 'Ghost',
    desc: 'Spectral fog slate paired with icy frost highlights.',
    swatches: ['#0B0F13', '#12181E', '#5EEAD4'],
  },
  {
    id: 'pink',
    name: 'Sakura Pink',
    desc: 'Velvet berry dark surfaces with gentle rose highlights (easy on the eyes).',
    swatches: ['#160B12', '#21111B', '#EC4899'],
  },
];

interface SettingsViewProps {
  settings: AppSettings;
  dbHealth: DatabaseHealthReport | null;
  safetyPolicies: SafetyPolicySummary[];
  auditLogs: AuditLogEntry[];
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onToggleTheme: () => void;
  onSelectUiTheme: (skin: UiThemePreset) => void;
  onBackupDatabase: () => Promise<string>;
  onCompactDatabase: () => Promise<DatabaseHealthReport>;
  onRefreshHealth: () => Promise<void>;
  onResetConfiguration: () => Promise<void>;
}

export function SettingsView({
  settings,
  dbHealth,
  safetyPolicies,
  auditLogs,
  onUpdateSettings,
  onToggleTheme,
  onSelectUiTheme,
  onBackupDatabase,
  onCompactDatabase,
  onRefreshHealth,
  onResetConfiguration,
}: SettingsViewProps) {
  const [backupMessage, setBackupMessage] = useState<string | null>(null);
  const [resetModalOpen, setResetModalOpen] = useState(false);
  const [working, setWorking] = useState(false);

  async function handleCompact() {
    setWorking(true);
    setBackupMessage(null);
    try {
      const report = await onCompactDatabase();
      const kib = (report.dbSizeBytes / 1024).toFixed(1);
      setBackupMessage(`Compacted settings-only database: ${kib} KiB.`);
    } catch (err) {
      setBackupMessage(`Compact failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setWorking(false);
    }
  }

  async function handleBackup() {
    setWorking(true);
    setBackupMessage(null);
    try {
      const path = await onBackupDatabase();
      setBackupMessage(`Backup saved: ${path}`);
    } catch (err) {
      setBackupMessage(`Backup failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setWorking(false);
    }
  }

  async function handleConfirmReset() {
    setWorking(true);
    try {
      await onResetConfiguration();
      setResetModalOpen(false);
      setBackupMessage('Configuration reset to defaults with pre-reset backup.');
    } finally {
      setWorking(false);
    }
  }

  return (
    <>
      <div>
        <span className="telemetry-kicker block">SANCTUM // SYSTEM ARCHIVE</span>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Settings
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          Startup defaults, theme polarity, local SQLite maintenance, and transparent audit logs.
        </p>
      </div>

      {/* Startup & Appearance */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section aria-labelledby="startup-heading" className="telemetry-frame p-5 flex flex-col gap-4">
          <h2 id="startup-heading" className="m-0 text-base font-semibold">
            Startup &amp; Defaults
          </h2>

          <div className="flex items-center justify-between gap-3">
            <span className="text-sm">Launch on Windows startup</span>
            <button
              type="button"
              role="switch"
              aria-checked={settings.launchOnStartup}
              onClick={() =>
                onUpdateSettings({ ...settings, launchOnStartup: !settings.launchOnStartup })
              }
              className="btn-secondary min-h-[44px] px-4"
            >
              {settings.launchOnStartup ? 'Enabled' : 'Disabled'}
            </button>
          </div>

          <div className="flex items-center justify-between gap-3">
            <span className="text-sm">Minimize to System Tray on close</span>
            <button
              type="button"
              role="switch"
              aria-checked={settings.minimizeToTray}
              onClick={() =>
                onUpdateSettings({ ...settings, minimizeToTray: !settings.minimizeToTray })
              }
              className="btn-secondary min-h-[44px] px-4"
            >
              {settings.minimizeToTray ? 'Tray Enabled' : 'Close App'}
            </button>
          </div>

          <div className="flex items-center justify-between gap-3">
            <span className="text-sm">Global toggle hotkey (Alt+Shift+A)</span>
            <button
              type="button"
              role="switch"
              aria-checked={settings.globalHotkeyEnabled}
              onClick={() =>
                onUpdateSettings({
                  ...settings,
                  globalHotkeyEnabled: !settings.globalHotkeyEnabled,
                })
              }
              className="btn-secondary min-h-[44px] px-4"
            >
              {settings.globalHotkeyEnabled ? 'Hotkey: ON' : 'Hotkey: OFF'}
            </button>
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="settings-default-profile" className="text-xs font-medium">
              Default Performance Profile
            </label>
            <select
              id="settings-default-profile"
              value={settings.defaultPerformanceProfile}
              onChange={(e) =>
                onUpdateSettings({
                  ...settings,
                  defaultPerformanceProfile: e.target.value as PerformanceProfile,
                })
              }
              className="input-control"
            >
              <option value="Eco">Eco Mode</option>
              <option value="Balanced">Balanced Mode</option>
              <option value="Performance">Performance Mode</option>
            </select>
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="settings-default-activation" className="text-xs font-medium">
              Default Activation Mode
            </label>
            <select
              id="settings-default-activation"
              value={settings.defaultActivationMode}
              onChange={(e) =>
                onUpdateSettings({
                  ...settings,
                  defaultActivationMode: e.target.value as ActivationMode,
                })
              }
              className="input-control"
            >
              <option value="Manual">Manual</option>
              <option value="Automatic">Automatic</option>
              <option value="Hybrid">Hybrid</option>
            </select>
          </div>
        </section>

        <section aria-labelledby="appearance-heading" className="surface-panel p-5 flex flex-col gap-4">
          <h2 id="appearance-heading" className="m-0 text-base font-semibold">
            Appearance &amp; Sampling
          </h2>

          <div className="flex flex-col gap-2">
            <span className="text-sm font-medium">UI Visual Theme</span>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5" role="group" aria-label="UI Visual Theme presets">
              {THEME_OPTIONS.map((item) => {
                const selected = settings.uiTheme === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={selected}
                    onClick={() => onSelectUiTheme(item.id)}
                    className="p-3 border text-left flex flex-col gap-1.5"
                    style={{
                      borderRadius: 'var(--radius-sm)',
                      borderColor: selected ? 'var(--accent-text)' : 'var(--border-control)',
                      backgroundColor: selected ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                      color: 'var(--text-primary)',
                    }}
                  >
                    <div className="flex items-center justify-between gap-2 w-full">
                      <span className="text-sm font-semibold">{item.name}</span>
                      <span className="inline-flex items-center gap-1" aria-hidden="true">
                        {item.swatches.map((hex) => (
                          <span
                            key={hex}
                            className="w-3 h-3 rounded-xs border"
                            style={{ backgroundColor: hex, borderColor: 'var(--border-subtle)' }}
                          />
                        ))}
                      </span>
                    </div>
                    <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                      {item.desc}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex items-center justify-between gap-3">
            <div className="flex flex-col gap-0.5">
              <span className="text-sm font-medium">Color Polarity (Light / Dark)</span>
              <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                Current mode: {settings.theme === 'dark' ? 'Dark Mode' : 'Light Mode'}
              </span>
            </div>
            <button type="button" onClick={onToggleTheme} className="btn-secondary min-h-[44px]">
              Switch to {settings.theme === 'dark' ? 'Light' : 'Dark'}
            </button>
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="settings-refresh-interval" className="text-xs font-medium">
              UI Monitoring Refresh Interval (In-Memory)
            </label>
            <select
              id="settings-refresh-interval"
              value={settings.refreshIntervalMs}
              onChange={(e) =>
                onUpdateSettings({
                  ...settings,
                  refreshIntervalMs: Number(e.target.value),
                })
              }
              className="input-control"
            >
              <option value={1000}>1000 ms (1s)</option>
              <option value={2000}>2000 ms (2s)</option>
              <option value={5000}>5000 ms (5s)</option>
            </select>
          </div>

          <div className="flex items-center justify-between gap-3">
            <span className="text-sm">Confirm before closing background apps</span>
            <button
              type="button"
              role="switch"
              aria-checked={settings.confirmBeforeCloseApps}
              onClick={() =>
                onUpdateSettings({
                  ...settings,
                  confirmBeforeCloseApps: !settings.confirmBeforeCloseApps,
                })
              }
              className="btn-secondary min-h-[44px] px-4"
            >
              {settings.confirmBeforeCloseApps ? 'Required' : 'Bypassed'}
            </button>
          </div>
        </section>
      </div>

      {/* Adaptive Safety Policies Reference */}
      <section aria-labelledby="safety-ref-heading" className="surface-panel p-5 flex flex-col gap-3">
        <h2 id="safety-ref-heading" className="m-0 text-base font-semibold">
          Adaptive Safety Policies (Read-Only Backend Rules)
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          {safetyPolicies.map((policy) => (
            <div
              key={policy.tier}
              className="p-3.5 border flex flex-col gap-2"
              style={{ borderRadius: 'var(--radius-sm)', borderColor: 'var(--border-subtle)' }}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-sm font-semibold">{policy.tier}</span>
                <StatusBadge
                  tone={policy.allowsOsOptimizations ? 'safe' : 'warn'}
                  label={policy.allowsOsOptimizations ? 'Validated OS Ops' : 'Read-Only'}
                />
              </div>
              <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
                {policy.description}
              </p>
            </div>
          ))}
        </div>
      </section>

      {/* Local Database & Storage */}
      <section aria-labelledby="db-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 id="db-heading" className="m-0 text-base font-semibold">
            Local SQLite Database
          </h2>
          {dbHealth && (
            <StatusBadge
              tone={dbHealth.integrityOk ? 'safe' : 'danger'}
              label={dbHealth.integrityOk ? 'Integrity OK' : 'Integrity Issue'}
            />
          )}
        </div>

        <div className="flex flex-col gap-1 text-xs" style={{ color: 'var(--text-secondary)' }}>
          <span>
            Storage Path:{' '}
            <code className="font-mono-data">{dbHealth?.dbPath ?? '%LOCALAPPDATA%\\AchlysMode\\data\\achlys.db'}</code>
          </span>
          {dbHealth && (
            <span>
              Schema v{dbHealth.schemaVersion} | {(dbHealth.dbSizeBytes / 1024).toFixed(1)} KiB
              {' '}(Settings-only store; session history kept in memory | {dbHealth.integrityMessage})
            </span>
          )}
          {dbHealth?.recoveryNotice && (
            <span style={{ color: 'var(--status-warn-badge-fg)' }}>{dbHealth.recoveryNotice}</span>
          )}
        </div>

        <div className="flex flex-wrap gap-2.5">
          <button type="button" onClick={handleCompact} disabled={working} className="btn-secondary">
            Compact Database
          </button>
          <button type="button" onClick={handleBackup} disabled={working} className="btn-secondary">
            Backup Database
          </button>
          <button type="button" onClick={onRefreshHealth} disabled={working} className="btn-secondary">
            Verify Integrity
          </button>
          <button
            type="button"
            onClick={() => setResetModalOpen(true)}
            disabled={working}
            className="btn-danger-outline"
          >
            Reset Configuration
          </button>
        </div>

        {backupMessage && (
          <p role="status" className="m-0 text-xs" style={{ color: 'var(--status-safe-fg)' }}>
            {backupMessage}
          </p>
        )}
      </section>

      {/* Audit Logs & Diagnostics */}
      <section aria-labelledby="audit-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 id="audit-heading" className="m-0 text-base font-semibold">
              Audit Logs &amp; Diagnostics
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Achlys Mode v1.0.0-rc.1 (Release Candidate)
            </p>
          </div>
          <div className="flex items-center gap-2">
            <label htmlFor="log-level-select" className="text-xs font-medium">
              Tracing Level
            </label>
            <select
              id="log-level-select"
              value={settings.logLevel}
              onChange={(e) => onUpdateSettings({ ...settings, logLevel: e.target.value })}
              className="input-control w-auto"
            >
              <option value="error">error</option>
              <option value="warn">warn</option>
              <option value="info">info</option>
              <option value="debug">debug</option>
            </select>
          </div>
        </div>

        {auditLogs.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No system changes recorded yet.
          </p>
        ) : (
          <div className="table-wrapper" tabIndex={0} role="region" aria-label="Audit log entries">
            <table className="responsive-table">
              <thead>
                <tr>
                  <th scope="col">Timestamp</th>
                  <th scope="col">Module</th>
                  <th scope="col">Action</th>
                  <th scope="col">Target</th>
                  <th scope="col">Outcome</th>
                </tr>
              </thead>
              <tbody>
                {auditLogs.map((entry) => (
                  <tr key={entry.id}>
                    <th scope="row" className="font-mono-data text-xs font-normal">
                      {entry.timestamp}
                    </th>
                    <td data-label="Module" className="text-xs font-medium">
                      {entry.module}
                    </td>
                    <td data-label="Action" className="text-xs">
                      {entry.action}
                    </td>
                    <td data-label="Target" className="font-mono-data text-xs break-all">
                      {entry.target}
                    </td>
                    <td data-label="Outcome" className="text-xs">
                      {entry.outcome}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {/* Two-Step Reset Confirmation Dialog */}
      <ModalDialog
        open={resetModalOpen}
        title="Reset Configuration?"
        onClose={() => setResetModalOpen(false)}
      >
        <div className="flex flex-col gap-4">
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            This restores App Settings, Overlay Settings, and user-added Protected Apps back to
            defaults after creating a local SQLite backup. Registered games remain untouched.
          </p>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              autoFocus
              onClick={() => setResetModalOpen(false)}
              className="btn-secondary"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={handleConfirmReset}
              disabled={working}
              className="btn-danger-outline"
            >
              {working ? 'Resetting...' : 'Confirm Reset'}
            </button>
          </div>
        </div>
      </ModalDialog>
    </>
  );
}
