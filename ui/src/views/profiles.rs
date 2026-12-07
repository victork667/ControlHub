use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Length};
use shared_types::{AppProfileRule, ProfileSummary};

use crate::app::Message;
use crate::theme::{card_style, STATUS_OK, TEXT_MUTED};

#[derive(Default)]
pub struct ProfilesState {
    pub new_name: String,
    pub new_description: String,
    pub new_rule_exe: String,
    pub feedback: Option<String>,
}

pub fn view<'a>(
    state: &'a ProfilesState,
    profiles: &'a [ProfileSummary],
    rules: &'a [AppProfileRule],
) -> Element<'a, Message> {
    let create_box = container(
        column![
            text("Criar Novo Perfil Unificado").size(16),
            row![
                text_input("Nome do perfil (ex: Valorant)", &state.new_name)
                    .on_input(Message::ProfileNameChanged)
                    .width(Length::FillPortion(2)),
                text_input("Descrição opcional", &state.new_description)
                    .on_input(Message::ProfileDescChanged)
                    .width(Length::FillPortion(3)),
                button(text("Criar Perfil")).on_press(Message::CreateProfile),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style);

    let mut list = column![text("Perfis Cadastrados").size(18)].spacing(10);
    if profiles.is_empty() {
        list = list.push(
            text("Nenhum perfil carregado (verifique conexão com ControlHubService).")
                .color(TEXT_MUTED),
        );
    } else {
        for profile in profiles {
            let badge = if profile.is_active { " [ATIVO]" } else { "" };
            let mut actions = row![].spacing(8);
            if !profile.is_active {
                actions = actions.push(
                    button(text("Ativar")).on_press(Message::ActivateProfile(profile.id.clone())),
                );
            }
            if !profile.is_default {
                actions = actions.push(
                    button(text("Excluir")).on_press(Message::DeleteProfile(profile.id.clone())),
                );
            }

            list = list.push(
                container(
                    row![
                        column![
                            text(format!("{}{}", profile.name, badge)).size(16),
                            text(&profile.description).size(13).color(TEXT_MUTED),
                        ]
                        .spacing(4),
                        horizontal_space(),
                        actions,
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(12)
                .width(Length::Fill)
                .style(card_style),
            );
        }
    }

    let mut rules_box = column![
        text("Troca Automática por Aplicativo (.exe)").size(18),
        row![
            text_input("Executável (ex: cs2.exe)", &state.new_rule_exe)
                .on_input(Message::RuleExeChanged)
                .width(Length::Fill),
            button(text("Vincular ao Perfil Ativo")).on_press(Message::AddAppRule),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    for r in rules {
        let prof_name = profiles
            .iter()
            .find(|p| p.id == r.profile_id)
            .map(|p| p.name.as_str())
            .unwrap_or("Perfil");
        rules_box = rules_box.push(
            container(
                row![
                    text(format!("{} -> {}", r.executable_name, prof_name)).size(14),
                    horizontal_space(),
                    button(text("Remover").size(13))
                        .on_press(Message::DeleteAppRule(r.id.clone())),
                ]
                .align_y(Alignment::Center),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style),
        );
    }

    let mut root = column![create_box, list, rules_box].spacing(16);
    if let Some(msg) = &state.feedback {
        root = root.push(text(msg).size(14).color(STATUS_OK));
    }
    root.into()
}
