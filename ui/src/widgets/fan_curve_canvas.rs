use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Fill, Frame, Geometry, Gradient, Path, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme};
use shared_types::FanCurvePoint;

use crate::app::Message;
use crate::theme::{AppThemeMode, FONT_MONO};

const PAD_LEFT: f32 = 38.0;
const PAD_RIGHT: f32 = 16.0;
const PAD_TOP: f32 = 14.0;
const PAD_BOTTOM: f32 = 24.0;

/// Editor interativo de curva de ventoinha acelerado por GPU via `iced::widget::canvas`.
pub struct FanCurveProgram<'a> {
    pub points: &'a [FanCurvePoint],
    pub live_temp_c: Option<f32>,
    pub cache: &'a canvas::Cache,
    pub mode: AppThemeMode,
}

#[derive(Default)]
pub struct FanCurveInteraction {
    dragging_idx: Option<usize>,
}

impl<'a> canvas::Program<Message> for FanCurveProgram<'a> {
    type State = FanCurveInteraction;

    fn update(
        &self,
        state: &mut Self::State,
        event: Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let Some(pos) = cursor.position_in(bounds) else {
            if matches!(event, Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))) {
                state.dragging_idx = None;
            }
            return (canvas::event::Status::Ignored, None);
        };

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let mut closest = None;
                let mut best_dist = 16.0_f32;
                for (i, pt) in self.points.iter().enumerate() {
                    let p = to_canvas_point(*pt, bounds);
                    let dist = ((p.x - pos.x).powi(2) + (p.y - pos.y).powi(2)).sqrt();
                    if dist < best_dist {
                        best_dist = dist;
                        closest = Some(i);
                    }
                }
                state.dragging_idx = closest;
                if closest.is_some() {
                    return (canvas::event::Status::Captured, None);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging_idx.is_some() {
                    state.dragging_idx = None;
                    return (canvas::event::Status::Captured, None);
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(idx) = state.dragging_idx {
                    let (temp_c, duty_percent) = from_canvas_point(pos, bounds);
                    return (
                        canvas::event::Status::Captured,
                        Some(Message::UpdateFanCurvePoint(idx, temp_c, duty_percent)),
                    );
                }
            }
            _ => {}
        }

        (canvas::event::Status::Ignored, None)
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = self.mode.tokens();
        let plot_w = (bounds.width - PAD_LEFT - PAD_RIGHT).max(10.0);
        let plot_h = (bounds.height - PAD_TOP - PAD_BOTTOM).max(10.0);

        let geom = self.cache.draw(renderer, bounds.size(), |frame: &mut Frame| {
            // Grade Y (%)
            for step in 0..=4 {
                let pct = 100 - step * 25;
                let y = PAD_TOP + plot_h * (step as f32 / 4.0);
                frame.stroke(
                    &Path::line(Point::new(PAD_LEFT, y), Point::new(PAD_LEFT + plot_w, y)),
                    Stroke::default().with_color(t.border).with_width(1.0),
                );
                frame.fill_text(canvas::Text {
                    content: format!("{pct}%"),
                    position: Point::new(4.0, y - 6.0),
                    color: t.text_muted,
                    size: 10.0.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }

            // Grade X (°C: 30..100)
            for temp in [30, 50, 70, 85, 100] {
                let norm = (temp as f32 - 30.0) / 70.0;
                let x = PAD_LEFT + norm * plot_w;
                frame.stroke(
                    &Path::line(Point::new(x, PAD_TOP), Point::new(x, PAD_TOP + plot_h)),
                    Stroke::default().with_color(t.border).with_width(1.0),
                );
                frame.fill_text(canvas::Text {
                    content: format!("{temp}°"),
                    position: Point::new(x - 10.0, PAD_TOP + plot_h + 6.0),
                    color: t.text_muted,
                    size: 10.0.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }

            // Linha da temperatura atual
            if let Some(temp) = self.live_temp_c {
                let norm_x = ((temp - 30.0) / 70.0).clamp(0.0, 1.0);
                let x = PAD_LEFT + norm_x * plot_w;
                frame.stroke(
                    &Path::line(Point::new(x, PAD_TOP), Point::new(x, PAD_TOP + plot_h)),
                    Stroke::default().with_color(t.status_warn).with_width(1.5),
                );
            }

            if self.points.len() >= 2 {
                let pts: Vec<Point> = self.points.iter().map(|p| to_canvas_point(*p, bounds)).collect();
                let base_y = PAD_TOP + plot_h;
                let area = Path::new(|b| {
                    b.move_to(Point::new(pts[0].x, base_y));
                    for p in &pts {
                        b.line_to(*p);
                    }
                    b.line_to(Point::new(pts[pts.len() - 1].x, base_y));
                    b.close();
                });
                let area_grad = canvas::gradient::Linear::new(
                    Point::new(0.0, PAD_TOP),
                    Point::new(0.0, base_y),
                )
                .add_stop(0.0, t.chart_grad_top)
                .add_stop(1.0, t.chart_grad_bot);
                frame.fill(&area, Fill::from(Gradient::Linear(area_grad)));

                let line = Path::new(|b| {
                    b.move_to(pts[0]);
                    for p in &pts[1..] {
                        b.line_to(*p);
                    }
                });
                frame.stroke(&line, Stroke::default().with_color(t.accent_bg).with_width(2.0));
            }

            for pt in self.points {
                let c = to_canvas_point(*pt, bounds);
                frame.fill(&Path::circle(c, 6.5), t.accent_bg);
                frame.fill(&Path::circle(c, 2.5), t.accent_fg);
                frame.fill_text(canvas::Text {
                    content: format!("{}°/{}%", pt.temp_c, pt.duty_percent),
                    position: Point::new((c.x + 8.0).min(bounds.width - 62.0), (c.y - 16.0).max(4.0)),
                    color: t.text_primary,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }
        });

        vec![geom]
    }
}

pub fn view<'a>(
    points: &'a [FanCurvePoint],
    live_temp_c: Option<f32>,
    cache: &'a canvas::Cache,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    Canvas::new(FanCurveProgram {
        points,
        live_temp_c,
        cache,
        mode,
    })
    .width(Length::Fill)
    .height(230)
    .into()
}

fn to_canvas_point(pt: FanCurvePoint, bounds: Rectangle) -> Point {
    let plot_w = (bounds.width - PAD_LEFT - PAD_RIGHT).max(10.0);
    let plot_h = (bounds.height - PAD_TOP - PAD_BOTTOM).max(10.0);
    let x = PAD_LEFT + ((pt.temp_c as f32 - 30.0) / 70.0).clamp(0.0, 1.0) * plot_w;
    let y = PAD_TOP + (1.0 - (pt.duty_percent as f32 / 100.0).clamp(0.0, 1.0)) * plot_h;
    Point::new(x, y)
}

fn from_canvas_point(pos: Point, bounds: Rectangle) -> (u8, u8) {
    let plot_w = (bounds.width - PAD_LEFT - PAD_RIGHT).max(10.0);
    let plot_h = (bounds.height - PAD_TOP - PAD_BOTTOM).max(10.0);
    let temp = (30.0 + ((pos.x - PAD_LEFT) / plot_w).clamp(0.0, 1.0) * 70.0).round() as u8;
    let duty = ((1.0 - ((pos.y - PAD_TOP) / plot_h).clamp(0.0, 1.0)) * 100.0).round() as u8;
    (temp.clamp(30, 100), duty.clamp(0, 100))
}
