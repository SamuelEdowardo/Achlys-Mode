export type SafetyTier = 'Competitive' | 'Standard' | 'Unknown';
export type UiThemePreset = 'demon' | 'futuristic' | 'ghost' | 'pink';
export type OperatingMode = 'Gaming' | 'Efficiency';
export type PerformanceProfile = 'Eco' | 'Balanced' | 'Performance';
export type GamingModeState =
  | 'Inactive'
  | 'Preparing'
  | 'Active'
  | 'Suspended'
  | 'Restoring'
  | 'Error';
export type OverlayStatus =
  | 'Disabled'
  | 'Enabled'
  | 'BlockedBySafety'
  | 'TemporarilySuspended';
export type ActivationMode = 'Manual' | 'Automatic' | 'Hybrid';
export type AppCategory =
  | 'ProtectedApps'
  | 'EssentialSystem'
  | 'LowPriority'
  | 'BackgroundApps'
  | 'UnknownApps';

export type NavPageId =
  | 'cockpit'
  | 'library'
  | 'gaming-mode'
  | 'monitor'
  | 'overlay'
  | 'settings';

export interface GameEntry {
  id: string;
  displayName: string;
  exePath: string;
  installDir: string;
  publisherSignature: string | null;
  pathExists: boolean;
  safetyTier: SafetyTier;
  performanceProfile: PerformanceProfile;
  overlayOverride: 'Default' | 'ForceOff' | 'Allow' | string;
  focusEnabled: boolean;
  backgroundPolicy: 'MonitorOnly' | 'RecommendOnly' | 'SafeCloseApproved' | string;
  createdAt: string;
}

export interface NewGameInput {
  displayName: string;
  exePath: string;
  safetyTier: SafetyTier;
  performanceProfile: PerformanceProfile;
}

export interface UpdateGameProfileInput {
  gameId: string;
  displayName: string;
  exePath: string;
  safetyTier: SafetyTier;
  performanceProfile: PerformanceProfile;
  overlayOverride: string;
  focusEnabled: boolean;
  backgroundPolicy: string;
}

export interface DetectedGameInfo {
  gameId: string;
  displayName: string;
  pid: number;
  processName: string;
  exePath: string;
  safetyTier: SafetyTier;
  matchedByFullPath: boolean;
  identitySignals: string[];
}

export interface DiscoveredGameCandidate {
  displayName: string;
  exePath: string;
  source: string;
  suggestedSafetyTier: SafetyTier;
  suggestedPerformanceProfile: PerformanceProfile;
  signals: string[];
  alreadyRegistered: boolean;
}

export interface MonitorDescriptor {
  index: number;
  name: string;
  width: number;
  height: number;
  isPrimary: boolean;
}

export interface ExecutableInspection {
  suggestedName: string;
  suggestedSafetyTier: SafetyTier;
  publisherSignature: string | null;
  signals: string[];
  pathExists: boolean;
}

export interface AppSettings {
  theme: 'dark' | 'light';
  uiTheme: UiThemePreset;
  launchOnStartup: boolean;
  operatingMode: OperatingMode;
  defaultPerformanceProfile: PerformanceProfile;
  defaultActivationMode: ActivationMode;
  refreshIntervalMs: number;
  logLevel: string;
  confirmBeforeCloseApps: boolean;
  focusDndEnabled: boolean;
  prioritizeForegroundApp: boolean;
  minimizeToTray: boolean;
  globalHotkeyEnabled: boolean;
  focusExcludedProcesses: string[];
}

export interface OverlaySettings {
  globalEnabled: boolean;
  position: 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right' | string;
  opacityPct: number;
  showCpu: boolean;
  showRam: boolean;
  showGpu: boolean;
  showVram: boolean;
  showTemp: boolean;
  showFps: boolean;
  monitorIndex: number;
  hudScale: 'compact' | 'standard' | string;
}

export interface ProtectedApp {
  id: string;
  processName: string;
  displayName: string;
  isSystemDefault: boolean;
  allowNotificationsInFocus: boolean;
}

export interface SafetyPolicySummary {
  tier: SafetyTier;
  allowsOsOptimizations: boolean;
  allowsOverlay: boolean;
  allowsBackgroundRecommendations: boolean;
  description: string;
}

export interface SystemSnapshot {
  id: string;
  sessionId: string;
  targetSetting: string;
  originalValue: string;
  appliedValue: string;
  status: string;
  createdAt: string;
}

export interface AuditLogEntry {
  id: string;
  timestamp: string;
  module: string;
  action: string;
  target: string;
  beforeState: string | null;
  afterState: string | null;
  outcome: string;
}

export interface SessionLogEntry {
  id: string;
  gameId: string | null;
  gameName: string;
  startedAt: string;
  endedAt: string | null;
  durationSeconds: number;
  profileUsed: string;
  resourceSummary: string;
}

export interface SystemMetricsSample {
  timestampMs: number;
  cpuUsagePct: number | null;
  ramUsedBytes: number | null;
  ramTotalBytes: number | null;
  ramUsagePct: number | null;
  gpuUsagePct: number | null;
  vramUsedBytes: number | null;
  vramTotalBytes: number | null;
  cpuTempC: number | null;
  gpuTempC: number | null;
  fps: number | null;
  fpsSource?: string | null;
  sensorNotes: string[];
  desktopRuntimeAvailable?: boolean;
}

export interface DatabaseHealthReport {
  dbPath: string;
  schemaVersion: number;
  dbSizeBytes: number;
  integrityOk: boolean;
  integrityMessage: string;
  corruptionRecovered: boolean;
  recoveryNotice: string | null;
  lastBackupPath: string | null;
}

export interface BackgroundProcessItem {
  pid: number;
  processName: string;
  exePath: string;
  cpuUsagePct: number;
  memoryBytes: number;
  category: AppCategory;
  recommendationReason: string | null;
  canRequestGracefulClose: boolean;
}

export interface GracefulCloseOutcome {
  pid: number;
  processName: string;
  attempted: boolean;
  message: string;
}

export interface RecoveryReportItem {
  snapshotId: string;
  targetSetting: string;
  outcome: string;
  detail: string;
}

export interface ForegroundFocusInfo {
  pid: number;
  processName: string;
  displayName: string;
  exePath: string;
  category: AppCategory;
  safetyTier: SafetyTier;
  priorityStatus: string;
  priorityApplied: boolean;
}

export interface OverlayWindowPayload {
  status: OverlayStatus;
  operatingMode: OperatingMode;
  efficiencyActiveCount: number;
  settings: OverlaySettings;
  metrics: SystemMetricsSample;
  activeGameName: string | null;
  foregroundAppName: string | null;
  safetyTier: SafetyTier;
  uiTheme: UiThemePreset;
}

export interface CockpitStatusPayload {
  gamingModeState: GamingModeState;
  operatingMode: OperatingMode;
  efficiencyActiveCount: number;
  activeGame: GameEntry | null;
  detectedGame: DetectedGameInfo | null;
  foregroundApp: ForegroundFocusInfo | null;
  pendingHybridGame: DetectedGameInfo | null;
  activeSafetyTier: SafetyTier;
  overlayStatus: OverlayStatus;
  pendingRecoverySnapshots: SystemSnapshot[];
  latestMetrics: SystemMetricsSample;
  protectedAppsCount: number;
  backgroundCandidatesCount: number;
  focusDndEnabled: boolean;
  prioritizeForegroundApp: boolean;
  trayEnabled: boolean;
  globalHotkeyLabel: string;
  activationMode: ActivationMode;
  sessionId: string | null;
  sessionStartedAt: string | null;
  activePid: number | null;
  lastErrorMessage: string | null;
}
