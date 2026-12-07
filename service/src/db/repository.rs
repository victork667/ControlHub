use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension};
use shared_types::{ProfileSummary, WatchdogStatus};
use thiserror::Error;

const INITIAL_MIGRATION_SQL: &str = include_str!("migrations/001_initial.sql");
pub const STOCK_PROFILE_ID: &str = "00000000-0000-4000-8000-000000000001";

#[derive(Debug, Error)]
pub enum DbError {
    #[error("erro SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("falha de lock interno no repositório")]
    PoisonedLock,
}

/// Repositório SQLite local em modo WAL com migrations automáticas.
#[derive(Clone)]
pub struct SqliteRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteRepository {
    /// Abre ou cria o banco SQLite, configura modo WAL e aplica migrations pendentes.
    pub fn open(db_path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let repo = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        repo.run_migrations()?;
        Ok(repo)
    }

    fn run_migrations(&self) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 1 {
            conn.execute_batch(INITIAL_MIGRATION_SQL)?;
            conn.pragma_update(None, "user_version", 1)?;
        }
        Ok(())
    }

    /// Executa `PRAGMA quick_check` para o healthcheck do serviço.
    pub fn quick_check(&self) -> Result<bool, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let res: String = conn.pragma_query_value(None, "quick_check", |row| row.get(0))?;
        Ok(res.eq_ignore_ascii_case("ok"))
    }

    /// Retorna o estado atual do `OcBootWatchdog`.
    pub fn get_watchdog_status(&self) -> Result<WatchdogStatus, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let status: Option<String> = conn
            .query_row(
                "SELECT status FROM watchdog_state WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;

        Ok(match status.as_deref() {
            Some("pending_verification") => WatchdogStatus::PendingVerification,
            Some("tripped") => WatchdogStatus::Tripped,
            _ => WatchdogStatus::Idle,
        })
    }

    /// Retorna o ID do perfil ativo atualmente.
    pub fn get_active_profile_id(&self) -> Result<String, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM profiles WHERE is_active = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(id.unwrap_or_else(|| STOCK_PROFILE_ID.to_string()))
    }

    /// Lista todos os perfis cadastrados ordenados por padrão e nome.
    pub fn list_profiles(&self) -> Result<Vec<ProfileSummary>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_default, is_active, created_at, updated_at
             FROM profiles ORDER BY is_default DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ProfileSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                is_default: row.get::<_, i64>(3)? == 1,
                is_active: row.get::<_, i64>(4)? == 1,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;

        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row?);
        }
        Ok(profiles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn opens_and_seeds_stock_profile() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("controlhub.db");
        let repo = SqliteRepository::open(&db_path).expect("open repo");

        assert!(repo.quick_check().expect("quick_check"));
        assert_eq!(repo.get_watchdog_status().expect("watchdog"), WatchdogStatus::Idle);
        assert_eq!(repo.get_active_profile_id().expect("active"), STOCK_PROFILE_ID);

        let profiles = repo.list_profiles().expect("list profiles");
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Stock");
        assert!(profiles[0].is_default);
        assert!(profiles[0].is_active);
    }
}
