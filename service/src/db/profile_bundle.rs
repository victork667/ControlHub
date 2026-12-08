use rusqlite::{params, OptionalExtension};
use shared_types::{
    AudioConfig, CpuPowerConfig, KeyboardConfig, MouseConfig, ProfileSummary,
};
use uuid::Uuid;

use super::repository::{DbError, SqliteRepository};

/// Configurações salvas vinculadas a um perfil para reaplicação automática na troca de perfil.
#[derive(Debug, Default)]
pub struct LoadedProfileBundle {
    pub mouse: Option<MouseConfig>,
    pub keyboard: Option<KeyboardConfig>,
    pub audio: Option<AudioConfig>,
    pub cpu_power: Option<CpuPowerConfig>,
}

impl SqliteRepository {
    /// Salva ou atualiza o preset de plano de energia/Turbo da CPU para um perfil.
    pub fn save_cpu_power_preset(&self, cfg: &CpuPowerConfig) -> Result<(), DbError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO cpu_power_presets (profile_id, power_plan, max_processor_pct, turbo_boost_enabled, updated_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
             ON CONFLICT(profile_id) DO UPDATE SET
                power_plan = excluded.power_plan,
                max_processor_pct = excluded.max_processor_pct,
                turbo_boost_enabled = excluded.turbo_boost_enabled,
                updated_at = excluded.updated_at",
            params![
                cfg.profile_id,
                cfg.power_plan,
                cfg.max_processor_pct,
                i32::from(cfg.turbo_boost_enabled),
            ],
        )?;
        Ok(())
    }

    /// Carrega configurações persistidas de um perfil para reaplicação no sistema.
    pub fn load_profile_bundle(&self, profile_id: &str) -> Result<LoadedProfileBundle, DbError> {
        let conn = self.lock_conn()?;
        let mut bundle = LoadedProfileBundle::default();

        let mut stmt = conn.prepare(
            "SELECT config_kind, payload_json FROM peripheral_configs WHERE profile_id = ?1 ORDER BY updated_at ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (kind, raw) = row?;
            match kind.as_str() {
                "mouse_dpi" => {
                    if let Ok(cfg) = serde_json::from_str::<MouseConfig>(&raw) {
                        bundle.mouse = Some(cfg);
                    }
                }
                "keyboard_rgb" => {
                    if let Ok(cfg) = serde_json::from_str::<KeyboardConfig>(&raw) {
                        bundle.keyboard = Some(cfg);
                    }
                }
                "audio_eq" => {
                    if let Ok(cfg) = serde_json::from_str::<AudioConfig>(&raw) {
                        bundle.audio = Some(cfg);
                    }
                }
                _ => {}
            }
        }

        bundle.cpu_power = conn
            .query_row(
                "SELECT power_plan, max_processor_pct, turbo_boost_enabled FROM cpu_power_presets WHERE profile_id = ?1",
                params![profile_id],
                |r| {
                    Ok(CpuPowerConfig {
                        profile_id: profile_id.to_string(),
                        power_plan: r.get(0)?,
                        max_processor_pct: r.get(1)?,
                        turbo_boost_enabled: r.get::<_, i64>(2)? == 1,
                    })
                },
            )
            .optional()?;

        Ok(bundle)
    }

    /// Exporta um perfil e seus presets como JSON consolidado.
    pub fn export_profile_json(&self, profile_id: &str) -> Result<serde_json::Value, DbError> {
        let conn = self.lock_conn()?;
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

        let cpu_power: Option<serde_json::Value> = conn
            .query_row(
                "SELECT power_plan, max_processor_pct, turbo_boost_enabled FROM cpu_power_presets WHERE profile_id = ?1",
                params![profile_id],
                |r| {
                    Ok(serde_json::json!({
                        "power_plan": r.get::<_, String>(0)?,
                        "max_processor_pct": r.get::<_, u8>(1)?,
                        "turbo_boost_enabled": r.get::<_, i64>(2)? == 1,
                    }))
                },
            )
            .optional()?;

        Ok(serde_json::json!({
            "schema": "controlhub.profile.v1",
            "profile": { "id": profile_id, "name": name, "description": description },
            "peripheral_configs": periphs,
            "cpu_power": cpu_power,
        }))
    }

    /// Importa um perfil a partir do JSON exportado (`controlhub.profile.v1`).
    pub fn import_profile_json(&self, bundle: &serde_json::Value) -> Result<ProfileSummary, DbError> {
        let prof_obj = bundle
            .get("profile")
            .ok_or_else(|| DbError::InvalidOperation("JSON sem objeto 'profile'".to_string()))?;
        let base_name = prof_obj
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DbError::InvalidOperation("nome do perfil ausente no JSON".to_string()))?;
        let desc = prof_obj
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // Evita colisão com nomes existentes gerando sufixo se necessário
        let candidate_name = match self.create_profile(base_name, desc) {
            Ok(p) => p,
            Err(_) => {
                let unique = format!(
                    "{} ({})",
                    &base_name[..base_name.len().min(48)],
                    &Uuid::new_v4().to_string()[..6]
                );
                self.create_profile(&unique, desc)?
            }
        };

        if let Some(arr) = bundle.get("peripheral_configs").and_then(|v| v.as_array()) {
            for item in arr {
                let Some(kind) = item.get("config_kind").and_then(|v| v.as_str()) else {
                    continue;
                };
                if !matches!(kind, "keyboard_keymap" | "keyboard_rgb" | "mouse_dpi" | "audio_eq") {
                    continue;
                }
                let dev_id = item
                    .get("device_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("windows-mouse");
                if let Some(mut payload) = item.get("payload").cloned() {
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert(
                            "profile_id".to_string(),
                            serde_json::Value::String(candidate_name.id.clone()),
                        );
                    }
                    let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
                    let _ = self.save_peripheral_config(&candidate_name.id, dev_id, kind, &json);
                }
            }
        }

        if let Some(cp) = bundle.get("cpu_power").filter(|v| v.is_object()) {
            let plan = cp
                .get("power_plan")
                .and_then(|v| v.as_str())
                .unwrap_or("balanced");
            if matches!(plan, "power_saver" | "balanced" | "high_performance") {
                let max_pct = cp
                    .get("max_processor_pct")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(100)
                    .clamp(20, 100) as u8;
                let turbo = cp
                    .get("turbo_boost_enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let _ = self.save_cpu_power_preset(&CpuPowerConfig {
                    profile_id: candidate_name.id.clone(),
                    power_plan: plan.to_string(),
                    max_processor_pct: max_pct,
                    turbo_boost_enabled: turbo,
                });
            }
        }

        Ok(candidate_name)
    }
}
