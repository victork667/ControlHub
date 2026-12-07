use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::theme::{card_style, danger_button_style, primary_button_style, AppThemeMode};

pub fn view<'a>(
    remaining_seconds: u8,
    live_gpu_temp: Option<f32>,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let temp_str = live_gpu_temp
        .map(|temp| format!("{temp:.1} °C"))
        .unwrap_or_else(|| "N/D".to_string());

    container(
        column![
            text(format!("Confirmar Estabilidade do Overclock ({remaining_seconds}s)"))
                .size(16)
                .color(t.status_warn),
            text(format!(
                "Se o sistema travar ou reiniciar, o Boot Watchdog restaurará Stock automaticamente. Temp GPU atual: {temp_str}"
            ))
            .size(13)
            .color(t.text_muted),
            row![
                horizontal_space(),
                button(text("Reverter Agora").size(13))
                    .padding([8, 14])
                    .style(danger_button_style(mode))
                    .on_press(Message::PanicResetAll),
                button(text("Confirmar Estabilidade").size(13))
                    .padding([8, 16])
                    .style(primary_button_style(mode))
                    .on_press(Message::ConfirmOcStability),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style(mode))
    .into()
}
