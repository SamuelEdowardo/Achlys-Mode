import { useState } from 'react';
import { StatusBadge } from '../components/StatusBadge';
import type {
  ActivationMode,
  AppSettings,
  PerformanceProfile,
  ProtectedApp,
  SystemSnapshot,
} from '../types/achlys';

interface GamingModeViewProps {
  settings: AppSettings;
  protectedApps: ProtectedApp[];
  snapshots: SystemSnapshot[];
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onAddProtectedApp: (processName: string, displayName: string) => Promise<void>;
  onRemoveProtectedApp: (id: string) => Promise<void>;
}

const ACTIVATION_MODES: { value: ActivationMode; label: string; hint: string }[] = [
  { value: 'Manual', label: 'Manual', hint: 'Activate and restore only when you trigger it.' },
  {
    value: 'Automatic',
    label: 'Automatic',
    hint: 'Reserved for Phase 2 game detection triggers.',
  },
  {
    value: 'Hybrid',
    label: 'Hybrid',
    hint: 'Prompt before applying optimizations on game launch.',
  },
];

const PERFORMANCE_PROFILES: { value: PerformanceProfile; label: string }[] = [
  { value: 'Eco', label: 'Eco Mode' },
  { value: 'Balanced', label: 'Balanced Mode' },
  { value: 'Performance', label: 'Performance Mode' },
];

export function GamingModeView({
  settings,
  protectedApps,
  snapshots,
  onUpdateSettings,
  onAddProtectedApp,
  onRemoveProtectedApp,
}: GamingModeViewProps) {
  const [procName, setProcName] = useState('');
  const [appDisplayName, setAppDisplayName] = useState('');
  const [appError, setAppError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function handleAddApp(event: React.FormEvent) {
    event.preventDefault();
    setAppError(null);
    if (!procName.trim() || !appDisplayName.trim()) {
      setAppError('Process name (e.g. teamviewer.exe) and display name are required.');
      return;
    }
    setSaving(true);
    try {
      await onAddProtectedApp(procName.trim(), appDisplayName.trim());
      setProcName('');
      setAppDisplayName('');
    } catch (err) {
      setAppError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <div>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Gaming Mode
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          Configure session activation behavior, Focus exemptions, and Protected Apps.
        </p>
      </div>

      {/* Activation & Profile Panel */}
      <section aria-labelledby="activation-heading" className="surface-panel p-5 flex flex-col gap-5">
        <h2 id="activation-heading" className="m-0 text-base font-semibold">
          Activation &amp; Performance Profile
        </h2>

        <fieldset className="border-0 m-0 p-0 flex flex-col gap-2">
          <legend className="text-xs font-semibold mb-1" style={{ color: 'var(--text-secondary)' }}>
            Activation Mode
          </legend>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            {ACTIVATION_MODES.map((mode) => {
              const checked = settings.defaultActivationMode === mode.value;
              return (
                <label
                  key={mode.value}
                  className="p-3 border flex items-start gap-2.5"
                  style={{
                    borderRadius: 'var(--radius-sm)',
                    borderColor: checked ? 'var(--accent-text)' : 'var(--border-control)',
                    backgroundColor: checked ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                  }}
                >
                  <input
                    type="radio"
                    name="activation-mode"
                    checked={checked}
                    onChange={() =>
                      onUpdateSettings({ ...settings, defaultActivationMode: mode.value })
                    }
                    className="mt-1"
                  />
                  <span className="flex flex-col gap-0.5">
                    <span className="text-sm font-medium">{mode.label}</span>
                    <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
                      {mode.hint}
                    </span>
                  </span>
                </label>
              );
            })}
          </div>
        </fieldset>

        <fieldset className="border-0 m-0 p-0 flex flex-col gap-2">
          <legend className="text-xs font-semibold mb-1" style={{ color: 'var(--text-secondary)' }}>
            Performance Profile
          </legend>
          <div className="flex flex-wrap gap-3">
            {PERFORMANCE_PROFILES.map((profile) => {
              const checked = settings.defaultPerformanceProfile === profile.value;
              return (
                <label
                  key={profile.value}
                  className="min-h-[44px] px-3.5 py-2 border inline-flex items-center gap-2"
                  style={{
                    borderRadius: 'var(--radius-sm)',
                    borderColor: checked ? 'var(--accent-text)' : 'var(--border-control)',
                    backgroundColor: checked ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                  }}
                >
                  <input
                    type="radio"
                    name="performance-profile"
                    checked={checked}
                    onChange={() =>
                      onUpdateSettings({ ...settings, defaultPerformanceProfile: profile.value })
                    }
                  />
                  <span className="text-sm font-medium">{profile.label}</span>
                </label>
              );
            })}
          </div>
          <p className="m-0 text-xs" style={{ color: 'var(--text-muted)' }}>
            Power plan changes prioritize responsiveness or battery efficiency; FPS gains depend on
            hardware and are not guaranteed.
          </p>
        </fieldset>
      </section>

      {/* Focus & DND Control */}
      <section aria-labelledby="focus-heading" className="surface-panel p-5 flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 id="focus-heading" className="m-0 text-base font-semibold">
              Focus &amp; Windows Do Not Disturb
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Suppresses non-essential notifications during active sessions without modifying Discord.
            </p>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.focusDndEnabled}
            onClick={() =>
              onUpdateSettings({ ...settings, focusDndEnabled: !settings.focusDndEnabled })
            }
            className="btn-secondary min-h-[44px] px-4"
          >
            {settings.focusDndEnabled ? 'Focus DND: ON' : 'Focus DND: OFF'}
          </button>
        </div>
      </section>

      {/* Protected Apps Whitelist */}
      <section aria-labelledby="protected-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div>
          <h2 id="protected-heading" className="m-0 text-base font-semibold">
            Protected Apps Whitelist
          </h2>
          <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
            Protected applications are never closed automatically, throttled aggressively, or altered without consent.
          </p>
        </div>

        <form onSubmit={handleAddApp} className="grid grid-cols-1 sm:grid-cols-3 gap-3 items-end" noValidate>
          <div className="flex flex-col gap-1">
            <label htmlFor="protected-display-input" className="text-xs font-medium">
              Application Name
            </label>
            <input
              id="protected-display-input"
              type="text"
              value={appDisplayName}
              onChange={(e) => setAppDisplayName(e.target.value)}
              placeholder="e.g. TeamSpeak"
              className="input-control"
            />
          </div>
          <div className="flex flex-col gap-1">
            <label htmlFor="protected-proc-input" className="text-xs font-medium">
              Process Executable
            </label>
            <input
              id="protected-proc-input"
              type="text"
              value={procName}
              onChange={(e) => setProcName(e.target.value)}
              placeholder="e.g. ts3client_win64.exe"
              className="input-control font-mono-data"
            />
          </div>
          <button type="submit" disabled={saving} className="btn-secondary">
            {saving ? 'Adding...' : 'Add App'}
          </button>
        </form>

        {appError && (
          <p role="alert" className="m-0 text-sm" style={{ color: 'var(--status-danger-fg)' }}>
            {appError}
          </p>
        )}

        <div className="table-wrapper" tabIndex={0} role="region" aria-label="Protected apps list">
          <table className="responsive-table">
            <thead>
              <tr>
                <th scope="col">Application</th>
                <th scope="col">Process Name</th>
                <th scope="col">Protection Status</th>
                <th scope="col">Action</th>
              </tr>
            </thead>
            <tbody>
              {protectedApps.map((app) => (
                <tr key={app.id}>
                  <th scope="row" className="font-medium">
                    {app.displayName}
                  </th>
                  <td data-label="Process Name" className="font-mono-data text-xs">
                    {app.processName}
                  </td>
                  <td data-label="Protection Status">
                    <StatusBadge
                      tone="safe"
                      label={app.isSystemDefault ? 'Protected (System Default)' : 'Protected (User)'}
                    />
                  </td>
                  <td data-label="Action">
                    {app.isSystemDefault ? (
                      <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
                        Protected (Read-Only)
                      </span>
                    ) : (
                      <button
                        type="button"
                        onClick={() => onRemoveProtectedApp(app.id)}
                        className="btn-danger-outline text-xs min-h-[44px] px-3"
                      >
                        Remove
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* Background Apps & Snapshot Inspector */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section aria-labelledby="bg-inspector-heading" className="surface-panel p-5 flex flex-col gap-2">
          <h2 id="bg-inspector-heading" className="m-0 text-base font-semibold">
            Background App Optimization Inspector
          </h2>
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No background optimization candidates found in Phase 1 Foundation. Live process
            classification across the 5 safety categories activates in Phase 3.
          </p>
        </section>

        <section aria-labelledby="snapshots-heading" className="surface-panel p-5 flex flex-col gap-2">
          <h2 id="snapshots-heading" className="m-0 text-base font-semibold">
            Auto Restore &amp; Active Snapshots
          </h2>
          {snapshots.length === 0 ? (
            <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
              No active OS modification snapshots stored. System settings remain at baseline.
            </p>
          ) : (
            <ul className="list-none m-0 p-0 flex flex-col gap-2">
              {snapshots.map((snap) => (
                <li
                  key={snap.id}
                  className="p-2.5 text-xs flex justify-between gap-2 border"
                  style={{ borderRadius: 'var(--radius-sm)', borderColor: 'var(--border-subtle)' }}
                >
                  <span className="font-mono-data">{snap.targetSetting}</span>
                  <span>{snap.status}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
    </>
  );
}
