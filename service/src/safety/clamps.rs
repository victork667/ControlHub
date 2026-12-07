use shared_types::{CpuOcConfig, FanCurve, GpuOcConfig};

/// Limites máximos físicos suportados por uma GPU detectada.
#[derive(Debug, Clone, Copy)]
pub struct GpuCapabilities {
    pub core_offset_min_mhz: i16,
    pub core_offset_max_mhz: i16,
    pub mem_offset_min_mhz: i16,
    pub mem_offset_max_mhz: i16,
    pub power_limit_min_pct: u8,
    pub power_limit_max_pct: u8,
    pub temp_limit_min_c: u8,
    pub temp_limit_max_c: u8,
    pub voltage_offset_min_mv: i16,
    pub voltage_offset_max_mv: i16,
}

impl Default for GpuCapabilities {
    fn default() -> Self {
        Self {
            core_offset_min_mhz: -500,
            core_offset_max_mhz: 400,
            mem_offset_min_mhz: -1000,
            mem_offset_max_mhz: 2000,
            power_limit_min_pct: 50,
            power_limit_max_pct: 133,
            temp_limit_min_c: 60,
            temp_limit_max_c: 92,
            voltage_offset_min_mv: -150,
            voltage_offset_max_mv: 100,
        }
    }
}

/// Validador de limites rígidos de hardware para GPU, CPU e curvas de ventoinha.
pub struct HardwareClampValidator;

impl HardwareClampValidator {
    /// Valida `GpuOcConfig` contra os limites físicos da GPU e a curva de ventoinha (`RN-01`, `RN-02`).
    pub fn validate_gpu_oc(cfg: &GpuOcConfig, caps: &GpuCapabilities) -> Result<(), String> {
        if cfg.core_clock_offset_mhz < caps.core_offset_min_mhz
            || cfg.core_clock_offset_mhz > caps.core_offset_max_mhz
        {
            return Err(format!(
                "core_clock_offset_mhz ({}) fora de [{}, {}]",
                cfg.core_clock_offset_mhz, caps.core_offset_min_mhz, caps.core_offset_max_mhz
            ));
        }
        if cfg.mem_clock_offset_mhz < caps.mem_offset_min_mhz
            || cfg.mem_clock_offset_mhz > caps.mem_offset_max_mhz
        {
            return Err(format!(
                "mem_clock_offset_mhz ({}) fora de [{}, {}]",
                cfg.mem_clock_offset_mhz, caps.mem_offset_min_mhz, caps.mem_offset_max_mhz
            ));
        }
        if cfg.power_limit_percent < caps.power_limit_min_pct
            || cfg.power_limit_percent > caps.power_limit_max_pct
        {
            return Err(format!(
                "power_limit_percent ({}) fora de [{}, {}]",
                cfg.power_limit_percent, caps.power_limit_min_pct, caps.power_limit_max_pct
            ));
        }
        if cfg.temp_limit_celsius < caps.temp_limit_min_c
            || cfg.temp_limit_celsius > caps.temp_limit_max_c
        {
            return Err(format!(
                "temp_limit_celsius ({}) fora de [{}, {}]",
                cfg.temp_limit_celsius, caps.temp_limit_min_c, caps.temp_limit_max_c
            ));
        }
        if cfg.voltage_offset_mv < caps.voltage_offset_min_mv
            || cfg.voltage_offset_mv > caps.voltage_offset_max_mv
        {
            return Err(format!(
                "voltage_offset_mv ({}) fora de [{}, {}]",
                cfg.voltage_offset_mv, caps.voltage_offset_min_mv, caps.voltage_offset_max_mv
            ));
        }

        if let Some(curve) = &cfg.fan_curve {
            Self::validate_fan_curve(curve)?;
        }

        Ok(())
    }

    /// Valida `RN-01`: monotonicidade estrita de temperatura, monotonicidade de duty e teto térmico.
    pub fn validate_fan_curve(curve: &FanCurve) -> Result<(), String> {
        if curve.points.len() < 2 {
            return Err("curva de ventoinha exige ao menos 2 pontos".to_string());
        }
        if curve.hysteresis_celsius < 1 || curve.hysteresis_celsius > 10 {
            return Err("hysteresis_celsius deve estar entre 1 e 10".to_string());
        }

        for pair in curve.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.temp_c >= b.temp_c {
                return Err(format!(
                    "temperaturas da curva devem ser estritamente crescentes ({} >= {})",
                    a.temp_c, b.temp_c
                ));
            }
            if a.duty_percent > b.duty_percent {
                return Err(format!(
                    "duty cycle não pode diminuir com aumento de temperatura ({}% > {}%)",
                    a.duty_percent, b.duty_percent
                ));
            }
        }

        for pt in &curve.points {
            if pt.duty_percent > 100 {
                return Err(format!("duty_percent inválido: {}%", pt.duty_percent));
            }
            if pt.temp_c >= 85 && pt.duty_percent < 70 {
                return Err(format!(
                    "segurança térmica (RN-01): a partir de 85°C o duty mínimo é 70% (recebido {}% em {}°C)",
                    pt.duty_percent, pt.temp_c
                ));
            }
        }

        Ok(())
    }

    /// Valida `CpuOcConfig` contra limites rígidos de tensão e potência (`RN-02`).
    #[allow(dead_code)]
    pub fn validate_cpu_oc(cfg: &CpuOcConfig) -> Result<(), String> {
        if cfg.core_voltage_offset_mv < -150 || cfg.core_voltage_offset_mv > 50 {
            return Err(format!(
                "core_voltage_offset_mv ({}) fora de [-150, +50] mV",
                cfg.core_voltage_offset_mv
            ));
        }
        if let Some(ppt) = cfg.ppt_watts {
            if !(35..=300).contains(&ppt) {
                return Err(format!("ppt_watts ({ppt}) fora de [35, 300] W"));
            }
        }
        if let Some(pl1) = cfg.pl1_watts {
            if !(35..=350).contains(&pl1) {
                return Err(format!("pl1_watts ({pl1}) fora de [35, 350] W"));
            }
        }
        if let Some(pl2) = cfg.pl2_watts {
            if !(35..=400).contains(&pl2) {
                return Err(format!("pl2_watts ({pl2}) fora de [35, 400] W"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::FanCurvePoint;

    #[test]
    fn validates_safe_gpu_oc_and_curve() {
        let cfg = GpuOcConfig {
            profile_id: "p1".to_string(),
            device_id: "gpu:10de:2684:0".to_string(),
            core_clock_offset_mhz: 150,
            mem_clock_offset_mhz: 600,
            power_limit_percent: 110,
            temp_limit_celsius: 84,
            voltage_offset_mv: 0,
            zero_rpm_enabled: true,
            fan_curve: Some(FanCurve {
                fan_index: 0,
                hysteresis_celsius: 3,
                step_delay_ms: 1000,
                points: vec![
                    FanCurvePoint { temp_c: 40, duty_percent: 0 },
                    FanCurvePoint { temp_c: 60, duty_percent: 45 },
                    FanCurvePoint { temp_c: 85, duty_percent: 80 },
                ],
            }),
            require_confirmation: true,
        };
        HardwareClampValidator::validate_gpu_oc(&cfg, &GpuCapabilities::default())
            .expect("valid gpu oc");
    }

    #[test]
    fn rejects_unsafe_fan_curve_or_power_limit() {
        let bad_curve = FanCurve {
            fan_index: 0,
            hysteresis_celsius: 3,
            step_delay_ms: 1000,
            points: vec![
                FanCurvePoint { temp_c: 50, duty_percent: 40 },
                FanCurvePoint { temp_c: 85, duty_percent: 50 }, // < 70% em 85°C!
            ],
        };
        assert!(HardwareClampValidator::validate_fan_curve(&bad_curve).is_err());

        let mut bad_gpu = GpuOcConfig {
            profile_id: "p1".to_string(),
            device_id: "gpu:10de:2684:0".to_string(),
            core_clock_offset_mhz: 100,
            mem_clock_offset_mhz: 0,
            power_limit_percent: 180, // acima de 133%
            temp_limit_celsius: 83,
            voltage_offset_mv: 0,
            zero_rpm_enabled: true,
            fan_curve: None,
            require_confirmation: true,
        };
        assert!(HardwareClampValidator::validate_gpu_oc(&bad_gpu, &GpuCapabilities::default()).is_err());
        bad_gpu.power_limit_percent = 100;
        bad_gpu.core_clock_offset_mhz = 900;
        assert!(HardwareClampValidator::validate_gpu_oc(&bad_gpu, &GpuCapabilities::default()).is_err());
    }
}
