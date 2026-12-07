import { useState } from 'react';
import type { GameEntry, SessionLogEntry, SystemMetricsSample } from '../types/achlys';

interface PerformanceMonitorViewProps {
  latest: SystemMetricsSample | null;
  history: SystemMetricsSample[];
  sessions: SessionLogEntry[];
  games: GameEntry[];
  loading: boolean;
}

function buildScaledPolylinePoints(
  values: (number | null | undefined)[],
  width: number,
  height: number,
  maxValue: number
): string {
  const valid = values.filter((v): v is number => v !== null && v !== undefined);
  if (valid.length < 2) return '';
  const scale = maxValue > 0 ? maxValue : 100;
  const stepX = width / Math.max(values.length - 1, 1);
  return values
    .map((val, idx) => {
      const clamped = Math.max(0, Math.min(scale, val ?? 0));
      const x = (idx * stepX).toFixed(1);
      const y = (height - (clamped / scale) * (height - 16) - 8).toFixed(1);
      return `${x},${y}`;
    })
    .join(' ');
}

function buildPolylinePoints(
  values: (number | null)[],
  width: number,
  height: number
): string {
  return buildScaledPolylinePoints(values, width, height, 100);
}

function formatDuration(totalSeconds: number): string {
  const hrs = Math.floor(totalSeconds / 3600);
  const mins = Math.floor((totalSeconds % 3600) / 60);
  const secs = totalSeconds % 60;
  if (hrs > 0) return `${hrs}h ${mins}m ${secs}s`;
  if (mins > 0) return `${mins}m ${secs}s`;
  return `${secs}s`;
}

function formatGiB(bytes: number | null): string {
  if (bytes === null) return 'Sensor unavailable';
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GiB`;
}

export function PerformanceMonitorView({
  latest,
  history,
  sessions,
  games,
  loading,
}: PerformanceMonitorViewProps) {
  const [selectedGameFilter, setSelectedGameFilter] = useState<string>('ALL');
  const [exportStatus, setExportStatus] = useState<string | null>(null);

  const hasCpuSeries =
    history.length >= 2 && history.some((sample) => sample.cpuUsagePct !== null);
  const cpuLine = hasCpuSeries
    ? buildPolylinePoints(
        history.map((h) => h.cpuUsagePct),
        600,
        150
      )
    : '';
  const ramLine = hasCpuSeries
    ? buildPolylinePoints(
        history.map((h) => h.ramUsagePct),
        600,
        150
      )
    : '';

  const hasGpuSeries =
    history.length >= 2 && history.some((sample) => sample.gpuUsagePct !== null);
  const gpuLine = hasGpuSeries
    ? buildPolylinePoints(
        history.map((h) => h.gpuUsagePct),
        600,
        120
      )
    : '';

  const fpsValid = history
    .map((sample) => sample.fps)
    .filter((v): v is number => v !== null && v !== undefined);
  const maxFpsScale = Math.max(60, Math.ceil((fpsValid.length > 0 ? Math.max(...fpsValid) : 60) / 30) * 30);
  const hasFpsSeries = fpsValid.length >= 2;
  const fpsLine = hasFpsSeries
    ? buildScaledPolylinePoints(
        history.map((h) => h.fps),
        600,
        120,
        maxFpsScale
      )
    : '';
  const avgFps =
    fpsValid.length > 0 ? fpsValid.reduce((acc, v) => acc + v, 0) / fpsValid.length : null;
  const peakFps = fpsValid.length > 0 ? Math.max(...fpsValid) : null;

  const filteredSessions = sessions.filter((s) =>
    selectedGameFilter === 'ALL' ? true : s.gameName === selectedGameFilter
  );

  const uniqueLoggedGames = Array.from(
    new Set([...games.map((g) => g.displayName), ...sessions.map((s) => s.gameName)])
  );

  const totalPlaySeconds = filteredSessions.reduce((acc, s) => acc + s.durationSeconds, 0);

  function handleExportReport() {
    const report = {
      exportedAt: new Date().toISOString(),
      filter: selectedGameFilter,
      sessionCount: filteredSessions.length,
      totalRecordedSeconds: totalPlaySeconds,
      sessions: filteredSessions,
    };
    const blob = new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `achlys-performance-report-${Date.now()}.json`;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
    setExportStatus(`Exported ${filteredSessions.length} recorded session(s) as JSON.`);
  }

  return (
    <>
      <div>
        <span className="telemetry-kicker block">TELEMETRY // SYSTEM PROBE</span>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Performance Monitor
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          In-memory telemetry ring buffer and SQLite session summaries. High-frequency samples are never written to SQLite every second.
        </p>
      </div>

      {/* Chart 1: CPU and RAM utilization */}
      <section aria-labelledby="cpu-ram-chart-heading" className="telemetry-frame p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 id="cpu-ram-chart-heading" className="m-0 text-base font-semibold">
            CPU and RAM utilization over the active window
          </h2>
          {latest?.cpuUsagePct !== null && latest?.cpuUsagePct !== undefined && (
            <span className="font-mono-data text-sm" style={{ color: 'var(--text-secondary)' }}>
              CPU {latest.cpuUsagePct.toFixed(1)}% / RAM {latest.ramUsagePct?.toFixed(1) ?? '--'}%
            </span>
          )}
        </div>

        {loading && !latest ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            Initializing local sensor stream...
          </p>
        ) : hasCpuSeries ? (
          <div className="flex flex-col gap-2">
            <svg
              role="img"
              aria-label="CPU and RAM utilization chart"
              viewBox="0 0 600 150"
              className="w-full h-40 border"
              style={{
                borderRadius: 'var(--radius-sm)',
                borderColor: 'var(--border-subtle)',
                backgroundColor: 'var(--bg-canvas)',
              }}
            >
              <defs>
                <linearGradient id="cpuAreaGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--accent-text)" stopOpacity="0.18" />
                  <stop offset="100%" stopColor="var(--accent-text)" stopOpacity="0" />
                </linearGradient>
              </defs>
              <line x1="0" y1="38" x2="600" y2="38" stroke="var(--border-subtle)" strokeWidth="1" />
              <line x1="0" y1="75" x2="600" y2="75" stroke="var(--border-subtle)" strokeWidth="1" />
              <line x1="0" y1="112" x2="600" y2="112" stroke="var(--border-subtle)" strokeWidth="1" />
              {cpuLine && (
                <polygon fill="url(#cpuAreaGrad)" points={`0,150 ${cpuLine} 600,150`} />
              )}
              <polyline fill="none" stroke="var(--accent-text)" strokeWidth="2" points={cpuLine} />
              <polyline fill="none" stroke="var(--status-safe-fg)" strokeWidth="2" points={ramLine} />
            </svg>
            <div className="flex flex-wrap gap-4 text-xs" style={{ color: 'var(--text-secondary)' }}>
              <span className="inline-flex items-center gap-1.5">
                <span
                  aria-hidden="true"
                  className="inline-block w-3 h-0.5"
                  style={{ backgroundColor: 'var(--accent-text)' }}
                />
                CPU (%)
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span
                  aria-hidden="true"
                  className="inline-block w-3 h-0.5"
                  style={{ backgroundColor: 'var(--status-safe-fg)' }}
                />
                RAM (%)
              </span>
            </div>
          </div>
        ) : (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            {latest?.desktopRuntimeAvailable === false
              ? 'Desktop runtime required for live Windows CPU and RAM sampling.'
              : 'Collecting initial in-memory samples...'}
          </p>
        )}
      </section>

      {/* Chart 2: GPU load and VRAM allocation */}
      <section aria-labelledby="gpu-vram-heading" className="surface-panel p-5 flex flex-col gap-3">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 id="gpu-vram-heading" className="m-0 text-base font-semibold">
            GPU load and VRAM allocation
          </h2>
          {latest && (latest.gpuUsagePct !== null || latest.vramUsedBytes !== null) && (
            <span className="font-mono-data text-sm" style={{ color: 'var(--text-secondary)' }}>
              GPU {latest.gpuUsagePct !== null ? `${latest.gpuUsagePct.toFixed(1)}%` : 'Unavailable'} / VRAM{' '}
              {formatGiB(latest.vramUsedBytes)}
              {latest.vramTotalBytes !== null ? ` of ${formatGiB(latest.vramTotalBytes)}` : ''}
            </span>
          )}
        </div>

        {hasGpuSeries ? (
          <svg
            role="img"
            aria-label="GPU 3D engine utilization chart"
            viewBox="0 0 600 120"
            className="w-full h-32 border"
            style={{
              borderRadius: 'var(--radius-sm)',
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-canvas)',
            }}
          >
            <line x1="0" y1="60" x2="600" y2="60" stroke="var(--border-subtle)" strokeWidth="1" />
            <polyline fill="none" stroke="var(--accent-text)" strokeWidth="2" points={gpuLine} />
          </svg>
        ) : (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            {latest?.desktopRuntimeAvailable === false
              ? 'Sensor unavailable: DXGI VRAM and PDH GPU counters require the Tauri desktop runtime.'
              : 'GPU 3D utilization sensor is not exposed by this adapter or still initializing.'}
          </p>
        )}
      </section>

      {/* Temperature & FPS Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <section aria-labelledby="temp-heading" className="surface-panel p-4 flex flex-col gap-2">
          <h2 id="temp-heading" className="m-0 text-sm font-semibold">
            CPU and GPU temperatures
          </h2>
          {latest && (latest.cpuTempC !== null || latest.gpuTempC !== null) ? (
            <div className="font-mono-data text-sm flex gap-4">
              <span>CPU: {latest.cpuTempC !== null ? `${latest.cpuTempC.toFixed(1)} C` : 'Unavailable'}</span>
              <span>GPU: {latest.gpuTempC !== null ? `${latest.gpuTempC.toFixed(1)} C` : 'Unavailable'}</span>
            </div>
          ) : (
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              Temperature sensors are not exposed on this device without vendor kernel drivers.
            </p>
          )}
        </section>

        <section aria-labelledby="fps-heading" className="surface-panel p-4 flex flex-col gap-3">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <h2 id="fps-heading" className="m-0 text-sm font-semibold">
              Frame rate telemetry (Live FPS)
            </h2>
            {latest?.fps !== null && latest?.fps !== undefined && (
              <span className="font-mono-data text-sm font-semibold" style={{ color: 'var(--accent-text)' }}>
                {latest.fps.toFixed(0)} FPS
              </span>
            )}
          </div>

          {latest?.fps !== null && latest?.fps !== undefined ? (
            <div className="flex flex-col gap-2">
              <div className="font-mono-data text-xs flex flex-wrap gap-4" style={{ color: 'var(--text-secondary)' }}>
                <span>
                  Frame Time: {latest.fps >= 1 ? `${(1000 / latest.fps).toFixed(1)} ms` : 'Idle (0 presents/s)'}
                </span>
                {avgFps !== null && <span>Avg: {avgFps.toFixed(0)} FPS</span>}
                {peakFps !== null && <span>Peak: {peakFps.toFixed(0)} FPS</span>}
              </div>
              {hasFpsSeries && (
                <svg
                  role="img"
                  aria-label="Live FPS telemetry chart"
                  viewBox="0 0 600 120"
                  className="w-full h-28 border"
                  style={{
                    borderRadius: 'var(--radius-sm)',
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-canvas)',
                  }}
                >
                  <line x1="0" y1="60" x2="600" y2="60" stroke="var(--border-subtle)" strokeWidth="1" />
                  <polyline fill="none" stroke="var(--status-safe-fg)" strokeWidth="2" points={fpsLine} />
                </svg>
              )}
              <span className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
                Source: {latest.fpsSource ?? 'DXGI Display Output'} (zero DLL injection; measures active desktop and borderless game frames).
              </span>
            </div>
          ) : (
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              {latest?.desktopRuntimeAvailable === false
                ? 'DXGI Display FPS measurement runs inside the Windows desktop runtime (values are never estimated).'
                : 'Waiting for DXGI Display Output frame samples or desktop session (exclusive fullscreen pauses capture).'}
            </p>
          )}
        </section>
      </div>

      {/* Performance Reports & Recent Game Sessions */}
      <section aria-labelledby="sessions-heading" className="surface-panel p-5 flex flex-col gap-4">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <h2 id="sessions-heading" className="m-0 text-base font-semibold">
              Performance Report &amp; Recent Game Sessions
            </h2>
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              {filteredSessions.length} session(s) recorded, total duration {formatDuration(totalPlaySeconds)}.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <label htmlFor="report-game-filter" className="visually-hidden">
              Filter sessions by game
            </label>
            <select
              id="report-game-filter"
              value={selectedGameFilter}
              onChange={(e) => setSelectedGameFilter(e.target.value)}
              className="input-control w-auto"
            >
              <option value="ALL">All Games</option>
              {uniqueLoggedGames.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
            <button
              type="button"
              disabled={filteredSessions.length === 0}
              onClick={handleExportReport}
              className="btn-secondary text-xs"
            >
              Export Report (JSON)
            </button>
          </div>
        </div>

        {exportStatus && (
          <p role="status" className="m-0 text-xs" style={{ color: 'var(--status-safe-fg)' }}>
            {exportStatus}
          </p>
        )}

        {filteredSessions.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No session history recorded yet. Launch or activate a session to record telemetry summaries.
          </p>
        ) : (
          <div className="table-wrapper" tabIndex={0} role="region" aria-label="Session history table">
            <table className="responsive-table">
              <thead>
                <tr>
                  <th scope="col">Game</th>
                  <th scope="col">Started</th>
                  <th scope="col">Duration</th>
                  <th scope="col">Profile Used</th>
                  <th scope="col">Resource Summary</th>
                </tr>
              </thead>
              <tbody>
                {filteredSessions.map((item) => (
                  <tr key={item.id}>
                    <th scope="row" className="font-medium">
                      {item.gameName}
                    </th>
                    <td data-label="Started" className="font-mono-data text-xs">
                      {item.startedAt}
                    </td>
                    <td data-label="Duration" className="font-mono-data text-xs">
                      {formatDuration(item.durationSeconds)}
                    </td>
                    <td data-label="Profile Used">{item.profileUsed}</td>
                    <td data-label="Resource Summary" className="text-xs">
                      {item.resourceSummary}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </>
  );
}
