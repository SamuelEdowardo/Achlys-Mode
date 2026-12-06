import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { achlysApi, isTauriRuntime } from '../lib/tauriBridge';
import type { OverlayWindowPayload } from '../types/achlys';

function formatGiB(bytes: number | null): string {
  if (bytes === null) return 'Unavailable';
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GiB`;
}

export function ExternalOverlayWindow() {
  const [payload, setPayload] = useState<OverlayWindowPayload | null>(null);

  useEffect(() => {
    document.title = 'Achlys Gaming Overlay';
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';

    let mounted = true;
    void achlysApi.getOverlayWindowState().then((res) => {
      if (mounted) setPayload(res);
    });

    let unlisten: (() => void) | undefined;
    if (isTauriRuntime()) {
      void listen<OverlayWindowPayload>('achlys-overlay-update', (event) => {
        if (mounted) {
          setPayload({
            ...event.payload,
            metrics: { ...event.payload.metrics, desktopRuntimeAvailable: true },
          });
        }
      }).then((fn) => {
        unlisten = fn;
      });
    }

    const timer = window.setInterval(() => {
      void achlysApi.getOverlayWindowState().then((res) => {
        if (mounted) setPayload(res);
      });
    }, 1000);

    return () => {
      mounted = false;
      window.clearInterval(timer);
      if (unlisten) unlisten();
    };
  }, []);

  if (!payload) {
    return null;
  }

  const clampedOpacity = Math.max(85, Math.min(100, payload.settings.opacityPct)) / 100;
  const m = payload.metrics;

  return (
    <main
      aria-label="External Gaming Overlay"
      className="p-3 border select-none"
      style={{
        borderRadius: '8px',
        backgroundColor: `rgba(17, 19, 21, ${clampedOpacity})`,
        borderColor: '#2C3138',
        color: '#F0F2F5',
        minWidth: '220px',
      }}
    >
      <div className="flex items-center justify-between gap-2 pb-1.5 mb-2 border-b" style={{ borderColor: '#2C3138' }}>
        <span className="text-[11px] font-semibold" style={{ color: '#F0A52B' }}>
          ACHLYS OVERLAY
        </span>
        <span className="text-[11px] font-mono-data" style={{ color: '#A6AEBA' }}>
          {payload.status}
        </span>
      </div>

      {payload.status !== 'Enabled' ? (
        <p className="m-0 text-xs" style={{ color: '#A6AEBA' }}>
          Overlay hidden ({payload.status}).
        </p>
      ) : (
        <div className="font-mono-data text-xs flex flex-col gap-1">
          {payload.settings.showCpu && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>CPU</span>
              <span>{m.cpuUsagePct !== null ? `${m.cpuUsagePct.toFixed(1)}%` : 'Unavailable'}</span>
            </div>
          )}
          {payload.settings.showRam && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>RAM</span>
              <span>{m.ramUsagePct !== null ? `${m.ramUsagePct.toFixed(1)}%` : 'Unavailable'}</span>
            </div>
          )}
          {payload.settings.showGpu && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>GPU</span>
              <span>{m.gpuUsagePct !== null ? `${m.gpuUsagePct.toFixed(1)}%` : 'Unavailable'}</span>
            </div>
          )}
          {payload.settings.showVram && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>VRAM</span>
              <span>{formatGiB(m.vramUsedBytes)}</span>
            </div>
          )}
          {payload.settings.showTemp && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>TEMP</span>
              <span>
                {m.cpuTempC !== null
                  ? `${m.cpuTempC.toFixed(0)}C`
                  : m.gpuTempC !== null
                    ? `${m.gpuTempC.toFixed(0)}C`
                    : 'Unavailable'}
              </span>
            </div>
          )}
          {payload.settings.showFps && (
            <div className="flex justify-between gap-3">
              <span style={{ color: '#A6AEBA' }}>FPS</span>
              <span>{m.fps !== null ? m.fps.toFixed(0) : 'Not captured'}</span>
            </div>
          )}
        </div>
      )}
    </main>
  );
}
