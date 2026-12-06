import { useState } from 'react';
import { ModalDialog } from '../components/ModalDialog';
import { StatusBadge } from '../components/StatusBadge';
import { achlysApi, isTauriRuntime, pickGameExecutable } from '../lib/tauriBridge';
import type {
  DetectedGameInfo,
  DiscoveredGameCandidate,
  ExecutableInspection,
  GameEntry,
  NewGameInput,
  PerformanceProfile,
  SafetyTier,
  UpdateGameProfileInput,
} from '../types/achlys';

interface GameLibraryViewProps {
  games: GameEntry[];
  detectedGame: DetectedGameInfo | null;
  activeGameId: string | null;
  loading: boolean;
  onAddGame: (input: NewGameInput) => Promise<void>;
  onUpdateGameProfile: (input: UpdateGameProfileInput) => Promise<void>;
  onRemoveGame: (gameId: string) => Promise<void>;
  onLaunchAndActivate: (gameId: string) => Promise<void>;
}

export function GameLibraryView({
  games,
  detectedGame,
  activeGameId,
  loading,
  onAddGame,
  onUpdateGameProfile,
  onRemoveGame,
  onLaunchAndActivate,
}: GameLibraryViewProps) {
  const [search, setSearch] = useState('');
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [configDraft, setConfigDraft] = useState<UpdateGameProfileInput | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);

  const [displayName, setDisplayName] = useState('');
  const [exePath, setExePath] = useState('');
  const [safetyTier, setSafetyTier] = useState<SafetyTier>('Standard');
  const [perfProfile, setPerfProfile] = useState<PerformanceProfile>('Balanced');
  const [inspection, setInspection] = useState<ExecutableInspection | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const [scanningGames, setScanningGames] = useState(false);
  const [discovered, setDiscovered] = useState<DiscoveredGameCandidate[] | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);
  const [importingPath, setImportingPath] = useState<string | null>(null);

  const filtered = games.filter((g) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return g.displayName.toLowerCase().includes(q) || g.exePath.toLowerCase().includes(q);
  });

  async function inspectSelectedPath(path: string) {
    if (!path.trim()) {
      setInspection(null);
      return;
    }
    const result = await achlysApi.inspectExecutable(path);
    setInspection(result);
    if (!displayName.trim()) {
      setDisplayName(result.suggestedName);
    }
    setSafetyTier(result.suggestedSafetyTier);
  }

  async function handleBrowseExeForAdd() {
    const picked = await pickGameExecutable();
    if (picked) {
      setExePath(picked);
      await inspectSelectedPath(picked);
    }
  }

  async function handleBrowseExeForEdit() {
    const picked = await pickGameExecutable();
    if (picked && configDraft) {
      setConfigDraft({ ...configDraft, exePath: picked });
    }
  }

  async function handleLocateMissingExe(game: GameEntry) {
    const picked = await pickGameExecutable();
    if (picked) {
      await onUpdateGameProfile({
        gameId: game.id,
        displayName: game.displayName,
        exePath: picked,
        safetyTier: game.safetyTier,
        performanceProfile: game.performanceProfile,
        overlayOverride: game.overlayOverride,
        focusEnabled: game.focusEnabled,
        backgroundPolicy: game.backgroundPolicy,
      });
    } else {
      openConfigureModal(game);
    }
  }

  function openConfigureModal(game: GameEntry) {
    setFormError(null);
    setConfigDraft({
      gameId: game.id,
      displayName: game.displayName,
      exePath: game.exePath,
      safetyTier: game.safetyTier,
      performanceProfile: game.performanceProfile,
      overlayOverride: game.overlayOverride,
      focusEnabled: game.focusEnabled,
      backgroundPolicy: game.backgroundPolicy,
    });
  }

  async function handleSubmitGame(event: React.FormEvent) {
    event.preventDefault();
    setFormError(null);
    if (!displayName.trim() || !exePath.trim()) {
      setFormError('Display name and executable (.exe) path are required.');
      return;
    }
    setSubmitting(true);
    try {
      await onAddGame({
        displayName: displayName.trim(),
        exePath: exePath.trim(),
        safetyTier,
        performanceProfile: perfProfile,
      });
      setDisplayName('');
      setExePath('');
      setSafetyTier('Standard');
      setPerfProfile('Balanced');
      setInspection(null);
      setAddModalOpen(false);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleSaveConfig(event: React.FormEvent) {
    event.preventDefault();
    if (!configDraft) return;
    setFormError(null);
    if (!configDraft.displayName.trim() || !configDraft.exePath.trim()) {
      setFormError('Display name and executable (.exe) path are required.');
      return;
    }
    setSubmitting(true);
    try {
      await onUpdateGameProfile(configDraft);
      setConfigDraft(null);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleLaunchClick(gameId: string) {
    setLaunchError(null);
    try {
      await onLaunchAndActivate(gameId);
    } catch (err) {
      setLaunchError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleScanInstalledGames() {
    setScanningGames(true);
    setScanError(null);
    try {
      const items = await achlysApi.scanInstalledGames();
      setDiscovered(items);
    } catch (err) {
      setScanError(err instanceof Error ? err.message : String(err));
    } finally {
      setScanningGames(false);
    }
  }

  async function handleImportCandidate(candidate: DiscoveredGameCandidate) {
    setImportingPath(candidate.exePath);
    try {
      await onAddGame({
        displayName: candidate.displayName,
        exePath: candidate.exePath,
        safetyTier: candidate.suggestedSafetyTier,
        performanceProfile: candidate.suggestedPerformanceProfile,
      });
      setDiscovered((prev) =>
        prev
          ? prev.map((item) =>
              item.exePath === candidate.exePath ? { ...item, alreadyRegistered: true } : item
            )
          : null
      );
    } finally {
      setImportingPath(null);
    }
  }

  return (
    <>
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div>
          <span className="telemetry-kicker block">ARSENAL // EXECUTABLE REGISTRY</span>
          <h1
            className="m-0 font-semibold"
            style={{ fontSize: 'clamp(1.25rem, 1.1rem + 0.5vw, 1.5rem)' }}
          >
            Game Library
          </h1>
          <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
            Register Windows game executables and bind each game to an Adaptive Safety profile.
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={scanningGames}
            onClick={handleScanInstalledGames}
            className="btn-secondary"
          >
            {scanningGames ? 'Scanning Libraries...' : 'Scan Installed Games'}
          </button>
          <button
            type="button"
            onClick={() => {
              setFormError(null);
              setAddModalOpen(true);
            }}
            className="btn-primary"
          >
            Add Game (.exe)
          </button>
        </div>
      </div>

      {(discovered !== null || scanError) && (
        <section aria-labelledby="scan-discovery-heading" className="surface-panel p-4 flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <h2 id="scan-discovery-heading" className="m-0 text-sm font-semibold">
              Local Library Discovery (Steam, Epic Games, Roblox)
            </h2>
            <button
              type="button"
              onClick={() => {
                setDiscovered(null);
                setScanError(null);
              }}
              className="btn-secondary min-h-[32px] px-2.5 text-xs"
            >
              Close
            </button>
          </div>
          {scanError ? (
            <p role="alert" className="m-0 text-xs" style={{ color: 'var(--status-danger-fg)' }}>
              Scan failed: {scanError}
            </p>
          ) : discovered && discovered.length === 0 ? (
            <p className="m-0 text-xs" style={{ color: 'var(--text-secondary)' }}>
              No local Steam, Epic Games, or Roblox manifests found. Use Add Game (.exe) for custom paths.
            </p>
          ) : (
            <ul className="list-none m-0 p-0 flex flex-col gap-2">
              {discovered?.map((item) => (
                <li
                  key={item.exePath}
                  className="p-3 border flex flex-col sm:flex-row sm:items-center justify-between gap-2"
                  style={{ borderRadius: 'var(--radius-sm)', borderColor: 'var(--border-subtle)' }}
                >
                  <div className="flex flex-col gap-0.5 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-sm font-semibold">{item.displayName}</span>
                      <StatusBadge
                        tone={item.suggestedSafetyTier === 'Standard' ? 'safe' : 'warn'}
                        label={`${item.source}: ${item.suggestedSafetyTier}`}
                      />
                    </div>
                    <span className="text-xs font-mono-data truncate" style={{ color: 'var(--text-muted)' }}>
                      {item.exePath}
                    </span>
                  </div>
                  <button
                    type="button"
                    disabled={item.alreadyRegistered || importingPath === item.exePath}
                    onClick={() => handleImportCandidate(item)}
                    className={item.alreadyRegistered ? 'btn-secondary text-xs' : 'btn-primary text-xs'}
                  >
                    {item.alreadyRegistered
                      ? 'Registered'
                      : importingPath === item.exePath
                        ? 'Importing...'
                        : 'Import Game'}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      {launchError && (
        <div
          role="alert"
          className="surface-panel p-3.5 text-sm"
          style={{ borderColor: 'var(--status-danger-fg)', color: 'var(--status-danger-fg)' }}
        >
          {launchError}
        </div>
      )}

      <div className="telemetry-frame p-4 flex flex-col gap-4">
        <div className="max-w-sm flex flex-col gap-1">
          <label
            htmlFor="library-search"
            className="text-xs font-medium"
            style={{ color: 'var(--text-secondary)' }}
          >
            Filter registered games
          </label>
          <input
            id="library-search"
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter by game name or .exe path"
            className="input-control"
          />
        </div>

        {loading && games.length === 0 ? (
          <p className="m-0 py-6 text-sm" style={{ color: 'var(--text-secondary)' }}>
            Reading registered games from local SQLite database...
          </p>
        ) : filtered.length === 0 ? (
          <div className="py-8 flex flex-col items-start gap-3">
            <p className="m-0 text-sm" style={{ color: 'var(--text-secondary)' }}>
              {games.length === 0
                ? 'No games added yet. Add a .exe file to assign a safety policy and optimization profile.'
                : 'No registered games match the current filter.'}
            </p>
            {games.length === 0 && (
              <button
                type="button"
                onClick={() => setAddModalOpen(true)}
                className="btn-secondary"
              >
                Add Game (.exe)
              </button>
            )}
          </div>
        ) : (
          <div
            className="table-wrapper"
            tabIndex={0}
            role="region"
            aria-label="Registered games table"
          >
            <table className="responsive-table">
              <thead>
                <tr>
                  <th scope="col">Game</th>
                  <th scope="col">Executable Path</th>
                  <th scope="col">Safety Tier</th>
                  <th scope="col">Profile &amp; Overlay</th>
                  <th scope="col">Actions</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((game) => {
                  const isRunning = detectedGame?.gameId === game.id || activeGameId === game.id;
                  return (
                    <tr key={game.id}>
                      <th scope="row" className="font-semibold">
                        <div className="flex items-center gap-2.5">
                          <span
                            aria-hidden="true"
                            className="inline-flex items-center justify-center w-8 h-8 text-xs font-semibold shrink-0"
                            style={{
                              borderRadius: 'var(--radius-sm)',
                              backgroundColor: 'var(--bg-nav-active)',
                              border: '1px solid var(--border-subtle)',
                            }}
                          >
                            {game.displayName.slice(0, 2).toUpperCase()}
                          </span>
                          <div className="flex flex-col">
                            <span>{game.displayName}</span>
                            {isRunning && (
                              <span className="text-xs" style={{ color: 'var(--status-safe-fg)' }}>
                                Active in session
                              </span>
                            )}
                          </div>
                        </div>
                      </th>
                      <td data-label="Executable Path" className="min-w-0 max-w-[260px]">
                        <div className="flex flex-col gap-1 min-w-0">
                          <span
                            className="font-mono-data text-xs truncate block"
                            title={game.exePath}
                            style={{ color: 'var(--text-secondary)' }}
                          >
                            {game.exePath}
                          </span>
                          {!game.pathExists && (
                            <div className="flex flex-wrap items-center gap-2">
                              <span
                                className="text-xs"
                                style={{ color: 'var(--status-danger-fg)' }}
                              >
                                Executable not found on disk
                              </span>
                              <button
                                type="button"
                                onClick={() => handleLocateMissingExe(game)}
                                className="btn-secondary text-xs min-h-[36px] px-2.5"
                              >
                                Locate .exe
                              </button>
                            </div>
                          )}
                        </div>
                      </td>
                      <td data-label="Safety Tier">
                        <StatusBadge
                          tone={game.safetyTier === 'Standard' ? 'safe' : 'warn'}
                          label={game.safetyTier}
                        />
                      </td>
                      <td data-label="Profile & Overlay">
                        <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                          {game.performanceProfile} / Overlay: {game.overlayOverride}
                        </span>
                      </td>
                      <td data-label="Actions">
                        <div className="flex flex-wrap gap-2">
                          <button
                            type="button"
                            disabled={!game.pathExists}
                            onClick={() => handleLaunchClick(game.id)}
                            className="btn-secondary text-xs min-h-[44px] px-3"
                          >
                            {isRunning ? 'Resume' : 'Launch & Activate'}
                          </button>
                          <button
                            type="button"
                            onClick={() => openConfigureModal(game)}
                            className="btn-secondary text-xs min-h-[44px] px-3"
                          >
                            Configure
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Add Game Modal */}
      <ModalDialog
        open={addModalOpen}
        title="Add Game (.exe)"
        onClose={() => {
          setAddModalOpen(false);
          setFormError(null);
        }}
      >
        <form onSubmit={handleSubmitGame} className="flex flex-col gap-4" noValidate>
          <div className="flex flex-col gap-1">
            <label htmlFor="game-exe-input" className="text-xs font-medium">
              Executable Path (.exe)
            </label>
            <div className="flex flex-col sm:flex-row gap-2">
              <input
                id="game-exe-input"
                type="text"
                value={exePath}
                onChange={(e) => setExePath(e.target.value)}
                onBlur={(e) => void inspectSelectedPath(e.target.value)}
                placeholder="C:\Games\Example\game.exe"
                required
                autoFocus
                className="input-control font-mono-data"
              />
              {isTauriRuntime() && (
                <button
                  type="button"
                  onClick={handleBrowseExeForAdd}
                  className="btn-secondary shrink-0"
                >
                  Browse .exe
                </button>
              )}
            </div>
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="game-name-input" className="text-xs font-medium">
              Game Display Name
            </label>
            <input
              id="game-name-input"
              type="text"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              placeholder="e.g. Valorant"
              required
              className="input-control"
            />
          </div>

          {inspection && inspection.signals.length > 0 && (
            <div
              className="p-3 border text-xs flex flex-col gap-1"
              style={{
                borderRadius: 'var(--radius-sm)',
                borderColor: 'var(--border-subtle)',
                color: 'var(--text-secondary)',
              }}
            >
              <strong style={{ color: 'var(--text-primary)' }}>
                Detection Signals (Suggested: {inspection.suggestedSafetyTier})
              </strong>
              {inspection.signals.map((sig) => (
                <span key={sig}>{sig}</span>
              ))}
            </div>
          )}

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label htmlFor="game-safety-select" className="text-xs font-medium">
                Safety Tier
              </label>
              <select
                id="game-safety-select"
                value={safetyTier}
                onChange={(e) => setSafetyTier(e.target.value as SafetyTier)}
                className="input-control"
              >
                <option value="Competitive">Competitive (Read-Only)</option>
                <option value="Standard">Standard</option>
                <option value="Unknown">Unknown (Cautious)</option>
              </select>
            </div>

            <div className="flex flex-col gap-1">
              <label htmlFor="game-perf-select" className="text-xs font-medium">
                Performance Profile
              </label>
              <select
                id="game-perf-select"
                value={perfProfile}
                onChange={(e) => setPerfProfile(e.target.value as PerformanceProfile)}
                className="input-control"
              >
                <option value="Eco">Eco</option>
                <option value="Balanced">Balanced</option>
                <option value="Performance">Performance</option>
              </select>
            </div>
          </div>

          {formError && (
            <p role="alert" className="m-0 text-sm" style={{ color: 'var(--status-danger-fg)' }}>
              {formError}
            </p>
          )}

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={() => setAddModalOpen(false)}
              className="btn-secondary"
            >
              Cancel
            </button>
            <button type="submit" disabled={submitting} className="btn-primary">
              {submitting ? 'Saving...' : 'Save Game'}
            </button>
          </div>
        </form>
      </ModalDialog>

      {/* Configure Game Profile Modal */}
      <ModalDialog
        open={configDraft !== null}
        title={configDraft ? `Configure ${configDraft.displayName}` : 'Configure Game'}
        onClose={() => {
          setConfigDraft(null);
          setFormError(null);
        }}
      >
        {configDraft && (
          <form onSubmit={handleSaveConfig} className="flex flex-col gap-4" noValidate>
            <div className="flex flex-col gap-1">
              <label htmlFor="edit-game-name" className="text-xs font-medium">
                Game Display Name
              </label>
              <input
                id="edit-game-name"
                type="text"
                value={configDraft.displayName}
                onChange={(e) =>
                  setConfigDraft({ ...configDraft, displayName: e.target.value })
                }
                required
                className="input-control"
              />
            </div>

            <div className="flex flex-col gap-1">
              <label htmlFor="edit-game-exe" className="text-xs font-medium">
                Executable Path (.exe)
              </label>
              <div className="flex flex-col sm:flex-row gap-2">
                <input
                  id="edit-game-exe"
                  type="text"
                  value={configDraft.exePath}
                  onChange={(e) =>
                    setConfigDraft({ ...configDraft, exePath: e.target.value })
                  }
                  required
                  className="input-control font-mono-data"
                />
                {isTauriRuntime() && (
                  <button
                    type="button"
                    onClick={handleBrowseExeForEdit}
                    className="btn-secondary shrink-0"
                  >
                    Browse .exe
                  </button>
                )}
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label htmlFor="edit-game-safety" className="text-xs font-medium">
                  Safety Tier
                </label>
                <select
                  id="edit-game-safety"
                  value={configDraft.safetyTier}
                  onChange={(e) =>
                    setConfigDraft({
                      ...configDraft,
                      safetyTier: e.target.value as SafetyTier,
                    })
                  }
                  className="input-control"
                >
                  <option value="Competitive">Competitive (Read-Only)</option>
                  <option value="Standard">Standard</option>
                  <option value="Unknown">Unknown (Cautious)</option>
                </select>
              </div>

              <div className="flex flex-col gap-1">
                <label htmlFor="edit-game-perf" className="text-xs font-medium">
                  Performance Profile
                </label>
                <select
                  id="edit-game-perf"
                  value={configDraft.performanceProfile}
                  onChange={(e) =>
                    setConfigDraft({
                      ...configDraft,
                      performanceProfile: e.target.value as PerformanceProfile,
                    })
                  }
                  className="input-control"
                >
                  <option value="Eco">Eco</option>
                  <option value="Balanced">Balanced</option>
                  <option value="Performance">Performance</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label htmlFor="edit-game-overlay" className="text-xs font-medium">
                  Per-Game Overlay Override
                </label>
                <select
                  id="edit-game-overlay"
                  value={configDraft.overlayOverride}
                  onChange={(e) =>
                    setConfigDraft({ ...configDraft, overlayOverride: e.target.value })
                  }
                  className="input-control"
                >
                  <option value="Default">Default (Follow Global)</option>
                  <option value="ForceOff">Force OFF</option>
                  <option value="Allow">Allow (Subject to Safety)</option>
                </select>
              </div>

              <div className="flex flex-col gap-1">
                <label htmlFor="edit-game-bg-policy" className="text-xs font-medium">
                  Background Policy
                </label>
                <select
                  id="edit-game-bg-policy"
                  value={configDraft.backgroundPolicy}
                  onChange={(e) =>
                    setConfigDraft({ ...configDraft, backgroundPolicy: e.target.value })
                  }
                  className="input-control"
                >
                  <option value="MonitorOnly">Monitor Only</option>
                  <option value="RecommendOnly">Recommend Only</option>
                  <option value="SafeCloseApproved">Safe Close (Approved)</option>
                </select>
              </div>
            </div>

            <label className="inline-flex items-center gap-2 text-sm min-h-[44px]">
              <input
                type="checkbox"
                checked={configDraft.focusEnabled}
                onChange={(e) =>
                  setConfigDraft({ ...configDraft, focusEnabled: e.target.checked })
                }
              />
              <span>Enable Focus / Do Not Disturb during this game</span>
            </label>

            {formError && (
              <p role="alert" className="m-0 text-sm" style={{ color: 'var(--status-danger-fg)' }}>
                {formError}
              </p>
            )}

            <div
              className="flex flex-wrap justify-between items-center gap-2 pt-3"
              style={{ borderTop: '1px solid var(--border-subtle)' }}
            >
              <button
                type="button"
                onClick={async () => {
                  const id = configDraft.gameId;
                  await onRemoveGame(id);
                  setConfigDraft(null);
                }}
                className="btn-danger-outline"
              >
                Remove From Library
              </button>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => setConfigDraft(null)}
                  className="btn-secondary"
                >
                  Cancel
                </button>
                <button type="submit" disabled={submitting} className="btn-primary">
                  {submitting ? 'Saving...' : 'Save Profile'}
                </button>
              </div>
            </div>
          </form>
        )}
      </ModalDialog>
    </>
  );
}
