import { describe, expect, it } from 'vitest';
import { achlysApi } from './lib/tauriBridge';

describe('Phase 5 Compatibility & Safety Policy Verification', () => {
  it('classifies Valorant competitively and preserves conservative compatibility for Roblox and Steam', async () => {
    const valorant = await achlysApi.inspectExecutable(
      'C:\\Riot Games\\VALORANT\\live\\VALORANT-Win64-Shipping.exe'
    );
    expect(valorant.suggestedSafetyTier).toBe('Competitive');

    const steamGame = await achlysApi.inspectExecutable(
      'D:\\SteamLibrary\\steamapps\\common\\ExampleGame\\ExampleGame.exe'
    );
    expect(steamGame.suggestedSafetyTier).toBe('Standard');

    const roblox = await achlysApi.inspectExecutable(
      'C:\\Users\\Player\\AppData\\Local\\Roblox\\Versions\\version-123\\RobloxPlayerBeta.exe'
    );
    expect(['Unknown', 'Standard']).toContain(roblox.suggestedSafetyTier);
  });

  it('protects system default communication and game launcher applications', async () => {
    const apps = await achlysApi.listProtectedApps();
    const names = apps.map((a) => a.displayName);
    expect(names).toContain('Discord');
    expect(names).toContain('OBS Studio');
    expect(names).toContain('Steam');
    expect(names).toContain('Riot Client');

    const discord = apps.find((a) => a.displayName === 'Discord');
    expect(discord?.isSystemDefault).toBe(true);
    await expect(achlysApi.removeProtectedApp(discord!.id)).rejects.toThrow();
  });

  it('blocks overlay opacity below 85% and keeps overlay OFF by default', async () => {
    const overlay = await achlysApi.getOverlaySettings();
    expect(overlay.globalEnabled).toBe(false);
    expect(overlay.opacityPct).toBeGreaterThanOrEqual(85);

    await expect(
      achlysApi.updateOverlaySettings({ ...overlay, opacityPct: 70 })
    ).rejects.toThrow(/85%/);
  });
});
