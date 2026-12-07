import { useEffect, useRef, useState, type ReactNode } from 'react';
import type { NavPageId, UiThemePreset } from '../types/achlys';
import {
  AchlysMonogram,
  ActivityIcon,
  CloseIcon,
  CockpitIcon,
  LayersIcon,
  LibraryIcon,
  MenuIcon,
  PanelCollapseIcon,
  ShieldIcon,
  SlidersIcon,
  ThemeIcon,
} from './Icons';

interface NavGroup {
  label: string;
  items: { id: NavPageId; title: string; icon: (props: { className?: string }) => ReactNode }[];
}

const NAV_GROUPS: NavGroup[] = [
  {
    label: 'Control',
    items: [
      { id: 'cockpit', title: 'Cockpit', icon: (p) => <CockpitIcon {...p} /> },
      { id: 'library', title: 'Game Library', icon: (p) => <LibraryIcon {...p} /> },
      { id: 'gaming-mode', title: 'Gaming Mode', icon: (p) => <ShieldIcon {...p} /> },
    ],
  },
  {
    label: 'Diagnostics',
    items: [
      { id: 'monitor', title: 'Performance Monitor', icon: (p) => <ActivityIcon {...p} /> },
      { id: 'overlay', title: 'Overlay Settings', icon: (p) => <LayersIcon {...p} /> },
    ],
  },
  {
    label: 'System',
    items: [{ id: 'settings', title: 'Settings', icon: (p) => <SlidersIcon {...p} /> }],
  },
];

const SKIN_META: Record<UiThemePreset, { short: string; label: string; kicker: string }> = {
  demon: { short: 'Demon', label: 'Demon', kicker: 'SYS.NODE // ABYSS' },
  futuristic: { short: 'Cyber', label: 'Futuristic', kicker: 'SYS.NODE // CYBER' },
  ghost: { short: 'Ghost', label: 'Ghost', kicker: 'SYS.NODE // GHOST' },
  pink: { short: 'Pink', label: 'Pink', kicker: 'SAKURA // ROSE HUD' },
};

const SKIN_ORDER: UiThemePreset[] = ['demon', 'futuristic', 'ghost', 'pink'];

interface ShellProps {
  activePage: NavPageId;
  onNavigate: (page: NavPageId) => void;
  theme: 'dark' | 'light';
  uiTheme: UiThemePreset;
  onToggleTheme: () => void;
  onSelectUiTheme: (skin: UiThemePreset) => void;
  isDesktopRuntime: boolean;
  children: ReactNode;
}

export function Shell({
  activePage,
  onNavigate,
  theme,
  uiTheme,
  onToggleTheme,
  onSelectUiTheme,
  isDesktopRuntime,
  children,
}: ShellProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const drawerRef = useRef<HTMLDialogElement | null>(null);

  useEffect(() => {
    const el = drawerRef.current;
    if (!el) return;
    if (drawerOpen && !el.open) {
      el.showModal();
    } else if (!drawerOpen && el.open) {
      el.close();
    }
  }, [drawerOpen]);

  function selectPage(page: NavPageId) {
    onNavigate(page);
    setDrawerOpen(false);
  }

  function handleDrawerBackdropClick(event: React.MouseEvent<HTMLDialogElement>) {
    const el = drawerRef.current;
    if (!el) return;
    const sheet = el.querySelector('[data-drawer-sheet]');
    if (sheet && !sheet.contains(event.target as Node)) {
      el.close();
    }
  }

  const themeActionLabel = theme === 'dark' ? 'Switch to Light' : 'Switch to Dark';
  const currentSkinMeta = SKIN_META[uiTheme] ?? SKIN_META.demon;
  const nextCycleSkin = SKIN_ORDER[(SKIN_ORDER.indexOf(uiTheme) + 1) % SKIN_ORDER.length];

  return (
    <div
      className="min-h-screen md:h-screen md:overflow-hidden flex flex-col md:flex-row"
      style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--text-primary)' }}
    >
      <a href="#main-content" className="skip-link">
        Skip to main content
      </a>

      {/* Compact mobile/narrow top bar (< 768px) */}
      <header
        className="flex md:hidden items-center justify-between gap-3 px-4 py-2.5"
        style={{
          backgroundColor: 'var(--bg-surface)',
          borderBottom: '1px solid var(--border-subtle)',
        }}
      >
        <div className="flex items-center gap-2.5 min-w-0">
          <AchlysMonogram className="shrink-0" />
          <div className="min-w-0 flex flex-col">
            <span className="text-sm font-semibold tracking-wide truncate">ACHLYS MODE</span>
            <span className="telemetry-kicker truncate">{currentSkinMeta.kicker}</span>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onToggleTheme}
            className="btn-secondary min-h-[44px] px-3 text-xs"
          >
            <ThemeIcon theme={theme} />
            <span>{theme === 'dark' ? 'Dark' : 'Light'}</span>
            <span className="visually-hidden">
              {' '}
              theme, switch to {theme === 'dark' ? 'Light' : 'Dark'}
            </span>
          </button>
          <button
            type="button"
            onClick={() => setDrawerOpen(true)}
            aria-expanded={drawerOpen}
            aria-controls="mobile-nav-drawer"
            className="btn-secondary min-h-[44px] px-3"
          >
            <MenuIcon />
            <span>Menu</span>
          </button>
        </div>
      </header>

      {/* Native top-layer navigation drawer for narrow windows (< 768px) */}
      <dialog
        ref={drawerRef}
        id="mobile-nav-drawer"
        className="achlys-drawer"
        aria-label="Primary navigation"
        onClose={() => setDrawerOpen(false)}
        onClick={handleDrawerBackdropClick}
      >
        <div data-drawer-sheet className="flex flex-col h-full p-4 gap-5">
          <div
            className="flex items-center justify-between gap-2 pb-3"
            style={{ borderBottom: '1px solid var(--border-subtle)' }}
          >
            <div className="flex items-center gap-2.5">
              <AchlysMonogram />
              <span className="text-sm font-semibold tracking-wide">ACHLYS MODE</span>
            </div>
            <button
              type="button"
              autoFocus
              onClick={() => drawerRef.current?.close()}
              aria-label="Close menu"
              className="btn-secondary min-h-[44px] min-w-[44px] px-2.5"
            >
              <CloseIcon />
            </button>
          </div>

          <nav aria-label="Mobile navigation" className="flex-1 flex flex-col gap-5 overflow-y-auto">
            {NAV_GROUPS.map((group) => (
              <div key={group.label} className="flex flex-col gap-1">
                <p
                  className="px-3 m-0 text-xs font-semibold"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {group.label}
                </p>
                <ul className="list-none m-0 p-0 flex flex-col gap-1">
                  {group.items.map((item) => {
                    const isActive = activePage === item.id;
                    return (
                      <li key={item.id}>
                        <button
                          type="button"
                          onClick={() => selectPage(item.id)}
                          aria-current={isActive ? 'page' : undefined}
                          className="nav-item-btn w-full min-h-[44px] px-3 flex items-center gap-3 text-sm text-left"
                          style={{
                            borderRadius: 'var(--radius-sm)',
                            backgroundColor: isActive ? 'var(--bg-nav-active)' : 'transparent',
                            borderLeft: isActive
                              ? '3px solid var(--accent-text)'
                              : '3px solid transparent',
                            fontWeight: isActive ? 600 : 500,
                            color: isActive ? 'var(--text-primary)' : 'var(--text-secondary)',
                          }}
                        >
                          {item.icon({ className: 'shrink-0' })}
                          <span>{item.title}</span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            ))}
          </nav>

          <div
            className="pt-3 flex flex-col gap-2"
            style={{ borderTop: '1px solid var(--border-subtle)' }}
          >
            <span className="telemetry-kicker px-1">UI THEME</span>
            <div className="grid grid-cols-2 gap-1.5" role="group" aria-label="Mobile UI theme selector">
              {SKIN_ORDER.map((skinId) => {
                const selected = uiTheme === skinId;
                return (
                  <button
                    key={skinId}
                    type="button"
                    aria-pressed={selected}
                    onClick={() => onSelectUiTheme(skinId)}
                    className="btn-secondary min-h-[36px] px-2 py-1 text-xs"
                    style={{
                      borderColor: selected ? 'var(--accent-text)' : 'var(--border-control)',
                      backgroundColor: selected ? 'var(--bg-nav-active)' : 'var(--bg-surface)',
                      color: selected ? 'var(--accent-text)' : 'var(--text-secondary)',
                    }}
                  >
                    {SKIN_META[skinId].label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </dialog>

      {/* Desktop navigation rail (>= 768px) */}
      <aside
        className="hidden md:flex flex-col shrink-0 rail-aside"
        style={{
          width: collapsed ? '72px' : '256px',
          backgroundColor: 'var(--bg-surface)',
          borderRight: '1px solid var(--border-subtle)',
        }}
      >
        <div
          className="flex items-center justify-between gap-2 px-3 py-3"
          style={{ borderBottom: '1px solid var(--border-subtle)' }}
        >
          {!collapsed && (
            <div className="flex items-center gap-2.5 min-w-0 pl-1">
              <AchlysMonogram className="shrink-0" />
              <div className="min-w-0 flex flex-col">
                <span className="text-sm font-semibold tracking-wide truncate">ACHLYS MODE</span>
                <span className="telemetry-kicker truncate">{currentSkinMeta.kicker}</span>
              </div>
            </div>
          )}
          <button
            type="button"
            onClick={() => setCollapsed((c) => !c)}
            aria-expanded={!collapsed}
            aria-label={collapsed ? 'Expand navigation' : 'Collapse navigation'}
            className="btn-secondary min-h-[44px] min-w-[44px] px-2.5 mx-auto md:mx-0"
            title={collapsed ? 'Expand navigation' : 'Collapse navigation'}
          >
            <PanelCollapseIcon collapsed={collapsed} />
          </button>
        </div>

        <nav aria-label="Primary" className="flex-1 flex flex-col gap-5 p-2.5 overflow-y-auto">
          {NAV_GROUPS.map((group) => (
            <div key={group.label} className="flex flex-col gap-1">
              {!collapsed && (
                <p
                  className="px-3 m-0 text-xs font-semibold"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {group.label}
                </p>
              )}
              <ul className="list-none m-0 p-0 flex flex-col gap-1">
                {group.items.map((item) => {
                  const isActive = activePage === item.id;
                  return (
                    <li key={item.id}>
                      <button
                        type="button"
                        onClick={() => selectPage(item.id)}
                        aria-current={isActive ? 'page' : undefined}
                        aria-label={collapsed ? item.title : undefined}
                        title={collapsed ? item.title : undefined}
                        className={`nav-item-btn w-full min-h-[44px] flex items-center gap-3 text-sm ${
                          collapsed ? 'justify-center px-2' : 'px-3 text-left'
                        }`}
                        style={{
                          borderRadius: 'var(--radius-sm)',
                          backgroundColor: isActive ? 'var(--bg-nav-active)' : 'transparent',
                          borderLeft: isActive
                            ? '3px solid var(--accent-text)'
                            : '3px solid transparent',
                          fontWeight: isActive ? 600 : 500,
                          color: isActive ? 'var(--text-primary)' : 'var(--text-secondary)',
                        }}
                      >
                        {item.icon({ className: 'shrink-0' })}
                        {!collapsed && <span className="truncate">{item.title}</span>}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </nav>

        <div
          className="p-2.5 flex flex-col gap-2"
          style={{ borderTop: '1px solid var(--border-subtle)' }}
        >
          {!collapsed ? (
            <div className="flex flex-col gap-1.5">
              <div className="px-1 flex items-center justify-between gap-2">
                <span className="telemetry-kicker">UI THEME</span>
                <span className="text-[11px] font-mono-data" style={{ color: 'var(--text-muted)' }}>
                  {currentSkinMeta.label}
                </span>
              </div>
              <div className="grid grid-cols-2 gap-1.5" role="group" aria-label="UI theme selector">
                {SKIN_ORDER.map((skinId) => {
                  const selected = uiTheme === skinId;
                  return (
                    <button
                      key={skinId}
                      type="button"
                      aria-pressed={selected}
                      onClick={() => onSelectUiTheme(skinId)}
                      className="btn-secondary min-h-[34px] px-2 py-1 text-xs"
                      style={{
                        borderColor: selected ? 'var(--accent-text)' : 'var(--border-control)',
                        backgroundColor: selected ? 'var(--bg-nav-active)' : 'var(--bg-surface)',
                        color: selected ? 'var(--accent-text)' : 'var(--text-secondary)',
                        fontWeight: selected ? 600 : 500,
                      }}
                    >
                      {SKIN_META[skinId].label}
                    </button>
                  );
                })}
              </div>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => onSelectUiTheme(nextCycleSkin)}
              aria-label={`Switch UI theme (${SKIN_META[nextCycleSkin].label})`}
              title={`Theme: ${currentSkinMeta.label} (click for ${SKIN_META[nextCycleSkin].label})`}
              className="btn-secondary w-full min-h-[40px] px-2 text-[11px] font-mono-data"
            >
              {currentSkinMeta.short}
            </button>
          )}
          {!collapsed && (
            <div className="px-2 flex items-center justify-between gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
              <span className="font-mono-data">
                {isDesktopRuntime ? 'ENGINE: TAURI' : 'MODE: PREVIEW'}
              </span>
              <span className="telemetry-kicker">v1.0-RC1</span>
            </div>
          )}
          <button
            type="button"
            onClick={onToggleTheme}
            aria-label={collapsed ? themeActionLabel : undefined}
            title={themeActionLabel}
            className={`btn-secondary w-full min-h-[44px] text-xs ${
              collapsed ? 'justify-center px-2' : 'justify-between px-3'
            }`}
          >
            <span className="inline-flex items-center gap-2">
              <ThemeIcon theme={theme} />
              {!collapsed && <span>{theme === 'dark' ? 'Dark Theme' : 'Light Theme'}</span>}
            </span>
            {!collapsed && (
              <span style={{ color: 'var(--accent-text)' }}>
                {theme === 'dark' ? 'Light' : 'Dark'}
              </span>
            )}
          </button>
        </div>
      </aside>

      <main
        id="main-content"
        tabIndex={-1}
        className="flex-1 min-w-0 p-4 sm:p-6 lg:p-8 overflow-y-auto"
      >
        <div className="max-w-5xl mx-auto flex flex-col gap-6">{children}</div>
      </main>
    </div>
  );
}
