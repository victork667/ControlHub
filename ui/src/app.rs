use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length, Task};
use shared_types::{HealthReport, ProfileSummary};

use crate::ipc_client::{IpcClientError, ServicePipeClient};
use crate::theme::{
    app_root_style, card_style, sidebar_style, ACCENT_CYAN, STATUS_ERR, STATUS_OK, TEXT_MUTED,
};

/// Rotas principais da interface nativa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Dashboard,
    Peripherals,
    OverclockGpu,
    OverclockCpu,
    Profiles,
}

/// Mensagens do ciclo MVU do `ControlHubApp`.
#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Route),
    RefreshServiceStatus,
    HealthLoaded(Result<HealthReport, IpcClientError>),
    ProfilesLoaded(Result<Vec<ProfileSummary>, IpcClientError>),
}

/// Estado principal da aplicação `iced`.
pub struct ControlHubApp {
    route: Route,
    client: ServicePipeClient,
    health: Option<HealthReport>,
    profiles: Vec<ProfileSummary>,
    last_error: Option<String>,
    loading: bool,
}

impl ControlHubApp {
    pub fn new() -> (Self, Task<Message>) {
        let client = ServicePipeClient::default();
        let app = Self {
            route: Route::Dashboard,
            client: client.clone(),
            health: None,
            profiles: Vec::new(),
            last_error: None,
            loading: true,
        };
        let task = Self::refresh_task(client);
        (app, task)
    }

    fn refresh_task(client: ServicePipeClient) -> Task<Message> {
        let c1 = client.clone();
        let c2 = client;
        Task::batch([
            Task::perform(async move { c1.fetch_health().await }, Message::HealthLoaded),
            Task::perform(async move { c2.list_profiles().await }, Message::ProfilesLoaded),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(route) => {
                self.route = route;
                Task::none()
            }
            Message::RefreshServiceStatus => {
                self.loading = true;
                self.last_error = None;
                Self::refresh_task(self.client.clone())
            }
            Message::HealthLoaded(Ok(report)) => {
                self.loading = false;
                self.last_error = None;
                self.health = Some(report);
                Task::none()
            }
            Message::HealthLoaded(Err(err)) => {
                self.loading = false;
                self.health = None;
                self.last_error = Some(err.to_string());
                Task::none()
            }
            Message::ProfilesLoaded(Ok(profiles)) => {
                self.profiles = profiles;
                Task::none()
            }
            Message::ProfilesLoaded(Err(_)) => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = container(
            column![
                text("ControlHub PC").size(22).color(ACCENT_CYAN),
                text("Rust Nativo v0.1").size(12).color(TEXT_MUTED),
                nav_button("Dashboard", Route::Dashboard, self.route),
                nav_button("Periféricos", Route::Peripherals, self.route),
                nav_button("Overclock GPU", Route::OverclockGpu, self.route),
                nav_button("Overclock CPU", Route::OverclockCpu, self.route),
                nav_button("Perfis & Apps", Route::Profiles, self.route),
            ]
            .spacing(10)
            .padding(16),
        )
        .width(220)
        .height(Length::Fill)
        .style(sidebar_style);

        let content = container(self.view_route())
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(24);

        container(row![sidebar, content])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(app_root_style)
            .into()
    }

    fn view_route(&self) -> Element<'_, Message> {
        let header = row![
            text(route_title(self.route)).size(24),
            horizontal_space(),
            button(text(if self.loading {
                "Sincronizando..."
            } else {
                "Reconectar Serviço"
            }))
            .on_press(Message::RefreshServiceStatus)
        ]
        .align_y(Alignment::Center);

        let body: Element<'_, Message> = match self.route {
            Route::Dashboard => self.view_dashboard(),
            Route::Peripherals => placeholder_card(
                "Hub de Periféricos (Fase 2)",
                "Teclado (QMK/HID), Mouse (DPI/Polling) e Headset (Core Audio + EQ 10 bandas) serão conectados na Fase 2.",
            ),
            Route::OverclockGpu => placeholder_card(
                "Overclocking & Curva de Fan GPU (Fase 3)",
                "Controles NVAPI / ADLX com Watchdog de 30s e curva interativa em Canvas serão conectados na Fase 3.",
            ),
            Route::OverclockCpu => placeholder_card(
                "Overclocking CPU AMD SMU / Intel MSR (Fase 4)",
                "Tuning seguro via PawnIO com limites rígidos será conectado na Fase 4.",
            ),
            Route::Profiles => self.view_profiles(),
        };

        column![header, body].spacing(20).into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        let status_card = if let Some(health) = &self.health {
            container(
                column![
                    text("ControlHubService Conectado").size(18).color(STATUS_OK),
                    text(format!("Versão do serviço: {}", health.service_version)),
                    text(format!("Named Pipe: {}", health.pipe_name)).color(TEXT_MUTED),
                    text(format!("SQLite WAL íntegro: {}", health.sqlite_ok)),
                    text(format!("Watchdog: {:?}", health.watchdog_status)),
                    text(format!("Perfil ativo: {}", health.active_profile_id)).color(TEXT_MUTED),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style)
        } else {
            let msg = self
                .last_error
                .as_deref()
                .unwrap_or("Aguardando resposta do ControlHubService...");
            container(
                column![
                    text("Serviço Offline").size(18).color(STATUS_ERR),
                    text(msg).color(TEXT_MUTED),
                    text("Execute `cargo run -p controlhub-service` em outro terminal para testar o IPC.")
                        .size(13)
                        .color(TEXT_MUTED),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style)
        };

        column![status_card].spacing(16).into()
    }

    fn view_profiles(&self) -> Element<'_, Message> {
        let mut list = column![text("Perfis Unificados Cadastrados").size(18)].spacing(10);
        if self.profiles.is_empty() {
            list = list.push(
                text("Nenhum perfil carregado (verifique conexão com ControlHubService).")
                    .color(TEXT_MUTED),
            );
        } else {
            for profile in &self.profiles {
                let badge = if profile.is_active { " [ATIVO]" } else { "" };
                list = list.push(
                    container(
                        column![
                            text(format!("{}{}", profile.name, badge)).size(16),
                            text(&profile.description).size(13).color(TEXT_MUTED),
                        ]
                        .spacing(4),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(card_style),
                );
            }
        }
        list.into()
    }
}

fn nav_button(label: &str, target: Route, active: Route) -> Element<'_, Message> {
    let prefix = if target == active { "> " } else { "  " };
    button(text(format!("{prefix}{label}")))
        .width(Length::Fill)
        .on_press(Message::Navigate(target))
        .into()
}

fn placeholder_card<'a>(title: &'a str, body: &'a str) -> Element<'a, Message> {
    container(column![text(title).size(18), text(body).color(TEXT_MUTED)].spacing(8))
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into()
}

fn route_title(route: Route) -> &'static str {
    match route {
        Route::Dashboard => "Dashboard de Sistema",
        Route::Peripherals => "Hub de Periféricos",
        Route::OverclockGpu => "Overclocking GPU",
        Route::OverclockCpu => "Overclocking CPU",
        Route::Profiles => "Perfis & Regras por Aplicativo",
    }
}
