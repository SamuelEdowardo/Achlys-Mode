import { useEffect, useRef } from 'react';
import { StatusBadge } from '../components/StatusBadge';
import type {
  GameEntry,
  MonitorDescriptor,
  OverlaySettings,
  OverlayStatus,
  SafetyTier,
  UiThemePreset,
  UpdateGameProfileInput,
} from '../types/achlys';

const HUD_ACCENT_BY_SKIN: Record<UiThemePreset, string> = {
  demon: '#FB7185',
  futuristic: '#38BDF8',
  ghost: '#5EEAD4',
  pink: '#F9A8D4',
};

interface OverlaySettingsViewProps {
  settings: OverlaySettings;
  games: GameEntry[];
  monitors: MonitorDescriptor[];
  uiTheme: UiThemePreset;
  activeSafetyTier: SafetyTier;
  liveStatus: OverlayStatus;
  onUpdate: (next: OverlaySettings) => Promise<void>;
  onUpdateGameProfile: (input: UpdateGameProfileInput) => Promise<void>;
}

const POSITIONS: { id: OverlaySettings['position']; label: string }[] = [
  { id: 'top-left', label: 'Top Left' },
  { id: 'top-right', label: 'Top Right' },
  { id: 'bottom-left', label: 'Bottom Left' },
  { id: 'bottom-right', label: 'Bottom Right' },
];

const PREVIEW_TEXT_SHADOW =
  '0 1px 2px #050304, 0 -1px 2px #050304, 1px 0 2px #050304, -1px 0 2px #050304, 0 0 6px rgba(5, 3, 4, 0.94)';

export function OverlaySettingsView({
  settings,
  games,
  monitors,
  uiTheme,
  activeSafetyTier,
  liveStatus,
  onUpdate,
  onUpdateGameProfile,
}: OverlaySettingsViewProps) {
  const latestRef = useRef(settings);
  useEffect(() => {
    latestRef.current = settings;
  }, [settings]);

  const blockedByPolicy =
    settings.globalEnabled &&
    (activeSafetyTier === 'Competitive' || activeSafetyTier === 'Unknown');

  const alignRight = settings.position.endsWith('right');
  const alignBottom = settings.position.startsWith('bottom');

  function stepOpacity(delta: number) {
    const current = latestRef.current;
    const nextOpacity = Math.max(85, Math.min(100, current.opacityPct + delta));
    const next = { ...current, opacityPct: nextOpacity };
    latestRef.current = next;
    void onUpdate(next);
  }

  return (
    <>
      <div>
        <span className="telemetry-kicker block">HUD // VOID OVERLAY</span>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Overlay Settings
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          Borderless transparent HUD window rendered independently from the game process (zero DLL injection).
        </p>
      </div>

      <section aria-labelledby="overlay-global-heading" className="telemetry-frame p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-col gap-1 min-w-0 flex-1">
            <h2 id="overlay-global-heading" className="m-0 text-base font-semibold">
              Global External Overlay
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Defaults to OFF. Spawns as a fully transparent, click-through always-on-top HUD over Desktop, Windowed, and Borderless Fullscreen games (Exclusive Fullscreen hides external windows by Windows design).
            </p>
          </div>
          <div className="flex items-center gap-3">
            {blockedByPolicy ? (
              <StatusBadge tone="danger" label="BlockedBySafety" />
            ) : (
              <StatusBadge
                tone={liveStatus === 'Enabled' ? 'safe' : 'neutral'}
                label={liveStatus}
              />
            )}
            <button
              type="button"
              role="switch"
              aria-checked={settings.globalEnabled}
              onClick={() =>
                onUpdate({ ...settings, globalEnabled: !settings.globalEnabled })
              }
              className="btn-secondary min-h-[44px] px-4"
            >
              {settings.globalEnabled ? 'Overlay: ON' : 'Overlay: OFF'}
            </button>
          </div>
        </div>
        {blockedByPolicy && (
          <p role="status" className="m-0 text-xs" style={{ color: 'var(--status-danger-fg)' }}>
            Current profile ({activeSafetyTier}) blocks overlay display until compatibility is verified.
          </p>
        )}
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section aria-labelledby="overlay-layout-heading" className="surface-panel p-5 flex flex-col gap-5">
          <h2 id="overlay-layout-heading" className="m-0 text-base font-semibold">
            Corner Alignment &amp; HUD Opacity
          </h2>

          <fieldset className="border-0 m-0 p-0 flex flex-col gap-2">
            <legend className="text-xs font-semibold mb-1" style={{ color: 'var(--text-secondary)' }}>
              Screen Corner Position
            </legend>
            <div className="grid grid-cols-2 gap-2.5">
              {POSITIONS.map((pos) => {
                const selected = settings.position === pos.id;
                return (
                  <label
                    key={pos.id}
                    className="min-h-[44px] px-3 py-2 border inline-flex items-center gap-2"
                    style={{
                      borderRadius: 'var(--radius-sm)',
                      borderColor: selected ? 'var(--accent-text)' : 'var(--border-control)',
                      backgroundColor: selected ? 'var(--bg-nav-active)' : 'var(--bg-canvas)',
                    }}
                  >
                    <input
                      type="radio"
                      name="overlay-position"
                      checked={selected}
                      onChange={() => onUpdate({ ...settings, position: pos.id })}
                    />
                    <span className="text-sm">{pos.label}</span>
                  </label>
                );
              })}
            </div>
          </fieldset>

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <label htmlFor="overlay-opacity-range" className="text-xs font-semibold">
                HUD Readout Opacity (Minimum 85% for Contrast)
              </label>
              <span className="font-mono-data text-sm font-semibold">{settings.opacityPct}%</span>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => stepOpacity(-1)}
                disabled={settings.opacityPct <= 85}
                aria-label="Decrease opacity by 1 percent"
                className="btn-secondary min-w-[44px] min-h-[44px] px-3"
              >
                -
              </button>
              <input
                id="overlay-opacity-range"
                type="range"
                min={85}
                max={100}
                step={1}
                value={settings.opacityPct}
                onChange={(e) =>
                  onUpdate({ ...settings, opacityPct: Number(e.target.value) })
                }
                className="flex-1 min-w-0"
              />
              <button
                type="button"
                onClick={() => stepOpacity(1)}
                disabled={settings.opacityPct >= 100}
                aria-label="Increase opacity by 1 percent"
                className="btn-secondary min-w-[44px] min-h-[44px] px-3"
              >
                +
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label htmlFor="overlay-monitor-select" className="text-xs font-semibold">
                Target Monitor
              </label>
              <select
                id="overlay-monitor-select"
                value={settings.monitorIndex}
                onChange={(e) => onUpdate({ ...settings, monitorIndex: Number(e.target.value) })}
                className="input-control"
              >
                <option value={0}>Follow Active / Primary Display</option>
                {monitors.map((mon) => (
                  <option key={mon.index} value={mon.index}>
                    Display {mon.index}: {mon.name} {mon.isPrimary ? '(Primary)' : ''}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-col gap-1">
              <label htmlFor="overlay-scale-select" className="text-xs font-semibold">
                HUD Scale
              </label>
              <select
                id="overlay-scale-select"
                value={settings.hudScale}
                onChange={(e) => onUpdate({ ...settings, hudScale: e.target.value })}
                className="input-control"
              >
                <option value="compact">Compact (204x138)</option>
                <option value="standard">Standard (236x162)</option>
              </select>
            </div>
          </div>

          <fieldset className="border-0 m-0 p-0 flex flex-col gap-2">
            <legend className="text-xs font-semibold mb-1" style={{ color: 'var(--text-secondary)' }}>
              Displayed Telemetry Channels
            </legend>
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
              {(
                [
                  ['showCpu', 'CPU Usage'],
                  ['showRam', 'RAM Usage'],
                  ['showGpu', 'GPU Usage'],
                  ['showVram', 'VRAM Allocation'],
                  ['showTemp', 'Temperature'],
                  ['showFps', 'FPS (P2)'],
                ] as const
              ).map(([field, label]) => (
                <label
                  key={field}
                  className="min-h-[44px] px-3 py-2 border inline-flex items-center gap-2 text-xs"
                  style={{
                    borderRadius: 'var(--radius-sm)',
                    borderColor: 'var(--border-control)',
                    backgroundColor: 'var(--bg-canvas)',
                  }}
                >
                  <input
                    type="checkbox"
                    checked={settings[field]}
                    onChange={(e) => onUpdate({ ...settings, [field]: e.target.checked })}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
          </fieldset>
        </section>

        {/* Full-Transparent HUD Preview over split bright/dark game scene */}
        <section aria-labelledby="overlay-preview-heading" className="surface-panel p-5 flex flex-col gap-3">
          <h2 id="overlay-preview-heading" className="m-0 text-base font-semibold">
            Full-Transparent HUD Preview
          </h2>
          <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
            Simulated over dark and bright game scenes at {settings.opacityPct}% HUD opacity with zero backing box.
          </p>

          <div
            className="p-4 flex min-h-[210px] border"
            style={{
              borderRadius: 'var(--radius-md)',
              borderColor: 'var(--border-subtle)',
              background: 'linear-gradient(135deg, #090608 0%, #090608 50%, #EFE8EC 50%, #FFFFFF 100%)',
              alignItems: alignBottom ? 'flex-end' : 'flex-start',
              justifyContent: alignRight ? 'flex-end' : 'flex-start',
            }}
          >
            <div
              className={`flex flex-col gap-0.5 ${
                alignRight ? 'items-end text-right' : 'items-start text-left'
              }`}
              style={{
                backgroundColor: 'transparent',
                color: '#F5EEF2',
                opacity: settings.opacityPct / 100,
                textShadow: PREVIEW_TEXT_SHADOW,
              }}
            >
              <span
                className="text-[10px] font-semibold tracking-wider"
                style={{ color: HUD_ACCENT_BY_SKIN[uiTheme] ?? '#FB7185' }}
              >
                ACHLYS OVERLAY ({settings.globalEnabled ? 'ENABLED' : 'OFF'})
              </span>
              <div
                className={`font-mono-data text-xs font-semibold flex flex-col gap-0.5 ${
                  alignRight ? 'items-end' : 'items-start'
                }`}
              >
                {settings.showCpu && <span>CPU --</span>}
                {settings.showRam && <span>RAM --</span>}
                {settings.showGpu && <span>GPU N/A</span>}
                {settings.showVram && <span>VRAM N/A</span>}
                {settings.showTemp && <span>TMP N/A</span>}
                {settings.showFps && <span>FPS Not captured</span>}
              </div>
            </div>
          </div>
        </section>
      </div>

      {/* Per-Game Overlay Override List */}
      <section aria-labelledby="per-game-overlay-heading" className="surface-panel p-5 flex flex-col gap-3">
        <h2 id="per-game-overlay-heading" className="m-0 text-base font-semibold">
          Per-Game Overlay Overrides
        </h2>
        <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
          Adaptive Safety overrides game-level permissions whenever a game uses Competitive or Unknown policies.
        </p>

        {games.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No registered games yet. Add a game in Game Library to configure per-game overlay overrides.
          </p>
        ) : (
          <div className="table-wrapper" tabIndex={0} role="region" aria-label="Per-game overlay overrides">
            <table className="responsive-table">
              <thead>
                <tr>
                  <th scope="col">Game</th>
                  <th scope="col">Safety Tier</th>
                  <th scope="col">Override</th>
                  <th scope="col">Effective Policy</th>
                </tr>
              </thead>
              <tbody>
                {games.map((game) => {
                  const isSafetyBlocked =
                    game.safetyTier === 'Competitive' || game.safetyTier === 'Unknown';
                  const effectiveLabel = !settings.globalEnabled
                    ? 'Disabled (Global OFF)'
                    : game.overlayOverride === 'ForceOff'
                      ? 'Disabled'
                      : isSafetyBlocked
                        ? 'BlockedBySafety'
                        : 'Allowed';
                  const effectiveTone =
                    effectiveLabel === 'BlockedBySafety'
                      ? 'danger'
                      : effectiveLabel === 'Allowed'
                        ? 'safe'
                        : 'neutral';

                  return (
                    <tr key={game.id}>
                      <th scope="row" className="font-medium">
                        {game.displayName}
                      </th>
                      <td data-label="Safety Tier">{game.safetyTier}</td>
                      <td data-label="Override">
                        <label htmlFor={`overlay-override-${game.id}`} className="visually-hidden">
                          Overlay override for {game.displayName}
                        </label>
                        <select
                          id={`overlay-override-${game.id}`}
                          value={game.overlayOverride}
                          onChange={(e) =>
                            onUpdateGameProfile({
                              gameId: game.id,
                              displayName: game.displayName,
                              exePath: game.exePath,
                              safetyTier: game.safetyTier,
                              performanceProfile: game.performanceProfile,
                              overlayOverride: e.target.value,
                              focusEnabled: game.focusEnabled,
                              backgroundPolicy: game.backgroundPolicy,
                            })
                          }
                          className="input-control w-auto"
                        >
                          <option value="Default">Default</option>
                          <option value="ForceOff">Force OFF</option>
                          <option value="Allow">Allow</option>
                        </select>
                      </td>
                      <td data-label="Effective Policy">
                        <StatusBadge tone={effectiveTone} label={effectiveLabel} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </>
  );
}
