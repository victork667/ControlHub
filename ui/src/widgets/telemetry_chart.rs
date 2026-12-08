use std::collections::VecDeque;

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Fill, Frame, Geometry, Gradient, Path, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme};
use shared_types::TelemetrySnapshot;

use crate::app::Message;
use crate::theme::{AppThemeMode, FONT_MONO};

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
        let pad_left = 38.0_f32;
        let pad_right = 12.0_f32;
        let pad_top = 12.0_f32;
        let pad_bottom = 14.0_f32;
        let plot_w = (bounds.width - pad_left - pad_right).max(10.0);
        let plot_h = (bounds.height - pad_top - pad_bottom).max(10.0);

        let geom = self.cache.draw(renderer, bounds.size(), |frame: &mut Frame| {
            // Grade horizontal e rótulos de temperatura (0°C - 100°C)
            let marks = [(100, "100°"), (75, "75°"), (50, "50°"), (25, "25°"), (0, "0°")];
            for (val, label) in marks {
                let y = pad_top + (1.0 - (val as f32 / 100.0)) * plot_h;
                frame.stroke(
                    &Path::line(Point::new(pad_left, y), Point::new(pad_left + plot_w, y)),
                    Stroke::default().with_color(t.border).with_width(1.0),
                );
                frame.fill_text(canvas::Text {
                    content: label.to_string(),
                    position: Point::new(4.0, y - 6.0),
                    color: t.text_muted,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }

            let temps: Vec<f32> = self
                .history
                .iter()
                .filter_map(|s| s.gpu_temp_c)
                .collect();

            if temps.len() >= 2 {
                let max_pts = (temps.len() - 1) as f32;
                let coords: Vec<Point> = temps
                    .iter()
                    .enumerate()
                    .map(|(i, &temp)| {
                        let x = pad_left + (i as f32 / max_pts) * plot_w;
                        let y = pad_top + (1.0 - (temp / 100.0).clamp(0.0, 1.0)) * plot_h;
                        Point::new(x, y)
                    })
                    .collect();

                // Área preenchida com gradiente vertical suave sob a curva
                let base_y = pad_top + plot_h;
                let area = Path::new(|b| {
                    b.move_to(Point::new(coords[0].x, base_y));
                    for p in &coords {
                        b.line_to(*p);
                    }
                    b.line_to(Point::new(coords[coords.len() - 1].x, base_y));
                    b.close();
                });
                let area_grad = canvas::gradient::Linear::new(
                    Point::new(0.0, pad_top),
                    Point::new(0.0, base_y),
                )
                .add_stop(0.0, t.chart_grad_top)
                .add_stop(1.0, t.chart_grad_bot);
                frame.fill(&area, Fill::from(Gradient::Linear(area_grad)));

                // Linha principal nítida
                let line = Path::new(|b| {
                    b.move_to(coords[0]);
                    for p in &coords[1..] {
                        b.line_to(*p);
                    }
                });
                frame.stroke(&line, Stroke::default().with_color(t.accent_bg).with_width(2.0));

                // Ponto de destaque na amostra atual
                if let Some(&last) = coords.last() {
                    frame.fill(&Path::circle(last, 6.5), t.chart_grad_top);
                    frame.fill(&Path::circle(last, 3.0), t.accent_bg);
                }
            } else {
                frame.fill_text(canvas::Text {
                    content: "Aguardando leituras de temperatura...".to_string(),
                    position: Point::new(pad_left + 12.0, pad_top + plot_h / 2.0 - 8.0),
                    color: t.text_muted,
                    size: 12.0.into(),
                    font: FONT_MONO,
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
    .height(165)
    .into()
}
