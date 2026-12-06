#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackDecision {
    RestoreOriginal,
    SkipUserModified,
}

pub struct RecoveryManager;

impl RecoveryManager {
    /// Conditional recovery skips restoration if the user altered the OS value manually after activation.
    pub fn evaluate_conditional_rollback(
        &self,
        applied_value: &str,
        current_os_value: &str,
    ) -> RollbackDecision {
        if current_os_value == applied_value {
            RollbackDecision::RestoreOriginal
        } else {
            RollbackDecision::SkipUserModified
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_restore_when_user_changed_setting_externally() {
        let mgr = RecoveryManager;
        assert_eq!(
            mgr.evaluate_conditional_rollback("dnd_on", "dnd_on"),
            RollbackDecision::RestoreOriginal
        );
        assert_eq!(
            mgr.evaluate_conditional_rollback("dnd_on", "dnd_off_manual"),
            RollbackDecision::SkipUserModified
        );
    }
}
