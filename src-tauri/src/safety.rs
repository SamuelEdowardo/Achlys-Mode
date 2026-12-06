use crate::models::{
    AppCategory, GamingModeState, OverlaySettings, OverlayStatus, PolicyCheckResult, ProtectedApp,
    SafetyTier,
};

const ESSENTIAL_SYSTEM_PROCESSES: &[&str] = &[
    "system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "explorer.exe",
    "dwm.exe",
    "vgk.sys",
    "vgc.exe",
    "vanguard",
];

pub struct AdaptiveSafetyEngine;

impl AdaptiveSafetyEngine {
    /// Enforce backend policy validation so the frontend cannot bypass safety bounds.
    pub fn evaluate_gaming_activation(
        &self,
        tier: SafetyTier,
        overlay_settings: &OverlaySettings,
        game_overlay_override: Option<&str>,
    ) -> PolicyCheckResult {
        let overlay_status = self.resolve_overlay_status(
            tier,
            overlay_settings,
            game_overlay_override,
            GamingModeState::Active,
        );
        match tier {
            SafetyTier::Competitive => PolicyCheckResult {
                allowed: true,
                overlay_status,
                reason: "Competitive policy active: read-only monitoring only; game processes and anti-cheat stay untouched.".to_string(),
            },
            SafetyTier::Standard => PolicyCheckResult {
                allowed: true,
                overlay_status,
                reason: "Standard policy active: validated Windows optimizations allowed within reversible snapshot bounds.".to_string(),
            },
            SafetyTier::Unknown => PolicyCheckResult {
                allowed: true,
                overlay_status,
                reason: "Unknown policy active: read-only monitoring until game identity and compatibility are confirmed.".to_string(),
            },
        }
    }

    pub fn resolve_overlay_status(
        &self,
        tier: SafetyTier,
        overlay_settings: &OverlaySettings,
        game_overlay_override: Option<&str>,
        gaming_state: GamingModeState,
    ) -> OverlayStatus {
        if !overlay_settings.global_enabled {
            return OverlayStatus::Disabled;
        }
        if matches!(game_overlay_override, Some("ForceOff")) {
            return OverlayStatus::Disabled;
        }
        match tier {
            SafetyTier::Competitive | SafetyTier::Unknown => OverlayStatus::BlockedBySafety,
            SafetyTier::Standard => match gaming_state {
                GamingModeState::Suspended | GamingModeState::Preparing | GamingModeState::Restoring => {
                    OverlayStatus::TemporarilySuspended
                }
                _ => OverlayStatus::Enabled,
            },
        }
    }

    pub fn classify_process(
        &self,
        process_name: &str,
        protected_apps: &[ProtectedApp],
    ) -> AppCategory {
        let lower = process_name.trim().to_ascii_lowercase();
        if ESSENTIAL_SYSTEM_PROCESSES
            .iter()
            .any(|sys_proc| *sys_proc == lower)
        {
            return AppCategory::EssentialSystem;
        }
        if protected_apps
            .iter()
            .any(|p| p.process_name.to_ascii_lowercase() == lower)
        {
            return AppCategory::ProtectedApps;
        }
        AppCategory::UnknownApps
    }

    pub fn can_request_graceful_close(&self, category: AppCategory) -> bool {
        matches!(category, AppCategory::LowPriority | AppCategory::BackgroundApps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competitive_blocks_overlay_even_when_global_enabled() {
        let engine = AdaptiveSafetyEngine;
        let overlay = OverlaySettings {
            global_enabled: true,
            position: "top-right".to_string(),
            opacity_pct: 90,
            show_cpu: true,
            show_ram: true,
            show_gpu: true,
            show_vram: false,
            show_temp: false,
            show_fps: false,
        };

        let result = engine.evaluate_gaming_activation(SafetyTier::Competitive, &overlay, None);
        assert_eq!(result.overlay_status, OverlayStatus::BlockedBySafety);
    }

    #[test]
    fn valorant_and_vanguard_stay_read_only_and_overlay_blocked() {
        let engine = AdaptiveSafetyEngine;
        let overlay = OverlaySettings {
            global_enabled: true,
            position: "top-right".to_string(),
            opacity_pct: 90,
            show_cpu: true,
            show_ram: true,
            show_gpu: true,
            show_vram: true,
            show_temp: true,
            show_fps: false,
        };

        let result = engine.evaluate_gaming_activation(
            SafetyTier::Competitive,
            &overlay,
            Some("Allow"),
        );
        assert_eq!(result.overlay_status, OverlayStatus::BlockedBySafety);

        let suspended = engine.resolve_overlay_status(
            SafetyTier::Standard,
            &overlay,
            Some("Allow"),
            GamingModeState::Suspended,
        );
        assert_eq!(suspended, OverlayStatus::TemporarilySuspended);
    }

    #[test]
    fn protected_and_essential_apps_cannot_be_closed() {
        let engine = AdaptiveSafetyEngine;
        let protected = vec![ProtectedApp {
            id: "1".to_string(),
            process_name: "discord.exe".to_string(),
            display_name: "Discord".to_string(),
            is_system_default: true,
            allow_notifications_in_focus: true,
        }];

        assert_eq!(
            engine.classify_process("Discord.exe", &protected),
            AppCategory::ProtectedApps
        );
        assert_eq!(
            engine.classify_process("vgc.exe", &protected),
            AppCategory::EssentialSystem
        );
        assert!(!engine.can_request_graceful_close(AppCategory::ProtectedApps));
        assert!(!engine.can_request_graceful_close(AppCategory::EssentialSystem));
    }
}
