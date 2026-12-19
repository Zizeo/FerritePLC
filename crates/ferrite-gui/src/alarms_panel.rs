use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length};

use ferrite_core::alarm::{AlarmSeverity, AlarmState};
use ferrite_runtime::PlcRuntime;

use crate::app::Message;
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

pub fn render_alarms_panel<'a>(
    runtime_opt: Option<&'a PlcRuntime>,
    lang: UiLanguage,
) -> Element<'a, Message> {
    let Some(runtime) = runtime_opt else {
        return container(
            text(crate::tr!("alarms.inactive", lang)).style(StudioTheme::text_muted_style),
        )
        .padding(24)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };

    let active_count = runtime
        .alarms
        .iter()
        .filter(|a| a.state.is_active())
        .count();
    let unack_count = runtime
        .alarms
        .iter()
        .filter(|a| {
            a.state == AlarmState::ActiveUnacknowledged
                || a.state == AlarmState::ClearedUnacknowledged
        })
        .count();

    // Toolbar Header
    let unack_badge = if unack_count > 0 {
        container(
            text(crate::tr!("alarms.unack_count", lang, count = unack_count))
                .size(12)
                .color(StudioTheme::ACCENT_ROSE),
        )
        .padding([3, 8])
        .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
            0.957, 0.247, 0.369, 0.15,
        )))
    } else {
        container(
            text(crate::tr!("alarms.all_acknowledged", lang))
                .size(12)
                .color(StudioTheme::ACCENT_EMERALD),
        )
        .padding([3, 8])
        .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
            0.063, 0.725, 0.506, 0.15,
        )))
    };

    let toolbar = row![
        text(crate::tr!("alarms.title", lang)).size(15),
        unack_badge,
        text(crate::tr!(
            "alarms.active_count",
            lang,
            count = active_count
        ))
        .size(12)
        .style(StudioTheme::text_secondary_style),
        iced::widget::Space::with_width(Length::Fill),
        button(text(crate::tr!("alarms.ack_all", lang)).size(12))
            .on_press(Message::AcknowledgeAllAlarms)
            .style(StudioTheme::primary_button)
            .padding([6, 12]),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // Left card: Active Alarms
    let mut active_list = column![
        row![
            text(crate::tr!("alarms.col.severity", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(1)),
            text(crate::tr!("alarms.col.id", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(2)),
            text(crate::tr!("alarms.col.tag", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(2)),
            text(crate::tr!("alarms.col.state", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(1)),
            text(crate::tr!("alarms.col.message", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(4)),
            text(crate::tr!("alarms.col.action", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::Shrink),
        ]
        .spacing(12)
    ]
    .spacing(6);

    let mut found_active = false;
    for alarm in runtime.alarms.iter().filter(|a| a.state.is_active()) {
        found_active = true;
        let (sev_txt, sev_color) = match alarm.definition.severity {
            AlarmSeverity::Critical => ("CRIT", StudioTheme::ACCENT_ROSE),
            AlarmSeverity::Major => ("MAJ", StudioTheme::ACCENT_AMBER),
            AlarmSeverity::Minor => ("MIN", iced::Color::from_rgb(0.9, 0.8, 0.2)),
            AlarmSeverity::Warning => ("WARN", StudioTheme::ACCENT_CYAN),
        };

        let state_txt = match alarm.state {
            AlarmState::ActiveUnacknowledged => "UNACK",
            AlarmState::ActiveAcknowledged => "ACKED",
            _ => "OTHER",
        };

        let ack_btn: Element<'_, Message> = if alarm.state == AlarmState::ActiveUnacknowledged {
            button(text("ACK").size(10))
                .on_press(Message::AcknowledgeAlarm(alarm.definition.id.clone()))
                .style(StudioTheme::secondary_button)
                .padding([3, 10])
                .into()
        } else {
            text("-")
                .size(12)
                .style(StudioTheme::text_muted_style)
                .into()
        };

        let item_row = row![
            text(sev_txt)
                .size(11)
                .color(sev_color)
                .width(Length::FillPortion(1)),
            text(alarm.definition.id.clone())
                .size(11)
                .width(Length::FillPortion(2)),
            text(alarm.definition.tag.clone())
                .size(11)
                .width(Length::FillPortion(2)),
            text(state_txt).size(11).width(Length::FillPortion(1)),
            text(alarm.definition.message.clone())
                .size(11)
                .width(Length::FillPortion(4))
                .wrapping(iced::widget::text::Wrapping::Word),
            ack_btn,
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        active_list = active_list.push(item_row);
    }

    if !found_active {
        active_list = active_list.push(
            text(crate::tr!("alarms.no_active", lang))
                .style(StudioTheme::text_muted_style)
                .size(12),
        );
    }

    let active_card = container(
        column![
            text(crate::tr!("alarms.active_title", lang)).size(13),
            scrollable(active_list).height(Length::Fill),
        ]
        .spacing(8)
        .height(Length::Fill),
    )
    .padding(12)
    .style(StudioTheme::card_style)
    .width(Length::FillPortion(1))
    .height(Length::Fill);

    // Right card: Sequence of Events (SOE) Journal
    let mut journal_list = column![
        row![
            text(crate::tr!("alarms.col.time", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(2)),
            text(crate::tr!("alarms.col.severity", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(1)),
            text(crate::tr!("alarms.col.id", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(2)),
            text(crate::tr!("alarms.col.state", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(2)),
            text(crate::tr!("alarms.col.event", lang))
                .size(11)
                .style(StudioTheme::text_muted_style)
                .width(Length::FillPortion(4)),
        ]
        .spacing(12)
    ]
    .spacing(6);

    if runtime.alarm_journal.is_empty() {
        journal_list = journal_list.push(
            text(crate::tr!("alarms.journal_empty", lang))
                .style(StudioTheme::text_muted_style)
                .size(12),
        );
    } else {
        for record in runtime.alarm_journal.iter().rev().take(30) {
            let (sev_txt, sev_color) = match record.severity {
                AlarmSeverity::Critical => ("CRIT", StudioTheme::ACCENT_ROSE),
                AlarmSeverity::Major => ("MAJ", StudioTheme::ACCENT_AMBER),
                AlarmSeverity::Minor => ("MIN", iced::Color::from_rgb(0.9, 0.8, 0.2)),
                AlarmSeverity::Warning => ("WARN", StudioTheme::ACCENT_CYAN),
            };
            let (state_label, state_color) = alarm_state_display(record.state);

            let row_item = row![
                text(format!("T+{}ms", record.timestamp_ms))
                    .size(11)
                    .width(Length::FillPortion(2)),
                text(sev_txt)
                    .size(11)
                    .color(sev_color)
                    .width(Length::FillPortion(1)),
                text(record.alarm_id.clone())
                    .size(11)
                    .width(Length::FillPortion(2)),
                text(state_label)
                    .size(10.5)
                    .color(state_color)
                    .width(Length::FillPortion(2)),
                text(record.message.clone())
                    .size(11)
                    .width(Length::FillPortion(4))
                    .wrapping(iced::widget::text::Wrapping::Word),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            journal_list = journal_list.push(row_item);
        }
    }

    let journal_card = container(
        column![
            text(crate::tr!("alarms.journal_title", lang)).size(13),
            scrollable(journal_list).height(Length::Fill),
        ]
        .spacing(8)
        .height(Length::Fill),
    )
    .padding(12)
    .style(StudioTheme::card_style)
    .width(Length::FillPortion(1))
    .height(Length::Fill);

    column![
        toolbar,
        row![active_card, journal_card]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

pub fn alarm_state_display(state: AlarmState) -> (&'static str, iced::Color) {
    match state {
        AlarmState::ActiveUnacknowledged => ("ACTIVE (UNACK)", StudioTheme::ACCENT_ROSE),
        AlarmState::ActiveAcknowledged => ("ACTIVE (ACK)", StudioTheme::ACCENT_AMBER),
        AlarmState::ClearedUnacknowledged => ("CLEARED (UNACK)", StudioTheme::ACCENT_CYAN),
        AlarmState::Normal => ("NORMAL", StudioTheme::ACCENT_EMERALD),
    }
}
