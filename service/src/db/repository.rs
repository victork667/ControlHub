use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};
use shared_types::{
    AppProfileRule, AuditLogEntry, CpuOcConfig, DeviceInfo, DeviceKind, DriverBackend,
    MacroDefinition, MacroStep, ProfileSummary, WatchdogStatus,
};
use thiserror::Error;
use uuid::Uuid;

const INITIAL_MIGRATION_SQL: &str = include_str!("migrations/001_initial.sql");
pub const STOCK_PROFILE_ID: &str = "00000000-0000-4000-8000-000000000001";

#[derive(Debug, Error)]
pub enum DbError {
    #[error("erro SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("falha de lock interno no repositório")]
    PoisonedLock,
    #[error("operação inválida: {0}")]
    InvalidOperation(String),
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

    /// Atualiza o estado persistido do `OcBootWatchdog`.
    pub fn set_watchdog_state(
        &self,
        status: WatchdogStatus,
        pending_profile_id: Option<&str>,
        last_safe_profile_id: &str,
    ) -> Result<(), DbError> {
        let status_str = match status {
            WatchdogStatus::Idle => "idle",
            WatchdogStatus::PendingVerification => "pending_verification",
            WatchdogStatus::Tripped => "tripped",
        };
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute(
            "UPDATE watchdog_state
             SET status = ?1,
                 pending_profile_id = ?2,
                 started_at = CASE WHEN ?1 = 'pending_verification' THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') ELSE NULL END,
                 last_safe_profile_id = ?3
             WHERE id = 1",
            params![status_str, pending_profile_id, last_safe_profile_id],
        )?;
        Ok(())
    }

    /// Persiste ou atualiza o preset de overclock de GPU para um perfil e dispositivo.
    pub fn save_gpu_oc_preset(&self, cfg: &shared_types::GpuOcConfig) -> Result<(), DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM gpu_oc_presets WHERE profile_id = ?1 AND device_id = ?2",
            params![cfg.profile_id, cfg.device_id],
        )?;
        tx.execute(
            "INSERT INTO gpu_oc_presets (id, profile_id, device_id, core_clock_offset_mhz, mem_clock_offset_mhz, power_limit_percent, temp_limit_celsius, voltage_offset_mv, zero_rpm_enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                Uuid::new_v4().to_string(),
                cfg.profile_id,
                cfg.device_id,
                cfg.core_clock_offset_mhz,
                cfg.mem_clock_offset_mhz,
                cfg.power_limit_percent,
                cfg.temp_limit_celsius,
                cfg.voltage_offset_mv,
                i32::from(cfg.zero_rpm_enabled),
            ],
        )?;
        if let Some(curve) = &cfg.fan_curve {
            let points_json = serde_json::to_string(&curve.points).unwrap_or_else(|_| "[]".to_string());
            tx.execute(
                "DELETE FROM fan_curves WHERE profile_id = ?1 AND device_id = ?2 AND fan_index = ?3",
                params![cfg.profile_id, cfg.device_id, curve.fan_index],
            )?;
            tx.execute(
                "INSERT INTO fan_curves (id, profile_id, device_id, fan_index, points_json, hysteresis_celsius, step_delay_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    Uuid::new_v4().to_string(),
                    cfg.profile_id,
                    cfg.device_id,
                    curve.fan_index,
                    points_json,
                    curve.hysteresis_celsius,
                    curve.step_delay_ms,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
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

    /// Registra ou atualiza dispositivos detectados no banco local.
    pub fn upsert_devices(&self, devices: &[DeviceInfo]) -> Result<(), DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let tx = conn.transaction()?;
        for dev in devices {
            let kind = match dev.kind {
                DeviceKind::Keyboard => "keyboard",
                DeviceKind::Mouse => "mouse",
                DeviceKind::Headset => "headset",
                DeviceKind::Gpu => "gpu",
                DeviceKind::Cpu => "cpu",
            };
            let backend = match dev.driver_backend {
                DriverBackend::HidQmk => "hid_qmk",
                DriverBackend::HidGeneric => "hid_generic",
                DriverBackend::CoreAudio => "core_audio",
                DriverBackend::Nvapi => "nvapi",
                DriverBackend::Adlx => "adlx",
                DriverBackend::Igcl => "igcl",
                DriverBackend::AmdSmu => "amd_smu",
                DriverBackend::IntelMsr => "intel_msr",
            };
            let caps = serde_json::to_string(&dev.capabilities).unwrap_or_else(|_| "{}".to_string());
            tx.execute(
                "INSERT INTO devices (id, kind, vendor_id, product_id, serial_number, display_name, driver_backend, capabilities_json, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
                 ON CONFLICT(id) DO UPDATE SET
                    display_name = excluded.display_name,
                    driver_backend = excluded.driver_backend,
                    capabilities_json = excluded.capabilities_json,
                    last_seen_at = excluded.last_seen_at",
                params![dev.id, kind, dev.vendor_id, dev.product_id, dev.serial_number, dev.display_name, backend, caps],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Persiste configuração de periférico vinculada a um perfil e dispositivo.
    pub fn save_peripheral_config(
        &self,
        profile_id: &str,
        device_id: &str,
        config_kind: &str,
        payload_json: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let fallback_kind = match config_kind {
            "mouse_dpi" => "mouse",
            "audio_eq" => "headset",
            _ => "keyboard",
        };
        let fallback_name = match fallback_kind {
            "mouse" => "Windows Pointer & Mouse",
            "headset" => "Windows Core Audio",
            _ => "Windows Keyboard",
        };
        conn.execute(
            "INSERT OR IGNORE INTO devices (id, kind, vendor_id, product_id, display_name, driver_backend)
             VALUES (?1, ?2, '0000', '0000', ?3, 'hid_generic')",
            params![device_id, fallback_kind, fallback_name],
        )?;
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO peripheral_configs (id, profile_id, device_id, config_kind, payload_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
             ON CONFLICT(profile_id, device_id, config_kind) DO UPDATE SET
                payload_json = excluded.payload_json,
                updated_at = excluded.updated_at",
            params![id, profile_id, device_id, config_kind, payload_json],
        )?;
        Ok(())
    }

    /// Cria um novo perfil unificado.
    pub fn create_profile(&self, name: &str, description: &str) -> Result<ProfileSummary, DbError> {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(DbError::InvalidOperation(
                "nome do perfil deve ter entre 1 e 64 caracteres".to_string(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO profiles (id, name, description, is_default, is_active) VALUES (?1, ?2, ?3, 0, 0)",
            params![id, trimmed, description.trim()],
        )?;
        let summary = conn.query_row(
            "SELECT id, name, description, is_default, is_active, created_at, updated_at FROM profiles WHERE id = ?1",
            params![id],
            |row| {
                Ok(ProfileSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    is_default: row.get::<_, i64>(3)? == 1,
                    is_active: row.get::<_, i64>(4)? == 1,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        )?;
        Ok(summary)
    }

    /// Ativa atomicamente um perfil existente (garantindo único `is_active = 1`).
    pub fn activate_profile(&self, profile_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let tx = conn.transaction()?;
        let exists: Option<String> = tx
            .query_row("SELECT id FROM profiles WHERE id = ?1", params![profile_id], |r| r.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(DbError::InvalidOperation(format!("perfil {profile_id} não encontrado")));
        }
        tx.execute("UPDATE profiles SET is_active = 0 WHERE is_active = 1", [])?;
        tx.execute(
            "UPDATE profiles SET is_active = 1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![profile_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Remove um perfil (proibido remover o perfil padrão `Stock`).
    pub fn delete_profile(&self, profile_id: &str) -> Result<(), DbError> {
        if profile_id == STOCK_PROFILE_ID {
            return Err(DbError::InvalidOperation("não é permitido remover o perfil Stock".to_string()));
        }
        let mut conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let tx = conn.transaction()?;
        let was_active: Option<i64> = tx
            .query_row("SELECT is_active FROM profiles WHERE id = ?1", params![profile_id], |r| r.get(0))
            .optional()?;
        let Some(active_flag) = was_active else {
            return Err(DbError::InvalidOperation(format!("perfil {profile_id} não encontrado")));
        };
        tx.execute("DELETE FROM profiles WHERE id = ?1", params![profile_id])?;
        if active_flag == 1 {
            tx.execute("UPDATE profiles SET is_active = 1 WHERE id = ?1", params![STOCK_PROFILE_ID])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Registra entrada na trilha de auditoria.
    pub fn log_audit(
        &self,
        actor: &str,
        action: &str,
        target_id: &str,
        prev_json: &str,
        new_json: &str,
        outcome: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute(
            "INSERT INTO audit_logs (actor, action, target_id, previous_state_json, new_state_json, outcome)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![actor, action, target_id, prev_json, new_json, outcome],
        )?;
        Ok(())
    }

    /// Persiste preset de overclock de CPU para um perfil.
    pub fn save_cpu_oc_preset(&self, cfg: &CpuOcConfig) -> Result<(), DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM cpu_oc_presets WHERE profile_id = ?1",
            params![cfg.profile_id],
        )?;
        let per_core_json =
            serde_json::to_string(&cfg.per_core_offsets).unwrap_or_else(|_| "[]".to_string());
        tx.execute(
            "INSERT INTO cpu_oc_presets (id, profile_id, vendor, ppt_watts, tdc_amps, edc_amps, boost_override_mhz, pl1_watts, pl2_watts, core_voltage_offset_mv, per_core_offsets_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                Uuid::new_v4().to_string(),
                cfg.profile_id,
                cfg.vendor,
                cfg.ppt_watts,
                cfg.tdc_amps,
                cfg.edc_amps,
                cfg.boost_override_mhz,
                cfg.pl1_watts,
                cfg.pl2_watts,
                cfg.core_voltage_offset_mv,
                per_core_json,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Adiciona regra de vinculação de executável `.exe` a um perfil.
    pub fn add_app_rule(
        &self,
        profile_id: &str,
        executable_name: &str,
    ) -> Result<AppProfileRule, DbError> {
        let clean = executable_name.trim().to_ascii_lowercase();
        if clean.is_empty() {
            return Err(DbError::InvalidOperation(
                "executable_name não pode ser vazio".to_string(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute(
            "INSERT INTO app_profile_rules (id, profile_id, executable_name, priority, enabled)
             VALUES (?1, ?2, ?3, 10, 1)",
            params![id, profile_id, clean],
        )?;
        Ok(AppProfileRule {
            id,
            profile_id: profile_id.to_string(),
            executable_name: clean,
            priority: 10,
            enabled: true,
        })
    }

    /// Lista regras de vinculação por executável.
    pub fn list_app_rules(&self) -> Result<Vec<AppProfileRule>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, executable_name, priority, enabled FROM app_profile_rules ORDER BY priority DESC, executable_name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(AppProfileRule {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                executable_name: row.get(2)?,
                priority: row.get(3)?,
                enabled: row.get::<_, i64>(4)? == 1,
            })
        })?;
        let mut rules = Vec::new();
        for r in rows {
            rules.push(r?);
        }
        Ok(rules)
    }

    /// Remove uma regra de aplicativo pelo ID.
    pub fn delete_app_rule(&self, rule_id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute("DELETE FROM app_profile_rules WHERE id = ?1", params![rule_id])?;
        Ok(())
    }

    /// Resolve o `profile_id` vinculado a um executável em foco.
    pub fn find_profile_for_executable(&self, executable_name: &str) -> Result<Option<String>, DbError> {
        let clean = executable_name.trim().to_ascii_lowercase();
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let id: Option<String> = conn
            .query_row(
                "SELECT profile_id FROM app_profile_rules WHERE lower(executable_name) = ?1 AND enabled = 1 ORDER BY priority DESC LIMIT 1",
                params![clean],
                |row| row.get(0),
            )
            .optional()?;
        Ok(id)
    }

    /// Lista os registros mais recentes da trilha de auditoria.
    pub fn list_recent_audit_logs(&self, limit: usize) -> Result<Vec<AuditLogEntry>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, actor, action, target_id, outcome FROM audit_logs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(AuditLogEntry {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                actor: row.get(2)?,
                action: row.get(3)?,
                target_id: row.get(4)?,
                outcome: row.get(5)?,
            })
        })?;
        let mut logs = Vec::new();
        for r in rows {
            logs.push(r?);
        }
        Ok(logs)
    }

    /// Salva ou cria uma macro de teclado vinculada a um perfil.
    pub fn save_macro(
        &self,
        profile_id: &str,
        name: &str,
        trigger_key: &str,
        steps: &[MacroStep],
        repeat_mode: &str,
    ) -> Result<MacroDefinition, DbError> {
        let clean_name = name.trim();
        let clean_trigger = trigger_key.trim();
        if clean_name.is_empty() || clean_trigger.is_empty() {
            return Err(DbError::InvalidOperation(
                "nome e tecla gatilho da macro são obrigatórios".to_string(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let steps_json = serde_json::to_string(steps).unwrap_or_else(|_| "[]".to_string());
        let mode = match repeat_mode {
            "while_held" | "toggle" => repeat_mode,
            _ => "once",
        };
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute(
            "INSERT INTO macros (id, profile_id, name, trigger_key, steps_json, repeat_mode)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, profile_id, clean_name, clean_trigger, steps_json, mode],
        )?;
        Ok(MacroDefinition {
            id,
            profile_id: profile_id.to_string(),
            name: clean_name.to_string(),
            trigger_key: clean_trigger.to_string(),
            steps: steps.to_vec(),
            repeat_mode: mode.to_string(),
        })
    }

    /// Lista macros de um perfil (ou todas se `profile_id` vazio).
    pub fn list_macros(&self, profile_id: &str) -> Result<Vec<MacroDefinition>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, name, trigger_key, steps_json, repeat_mode
             FROM macros WHERE profile_id = ?1 ORDER BY name ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |row| {
            let steps_raw: String = row.get(4)?;
            let steps: Vec<MacroStep> = serde_json::from_str(&steps_raw).unwrap_or_default();
            Ok(MacroDefinition {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                name: row.get(2)?,
                trigger_key: row.get(3)?,
                steps,
                repeat_mode: row.get(5)?,
            })
        })?;
        let mut macros = Vec::new();
        for r in rows {
            macros.push(r?);
        }
        Ok(macros)
    }

    /// Remove uma macro pelo ID.
    pub fn delete_macro(&self, macro_id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        conn.execute("DELETE FROM macros WHERE id = ?1", params![macro_id])?;
        Ok(())
    }

    /// Exporta um perfil e seus presets como JSON consolidado.
    pub fn export_profile_json(&self, profile_id: &str) -> Result<serde_json::Value, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::PoisonedLock)?;
        let (name, description): (String, String) = conn
            .query_row(
                "SELECT name, description FROM profiles WHERE id = ?1",
                params![profile_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| DbError::InvalidOperation("perfil não encontrado".to_string()))?;

        let mut p_stmt = conn.prepare(
            "SELECT device_id, config_kind, payload_json FROM peripheral_configs WHERE profile_id = ?1",
        )?;
        let periphs = p_stmt
            .query_map(params![profile_id], |r| {
                let raw: String = r.get(2)?;
                let val: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
                Ok(serde_json::json!({
                    "device_id": r.get::<_, String>(0)?,
                    "config_kind": r.get::<_, String>(1)?,
                    "payload": val,
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(serde_json::json!({
            "schema": "controlhub.profile.v1",
            "profile": { "id": profile_id, "name": name, "description": description },
            "peripheral_configs": periphs,
        }))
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

        let macro_def = repo
            .save_macro(
                STOCK_PROFILE_ID,
                "Compra",
                "F9",
                &[MacroStep {
                    action: "tap".to_string(),
                    key: "B".to_string(),
                    delay_ms: 25,
                }],
                "once",
            )
            .expect("save macro");
        assert_eq!(repo.list_macros(STOCK_PROFILE_ID).unwrap().len(), 1);
        repo.delete_macro(&macro_def.id).unwrap();
        assert_eq!(repo.list_macros(STOCK_PROFILE_ID).unwrap().len(), 0);

        let exported = repo.export_profile_json(STOCK_PROFILE_ID).expect("export");
        assert_eq!(exported["schema"], "controlhub.profile.v1");
    }
}
