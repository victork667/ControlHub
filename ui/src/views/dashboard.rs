use std::collections::VecDeque;

use iced::widget::{
    button, canvas, column, container, horizontal_space, progress_bar, row, rule, scrollable, text,
};
use iced::{Alignment, Element, Length};
use shared_types::{
    AuditLogEntry, DeviceInfo, DeviceKind, EnvironmentStatus, HealthReport, TelemetrySnapshot,
};

use crate::app::Message;
use crate::theme::{
    card_style, hero_card_style, pill_badge_style, primary_button_style, progress_bar_style,
    rule_style, secondary_button_style, AppThemeMode, FONT_MONO, FONT_MONO_BOLD,
    FONT_UI_SEMIBOLD,
};
use crate::widgets::telemetry_chart;

pub struct DashboardProps<'a> {
    pub health: Option<&'a HealthReport>,
    pub env_status: Option<&'a EnvironmentStatus>,
    pub devices: &'a [DeviceInfo],
    pub audit_logs: &'a [AuditLogEntry],
    pub telemetry_history: &'a VecDeque<TelemetrySnapshot>,
    pub telemetry_cache: &'a canvas::Cache,
    pub last_error: Option<&'a str>,
    pub mode: AppThemeMode,
}

pub fn view<'a>(props: DashboardProps<'a>) -> Element<'a, Message> {
    let DashboardProps {
        health,
        env_status,
        devices,
        audit_logs,
        telemetry_history,
        telemetry_cache,
        last_error,
        mode,
    } = props;
    let t = mode.tokens();
    let latest = telemetry_history.back();

    let cpu_mhz = latest.and_then(|s| s.cpu_avg_clock_mhz).unwrap_or(0);
    let cpu_usage = latest.and_then(|s| s.cpu_usage_pct).unwrap_or(0);
    let cpu_temp = latest.and_then(|s| s.cpu_temp_c);
    let cpu_sub = match cpu_temp {
        Some(c) => format!("Temp: {c:.1} °C • Carga CPU: {cpu_usage}%"),
        None => format!("Carga CPU: {cpu_usage}%"),
    };
    let gpu_temp = latest.and_then(|s| s.gpu_temp_c).unwrap_or(0.0);
    let gpu_clock = latest.and_then(|s| s.gpu_core_clock_mhz).unwrap_or(0);
    let gpu_mem = latest.and_then(|s| s.gpu_mem_clock_mhz).unwrap_or(0);
    let gpu_power = latest.and_then(|s| s.gpu_power_w);
    let gpu_util = latest.and_then(|s| s.gpu_utilization_pct).unwrap_or(0);
    let gpu_sub = match gpu_power {
        Some(w) if w > 0.0 => format!("VRAM: {gpu_mem} MHz • {w:.1} W"),
        _ => format!("VRAM: {gpu_mem} MHz"),
    };

    let metrics_row = row![
        metric_tile(
            "CPU CLOCK",
            if cpu_mhz > 0 { format!("{cpu_mhz} MHz") } else { "N/D".to_string() },
            cpu_usage as f32,
            &cpu_sub,
            mode,
        ),
        metric_tile(
            "GPU TEMP",
            if gpu_temp > 0.0 { format!("{gpu_temp:.1} °C") } else { "N/D".to_string() },
            gpu_temp.clamp(0.0, 100.0),
            "Sensor térmico NVAPI",
            mode,
        ),
        metric_tile(
            "GPU CLOCK",
            if gpu_clock > 0 { format!("{gpu_clock} MHz") } else { "N/D".to_string() },
            (gpu_clock as f32 / 2800.0 * 100.0).clamp(0.0, 100.0),
            &gpu_sub,
            mode,
        ),
        metric_tile(
            "CARGA GPU",
            format!("{gpu_util}%"),
            gpu_util as f32,
            &format!("{} dispositivos", devices.len()),
            mode,
        ),
    ]
    .spacing(12);

    let mut min_t: Option<f32> = None;
    let mut max_t: Option<f32> = None;
    for temp in telemetry_history.iter().filter_map(|s| s.gpu_temp_c) {
        min_t = Some(min_t.map_or(temp, |m| m.min(temp)));
        max_t = Some(max_t.map_or(temp, |m| m.max(temp)));
    }

    let live_temp_badge = if gpu_temp > 0.0 {
        format!("ATUAL {gpu_temp:.1}°C")
    } else {
        "ATUAL --°C".to_string()
    };
    let min_badge = min_t
        .map(|v| format!("MIN {v:.1}°C"))
        .unwrap_or_else(|| "MIN --°C".to_string());
    let max_badge = max_t
        .map(|v| format!("PICO {v:.1}°C"))
        .unwrap_or_else(|| "PICO --°C".to_string());

    let chart_card = container(
        column![
            row![
                text("CURVA TÉRMICA GPU (500ms)").size(12).font(FONT_MONO).color(t.text_muted),
                horizontal_space(),
                container(text(min_badge).size(11).font(FONT_MONO).color(t.text_muted))
                    .padding([3, 8])
                    .style(pill_badge_style(mode)),
                container(text(live_temp_badge).size(11).font(FONT_MONO_BOLD))
                    .padding([3, 9])
                    .style(pill_badge_style(mode)),
                container(text(max_badge).size(11).font(FONT_MONO).color(t.text_muted))
                    .padding([3, 8])
                    .style(pill_badge_style(mode)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            telemetry_chart::view(telemetry_history, telemetry_cache, mode),
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::Fill)
    .style(card_style(mode));

    let mut dev_col = column![text("HARDWARE & PERIFÉRICOS").size(11).font(FONT_MONO).color(t.text_muted)]
        .spacing(8)
        .width(Length::FillPortion(3));
    if devices.is_empty() {
        dev_col = dev_col.push(
            container(
                text(last_error.unwrap_or("Nenhum dispositivo listado."))
                    .size(13)
                    .color(t.text_muted),
            )
            .padding(14)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    } else {
        for d in devices {
            let tag = match d.kind {
                DeviceKind::Keyboard => "TECLADO",
                DeviceKind::Mouse => "MOUSE",
                DeviceKind::Headset => "ÁUDIO",
                DeviceKind::Gpu => "GPU",
                DeviceKind::Cpu => "CPU",
            };
            dev_col = dev_col.push(
                container(
                    row![
                        container(text(tag).size(10).font(FONT_MONO_BOLD))
                            .padding([3, 8])
                            .style(pill_badge_style(mode)),
                        text(&d.display_name).size(13).font(FONT_UI_SEMIBOLD),
                        horizontal_space(),
                        text(format!("{}:{}", d.vendor_id, d.product_id))
                            .size(11)
                            .font(FONT_MONO)
                            .color(t.text_muted),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(12)
                .width(Length::Fill)
                .style(card_style(mode)),
            );
        }
    }

    let health_info = if let Some(h) = health {
        format!(
            "v{} • WAL {} • Watchdog {:?}",
            h.service_version,
            if h.sqlite_ok { "OK" } else { "ERR" },
            h.watchdog_status
        )
    } else {
        "ControlHubService offline".to_string()
    };

    let mut sys_card_body = column![
        text(health_info).size(12).font(FONT_MONO),
        rule::Rule::horizontal(1).style(rule_style(mode)),
    ]
    .spacing(8);

    if let Some(env) = env_status {
        let env_badge = |label: &'static str, ok: bool, ok_txt: &'static str, warn_txt: &'static str| {
            let col = if ok { t.status_ok } else { t.status_warn };
            row![
                text(label).size(11).font(FONT_MONO),
                horizontal_space(),
                container(text(if ok { ok_txt } else { warn_txt }).size(10).font(FONT_MONO_BOLD).color(col))
                    .padding([2, 8])
                    .style(pill_badge_style(mode)),
            ]
            .align_y(Alignment::Center)
        };
        sys_card_body = sys_card_body
            .push(env_badge("Privilégio Serviço (NVML)", env.service_elevated, "ADMIN/SYSTEM", "USER MODE"))
            .push(env_badge("Serviço SCM Boot", env.service_scm_running, "ATIVO", "PORTÁTIL"))
            .push(env_badge("Driver PawnIO (CPU MSR)", env.pawnio_installed && env.pawnio_lib_present, "ATIVO", "AUSENTE"))
            .push(env_badge("EqualizerAPO (EQ 10B)", env.equalizer_apo_installed && env.equalizer_apo_linked, "VINCULADO", "PENDENTE"));

        let needs_setup = !env.service_elevated
            || !env.pawnio_installed
            || !env.equalizer_apo_installed
            || !env.equalizer_apo_linked;
        if needs_setup {
            sys_card_body = sys_card_body.push(
                row![
                    button(text("Elevar UAC").size(11).font(FONT_UI_SEMIBOLD))
                        .padding([6, 10])
                        .style(secondary_button_style(mode))
                        .on_press(Message::ElevateServiceUac),
                    button(text("Configurar Ambiente (Admin)").size(11).font(FONT_UI_SEMIBOLD))
                        .padding([6, 10])
                        .style(primary_button_style(mode))
                        .on_press(Message::LaunchEnvironmentSetup),
                ]
                .spacing(8),
            );
        }
    }

    let mut audit_col = column![
        text("SISTEMA & AMBIENTE").size(11).font(FONT_MONO).color(t.text_muted),
        container(sys_card_body)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(mode)),
    ]
    .spacing(8)
    .width(Length::FillPortion(2));

    let mut logs_box = column![].spacing(6);
    if audit_logs.is_empty() {
        logs_box = logs_box.push(
            text("Nenhum evento registrado ainda.").size(12).font(FONT_MONO).color(t.text_muted),
        );
    } else {
        for log in audit_logs.iter().take(6) {
            logs_box = logs_box.push(
                text(format!("{} • {}", log.action, log.outcome))
                    .size(11)
                    .font(FONT_MONO)
                    .color(t.text_muted),
            );
        }
    }
    audit_col = audit_col.push(
        container(logs_box)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(mode)),
    );

    scrollable(
        column![metrics_row, chart_card, row![dev_col, audit_col].spacing(14)].spacing(16),
    )
    .height(Length::Fill)
    .into()
}

fn metric_tile<'a>(
    label: &'a str,
    value: String,
    progress_pct: f32,
    subtitle: &str,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    container(
        column![
            text(label).size(10).font(FONT_MONO).color(t.text_muted),
            text(value).size(24).font(FONT_MONO_BOLD),
            progress_bar(0.0..=100.0, progress_pct)
                .height(4)
                .style(progress_bar_style(mode)),
            text(subtitle.to_string()).size(11).color(t.text_muted),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(Length::FillPortion(1))
    .style(hero_card_style(mode))
    .into()
}
