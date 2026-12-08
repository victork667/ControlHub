mod app;
mod icons;
mod ipc_client;
mod macro_engine;
mod theme;
mod tray;
mod views;
mod watcher;
mod widgets;

use iced::Size;

use crate::app::ControlHubApp;

pub fn main() -> iced::Result {
    iced::application("ControlHub PC", ControlHubApp::update, ControlHubApp::view)
        .subscription(ControlHubApp::subscription)
        .theme(ControlHubApp::theme)
        .window(iced::window::Settings {
            size: Size::new(1280.0, 800.0),
            min_size: Some(Size::new(1024.0, 680.0)),
            decorations: false,
            ..Default::default()
        })
        .run_with(ControlHubApp::new)
}
