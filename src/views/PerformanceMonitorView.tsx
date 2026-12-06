import type { SessionLogEntry, SystemMetricsSample } from '../types/achlys';

interface PerformanceMonitorViewProps {
  latest: SystemMetricsSample | null;
  history: SystemMetricsSample[];
  sessions: SessionLogEntry[];
  loading: boolean;
}

function buildPolylinePoints(
  values: (number | null)[],
  width: number,
  height: number
): string {
  const valid = values.filter((v): v is number => v !== null);
  if (valid.length < 2) return '';
  const stepX = width / Math.max(values.length - 1, 1);
  return values
    .map((val, idx) => {
      const clamped = Math.max(0, Math.min(100, val ?? 0));
      const x = (idx * stepX).toFixed(1);
      const y = (height - (clamped / 100) * (height - 16) - 8).toFixed(1);
      return `${x},${y}`;
    })
    .join(' ');
}

function formatDuration(totalSeconds: number): string {
  const hrs = Math.floor(totalSeconds / 3600);
  const mins = Math.floor((totalSeconds % 3600) / 60);
  const secs = totalSeconds % 60;
  if (hrs > 0) return `${hrs}h ${mins}m ${secs}s`;
  if (mins > 0) return `${mins}m ${secs}s`;
  return `${secs}s`;
}

export function PerformanceMonitorView({
  latest,
  history,
  sessions,
  loading,
}: PerformanceMonitorViewProps) {
  const hasRealSeries =
    history.length >= 2 && history.some((sample) => sample.cpuUsagePct !== null);
  const cpuLine = hasRealSeries
    ? buildPolylinePoints(
        history.map((h) => h.cpuUsagePct),
        600,
        150
      )
    : '';
  const ramLine = hasRealSeries
    ? buildPolylinePoints(
        history.map((h) => h.ramUsagePct),
        600,
        150
      )
    : '';

  return (
    <>
      <div>
        <h1
          className="m-0 font-semibold"
          style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
        >
          Performance Monitor
        </h1>
        <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
          In-memory telemetry ring buffer; high-frequency samples are never written to SQLite every second.
        </p>
      </div>

      {/* Chart 1: CPU and RAM utilization */}
      <section aria-labelledby="cpu-ram-chart-heading" className="surface-panel p-5 flex flex-col gap-4">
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
        ) : hasRealSeries ? (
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
              <line x1="0" y1="38" x2="600" y2="38" stroke="var(--border-subtle)" strokeWidth="1" />
              <line x1="0" y1="75" x2="600" y2="75" stroke="var(--border-subtle)" strokeWidth="1" />
              <line x1="0" y1="112" x2="600" y2="112" stroke="var(--border-subtle)" strokeWidth="1" />
              <polyline
                fill="none"
                stroke="var(--accent-text)"
                strokeWidth="2"
                points={cpuLine}
              />
              <polyline
                fill="none"
                stroke="var(--status-safe-fg)"
                strokeWidth="2"
                points={ramLine}
              />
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

      {/* Honest P1/P2 Sensor Fallbacks */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <section aria-labelledby="gpu-vram-heading" className="surface-panel p-4 flex flex-col gap-1.5">
          <h2 id="gpu-vram-heading" className="m-0 text-sm font-semibold">
            GPU load and VRAM allocation
          </h2>
          <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
            Sensor unavailable: GPU and VRAM telemetry is scheduled for P1.
          </p>
        </section>

        <section aria-labelledby="temp-heading" className="surface-panel p-4 flex flex-col gap-1.5">
          <h2 id="temp-heading" className="m-0 text-sm font-semibold">
            CPU and GPU temperatures
          </h2>
          <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
            Temperature sensors are not exposed on this device or require P1 hardware bindings.
          </p>
        </section>

        <section aria-labelledby="fps-heading" className="surface-panel p-4 flex flex-col gap-1.5">
          <h2 id="fps-heading" className="m-0 text-sm font-semibold">
            Frame rate telemetry
          </h2>
          <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
            FPS telemetry unavailable: compatible capture not active (values are never estimated).
          </p>
        </section>
      </div>

      {/* Recent Game Sessions */}
      <section aria-labelledby="sessions-heading" className="surface-panel p-5 flex flex-col gap-3">
        <h2 id="sessions-heading" className="m-0 text-base font-semibold">
          Recent Game Sessions
        </h2>
        {sessions.length === 0 ? (
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            No session history recorded yet. Launch a game to log session telemetry.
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
                {sessions.map((item) => (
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
