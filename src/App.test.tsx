import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import App from './App';
import { ExternalOverlayWindow } from './views/ExternalOverlayWindow';

describe('Achlys Mode Phase 2 UI', () => {
  it('renders Cockpit in dark mode by default and toggles to light mode', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    expect(document.documentElement.dataset.theme).toBe('dark');
    const toggleBtn = screen.getAllByRole('button', { name: /Switch to Light/i })[0];
    fireEvent.click(toggleBtn);

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe('light');
    });
  });

  it('transitions through Active, Suspended, Active, and Inactive and logs session history', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Activate Gaming Mode' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Activate Gaming Mode' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Pause Session' })).toBeTruthy();
      expect(screen.getByText(/Manual Focus Session/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('switch', { name: 'Focus Boost: ON' }));
    await waitFor(() => {
      expect(screen.getByRole('switch', { name: 'Focus Boost: OFF' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Pause Session' }));
    await waitFor(() => {
      expect(screen.getByText('Suspended')).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Resume Session' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Resume Session' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Pause Session' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Restore System State' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Activate Gaming Mode' })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Performance Monitor' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('rowheader', { name: 'System Profile' })).toBeTruthy();
      expect(screen.getByText(/1 session\(s\) recorded/i)).toBeTruthy();
    });

    // Verify Performance Report JSON export triggers cleanly
    const origCreateObjectURL = URL.createObjectURL;
    const origRevokeObjectURL = URL.revokeObjectURL;
    URL.createObjectURL = vi.fn(() => 'blob:mock-report');
    URL.revokeObjectURL = vi.fn();
    try {
      fireEvent.click(screen.getByRole('button', { name: /Export Report \(JSON\)/i }));
      expect(screen.getByText(/Exported 1 recorded session\(s\) as JSON/i)).toBeTruthy();
    } finally {
      URL.createObjectURL = origCreateObjectURL;
      URL.revokeObjectURL = origRevokeObjectURL;
    }
  });

  it('inspects .exe path, edits a game profile, and updates per-game overlay overrides', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Game Library' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Game Library', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Add Game (.exe)' })[0]);
    const exeInput = screen.getByLabelText('Executable Path (.exe)');
    fireEvent.change(exeInput, {
      target: { value: 'C:\\Riot Games\\VALORANT\\live\\VALORANT-Win64-Shipping.exe' },
    });
    fireEvent.blur(exeInput);

    await waitFor(() => {
      expect(screen.getByText(/Detection Signals \(Suggested: Competitive\)/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Save Game' }));
    await waitFor(() => {
      expect(screen.getByText('VALORANT')).toBeTruthy();
    });

    // Edit game profile via Configure modal
    fireEvent.click(screen.getByRole('button', { name: 'Configure' }));
    const openDialog = document.querySelector('dialog[open]') as HTMLElement;
    expect(openDialog).toBeTruthy();
    fireEvent.change(within(openDialog).getByLabelText('Performance Profile'), {
      target: { value: 'Eco' },
    });
    fireEvent.click(within(openDialog).getByRole('button', { name: 'Save Profile' }));

    await waitFor(() => {
      expect(screen.getByText(/Eco \/ Overlay: Default/i)).toBeTruthy();
    });

    // Verify per-game overlay override respects AdaptiveSafetyEngine BlockedBySafety
    fireEvent.click(screen.getAllByRole('button', { name: 'Overlay Settings' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Overlay Settings', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('switch'));
    await waitFor(() => {
      expect(screen.getByText('BlockedBySafety')).toBeTruthy();
    });
  });

  it('validates and manages Protected Apps, Focus DND, and Background Inspector in Gaming Mode', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Gaming Mode' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Gaming Mode', level: 1 })).toBeTruthy();
      expect(screen.getByText('Discord')).toBeTruthy();
    });

    // Verify Focus DND toggle and Background App Inspector controls work cleanly
    const focusSwitch = screen.getByRole('switch', { name: /Focus DND/i });
    fireEvent.click(focusSwitch);
    await waitFor(() => {
      expect(screen.getByRole('switch', { name: 'Focus DND: OFF' })).toBeTruthy();
    });

    const fgSwitch = screen.getByRole('switch', { name: /Foreground Priority/i });
    fireEvent.click(fgSwitch);
    await waitFor(() => {
      expect(screen.getByRole('switch', { name: 'Foreground Priority: OFF' })).toBeTruthy();
    });

    fireEvent.change(screen.getByLabelText('Filter process category'), {
      target: { value: 'LowPriority' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Scan Running Processes' }));
    await waitFor(() => {
      expect(screen.getByText(/No background optimization candidates found/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Add App' }));
    expect(screen.getByText(/Process name .* and display name are required/i)).toBeTruthy();

    fireEvent.change(screen.getByLabelText('Application Name'), {
      target: { value: 'TeamSpeak' },
    });
    fireEvent.change(screen.getByLabelText('Process Executable'), {
      target: { value: 'ts3client_win64.exe' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add App' }));

    await waitFor(() => {
      expect(screen.getByText('TeamSpeak')).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Remove' }));
    await waitFor(() => {
      expect(screen.queryByText('TeamSpeak')).toBeNull();
    });
  });

  it('enforces overlay minimum opacity of 85% via step controls', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Overlay Settings' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Overlay Settings', level: 1 })).toBeTruthy();
    });

    const decBtn = screen.getByRole('button', { name: 'Decrease opacity by 1 percent' });
    for (let i = 0; i < 6; i++) {
      fireEvent.click(decBtn);
    }

    await waitFor(() => {
      expect(screen.getByText('85%')).toBeTruthy();
      expect((decBtn as HTMLButtonElement).disabled).toBe(true);
    });
  });

  it('supports database backup, audit log inspection, and two-step Reset Configuration in Settings', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Settings' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Settings', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Backup Database' }));
    await waitFor(() => {
      expect(screen.getByText(/Backup saved:/i)).toBeTruthy();
      expect(screen.getByText('BackupDatabase')).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Reset Configuration' }));
    expect(screen.getByRole('heading', { name: 'Reset Configuration?' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Confirm Reset' }));

    await waitFor(() => {
      expect(screen.getByText(/Configuration reset to defaults/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('switch', { name: 'Tray Enabled' }));
    await waitFor(() => {
      expect(screen.getByRole('switch', { name: 'Close App' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('switch', { name: 'Hotkey: ON' }));
    await waitFor(() => {
      expect(screen.getByRole('switch', { name: 'Hotkey: OFF' })).toBeTruthy();
    });
  });

  it('supports installed game scanner and foreground focus exclusions', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Game Library' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Scan Installed Games' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Scan Installed Games' }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /Local Library Discovery/i })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Gaming Mode' })[0]);
    await waitFor(() => {
      expect(screen.getByLabelText('Process name to exclude from foreground boost')).toBeTruthy();
    });
    fireEvent.change(screen.getByLabelText('Process name to exclude from foreground boost'), {
      target: { value: 'chrome.exe' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add Exclusion' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /chrome\.exe/i })).toBeTruthy();
    });
  });

  it('switches cleanly across Demon, Futuristic, Ghost, and Pink UI themes with Light/Dark parity', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Cockpit', level: 1 })).toBeTruthy();
    });

    expect(document.documentElement.dataset.skin).toBe('demon');

    fireEvent.click(screen.getByRole('button', { name: 'Futuristic' }));
    await waitFor(() => {
      expect(document.documentElement.dataset.skin).toBe('futuristic');
      expect(document.documentElement.dataset.theme).toBe('dark');
    });

    fireEvent.click(screen.getByRole('button', { name: 'Ghost' }));
    await waitFor(() => {
      expect(document.documentElement.dataset.skin).toBe('ghost');
      expect(document.documentElement.dataset.theme).toBe('dark');
    });

    fireEvent.click(screen.getByRole('button', { name: 'Pink' }));
    await waitFor(() => {
      expect(document.documentElement.dataset.skin).toBe('pink');
      expect(document.documentElement.dataset.theme).toBe('dark');
    });

    // Pink also supports toggling cleanly into Muted Dusty Rose Light.
    const toggleBtn = screen.getAllByRole('button', { name: /Switch to Light/i })[0];
    fireEvent.click(toggleBtn);
    await waitFor(() => {
      expect(document.documentElement.dataset.skin).toBe('pink');
      expect(document.documentElement.dataset.theme).toBe('light');
    });
  });

  it('displays Live FPS telemetry readiness card on Cockpit and FPS graph section on Monitor', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText('Live FPS')).toBeTruthy();
      expect(screen.getByRole('button', { name: 'FPS Graph' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'FPS Graph' }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /Frame rate telemetry \(Live FPS\)/i })).toBeTruthy();
    });
  });

  it('renders ExternalOverlayWindow safely when overlay is disabled by default', async () => {
    render(<ExternalOverlayWindow />);
    await waitFor(() => {
      expect(screen.getByText('ACHLYS OVERLAY')).toBeTruthy();
      expect(screen.getByText(/Overlay hidden \(Disabled\)/i)).toBeTruthy();
    });
  });

  it('switches to Light Mode (Efficiency), activates Eco throttling, and compacts settings DB', async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Light Mode (Efficiency)' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Light Mode (Efficiency)' }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'Light Mode Session' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Activate Light Mode' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Activate Light Mode' }));
    await waitFor(() => {
      expect(screen.getByText(/Efficiency Scope:/i)).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Restore System State' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Restore System State' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Activate Light Mode' })).toBeTruthy();
    });

    // Return operating mode to Gaming cleanly before DB compaction test
    const modeGroup = screen.getByRole('group', { name: 'Operating Mode' });
    fireEvent.click(within(modeGroup).getByRole('button', { name: 'Gaming Mode' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Activate Gaming Mode' })).toBeTruthy();
    });

    fireEvent.click(screen.getAllByRole('button', { name: 'Settings' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Compact Database' })).toBeTruthy();
      expect(screen.getByText(/Settings-only store/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Compact Database' }));
    await waitFor(() => {
      expect(screen.getByText(/Compacted settings-only database:/i)).toBeTruthy();
    });
  });
});
