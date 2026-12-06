import {
  BlockShapeIcon,
  CheckShapeIcon,
  NeutralShapeIcon,
  WarnShapeIcon,
} from './Icons';

export type BadgeTone = 'safe' | 'warn' | 'danger' | 'neutral';

interface StatusBadgeProps {
  tone: BadgeTone;
  label: string;
}

export function StatusBadge({ tone, label }: StatusBadgeProps) {
  const toneStyles: Record<BadgeTone, { color: string; backgroundColor: string; borderColor: string }> = {
    safe: {
      color: 'var(--status-safe-badge-fg)',
      backgroundColor: 'var(--status-safe-badge-bg)',
      borderColor: 'var(--status-safe-fg)',
    },
    warn: {
      color: 'var(--status-warn-badge-fg)',
      backgroundColor: 'var(--status-warn-badge-bg)',
      borderColor: 'var(--accent-text)',
    },
    danger: {
      color: 'var(--status-danger-badge-fg)',
      backgroundColor: 'var(--status-danger-badge-bg)',
      borderColor: 'var(--status-danger-fg)',
    },
    neutral: {
      color: 'var(--text-secondary)',
      backgroundColor: 'var(--bg-surface-hover)',
      borderColor: 'var(--border-control)',
    },
  };

  return (
    <span
      className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-semibold border"
      style={{
        borderRadius: 'var(--radius-sm)',
        ...toneStyles[tone],
      }}
    >
      {tone === 'safe' && <CheckShapeIcon />}
      {tone === 'warn' && <WarnShapeIcon />}
      {tone === 'danger' && <BlockShapeIcon />}
      {tone === 'neutral' && <NeutralShapeIcon />}
      <span>{label}</span>
    </span>
  );
}
