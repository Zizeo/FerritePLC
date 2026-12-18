//! Shared UI components and availability badges for the in-app Help & Reference Manual.

use iced::border::Radius;
use iced::widget::{column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Theme};

use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

/// Indicates which FerritePLC surfaces expose a documented capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Availability {
    StudioGui,
    CliTui,
    RustLibrary,
    Windows,
}

impl Availability {
    fn label(self, lang: UiLanguage) -> &'static str {
        match self {
            Availability::StudioGui => lang.tr("Studio GUI", "Studio GUI"),
            Availability::CliTui => lang.tr("CLI & TUI", "CLI & TUI"),
            Availability::RustLibrary => lang.tr("Rust Library", "Bibliothèque Rust"),
            Availability::Windows => lang.tr("Windows", "Windows"),
        }
    }

    fn accent(self) -> Color {
        match self {
            Availability::StudioGui => StudioTheme::ACCENT_EMERALD,
            Availability::CliTui => StudioTheme::ACCENT_CYAN,
            Availability::RustLibrary => StudioTheme::ACCENT_AMBER,
            Availability::Windows => StudioTheme::ACCENT_INDIGO,
        }
    }
}

pub(super) fn text_primary_style(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(StudioTheme::text_primary(theme)),
    }
}

pub(super) fn text_secondary_style(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(StudioTheme::text_secondary(theme)),
    }
}

pub(super) fn text_muted_style(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(StudioTheme::text_muted(theme)),
    }
}

pub(super) fn availability_pill<'a, Message: 'a>(
    kind: Availability,
    lang: UiLanguage,
) -> Element<'a, Message> {
    let accent = kind.accent();
    container(text(kind.label(lang)).size(10.5).color(accent))
        .padding([2, 8])
        .style(move |theme: &Theme| container::Style {
            background: Some(Background::Color(StudioTheme::bg_surface(theme))),
            border: Border {
                color: accent,
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        })
        .into()
}

pub(super) fn topic_header<'a, Message: 'a>(
    title: &str,
    badges: &[Availability],
    lang: UiLanguage,
) -> Element<'a, Message> {
    let mut header_col =
        column![text(title.to_string()).size(18).style(text_primary_style)].spacing(6);

    if !badges.is_empty() {
        let pills: Vec<Element<'a, Message>> = badges
            .iter()
            .map(|&b| availability_pill(b, lang))
            .collect();
        header_col = header_col.push(row(pills).spacing(6).align_y(Alignment::Center));
    }

    header_col.into()
}

pub(super) fn section_title<'a, Message: 'a>(text_str: &str) -> Element<'a, Message> {
    container(
        text(text_str.to_string())
            .size(15)
            .style(text_primary_style),
    )
    .padding([8, 0])
    .into()
}

pub(super) fn paragraph<'a, Message: 'a>(text_str: &str) -> Element<'a, Message> {
    text(text_str.to_string())
        .size(13)
        .style(text_secondary_style)
        .into()
}

pub(super) fn callout_box<'a, Message: 'a>(
    title: &str,
    content: &str,
    accent: Color,
) -> Element<'a, Message> {
    container(
        column![
            text(title.to_string()).size(13).color(accent),
            text(content.to_string())
                .size(12)
                .style(text_secondary_style),
        ]
        .spacing(4),
    )
    .padding(10)
    .style(move |theme: &Theme| container::Style {
        background: Some(Background::Color(StudioTheme::bg_surface(theme))),
        border: Border {
            color: accent,
            width: 1.0,
            radius: Radius::from(6.0),
        },
        ..Default::default()
    })
    .into()
}

pub(super) fn symbol_card<'a, Message: 'a>(
    glyph: &str,
    name: &str,
    kind: &str,
    semantics: &str,
    example: &str,
) -> Element<'a, Message> {
    let glyph_badge = container(
        text(glyph.to_string())
            .size(15)
            .color(StudioTheme::ACCENT_CYAN),
    )
    .padding([5, 10])
    .style(|theme: &Theme| container::Style {
        background: Some(Background::Color(StudioTheme::bg_base(theme))),
        border: Border {
            color: StudioTheme::border_card(theme),
            width: 1.0,
            radius: Radius::from(6.0),
        },
        ..Default::default()
    });

    let header_row = row![
        glyph_badge,
        column![
            text(name.to_string()).size(13).style(text_primary_style),
            text(kind.to_string()).size(11).style(text_muted_style),
        ]
        .spacing(2),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let content_col = column![
        header_row,
        text(semantics.to_string())
            .size(12)
            .style(text_secondary_style),
        container(
            text(example.to_string())
                .size(11)
                .color(StudioTheme::ACCENT_EMERALD)
        )
        .padding([4, 8])
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(StudioTheme::bg_base(theme))),
            border: Border {
                color: StudioTheme::border_hairline(theme),
                width: 1.0,
                radius: Radius::from(4.0),
            },
            ..Default::default()
        }),
    ]
    .spacing(8);

    container(content_col)
        .padding(12)
        .style(StudioTheme::card_style)
        .into()
}

pub(super) fn code_snippet<'a, Message: 'a>(code: &str) -> Element<'a, Message> {
    container(text(code.to_string()).size(12).style(text_primary_style))
        .padding(10)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(StudioTheme::bg_base(theme))),
            border: Border {
                color: StudioTheme::border_hairline(theme),
                width: 1.0,
                radius: Radius::from(6.0),
            },
            ..Default::default()
        })
        .into()
}

pub(super) fn table_card<'a, Message: 'a>(
    headers: &[&str],
    rows: &[&[&str]],
) -> Element<'a, Message> {
    let header_cells = headers.iter().map(|&h| {
        container(text(h.to_string()).size(12).color(StudioTheme::ACCENT_CYAN))
            .padding([6, 8])
            .width(Length::Fill)
            .into()
    });
    let header_row = row(header_cells.collect::<Vec<_>>()).spacing(4);

    let mut body_rows: Vec<Element<'a, Message>> = Vec::new();
    body_rows.push(header_row.into());

    for row_data in rows {
        let cells = row_data.iter().map(|&cell| {
            container(
                text(cell.to_string())
                    .size(11)
                    .style(text_secondary_style),
            )
            .padding([4, 8])
            .width(Length::Fill)
            .into()
        });
        let r = row(cells.collect::<Vec<_>>()).spacing(4).padding([2, 0]);
        body_rows.push(r.into());
    }

    container(column(body_rows).spacing(4))
        .padding(10)
        .style(StudioTheme::card_style)
        .into()
}
