import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { achlysApi, isTauriRuntime } from '../lib/tauriBridge';
import type { OverlayWindowPayload, UiThemePreset } from '../types/achlys';

const HUD_ACCENT_BY_SKIN: Record<UiThemePreset, string> = {
  demon: '#FB7185',
  futuristic: '#38BDF8',
  ghost: '#5EEAD4',
  pink: '#F9A8D4',
};

function formatGiB(bytes: number | null): string {
  if (bytes === null) return 'N/A';
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)}G`;
}

const HUD_TEXT_SHADOW =
  '0 1px 2px #050304, 0 -1px 2px #050304, 1px 0 2px #050304, -1px 0 2px #050304, 0 0 6px rgba(5, 3, 4, 0.94)';

export function ExternalOverlayWindow() {
  const [payload, setPayload] = useState<OverlayWindowPayload | null>(null);
  const [ipcError, setIpcError] = useState<string | null>(null);

  useEffect(() => {
    document.title = 'Achlys Gaming Overlay';
    document.documentElement.dataset.window = 'overlay';
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';

    let mounted = true;
    const refresh = () => {
      void achlysApi
        .getOverlayWindowState()
        .then((res) => {
          if (mounted) {
            setPayload(res);
            setIpcError(null);
          }
        })
        .catch((err) => {
          if (mounted) {
            setIpcError(err instanceof Error ? err.message : String(err));
          }
        });
    };

    refresh();

    let unlisten: (() => void) | undefined;
    if (isTauriRuntime()) {
      void listen<OverlayWindowPayload>('achlys-overlay-update', (event) => {
        if (mounted) {
          setPayload({
            ...event.payload,
            metrics: { ...event.payload.metrics, desktopRuntimeAvailable: true },
          });
          setIpcError(null);
        }
      }).then((fn) => {
        unlisten = fn;
      });
    }

    const timer = window.setInterval(refresh, 1000);

    return () => {
      mounted = false;
      window.clearInterval(timer);
      if (unlisten) unlisten();
    };
  }, []);

  const clampedOpacity = payload
    ? Math.max(85, Math.min(100, payload.settings.opacityPct)) / 100
    : 0.9;
  const alignRight = payload?.settings.position.endsWith('right') ?? true;
  const alignBottom = payload?.settings.position.startsWith('bottom') ?? false;
  const isStandardScale = payload?.settings.hudScale === 'standard';
  const hudAccent = payload ? (HUD_ACCENT_BY_SKIN[payload.uiTheme] ?? '#FB7185') : '#FB7185';
  const m = payload?.metrics;

  return (
    <main
      aria-label="External Gaming Overlay"
      className={`w-full h-full px-1.5 py-1 flex flex-col ${
        alignBottom ? 'justify-end' : 'justify-start'
      } ${alignRight ? 'items-end text-right' : 'items-start text-left'} select-none pointer-events-none`}
      style={{
        backgroundColor: 'transparent',
        color: '#F5EEF2',
        opacity: clampedOpacity,
        textShadow: HUD_TEXT_SHADOW,
      }}
    >
      <div
        className={`flex items-center gap-2 pb-0.5 mb-0.5 ${
          alignRight ? 'flex-row-reverse' : 'flex-row'
        }`}
      >
        <span className="text-[10px] font-semibold tracking-wider" style={{ color: hudAccent }}>
          ACHLYS OVERLAY
        </span>
        {payload?.status === 'Enabled' && payload.operatingMode === 'Efficiency' && (
          <span className="text-[10px] font-mono-data font-semibold" style={{ color: '#A7F3D0' }}>
            [ECO {payload.efficiencyActiveCount}]
          </span>
        )}
        {(payload?.activeGameName || payload?.foregroundAppName) && payload.status === 'Enabled' && (
          <span
            className="text-[10px] font-mono-data truncate max-w-[115px]"
            style={{ color: '#6EE7B7' }}
          >
            {payload.activeGameName ?? payload.foregroundAppName}
          </span>
        )}
      </div>

      {!payload ? (
        <p className="m-0 text-[11px] font-mono-data" style={{ color: '#C9B7C0' }}>
          {ipcError ? `Telemetry error: ${ipcError}` : 'Connecting HUD...'}
        </p>
      ) : payload.status !== 'Enabled' ? (
        <p className="m-0 text-[11px] font-mono-data" style={{ color: '#C9B7C0' }}>
          Overlay hidden ({payload.status}).
        </p>
      ) : (
        <div
          className={`font-mono-data ${
            isStandardScale ? 'text-[13px]' : 'text-[12px]'
          } leading-tight font-semibold flex flex-col gap-0.5 ${
            alignRight ? 'items-end' : 'items-start'
          }`}
        >
          {payload.settings.showCpu && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                CPU
              </span>
              <span>{m.cpuUsagePct !== null ? `${m.cpuUsagePct.toFixed(0)}%` : 'N/A'}</span>
            </div>
          )}
          {payload.settings.showRam && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                RAM
              </span>
              <span>{m.ramUsagePct !== null ? `${m.ramUsagePct.toFixed(0)}%` : 'N/A'}</span>
            </div>
          )}
          {payload.settings.showGpu && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                GPU
              </span>
              <span>{m.gpuUsagePct !== null ? `${m.gpuUsagePct.toFixed(0)}%` : 'N/A'}</span>
            </div>
          )}
          {payload.settings.showVram && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                VRAM
              </span>
              <span>{formatGiB(m.vramUsedBytes)}</span>
            </div>
          )}
          {payload.settings.showTemp && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                TMP
              </span>
              <span>
                {m.cpuTempC !== null
                  ? `${m.cpuTempC.toFixed(0)}C`
                  : m.gpuTempC !== null
                    ? `${m.gpuTempC.toFixed(0)}C`
                    : 'N/A'}
              </span>
            </div>
          )}
          {payload.settings.showFps && m && (
            <div className="inline-flex items-baseline gap-2">
              <span className="text-[10px] font-medium" style={{ color: '#94A3B8' }}>
                FPS
              </span>
              <span>{m.fps !== null ? m.fps.toFixed(0) : 'Not captured'}</span>
            </div>
          )}
        </div>
      )}
    </main>
  );
}
