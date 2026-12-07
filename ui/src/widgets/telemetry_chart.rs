use std::collections::VecDeque;

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme};
use shared_types::TelemetrySnapshot;

use crate::app::Message;
use crate::theme::AppThemeMode;

pub struct TelemetryChartProgram<'a> {
    pub history: &'a VecDeque<TelemetrySnapshot>,
    pub cache: &'a canvas::Cache,
    pub mode: AppThemeMode,
}

impl<'a> canvas::Program<Message> for TelemetryChartProgram<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = self.mode.tokens();
        let geom = self.cache.draw(renderer, bounds.size(), |frame: &mut Frame| {
            for step in 0..=4 {
                let y = bounds.height * (step as f32 / 4.0);
                frame.stroke(
                    &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                    Stroke::default().with_color(t.border).with_width(1.0),
                );
            }

            let temps: Vec<f32> = self
                .history
                .iter()
                .filter_map(|s| s.gpu_temp_c)
                .collect();

            if temps.len() >= 2 {
                let max_pts = (temps.len() - 1) as f32;
                let path = Path::new(|builder| {
                    for (i, &temp) in temps.iter().enumerate() {
                        let x = (i as f32 / max_pts) * bounds.width;
                        let y = (1.0 - (temp / 100.0).clamp(0.0, 1.0)) * bounds.height;
                        if i == 0 {
                            builder.move_to(Point::new(x, y));
                        } else {
                            builder.line_to(Point::new(x, y));
                        }
                    }
                });
                frame.stroke(&path, Stroke::default().with_color(t.accent_bg).with_width(2.0));
            } else {
                frame.fill_text(canvas::Text {
                    content: "Aguardando amostras de temperatura da GPU...".to_string(),
                    position: Point::new(12.0, bounds.height / 2.0 - 8.0),
                    color: t.text_muted,
                    size: 13.0.into(),
                    ..Default::default()
                });
            }
        });

        vec![geom]
    }
}

pub fn view<'a>(
    history: &'a VecDeque<TelemetrySnapshot>,
    cache: &'a canvas::Cache,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    Canvas::new(TelemetryChartProgram {
        history,
        cache,
        mode,
    })
    .width(Length::Fill)
    .height(140)
    .into()
}
