use iced::widget::{
    button, column, container, horizontal_space, row, rule, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};
use shared_types::{AppProfileRule, AuditLogEntry, ProfileSummary};

use crate::app::Message;
use crate::icons;
use crate::theme::{
    card_style, danger_button_style, pill_badge_style, primary_button_style, rule_style,
    secondary_button_style, text_input_style, AppThemeMode, FONT_MONO, FONT_MONO_BOLD,
    FONT_UI_SEMIBOLD,
};

#[derive(Default)]
pub struct ProfilesState {
    pub new_name: String,
    pub new_description: String,
    pub new_rule_exe: String,
    pub import_input: String,
    pub feedback: Option<(String, bool)>,
}

pub fn view<'a>(
    state: &'a ProfilesState,
    profiles: &'a [ProfileSummary],
    rules: &'a [AppProfileRule],
    audit_logs: &'a [AuditLogEntry],
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();

    // Coluna Esquerda: Criar e gerenciar perfis
    let create_box = container(
        column![
            text("NOVO PERFIL UNIFICADO").size(11).font(FONT_MONO).color(t.text_muted),
            text_input("Nome (ex: Valorant Competitive)", &state.new_name)
                .padding(10)
                .style(text_input_style(mode))
                .on_input(Message::ProfileNameChanged),
            text_input("Descrição opcional", &state.new_description)
                .padding(10)
                .style(text_input_style(mode))
                .on_input(Message::ProfileDescChanged),
            row![
                horizontal_space(),
                button(text("Criar Perfil").size(13).font(FONT_UI_SEMIBOLD))
                    .padding([9, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::CreateProfile),
            ],
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::Fill)
    .style(card_style(mode));

    let mut list = column![text("PERFIS SALVOS").size(11).font(FONT_MONO).color(t.text_muted)].spacing(8);
    if profiles.is_empty() {
        list = list.push(
            text("Nenhum perfil carregado.").size(13).color(t.text_muted),
        );
    } else {
        for profile in profiles {
            let mut actions = row![].spacing(6);
            if profile.is_active {
                actions = actions.push(
                    container(text("ATIVO").size(11).font(FONT_MONO_BOLD).color(t.status_ok))
                        .padding([4, 10])
                        .style(pill_badge_style(mode)),
                );
            } else {
                actions = actions.push(
                    button(text("Ativar").size(12))
                        .padding([6, 12])
                        .style(secondary_button_style(mode))
                        .on_press(Message::ActivateProfile(profile.id.clone())),
                );
            }
            if !profile.is_default {
                actions = actions.push(
                    button(text("Excluir").size(12))
                        .padding([6, 12])
                        .style(danger_button_style(mode))
                        .on_press(Message::DeleteProfile(profile.id.clone())),
                );
            }
            actions = actions.push(
                button(text("Exportar").size(12))
                    .padding([6, 12])
                    .style(secondary_button_style(mode))
                    .on_press(Message::ExportProfile(profile.id.clone())),
            );

            list = list.push(
                container(
                    row![
                        column![
                            text(&profile.name).size(14).font(FONT_UI_SEMIBOLD),
                            text(&profile.description).size(12).color(t.text_muted),
                        ]
                        .spacing(3),
                        horizontal_space(),
                        actions,
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(14)
                .width(Length::Fill)
                .style(card_style(mode)),
            );
        }
    }

    let import_box = container(
        column![
            text("IMPORTAR PERFIL (.controlhub.json)").size(11).font(FONT_MONO).color(t.text_muted),
            row![
                text_input("Nome do arquivo em Downloads, caminho completo ou JSON...", &state.import_input)
                    .padding(10)
                    .style(text_input_style(mode))
                    .on_input(Message::ProfileImportChanged),
                button(text("Importar").size(12).font(FONT_UI_SEMIBOLD))
                    .padding([10, 16])
                    .style(secondary_button_style(mode))
                    .on_press(Message::ImportProfile),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style(mode));

    let left_col = column![create_box, import_box, list].spacing(16).width(Length::FillPortion(3));

    // Coluna Direita: Regras por .exe
    let mut rules_col = column![
        container(
            column![
                text("AUTOMAÇÃO POR EXECUTÁVEL (.EXE)").size(11).font(FONT_MONO).color(t.text_muted),
                text("Troca automaticamente DPI, EQ e OC quando o jogo ou app entrar em foco.")
                    .size(12)
                    .color(t.text_muted),
                rule::Rule::horizontal(1).style(rule_style(mode)),
                text_input("Ex: cs2.exe", &state.new_rule_exe)
                    .padding(10)
                    .style(text_input_style(mode))
                    .on_input(Message::RuleExeChanged),
                row![
                    horizontal_space(),
                    button(text("Vincular ao Perfil Ativo").size(12).font(FONT_UI_SEMIBOLD))
                        .padding([9, 16])
                        .style(primary_button_style(mode))
                        .on_press(Message::AddAppRule),
                ],
            ]
            .spacing(10),
        )
        .padding(18)
        .width(Length::Fill)
        .style(card_style(mode)),
    ]
    .spacing(10)
    .width(Length::FillPortion(2));

    for r in rules {
        let prof_name = profiles
            .iter()
            .find(|p| p.id == r.profile_id)
            .map(|p| p.name.as_str())
            .unwrap_or("Perfil");
        rules_col = rules_col.push(
            container(
                row![
                    column![
                        text(&r.executable_name).size(13).font(FONT_MONO_BOLD),
                        text(format!("-> {prof_name}")).size(11).color(t.text_muted),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    button(icons::close(12.0, t.status_err))
                        .padding([6, 9])
                        .style(danger_button_style(mode))
                        .on_press(Message::DeleteAppRule(r.id.clone())),
                ]
                .align_y(Alignment::Center),
            )
            .padding(12)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    }

    let mut audit_list = column![
        text("TRILHA DE AUDITORIA (SQLITE)").size(11).font(FONT_MONO).color(t.text_muted),
        rule::Rule::horizontal(1).style(rule_style(mode)),
    ]
    .spacing(8);
    if audit_logs.is_empty() {
        audit_list = audit_list.push(
            text("Nenhum evento de hardware registrado ainda.")
                .size(12)
                .color(t.text_muted),
        );
    } else {
        for log in audit_logs.iter().take(12) {
            let out_color = match log.outcome.as_str() {
                "success" => t.status_ok,
                "rolled_back" | "rejected" => t.status_err,
                _ => t.status_warn,
            };
            audit_list = audit_list.push(
                row![
                    text(&log.timestamp).size(11).font(FONT_MONO).color(t.text_muted),
                    text(&log.actor).size(11).font(FONT_MONO_BOLD),
                    text(&log.action).size(11).font(FONT_MONO),
                    horizontal_space(),
                    text(&log.target_id).size(11).font(FONT_MONO).color(t.text_muted),
                    container(text(&log.outcome).size(10).font(FONT_MONO_BOLD).color(out_color))
                        .padding([2, 8])
                        .style(pill_badge_style(mode)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
    }
    let audit_card = container(audit_list)
        .padding(18)
        .width(Length::Fill)
        .style(card_style(mode));

    let mut root = column![row![left_col, rules_col].spacing(16), audit_card].spacing(14);
    if let Some((msg, is_err)) = &state.feedback {
        let color = if *is_err { t.status_err } else { t.status_ok };
        root = root.push(
            container(text(msg).size(13).font(FONT_MONO).color(color))
                .padding([10, 14])
                .width(Length::Fill)
                .style(card_style(mode)),
        );
    }
    scrollable(root).height(Length::Fill).into()
}
