use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::theme::{card_style, STATUS_ERR, STATUS_WARN, TEXT_MUTED};

pub fn view<'a>(remaining_seconds: u8, live_gpu_temp: Option<f32>) -> Element<'a, Message> {
    let temp_str = live_gpu_temp
        .map(|t| format!("{t:.1} °C"))
        .unwrap_or_else(|| "N/D".to_string());

    container(
        column![
            text(format!("Confirmar Estabilidade do Overclock ({remaining_seconds}s)"))
                .size(18)
                .color(STATUS_WARN),
            text(format!(
                "Se o sistema travar ou reiniciar, o Boot Watchdog restaurará Stock automaticamente. Temp GPU atual: {temp_str}"
            ))
            .size(13)
            .color(TEXT_MUTED),
            row![
                horizontal_space(),
                button(text("Reverter Agora").color(STATUS_ERR))
                    .on_press(Message::PanicResetAll),
                button(text("Confirmar Estabilidade")).on_press(Message::ConfirmOcStability),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style)
    .into()
}
