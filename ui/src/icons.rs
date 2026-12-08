use iced::widget::svg::{self, Handle, Svg};
use iced::Color;

fn render_svg(raw: &'static [u8], size: f32, color: Color) -> Svg<'static> {
    Svg::new(Handle::from_memory(raw))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}

const SVG_DASHBOARD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="9" rx="1"/><rect x="14" y="3" width="7" height="5" rx="1"/><rect x="14" y="12" width="7" height="9" rx="1"/><rect x="3" y="16" width="7" height="5" rx="1"/></svg>"##;

const SVG_PERIPHERALS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/></svg>"##;

const SVG_GPU: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 12c0-3 2.5-5 5-5 1.5 0 2.5.8 2.5 2s-1 2-2.5 2"/><path d="M12 12c3 0 5 2.5 5 5 0 1.5-.8 2.5-2 2.5s-2-1-2-2.5"/><path d="M12 12c0 3-2.5 5-5 5-1.5 0-2.5-.8-2.5-2s1-2 2.5-2"/><path d="M12 12c-3 0-5-2.5-5-5 0-1.5.8-2.5 2-2.5s2 1 2 2.5"/><circle cx="12" cy="12" r="9"/></svg>"##;

const SVG_CPU: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>"##;

const SVG_PROFILES: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 2 10 5-10 5L2 7l10-5Z"/><path d="m2 12 10 5 10-5"/><path d="m2 17 10 5 10-5"/></svg>"##;

const SVG_SUN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>"##;

const SVG_MOON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>"##;

const SVG_REFRESH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 15-6.7L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-15 6.7L3 16"/><path d="M8 16H3v5"/></svg>"##;

const SVG_MINIMIZE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round"><path d="M5 12h14"/></svg>"##;

const SVG_MAXIMIZE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="5" width="14" height="14" rx="1.5"/></svg>"##;

const SVG_CLOSE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>"##;

pub fn dashboard(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_DASHBOARD, size, color)
}

pub fn peripherals(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_PERIPHERALS, size, color)
}

pub fn gpu(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_GPU, size, color)
}

pub fn cpu(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_CPU, size, color)
}

pub fn profiles(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_PROFILES, size, color)
}

pub fn sun(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_SUN, size, color)
}

pub fn moon(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_MOON, size, color)
}

pub fn refresh(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_REFRESH, size, color)
}

pub fn minimize(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_MINIMIZE, size, color)
}

pub fn maximize(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_MAXIMIZE, size, color)
}

pub fn close(size: f32, color: Color) -> Svg<'static> {
    render_svg(SVG_CLOSE, size, color)
}
