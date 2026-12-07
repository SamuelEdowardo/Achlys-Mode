import { useState } from 'react';
import { ModalDialog } from '../components/ModalDialog';
import { StatusBadge, type BadgeTone } from '../components/StatusBadge';
import { isTauriRuntime } from '../lib/tauriBridge';
import type {
  ActivationMode,
  AppCategory,
  AppSettings,
  BackgroundProcessItem,
  GracefulCloseOutcome,
  OperatingMode,
  PerformanceProfile,
  ProtectedApp,
  RecoveryReportItem,
  SystemSnapshot,
} from '../types/achlys';

const OPERATING_MODES: { value: OperatingMode; label: string; hint: string }[] = [
  {
    value: 'Gaming',
    label: 'Gaming Mode',
    hint: 'Applies your Performance Profile power plan and promotes active foreground apps to AboveNormal.',
  },
  {
    value: 'Efficiency',
    label: 'Light Mode (Efficiency)',
    hint: 'Applies Windows Eco power plan and lowers eligible open & background apps via EcoQoS (Protected Apps stay untouched).',
  },
];

interface GamingModeViewProps {
  settings: AppSettings;
  protectedApps: ProtectedApp[];
  snapshots: SystemSnapshot[];
  backgroundProcesses: BackgroundProcessItem[];
  scanningProcesses: boolean;
  onScanProcesses: () => Promise<void>;
  onRequestGracefulClose: (pid: number) => Promise<GracefulCloseOutcome>;
  onRestoreSnapshots: () => Promise<RecoveryReportItem[]>;
  onDismissSnapshots: () => Promise<void>;
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onAddProtectedApp: (processName: string, displayName: string) => Promise<void>;
  onRemoveProtectedApp: (id: string) => Promise<void>;
}

const ACTIVATION_MODES: { value: ActivationMode; label: string; hint: string }[] = [
  {
    value: 'Manual',
    label: 'Manual',
    hint: 'Activate manually anytime, even without a game open, to optimize focused apps and power.',
  },
  {
    value: 'Automatic',
    label: 'Automatic',
    hint: 'Automatically activates on registered game detection and also allows manual activation.',
  },
  {
    value: 'Hybrid',
    label: 'Hybrid',
    hint: 'Prompts for approval on registered games while supporting manual focus sessions anytime.',
  },
];

const PERFORMANCE_PROFILES: { value: PerformanceProfile; label: string }[] = [
  { value: 'Eco', label: 'Eco Mode' },
  { value: 'Balanced', label: 'Balanced Mode' },
  { value: 'Performance', label: 'Performance Mode' },
];

const CATEGORY_LABELS: Record<AppCategory, string> = {
  ProtectedApps: 'Protected Apps',
  EssentialSystem: 'Essential System',
  LowPriority: 'Low Priority',
  BackgroundApps: 'Background Apps',
  UnknownApps: 'Unknown Apps',
};

function categoryTone(category: AppCategory): BadgeTone {
  switch (category) {
    case 'ProtectedApps':
    case 'EssentialSystem':
      return 'safe';
    case 'LowPriority':
    case 'BackgroundApps':
      return 'warn';
    default:
      return 'neutral';
  }
}

export function GamingModeView({
  settings,
  protectedApps,
  snapshots,
  backgroundProcesses,
  scanningProcesses,
  onScanProcesses,
  onRequestGracefulClose,
  onRestoreSnapshots,
  onDismissSnapshots,
  onUpdateSettings,
  onAddProtectedApp,
  onRemoveProtectedApp,
}: GamingModeViewProps) {
  const [procName, setProcName] = useState('');
  const [appDisplayName, setAppDisplayName] = useState('');
  const [appError, setAppError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const [categoryFilter, setCategoryFilter] = useState<'ALL' | AppCategory>('ALL');
  const [confirmTarget, setConfirmTarget] = useState<BackgroundProcessItem | null>(null);
  const [bgFeedback, setBgFeedback] = useState<string | null>(null);
  const [closingPid, setClosingPid] = useState<number | null>(null);
  const [excludeInput, setExcludeInput] = useState('');

  const filteredProcesses = backgroundProcesses.filter((item) =>
    categoryFilter === 'ALL' ? true : item.category === categoryFilter
  );

  async function handleAddApp(event: React.FormEvent) {
    event.preventDefault();
    setAppError(null);
    if (!procName.trim() || !appDisplayName.trim()) {
      setAppError('Process name (e.g. ts3client_win64.exe) and display name are required.');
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

  async function executeGracefulClose(proc: BackgroundProcessItem) {
    setClosingPid(proc.pid);
    setBgFeedback(null);
    try {
      const outcome = await onRequestGracefulClose(proc.pid);
      setBgFeedback(outcome.message);
      setConfirmTarget(null);
    } catch (err) {
      setBgFeedback(err instanceof Error ? err.message : String(err));
      setConfirmTarget(null);
    } finally {
      setClosingPid(null);
    }
  }

  return (
    <>
      <div>
        <span className="telemetry-kicker block">DAEMON // SAFETY POLICIES</span>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Gaming Mode
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          Configure session activation behavior, Focus exemptions, background inspection, and Protected Apps.
        </p>
      </div>

      {/* Activation & Profile Panel */}
      <section aria-labelledby="activation-heading" className="telemetry-frame p-5 flex flex-col gap-5">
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
            Operating Mode
          </legend>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {OPERATING_MODES.map((op) => {
              const checked = settings.operatingMode === op.value;
              return (
                <label
                  key={op.value}
                  className="p-3 border flex items-start gap-2.5"
                  style={{
                    borderRadius: 'var(--radius-sm)',
                    borderColor: checked ? 'var(--accent-text)' : 'var(--border-control)',
                    backgroundColor: checked ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                  }}
                >
                  <input
                    type="radio"
                    name="operating-mode"
                    checked={checked}
                    onChange={() => onUpdateSettings({ ...settings, operatingMode: op.value })}
                    className="mt-1"
                  />
                  <span className="flex flex-col gap-0.5">
                    <span className="text-sm font-medium">{op.label}</span>
                    <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
                      {op.hint}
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

      {/* Focus, DND & Foreground App Priority Control */}
      <section aria-labelledby="focus-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 id="focus-heading" className="m-0 text-base font-semibold">
              Focus &amp; Windows Do Not Disturb
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Suppresses non-essential Windows toast notifications during Standard sessions without modifying Discord.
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

        <div
          className="pt-4 flex flex-wrap items-center justify-between gap-3"
          style={{ borderTop: '1px solid var(--border-subtle)' }}
        >
          <div className="max-w-2xl">
            <h3 className="m-0 text-sm font-semibold">Prioritize Active Foreground Window</h3>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              When Achlys Mode is Active (even with no game open), grants reversible AboveNormal CPU priority to the focused window, skipping Protected Apps, Essential System processes, and Competitive anti-cheat titles.
            </p>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.prioritizeForegroundApp}
            onClick={() =>
              onUpdateSettings({
                ...settings,
                prioritizeForegroundApp: !settings.prioritizeForegroundApp,
              })
            }
            className="btn-secondary min-h-[44px] px-4"
          >
            {settings.prioritizeForegroundApp
              ? 'Foreground Priority: ON'
              : 'Foreground Priority: OFF'}
          </button>
        </div>

        <div
          className="pt-4 flex flex-col gap-3"
          style={{ borderTop: '1px solid var(--border-subtle)' }}
        >
          <div>
            <h3 className="m-0 text-sm font-semibold">Foreground Focus Exclusions</h3>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Processes listed here remain at default Windows priority even when Focus Boost is active.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <label htmlFor="focus-exclude-input" className="visually-hidden">
              Process name to exclude from foreground boost
            </label>
            <input
              id="focus-exclude-input"
              type="text"
              value={excludeInput}
              onChange={(e) => setExcludeInput(e.target.value)}
              placeholder="e.g. chrome.exe"
              className="input-control max-w-xs"
            />
            <button
              type="button"
              onClick={() => {
                const clean = excludeInput.trim().toLowerCase();
                if (!clean) return;
                if (!settings.focusExcludedProcesses.includes(clean)) {
                  void onUpdateSettings({
                    ...settings,
                    focusExcludedProcesses: [...settings.focusExcludedProcesses, clean],
                  });
                }
                setExcludeInput('');
              }}
              className="btn-secondary"
            >
              Add Exclusion
            </button>
          </div>
          {settings.focusExcludedProcesses.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {settings.focusExcludedProcesses.map((proc) => (
                <button
                  key={proc}
                  type="button"
                  onClick={() =>
                    void onUpdateSettings({
                      ...settings,
                      focusExcludedProcesses: settings.focusExcludedProcesses.filter(
                        (p) => p !== proc
                      ),
                    })
                  }
                  className="btn-secondary min-h-[32px] px-2.5 py-1 text-xs font-mono-data"
                  title={`Remove ${proc} exclusion`}
                >
                  <span>{proc}</span>
                  <span style={{ color: 'var(--accent-text)' }}>x</span>
                </button>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Background App Optimization Inspector (5 Categories, Levels 1-3) */}
      <section aria-labelledby="bg-inspector-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <h2 id="bg-inspector-heading" className="m-0 text-base font-semibold">
              Background App Optimization Inspector
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Detects running processes across 5 safety categories. Only Low Priority and Background Apps may request graceful WM_CLOSE.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <label htmlFor="bg-category-filter" className="visually-hidden">
              Filter process category
            </label>
            <select
              id="bg-category-filter"
              value={categoryFilter}
              onChange={(e) => setCategoryFilter(e.target.value as 'ALL' | AppCategory)}
              className="input-control w-auto"
            >
              <option value="ALL">All Categories</option>
              <option value="LowPriority">Low Priority</option>
              <option value="BackgroundApps">Background Apps</option>
              <option value="ProtectedApps">Protected Apps</option>
              <option value="EssentialSystem">Essential System</option>
              <option value="UnknownApps">Unknown Apps</option>
            </select>
            <button
              type="button"
              disabled={scanningProcesses}
              onClick={() => void onScanProcesses()}
              className="btn-secondary"
            >
              {scanningProcesses ? 'Scanning...' : 'Scan Running Processes'}
            </button>
          </div>
        </div>

        {bgFeedback && (
          <p role="status" className="m-0 text-xs" style={{ color: 'var(--accent-text)' }}>
            {bgFeedback}
          </p>
        )}

        {scanningProcesses && backgroundProcesses.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            Scanning running user processes...
          </p>
        ) : filteredProcesses.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            {!isTauriRuntime()
              ? 'No background optimization candidates found in browser preview. Live Windows process inspection runs inside the Tauri desktop runtime.'
              : 'No background processes match the current filter.'}
          </p>
        ) : (
          <div
            className="table-wrapper"
            tabIndex={0}
            role="region"
            aria-label="Running background processes"
          >
            <table className="responsive-table">
              <thead>
                <tr>
                  <th scope="col">Process</th>
                  <th scope="col">CPU / RAM</th>
                  <th scope="col">Category</th>
                  <th scope="col">Policy Action</th>
                </tr>
              </thead>
              <tbody>
                {filteredProcesses.map((proc) => (
                  <tr key={proc.pid}>
                    <th scope="row" className="font-medium">
                      <div className="flex flex-col gap-0.5">
                        <span>{proc.processName}</span>
                        <span className="font-mono-data text-xs" style={{ color: 'var(--text-muted)' }}>
                          PID {proc.pid}
                        </span>
                      </div>
                    </th>
                    <td data-label="CPU / RAM" className="font-mono-data text-xs">
                      {proc.cpuUsagePct.toFixed(1)}% / {(proc.memoryBytes / (1024 * 1024)).toFixed(0)} MiB
                    </td>
                    <td data-label="Category">
                      <StatusBadge
                        tone={categoryTone(proc.category)}
                        label={CATEGORY_LABELS[proc.category]}
                      />
                    </td>
                    <td data-label="Policy Action">
                      {proc.canRequestGracefulClose ? (
                        <button
                          type="button"
                          disabled={closingPid === proc.pid}
                          onClick={() => {
                            if (settings.confirmBeforeCloseApps) {
                              setConfirmTarget(proc);
                            } else {
                              void executeGracefulClose(proc);
                            }
                          }}
                          className="btn-secondary text-xs min-h-[44px] px-3"
                        >
                          {closingPid === proc.pid ? 'Closing...' : 'Request Graceful Close'}
                        </button>
                      ) : (
                        <span className="text-xs" style={{ color: 'var(--text-muted)' }}>
                          {proc.category === 'UnknownApps'
                            ? 'Monitor Only'
                            : 'Protected (Read-Only)'}
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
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

      {/* Auto Restore & Active Snapshots Inspector */}
      <section aria-labelledby="snapshots-heading" className="surface-panel p-5 flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 id="snapshots-heading" className="m-0 text-base font-semibold">
            Auto Restore &amp; Active Snapshots
          </h2>
          {snapshots.length > 0 && (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => void onRestoreSnapshots()}
                className="btn-primary text-xs"
              >
                Restore Pending Snapshots
              </button>
              <button
                type="button"
                onClick={() => void onDismissSnapshots()}
                className="btn-secondary text-xs"
              >
                Dismiss &amp; Keep Current
              </button>
            </div>
          )}
        </div>

        {snapshots.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No active OS modification snapshots stored. System settings remain at baseline.
          </p>
        ) : (
          <ul className="list-none m-0 p-0 flex flex-col gap-2">
            {snapshots.map((snap) => (
              <li
                key={snap.id}
                className="p-3 text-xs flex flex-wrap justify-between gap-2 border"
                style={{ borderRadius: 'var(--radius-sm)', borderColor: 'var(--border-subtle)' }}
              >
                <span className="font-mono-data">
                  {snap.targetSetting}: {snap.originalValue} -&gt; {snap.appliedValue}
                </span>
                <StatusBadge tone="warn" label={snap.status} />
              </li>
            ))}
          </ul>
        )}
      </section>

      {/* Graceful Close Confirmation Modal */}
      <ModalDialog
        open={confirmTarget !== null}
        title={confirmTarget ? `Close ${confirmTarget.processName}?` : 'Close Background App'}
        onClose={() => setConfirmTarget(null)}
      >
        {confirmTarget && (
          <div className="flex flex-col gap-4">
            <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
              Achlys Mode will send a standard Windows close request (WM_CLOSE) to{' '}
              <strong>{confirmTarget.processName}</strong> (PID {confirmTarget.pid}). Force
              termination is never used automatically so unsaved work prompts remain intact.
            </p>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                autoFocus
                onClick={() => setConfirmTarget(null)}
                className="btn-secondary"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={closingPid === confirmTarget.pid}
                onClick={() => void executeGracefulClose(confirmTarget)}
                className="btn-primary"
              >
                Send Graceful Close
              </button>
            </div>
          </div>
        )}
      </ModalDialog>
    </>
  );
}
