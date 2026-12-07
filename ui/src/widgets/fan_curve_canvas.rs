use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Frame, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};
use shared_types::FanCurvePoint;

use crate::app::Message;
use crate::theme::{ACCENT_CYAN, BORDER_SUBTLE, STATUS_WARN, TEXT_MUTED};

/// Editor interativo de curva de ventoinha acelerado por GPU via `iced::widget::canvas`.
pub struct FanCurveProgram<'a> {
    pub points: &'a [FanCurvePoint],
    pub live_temp_c: Option<f32>,
    pub cache: &'a canvas::Cache,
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
                let mut best_dist = 14.0_f32;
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
        let geom = self.cache.draw(renderer, bounds.size(), |frame: &mut Frame| {
            // Grade de fundo
            for step in 0..=4 {
                let y = bounds.height * (step as f32 / 4.0);
                frame.stroke(
                    &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                    Stroke::default().with_color(BORDER_SUBTLE).with_width(1.0),
                );
                let x = bounds.width * (step as f32 / 4.0);
                frame.stroke(
                    &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                    Stroke::default().with_color(BORDER_SUBTLE).with_width(1.0),
                );
            }

            // Linha da temperatura atual da GPU
            if let Some(temp) = self.live_temp_c {
                let norm_x = ((temp - 30.0) / 70.0).clamp(0.0, 1.0) * bounds.width;
                frame.stroke(
                    &Path::line(Point::new(norm_x, 0.0), Point::new(norm_x, bounds.height)),
                    Stroke::default().with_color(STATUS_WARN).with_width(1.5),
                );
            }

            // Polilinha da curva
            if self.points.len() >= 2 {
                let path = Path::new(|builder| {
                    let first = to_canvas_point(self.points[0], bounds);
                    builder.move_to(first);
                    for pt in &self.points[1..] {
                        builder.line_to(to_canvas_point(*pt, bounds));
                    }
                });
                frame.stroke(&path, Stroke::default().with_color(ACCENT_CYAN).with_width(2.5));
            }

            // Pontos arrastáveis
            for pt in self.points {
                let c = to_canvas_point(*pt, bounds);
                frame.fill(&Path::circle(c, 6.0), ACCENT_CYAN);
                frame.fill(&Path::circle(c, 3.0), Color::WHITE);
                frame.fill_text(canvas::Text {
                    content: format!("{}°C / {}%", pt.temp_c, pt.duty_percent),
                    position: Point::new((c.x + 8.0).min(bounds.width - 75.0), (c.y - 14.0).max(4.0)),
                    color: TEXT_MUTED,
                    size: 11.0.into(),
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
) -> Element<'a, Message> {
    Canvas::new(FanCurveProgram {
        points,
        live_temp_c,
        cache,
    })
    .width(Length::Fill)
    .height(220)
    .into()
}

fn to_canvas_point(pt: FanCurvePoint, bounds: Rectangle) -> Point {
    let x = ((pt.temp_c as f32 - 30.0) / 70.0).clamp(0.0, 1.0) * bounds.width;
    let y = (1.0 - (pt.duty_percent as f32 / 100.0).clamp(0.0, 1.0)) * bounds.height;
    Point::new(x, y)
}

fn from_canvas_point(pos: Point, bounds: Rectangle) -> (u8, u8) {
    let temp = (30.0 + (pos.x / bounds.width).clamp(0.0, 1.0) * 70.0).round() as u8;
    let duty = ((1.0 - (pos.y / bounds.height).clamp(0.0, 1.0)) * 100.0).round() as u8;
    (temp.clamp(30, 100), duty.clamp(0, 100))
}
