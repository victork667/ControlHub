use shared_types::WatchdogStatus;

use crate::db::repository::{DbError, SqliteRepository, STOCK_PROFILE_ID};

/// Máquina de estados transacional do Boot Watchdog de 30s (`RN-03`).
pub struct OcBootWatchdog;

impl OcBootWatchdog {
    /// Verifica no boot do serviço se houve crash/BSOD durante janela pendente (`TEST-15`).
    /// Se `status == PendingVerification`, marca como `Tripped` e retorna `Some(STOCK_PROFILE_ID)`.
    pub fn recover_on_boot(repo: &SqliteRepository) -> Result<Option<String>, DbError> {
        let current = repo.get_watchdog_status()?;
        if current == WatchdogStatus::PendingVerification {
            repo.set_watchdog_state(WatchdogStatus::Tripped, None, STOCK_PROFILE_ID)?;
            repo.activate_profile(STOCK_PROFILE_ID)?;
            let _ = repo.log_audit(
                "boot_watchdog",
                "watchdog.boot_recovery",
                STOCK_PROFILE_ID,
                r#"{"status":"pending_verification"}"#,
                r#"{"status":"tripped","restored":"stock"}"#,
                "rolled_back",
            );
            return Ok(Some(STOCK_PROFILE_ID.to_string()));
        }
        Ok(None)
    }

    /// Inicia transação de 30s gravando `PendingVerification` antes de tocar no hardware.
    pub fn begin_transaction(
        repo: &SqliteRepository,
        pending_profile_id: &str,
    ) -> Result<(), DbError> {
        let status = repo.get_watchdog_status()?;
        if status == WatchdogStatus::PendingVerification {
            return Err(DbError::InvalidOperation(
                "existe uma verificação de overclock pendente".to_string(),
            ));
        }
        let safe_id = repo.get_active_profile_id()?;
        repo.set_watchdog_state(
            WatchdogStatus::PendingVerification,
            Some(pending_profile_id),
            &safe_id,
        )?;
        Ok(())
    }

    /// Confirma estabilidade dentro da janela de 30s, retornando o estado para `Idle`.
    pub fn confirm_stability(repo: &SqliteRepository) -> Result<(), DbError> {
        let active_id = repo.get_active_profile_id()?;
        repo.set_watchdog_state(WatchdogStatus::Idle, None, &active_id)?;
        let _ = repo.log_audit(
            "user_ui",
            "overclock.confirm",
            &active_id,
            r#"{"status":"pending_verification"}"#,
            r#"{"status":"idle"}"#,
            "success",
        );
        Ok(())
    }

    /// Executa rollback imediato (pânico ou timeout de 30s), restaurando estado `Idle` em `Stock`.
    pub fn trip_and_reset(repo: &SqliteRepository, actor: &str) -> Result<(), DbError> {
        repo.set_watchdog_state(WatchdogStatus::Idle, None, STOCK_PROFILE_ID)?;
        repo.activate_profile(STOCK_PROFILE_ID)?;
        let _ = repo.log_audit(
            actor,
            "overclock.panic_reset",
            STOCK_PROFILE_ID,
            "{}",
            r#"{"status":"idle","restored":"stock"}"#,
            "rolled_back",
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn recovers_dirty_pending_state_on_boot() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("watchdog.db")).expect("open");

        OcBootWatchdog::begin_transaction(&repo, "custom-oc").expect("begin");
        assert_eq!(repo.get_watchdog_status().unwrap(), WatchdogStatus::PendingVerification);

        // Simula reboot abrupto chamando recover_on_boot
        let recovered = OcBootWatchdog::recover_on_boot(&repo).expect("recover");
        assert_eq!(recovered.as_deref(), Some(STOCK_PROFILE_ID));
        assert_eq!(repo.get_watchdog_status().unwrap(), WatchdogStatus::Tripped);
    }

    #[test]
    fn confirms_stability_and_clears_pending() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("watchdog2.db")).expect("open");

        OcBootWatchdog::begin_transaction(&repo, STOCK_PROFILE_ID).expect("begin");
        OcBootWatchdog::confirm_stability(&repo).expect("confirm");
        assert_eq!(repo.get_watchdog_status().unwrap(), WatchdogStatus::Idle);
    }
}
