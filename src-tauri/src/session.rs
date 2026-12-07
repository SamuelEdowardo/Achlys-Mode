use std::collections::HashSet;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::models::{GamingModeState, SessionLogEntry, SystemMetricsSample};

pub struct GameSessionManager {
    pub state: GamingModeState,
    pub session_id: Option<String>,
    pub active_game_id: Option<String>,
    pub active_game_name: Option<String>,
    pub profile_used: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub tracked_pid: Option<u32>,
    pub last_error_message: Option<String>,
    pub dismissed_hybrid_games: HashSet<String>,
    cpu_sum: f64,
    ram_sum: f64,
    sample_count: u64,
    gpu_sum: f64,
    gpu_count: u64,
    cpu_temp_sum: f64,
    cpu_temp_count: u64,
}

impl GameSessionManager {
    pub fn new() -> Self {
        Self {
            state: GamingModeState::Inactive,
            session_id: None,
            active_game_id: None,
            active_game_name: None,
            profile_used: None,
            started_at: None,
            tracked_pid: None,
            last_error_message: None,
            dismissed_hybrid_games: HashSet::new(),
            cpu_sum: 0.0,
            ram_sum: 0.0,
            sample_count: 0,
            gpu_sum: 0.0,
            gpu_count: 0,
            cpu_temp_sum: 0.0,
            cpu_temp_count: 0,
        }
    }

    pub fn can_transition(from: GamingModeState, to: GamingModeState) -> bool {
        matches!(
            (from, to),
            (GamingModeState::Inactive, GamingModeState::Preparing)
                | (GamingModeState::Preparing, GamingModeState::Active)
                | (GamingModeState::Preparing, GamingModeState::Error)
                | (GamingModeState::Active, GamingModeState::Suspended)
                | (GamingModeState::Active, GamingModeState::Restoring)
                | (GamingModeState::Active, GamingModeState::Error)
                | (GamingModeState::Suspended, GamingModeState::Active)
                | (GamingModeState::Suspended, GamingModeState::Restoring)
                | (GamingModeState::Suspended, GamingModeState::Error)
                | (GamingModeState::Restoring, GamingModeState::Inactive)
                | (GamingModeState::Restoring, GamingModeState::Error)
                | (GamingModeState::Error, GamingModeState::Restoring)
                | (GamingModeState::Error, GamingModeState::Inactive)
        )
    }

    pub fn transition_to(&mut self, next: GamingModeState) -> Result<(), String> {
        if self.state == next {
            return Ok(());
        }
        if !Self::can_transition(self.state, next) {
            return Err(format!(
                "Invalid Gaming Mode state transition: {} -> {}",
                self.state.as_str(),
                next.as_str()
            ));
        }
        self.state = next;
        Ok(())
    }

    pub fn begin_session(
        &mut self,
        game_id: Option<String>,
        game_name: String,
        profile_used: String,
        tracked_pid: Option<u32>,
    ) -> Result<String, String> {
        self.transition_to(GamingModeState::Preparing)?;
        let session_id = Uuid::new_v4().to_string();
        self.session_id = Some(session_id.clone());
        self.active_game_id = game_id;
        self.active_game_name = Some(game_name);
        self.profile_used = Some(profile_used);
        self.started_at = Some(Utc::now());
        self.tracked_pid = tracked_pid;
        self.last_error_message = None;
        self.reset_counters();

        self.transition_to(GamingModeState::Active)?;
        Ok(session_id)
    }

    pub fn record_sample(&mut self, sample: &SystemMetricsSample) {
        if self.state != GamingModeState::Active {
            return;
        }
        self.cpu_sum += f64::from(sample.cpu_usage_pct);
        self.ram_sum += f64::from(sample.ram_usage_pct);
        self.sample_count += 1;
        if let Some(gpu) = sample.gpu_usage_pct {
            self.gpu_sum += f64::from(gpu);
            self.gpu_count += 1;
        }
        if let Some(temp) = sample.cpu_temp_c {
            self.cpu_temp_sum += f64::from(temp);
            self.cpu_temp_count += 1;
        }
    }

    pub fn suspend_session(&mut self) -> Result<(), String> {
        self.transition_to(GamingModeState::Suspended)
    }

    pub fn resume_session(&mut self) -> Result<(), String> {
        self.transition_to(GamingModeState::Active)
    }

    pub fn fail_session(&mut self, reason: String) {
        self.last_error_message = Some(reason);
        let _ = self.transition_to(GamingModeState::Error);
    }

    pub fn finish_session(&mut self) -> Result<Option<SessionLogEntry>, String> {
        if self.state == GamingModeState::Inactive {
            return Ok(None);
        }
        self.transition_to(GamingModeState::Restoring)?;

        let ended_at = Utc::now();
        let entry = match (
            self.session_id.take(),
            self.active_game_name.take(),
            self.started_at.take(),
        ) {
            (Some(id), Some(game_name), Some(started)) => {
                let duration_seconds = (ended_at - started).num_seconds().max(0);
                let summary = if self.sample_count > 0 {
                    let avg_cpu = self.cpu_sum / self.sample_count as f64;
                    let avg_ram = self.ram_sum / self.sample_count as f64;
                    let mut parts = vec![
                        format!("Avg CPU {:.1}%", avg_cpu),
                        format!("Avg RAM {:.1}%", avg_ram),
                    ];
                    if self.gpu_count > 0 {
                        let avg_gpu = self.gpu_sum / self.gpu_count as f64;
                        parts.push(format!("Avg GPU {:.1}%", avg_gpu));
                    }
                    if self.cpu_temp_count > 0 {
                        let avg_temp = self.cpu_temp_sum / self.cpu_temp_count as f64;
                        parts.push(format!("Avg CPU Temp {:.1}C", avg_temp));
                    }
                    format!("{} ({} samples)", parts.join(", "), self.sample_count)
                } else {
                    "No periodic sensor samples recorded in session".to_string()
                };
                Some(SessionLogEntry {
                    id,
                    game_id: self.active_game_id.take(),
                    game_name,
                    started_at: started.to_rfc3339(),
                    ended_at: Some(ended_at.to_rfc3339()),
                    duration_seconds,
                    profile_used: self
                        .profile_used
                        .take()
                        .unwrap_or_else(|| "Standard / Balanced".to_string()),
                    resource_summary: summary,
                })
            }
            _ => None,
        };

        self.tracked_pid = None;
        self.last_error_message = None;
        self.reset_counters();
        self.transition_to(GamingModeState::Inactive)?;
        Ok(entry)
    }

    fn reset_counters(&mut self) {
        self.cpu_sum = 0.0;
        self.ram_sum = 0.0;
        self.sample_count = 0;
        self.gpu_sum = 0.0;
        self.gpu_count = 0;
        self.cpu_temp_sum = 0.0;
        self.cpu_temp_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_valid_6_state_transitions_and_logs_session_summary() {
        let mut mgr = GameSessionManager::new();
        assert_eq!(mgr.state, GamingModeState::Inactive);
        assert!(mgr.suspend_session().is_err());

        mgr.begin_session(
            Some("game-1".to_string()),
            "Test Game".to_string(),
            "Standard / Balanced".to_string(),
            Some(1234),
        )
        .expect("begin session");
        assert_eq!(mgr.state, GamingModeState::Active);

        let sample = SystemMetricsSample {
            timestamp_ms: 0,
            cpu_usage_pct: 30.0,
            ram_used_bytes: 100,
            ram_total_bytes: 200,
            ram_usage_pct: 50.0,
            gpu_usage_pct: Some(42.0),
            vram_used_bytes: None,
            vram_total_bytes: None,
            cpu_temp_c: Some(61.0),
            gpu_temp_c: None,
            fps: None,
            fps_source: None,
            sensor_notes: Vec::new(),
        };
        mgr.record_sample(&sample);

        mgr.suspend_session().expect("suspend");
        assert_eq!(mgr.state, GamingModeState::Suspended);

        mgr.resume_session().expect("resume");
        assert_eq!(mgr.state, GamingModeState::Active);

        let log = mgr
            .finish_session()
            .expect("finish")
            .expect("session log created");
        assert_eq!(mgr.state, GamingModeState::Inactive);
        assert!(log.resource_summary.contains("Avg CPU 30.0%"));
        assert!(log.resource_summary.contains("Avg GPU 42.0%"));
        assert!(log.resource_summary.contains("Avg CPU Temp 61.0C"));
    }
}
