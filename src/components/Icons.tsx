import type { SVGProps } from 'react';

type IconProps = SVGProps<SVGSVGElement>;

export function AchlysMonogram(props: IconProps) {
  return (
    <svg
      width="28"
      height="28"
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      {...props}
    >
      <path
        d="M16.5 3.5H47.5L60.5 16.5V47.5L47.5 60.5H16.5L3.5 47.5V16.5L16.5 3.5Z"
        fill="var(--crest-bg, #080507)"
        stroke="var(--crest-rim, var(--accent-text))"
        strokeWidth="2.8"
      />
      <path
        d="M17.5 36C11 27.5 11.5 16.5 16.5 9.5C16.5 18 17.5 24.5 21.5 29L17.5 36Z"
        fill="var(--crest-horn, #E11D48)"
      />
      <path
        d="M46.5 36C53 27.5 52.5 16.5 47.5 9.5C47.5 18 46.5 24.5 42.5 29L46.5 36Z"
        fill="var(--crest-horn, #E11D48)"
      />
      <path d="M30.6 14L15 50.5H23L30.6 30V14Z" fill="var(--crest-blade-l, #FB7185)" />
      <path d="M33.4 14L49 50.5H41L33.4 30V14Z" fill="var(--crest-blade-r, #F5EEF2)" />
      <path d="M32 34L36.2 40.5L32 47.5L27.8 40.5L32 34Z" fill="var(--crest-core, #F43F5E)" />
    </svg>
  );
}

export function CockpitIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M4 4H17L20 7V20H4V4Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M7.5 14.5L10.5 11L13.5 13.5L16.5 9" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" />
    </svg>
  );
}

export function LibraryIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M4 5H8V19H4V5Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M10 5H14V19H10V5Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M16 5L20 7V19H16V5Z" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function ShieldIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path
        d="M12 2.5L19.5 5.5V11.8C19.5 16.4 16.2 19.8 12 21.5C7.8 19.8 4.5 16.4 4.5 11.8V5.5L12 2.5Z"
        stroke="currentColor"
        strokeWidth="1.5"
      />
      <path d="M9.5 12L11.5 14L15 9.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" />
    </svg>
  );
}

export function ActivityIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path
        d="M2.5 12H6.5L9.5 5.5L14.5 18.5L17.5 12H21.5"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="square"
      />
    </svg>
  );
}

export function LayersIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M4 4H13.5L15 5.5V13H4V4Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M9 11H18.5L20 12.5V20H9V11Z" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function SlidersIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M4 7H20M4 17H20M9 4V10M15 14V20" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" />
    </svg>
  );
}

export function MenuIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M4 7H20M4 12H16M4 17H20" stroke="currentColor" strokeWidth="1.6" strokeLinecap="square" />
    </svg>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M6 6L18 18M18 6L6 18" stroke="currentColor" strokeWidth="1.6" strokeLinecap="square" />
    </svg>
  );
}

export function PanelCollapseIcon({ collapsed, ...props }: IconProps & { collapsed: boolean }) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M3 4H21V20H3V4Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M9 4V20" stroke="currentColor" strokeWidth="1.5" />
      {collapsed ? (
        <path d="M13 9L16.5 12L13 15" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" />
      ) : (
        <path d="M16.5 9L13 12L16.5 15" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" />
      )}
    </svg>
  );
}

export function ThemeIcon({ theme, ...props }: IconProps & { theme: 'dark' | 'light' }) {
  if (theme === 'dark') {
    return (
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
        <polygon points="12,7 16,9.5 16,14.5 12,17 8,14.5 8,9.5" stroke="currentColor" strokeWidth="1.5" />
        <path
          d="M12 2.5V4.5M12 19.5V21.5M2.5 12H4.5M19.5 12H21.5M5.3 5.3L6.8 6.8M17.2 17.2L18.7 18.7M18.7 5.3L17.2 6.8M6.8 17.2L5.3 18.7"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="square"
        />
      </svg>
    );
  }
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path
        d="M20 14.5A8 8 0 0 1 9.5 4A8 8 0 1 0 20 14.5Z"
        stroke="currentColor"
        strokeWidth="1.5"
      />
    </svg>
  );
}

export function PlayIcon(props: IconProps) {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path d="M7 5L19 12L7 19V5Z" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function RestoreIcon(props: IconProps) {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true" {...props}>
      <path
        d="M4 12A8 8 0 1 0 6.5 6.2L4 8.5M4 4V8.5H8.5"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="square"
      />
    </svg>
  );
}

export function CheckShapeIcon(props: IconProps) {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true" {...props}>
      <path d="M3 8.5L6.5 12L13 4.5" stroke="currentColor" strokeWidth="1.7" strokeLinecap="square" />
    </svg>
  );
}

export function WarnShapeIcon(props: IconProps) {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true" {...props}>
      <path d="M8 2L14.5 13.5H1.5L8 2Z" stroke="currentColor" strokeWidth="1.4" />
      <path d="M8 6.5V9.5M8 11.5V11.8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="square" />
    </svg>
  );
}

export function BlockShapeIcon(props: IconProps) {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true" {...props}>
      <polygon points="5,2 11,2 14,5 14,11 11,14 5,14 2,11 2,5" stroke="currentColor" strokeWidth="1.4" />
      <path d="M4.5 11.5L11.5 4.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="square" />
    </svg>
  );
}

export function NeutralShapeIcon(props: IconProps) {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true" {...props}>
      <path d="M4.5 3H13V11.5L11.5 13H3V4.5L4.5 3Z" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  );
}
