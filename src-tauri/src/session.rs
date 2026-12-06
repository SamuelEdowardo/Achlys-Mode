use std::collections::HashSet;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::models::{GamingModeState, SessionLogEntry};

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
        self.cpu_sum = 0.0;
        self.ram_sum = 0.0;
        self.sample_count = 0;

        self.transition_to(GamingModeState::Active)?;
        Ok(session_id)
    }

    pub fn record_metric_sample(&mut self, cpu_pct: f32, ram_pct: f32) {
        if self.state == GamingModeState::Active {
            self.cpu_sum += f64::from(cpu_pct);
            self.ram_sum += f64::from(ram_pct);
            self.sample_count += 1;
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
                    format!(
                        "Avg CPU {:.1}%, Avg RAM {:.1}% ({} samples)",
                        avg_cpu, avg_ram, self.sample_count
                    )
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
        self.cpu_sum = 0.0;
        self.ram_sum = 0.0;
        self.sample_count = 0;
        self.transition_to(GamingModeState::Inactive)?;
        Ok(entry)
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

        mgr.record_metric_sample(25.0, 50.0);
        mgr.record_metric_sample(35.0, 60.0);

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
        assert!(log.resource_summary.contains("Avg RAM 55.0%"));
    }
}
