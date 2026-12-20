use std::collections::HashMap;

use iced::border::Radius;
use iced::widget::{
    button, column, container, mouse_area, pick_list, row, scrollable, stack, text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Theme, Vector};

use ferrite_core::{IecValue, LanguageKind, MemoryArea};
use ferrite_hal::{GpioHalConfig, PinDirection, RPI_40PIN_HEADER, RPiPinInfo};
use ferrite_project::PouSource;

use crate::alarms_panel::render_alarms_panel;
use crate::app::{
    ActiveMenu, ActiveSubmenu, BottomDockTab, BreakpointMode, FerriteStudioApp, Message,
    ProfibusBaudChoice, ProfibusTarget, SimSpeed, UiTheme, WorkspaceTab,
};
use crate::canvas_fbd::render_fbd_editor;
use crate::canvas_ld::render_ld_editor;
use crate::canvas_sfc::render_sfc_editor;
use crate::digital_twin::{render_digital_twin, render_digital_twin_window};
use crate::editor_st::render_st_editor;
use crate::editor_symbols::render_symbols_editor;
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;
use crate::trend_plotter::TrendCanvas;

impl FerriteStudioApp {
    pub fn view<'a>(&'a self, window_id: iced::window::Id) -> Element<'a, Message> {
        if Some(window_id) == self.detached_left_id {
            return self.view_detached_left();
        }
        if Some(window_id) == self.detached_right_id {
            return self.view_detached_right();
        }
        if Some(window_id) == self.detached_bottom_id {
            return self.view_detached_bottom();
        }
        if Some(window_id) == self.fbd_library_window_id {
            return crate::fbd_library_window::render_fbd_library_window(self);
        }
        if Some(window_id) == self.help_window_id {
            return self.view_help_window();
        }
        if Some(window_id) == self.digital_twin_window_id {
            return render_digital_twin_window(self);
        }
        self.view_main()
    }

    pub fn view_help_window(&self) -> Element<'_, Message> {
        crate::help_window::view_help_window(self)
    }


    fn menu_dropdown_item<'a>(
        label: String,
        shortcut: Option<&'static str>,
        is_active_selection: bool,
        on_press: Option<Message>,
    ) -> Element<'a, Message> {
        let mut item_row = row![text(label).size(12).style(if on_press.is_some() {
            StudioTheme::text_primary_style
        } else {
            StudioTheme::text_muted_style
        }),]
        .align_y(Alignment::Center);

        if is_active_selection {
            item_row = item_row.push(text(" ✓").size(11).color(StudioTheme::ACCENT_CYAN));
        }

        if let Some(sc) = shortcut {
            item_row = item_row.push(iced::widget::Space::with_width(Length::Fill));
            item_row = item_row.push(text(sc).size(10).style(StudioTheme::text_muted_style));
        } else {
            item_row = item_row.push(iced::widget::Space::with_width(Length::Fill));
        }

        button(item_row)
            .on_press_maybe(on_press)
            .style(StudioTheme::ghost_button)
            .width(Length::Fill)
            .padding([5, 10])
            .into()
    }

    fn menu_dropdown_divider<'a>() -> Element<'a, Message> {
        container(iced::widget::Space::with_height(1))
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 2.0,
                bottom: 2.0,
                left: 6.0,
                right: 6.0,
            })
            .style(|theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::border_card(theme))),
                ..Default::default()
            })
            .into()
    }

    fn view_active_menu(&self) -> Element<'_, Message> {
        let Some(active) = self.active_menu else {
            return column![].into();
        };

        let items_col: Element<'_, Message> = match active {
            ActiveMenu::File => {
                let save_pou_msg = if let WorkspaceTab::Pou(ref p_name) = self.active_tab {
                    Some(Message::SavePou(p_name.clone()))
                } else {
                    None
                };
                column![
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.save_active_pou", self.ui_lang),
                        Some("Ctrl+S"),
                        false,
                        save_pou_msg,
                    ),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.save_project", self.ui_lang),
                        Some("Ctrl+Shift+S"),
                        false,
                        Some(Message::SaveProject),
                    ),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.save_as", self.ui_lang),
                        None,
                        false,
                        Some(Message::SaveProjectAsDialog),
                    ),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.open_folder", self.ui_lang),
                        Some("Ctrl+O"),
                        false,
                        Some(Message::OpenProjectFolderDialog),
                    ),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.open_manifest", self.ui_lang),
                        None,
                        false,
                        Some(Message::OpenProjectManifestDialog),
                    ),
                    Self::menu_dropdown_divider(),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.export_xml", self.ui_lang),
                        None,
                        false,
                        Some(Message::ExportPlcopenXmlDialog),
                    ),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.import_xml", self.ui_lang),
                        None,
                        false,
                        Some(Message::ImportPlcopenXmlDialog),
                    ),
                    Self::menu_dropdown_divider(),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.global_tags", self.ui_lang),
                        None,
                        false,
                        Some(Message::SelectTab(WorkspaceTab::SymbolsAndConfig)),
                    ),
                    Self::menu_dropdown_divider(),
                    Self::menu_dropdown_item(
                        crate::tr!("menu.file.help", self.ui_lang),
                        Some("F1"),
                        false,
                        Some(Message::OpenHelpWindow),
                    ),
                ]
                .spacing(1)
                .into()
            }
            ActiveMenu::Plc => column![
                Self::menu_dropdown_item(
                    if self.sim_running {
                        crate::tr!("menu.plc.pause", self.ui_lang)
                    } else {
                        crate::tr!("menu.plc.run", self.ui_lang)
                    },
                    None,
                    false,
                    Some(Message::ToggleRunSim),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.plc.step", self.ui_lang),
                    None,
                    false,
                    Some(Message::StepSimTick),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.plc.reset_warm", self.ui_lang),
                    None,
                    false,
                    Some(Message::ResetSimWarm),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.plc.reset_cold", self.ui_lang),
                    None,
                    false,
                    Some(Message::ResetSimCold),
                ),
                Self::menu_dropdown_divider(),
                Self::menu_dropdown_item(
                    crate::tr!("menu.plc.check", self.ui_lang),
                    None,
                    false,
                    Some(Message::CheckProject),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.plc.scenarios", self.ui_lang),
                    None,
                    false,
                    Some(Message::RunScenarios),
                ),
            ]
            .spacing(1)
            .into(),
            ActiveMenu::Panels => column![
                Self::menu_dropdown_item(
                    crate::tr!("menu.panels.toggle_explorer", self.ui_lang),
                    None,
                    false,
                    Some(Message::ToggleLeftExplorer),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.panels.toggle_io", self.ui_lang),
                    None,
                    false,
                    Some(Message::ToggleRightIo),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.panels.toggle_dock", self.ui_lang),
                    None,
                    false,
                    Some(Message::ToggleBottomDock),
                ),
                Self::menu_dropdown_divider(),
                Self::menu_dropdown_item(
                    if self.detach_left_explorer {
                        crate::tr!("menu.panels.dock_explorer", self.ui_lang)
                    } else {
                        crate::tr!("menu.panels.detach_explorer", self.ui_lang)
                    },
                    None,
                    false,
                    Some(if self.detach_left_explorer {
                        Message::DockLeftExplorer
                    } else {
                        Message::DetachLeftExplorer
                    }),
                ),
                Self::menu_dropdown_item(
                    if self.detach_right_io {
                        crate::tr!("menu.panels.dock_io", self.ui_lang)
                    } else {
                        crate::tr!("menu.panels.detach_io", self.ui_lang)
                    },
                    None,
                    false,
                    Some(if self.detach_right_io {
                        Message::DockRightIo
                    } else {
                        Message::DetachRightIo
                    }),
                ),
                Self::menu_dropdown_item(
                    if self.detach_bottom_dock {
                        crate::tr!("menu.panels.dock_dock", self.ui_lang)
                    } else {
                        crate::tr!("menu.panels.detach_dock", self.ui_lang)
                    },
                    None,
                    false,
                    Some(if self.detach_bottom_dock {
                        Message::DockBottomDock
                    } else {
                        Message::DetachBottomDock
                    }),
                ),
                Self::menu_dropdown_divider(),
                Self::menu_dropdown_item(
                    crate::tr!("menu.panels.library", self.ui_lang),
                    None,
                    false,
                    Some(Message::OpenFbdLibraryWindow),
                ),
                Self::menu_dropdown_item(
                    crate::tr!("menu.panels.twin", self.ui_lang),
                    None,
                    false,
                    Some(Message::OpenDigitalTwinWindow),
                ),
            ]
            .spacing(1)
            .into(),
            ActiveMenu::Options => column![
                mouse_area(Self::menu_dropdown_item(
                    crate::tr!("menu.options.language", self.ui_lang),
                    Some("▸"),
                    false,
                    Some(Message::ToggleSubmenu(Some(ActiveSubmenu::Language))),
                ))
                .on_enter(Message::SubmenuHover(Some(ActiveSubmenu::Language))),
                Self::menu_dropdown_divider(),
                mouse_area(Self::menu_dropdown_item(
                    crate::tr!("menu.options.theme_dark", self.ui_lang),
                    None,
                    self.ui_theme == UiTheme::Dark,
                    Some(Message::SetTheme(UiTheme::Dark)),
                ))
                .on_enter(Message::SubmenuHover(None)),
                mouse_area(Self::menu_dropdown_item(
                    crate::tr!("menu.options.theme_light", self.ui_lang),
                    None,
                    self.ui_theme == UiTheme::Light,
                    Some(Message::SetTheme(UiTheme::Light)),
                ))
                .on_enter(Message::SubmenuHover(None)),
            ]
            .spacing(1)
            .into(),
        };

        container(items_col)
            .width(250)
            .padding(4)
            .style(|theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_elevated(theme))),
                border: Border {
                    color: StudioTheme::border_card(theme),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                shadow: iced::Shadow {
                    color: if StudioTheme::is_dark(theme) {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.4)
                    } else {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.15)
                    },
                    offset: iced::Vector::new(0.0, 4.0),
                    blur_radius: 12.0,
                },
                ..Default::default()
            })
            .into()
    }

    fn view_language_submenu(&self) -> Element<'_, Message> {
        let items_col = column![
            Self::menu_dropdown_item(
                "English".to_string(),
                None,
                self.ui_lang == UiLanguage::En,
                Some(Message::SetLanguage(UiLanguage::En)),
            ),
            Self::menu_dropdown_item(
                "Français".to_string(),
                None,
                self.ui_lang == UiLanguage::Fr,
                Some(Message::SetLanguage(UiLanguage::Fr)),
            ),
            Self::menu_dropdown_item(
                "Deutsch".to_string(),
                None,
                self.ui_lang == UiLanguage::De,
                Some(Message::SetLanguage(UiLanguage::De)),
            ),
            Self::menu_dropdown_item(
                "Español".to_string(),
                None,
                self.ui_lang == UiLanguage::Es,
                Some(Message::SetLanguage(UiLanguage::Es)),
            ),
            Self::menu_dropdown_item(
                "Italiano".to_string(),
                None,
                self.ui_lang == UiLanguage::It,
                Some(Message::SetLanguage(UiLanguage::It)),
            ),
        ]
        .spacing(1);

        container(items_col)
            .width(180)
            .padding(4)
            .style(|theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_elevated(theme))),
                border: Border {
                    color: StudioTheme::border_card(theme),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                shadow: iced::Shadow {
                    color: if StudioTheme::is_dark(theme) {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.4)
                    } else {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.15)
                    },
                    offset: iced::Vector::new(0.0, 4.0),
                    blur_radius: 12.0,
                },
                ..Default::default()
            })
            .into()
    }

    pub fn view_main(&self) -> Element<'_, Message> {
        let header = self.view_header();

        let mut body_row = row![];

        if !self.detach_left_explorer {
            body_row = body_row.push(if self.show_left_explorer {
                self.view_left_explorer()
            } else {
                self.view_collapsed_left()
            });
        }

        body_row = body_row.push(self.view_center_workspace());

        if !self.detach_right_io {
            body_row = body_row.push(if self.show_right_io {
                self.view_right_io()
            } else {
                self.view_collapsed_right()
            });
        }

        let main_area = container(body_row).width(Length::Fill).height(Length::Fill);

        let mut root_col = column![header, main_area];

        if !self.detach_bottom_dock {
            root_col = root_col.push(if self.show_bottom_dock {
                self.view_bottom_dock()
            } else {
                self.view_collapsed_bottom()
            });
        }

        root_col = root_col.push(self.view_status_bar());

        let base_content: Element<'_, Message> = container(root_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_base(theme))),
                ..Default::default()
            })
            .into();

        if self.show_close_confirm_modal {
            let modal_content = container(
                column![
                    text(crate::tr!("dialog.confirm_close.title", self.ui_lang)).size(16),
                    text(crate::tr!("dialog.confirm_close.message", self.ui_lang))
                        .size(13)
                        .style(StudioTheme::text_secondary_style)
                        .wrapping(iced::widget::text::Wrapping::Word),
                    row![
                        button(
                            text(crate::tr!(
                                "dialog.confirm_close.save_and_exit",
                                self.ui_lang
                            ))
                            .size(12)
                            .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::ConfirmCloseSaveAndExit)
                        .style(StudioTheme::primary_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                        button(
                            text(crate::tr!("dialog.confirm_close.discard", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::ConfirmCloseDiscardAndExit)
                        .style(StudioTheme::danger_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                        button(
                            text(crate::tr!("dialog.confirm_close.cancel", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::ConfirmCloseCancel)
                        .style(StudioTheme::secondary_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                    ]
                    .spacing(12)
                    .width(Length::Fill)
                    .align_y(Alignment::Center),
                ]
                .spacing(16),
            )
            .padding(20)
            .style(StudioTheme::modal_card_style)
            .width(Length::Shrink)
            .max_width(540);

            let backdrop = mouse_area(
                container(iced::widget::Space::with_width(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
                        ..Default::default()
                    }),
            )
            .on_press(Message::ConfirmCloseCancel);

            let centered = container(modal_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill);

            return stack![base_content, backdrop, centered].into();
        }

        if let Some((ref _pou_name, ref elements)) = self.sfc_delete_modal {
            let step_count = elements
                .iter()
                .filter(|e| matches!(e, crate::canvas_sfc::SfcElementKey::Step(_)))
                .count();
            let trans_count = elements
                .iter()
                .filter(|e| matches!(e, crate::canvas_sfc::SfcElementKey::Transition(_)))
                .count();
            let total = elements.len();

            let step_label = if step_count <= 1 {
                crate::tr!("dialog.sfc_delete.step", self.ui_lang)
            } else {
                crate::tr!("dialog.sfc_delete.steps", self.ui_lang)
            };
            let trans_label = if trans_count <= 1 {
                crate::tr!("dialog.sfc_delete.transition", self.ui_lang)
            } else {
                crate::tr!("dialog.sfc_delete.transitions", self.ui_lang)
            };
            let msg = crate::tr!(
                "dialog.sfc_delete.message",
                self.ui_lang,
                total = total,
                step_count = step_count,
                step_label = step_label,
                trans_count = trans_count,
                trans_label = trans_label
            );

            let modal_content = container(
                column![
                    text(crate::tr!("dialog.sfc_delete.title", self.ui_lang)).size(16),
                    text(msg)
                        .size(13)
                        .style(StudioTheme::text_secondary_style)
                        .wrapping(iced::widget::text::Wrapping::Word),
                    row![
                        button(
                            text(crate::tr!("dialog.sfc_delete.delete", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::SfcConfirmDeleteSelected)
                        .style(StudioTheme::danger_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                        button(
                            text(crate::tr!("dialog.sfc_delete.cancel", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::SfcCancelDeleteSelected)
                        .style(StudioTheme::secondary_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                    ]
                    .spacing(12)
                    .width(Length::Fill)
                    .align_y(Alignment::Center),
                ]
                .spacing(16),
            )
            .padding(20)
            .style(StudioTheme::modal_card_style)
            .width(Length::Shrink)
            .max_width(560);

            let backdrop = mouse_area(
                container(iced::widget::Space::with_width(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
                        ..Default::default()
                    }),
            )
            .on_press(Message::SfcCancelDeleteSelected);

            let centered = container(modal_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill);

            return stack![base_content, backdrop, centered].into();
        }

        if let Some(ref pou_name) = self.confirm_clear_modal {
            let p_name = pou_name.clone();
            let msg = crate::tr!("dialog.confirm_clear.message", self.ui_lang, name = p_name);
            let modal_content = container(
                column![
                    text(crate::tr!("dialog.confirm_clear.title", self.ui_lang)).size(16),
                    text(msg)
                        .size(13)
                        .style(StudioTheme::text_secondary_style)
                        .wrapping(iced::widget::text::Wrapping::Word),
                    row![
                        button(
                            text(crate::tr!("dialog.confirm_clear.confirm", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::ExecuteClearPou(p_name))
                        .style(StudioTheme::danger_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                        button(
                            text(crate::tr!("dialog.confirm_clear.cancel", self.ui_lang))
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .on_press(Message::CancelClearPou)
                        .style(StudioTheme::secondary_button)
                        .width(Length::FillPortion(1))
                        .padding([8, 16]),
                    ]
                    .spacing(12)
                    .width(Length::Fill)
                    .align_y(Alignment::Center),
                ]
                .spacing(16),
            )
            .padding(20)
            .style(StudioTheme::modal_card_style)
            .width(Length::Shrink)
            .max_width(520);

            let backdrop = mouse_area(
                container(iced::widget::Space::with_width(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
                        ..Default::default()
                    }),
            )
            .on_press(Message::CancelClearPou);

            let centered = container(modal_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill);

            stack![base_content, backdrop, centered].into()
        } else if let Some(active) = self.active_menu {
            let backdrop = column![
                iced::widget::Space::with_height(34.0),
                mouse_area(
                    container(iced::widget::Space::with_width(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::ToggleActiveMenu(None)),
            ];

            let x_offset = menu_dropdown_x_offset(active, self.ui_lang);

            let mut menu_content = row![self.view_active_menu()].spacing(2);
            if active == ActiveMenu::Options && self.active_submenu == Some(ActiveSubmenu::Language)
            {
                menu_content = menu_content.push(self.view_language_submenu());
            }

            let menu_card = container(menu_content).padding(iced::Padding {
                top: 35.0,
                left: x_offset,
                right: 0.0,
                bottom: 0.0,
            });

            stack![base_content, backdrop, menu_card].into()
        } else {
            base_content
        }
    }

    fn view_header(&self) -> Element<'_, Message> {
        let (scan_count, time_ms, duration_us) = if let Some(ref rt) = self.runtime {
            (rt.scan_count, rt.virtual_time_ms, rt.last_scan_duration_us)
        } else {
            (0, 0, 0)
        };

        let status_dot_color = if self.sim_running {
            StudioTheme::ACCENT_EMERALD
        } else {
            StudioTheme::ACCENT_AMBER
        };

        let active_forces = self
            .runtime
            .as_ref()
            .map(|rt| rt.active_forces_count())
            .unwrap_or(0);
        let forces_banner: Element<'_, Message> = if active_forces > 0 {
            let forces_txt = crate::tr!("app.forces_active", self.ui_lang, count = active_forces);
            row![
                container(
                    text(format!("[!] {forces_txt}"))
                        .size(11)
                        .color(StudioTheme::ACCENT_AMBER)
                )
                .padding([3, 8])
                .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                    0.961, 0.620, 0.043, 0.2
                ))),
                button(text(crate::tr!("app.unforce_all", self.ui_lang)).size(11))
                    .on_press(Message::UnforceAllTags)
                    .style(StudioTheme::danger_button)
                    .padding([3, 8]),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![].into()
        };

        let telemetry_pill = container(
            row![
                container(iced::widget::Space::with_width(Length::Fixed(8.0)))
                    .height(Length::Fixed(8.0))
                    .style(move |_theme: &Theme| container::Style {
                        background: Some(Background::Color(status_dot_color)),
                        border: Border {
                            radius: Radius::from(4.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                text(if self.sim_running { "RUN" } else { "PAUSED" })
                    .size(11)
                    .color(status_dot_color),
                text("|").size(11).style(StudioTheme::divider_text_style),
                text(format!("#{scan_count}  {time_ms}ms  {duration_us}us"))
                    .size(11)
                    .style(StudioTheme::text_secondary_style),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(StudioTheme::subtle_pill_style);

        let run_btn = button(
            text(if self.sim_running {
                crate::tr!("toolbar.pause", self.ui_lang)
            } else {
                crate::tr!("toolbar.run", self.ui_lang)
            })
            .size(12),
        )
        .on_press(Message::ToggleRunSim)
        .style(if self.sim_running {
            StudioTheme::success_button
        } else {
            StudioTheme::primary_button
        })
        .padding([8, 16]);

        let step_btn = button(text(crate::tr!("toolbar.step", self.ui_lang)).size(12))
            .on_press(Message::StepSimTick)
            .style(StudioTheme::secondary_button)
            .padding([8, 16]);

        let reset_warm_btn = button(text(crate::tr!("toolbar.reset_warm", self.ui_lang)).size(12))
            .on_press(Message::ResetSimWarm)
            .style(StudioTheme::secondary_button)
            .padding([8, 16]);

        let reset_cold_btn = button(text(crate::tr!("toolbar.reset_cold", self.ui_lang)).size(12))
            .on_press(Message::ResetSimCold)
            .style(StudioTheme::ghost_button)
            .padding([8, 16]);

        let speed_group = column![
            text(crate::tr!("toolbar.speed", self.ui_lang))
                .size(10.5)
                .color(StudioTheme::TEXT_MUTED),
            pick_list(
                &SimSpeed::ALL[..],
                Some(self.sim_speed),
                Message::SetSimSpeed,
            )
            .style(StudioTheme::styled_pick_list)
            .padding([3, 6]),
        ]
        .spacing(2)
        .align_x(Alignment::Start);

        let check_btn = button(text(crate::tr!("toolbar.check", self.ui_lang)).size(12))
            .on_press(Message::CheckProject)
            .style(StudioTheme::secondary_button)
            .padding([8, 16]);

        let undo_label = format!("↶ {}", crate::tr!("toolbar.undo", self.ui_lang));
        let undo_btn = iced::widget::tooltip(
            button(
                text(undo_label)
                    .size(11)
                    .shaping(iced::widget::text::Shaping::Advanced),
            )
            .on_press_maybe(if self.can_undo() {
                Some(Message::Undo)
            } else {
                None
            })
            .style(StudioTheme::ghost_button)
            .padding([8, 12]),
            container(text("Ctrl+Z").size(11))
                .padding([4, 7])
                .style(StudioTheme::tooltip_style),
            iced::widget::tooltip::Position::Bottom,
        )
        .gap(4);

        let redo_label = format!("{} ↷", crate::tr!("toolbar.redo", self.ui_lang));
        let redo_btn = iced::widget::tooltip(
            button(
                text(redo_label)
                    .size(11)
                    .shaping(iced::widget::text::Shaping::Advanced),
            )
            .on_press_maybe(if self.can_redo() {
                Some(Message::Redo)
            } else {
                None
            })
            .style(StudioTheme::ghost_button)
            .padding([8, 12]),
            container(text("Ctrl+Y").size(11))
                .padding([4, 7])
                .style(StudioTheme::tooltip_style),
            iced::widget::tooltip::Position::Bottom,
        )
        .gap(4);

        let scenarios_btn = button(text(crate::tr!("toolbar.scenarios", self.ui_lang)).size(12))
            .on_press(Message::RunScenarios)
            .style(StudioTheme::secondary_button)
            .padding([8, 16]);

        let lang_btn = iced::widget::tooltip(
            button(text(self.ui_lang.code()).size(11))
                .on_press(Message::SetLanguage(match self.ui_lang {
                    UiLanguage::En => UiLanguage::Fr,
                    UiLanguage::Fr => UiLanguage::De,
                    UiLanguage::De => UiLanguage::Es,
                    UiLanguage::Es => UiLanguage::It,
                    UiLanguage::It => UiLanguage::En,
                }))
                .style(StudioTheme::ghost_button)
                .padding([6, 10]),
            container(text(self.ui_lang.display_name()).size(11))
                .padding([4, 7])
                .style(StudioTheme::tooltip_style),
            iced::widget::tooltip::Position::Bottom,
        )
        .gap(4);

        let menu_bar = row![
            mouse_area(
                button(text(crate::tr!("menu.file.title", self.ui_lang)).size(11))
                    .on_press(Message::ToggleActiveMenu(Some(ActiveMenu::File)))
                    .style(if self.active_menu == Some(ActiveMenu::File) {
                        StudioTheme::secondary_button
                    } else {
                        StudioTheme::ghost_button
                    })
                    .padding([3, 7]),
            )
            .on_enter(Message::MenuHover(ActiveMenu::File)),
            mouse_area(
                button(text(crate::tr!("menu.plc.title", self.ui_lang)).size(11))
                    .on_press(Message::ToggleActiveMenu(Some(ActiveMenu::Plc)))
                    .style(if self.active_menu == Some(ActiveMenu::Plc) {
                        StudioTheme::secondary_button
                    } else {
                        StudioTheme::ghost_button
                    })
                    .padding([3, 7]),
            )
            .on_enter(Message::MenuHover(ActiveMenu::Plc)),
            mouse_area(
                button(text(crate::tr!("menu.panels.title", self.ui_lang)).size(11))
                    .on_press(Message::ToggleActiveMenu(Some(ActiveMenu::Panels)))
                    .style(if self.active_menu == Some(ActiveMenu::Panels) {
                        StudioTheme::secondary_button
                    } else {
                        StudioTheme::ghost_button
                    })
                    .padding([3, 7]),
            )
            .on_enter(Message::MenuHover(ActiveMenu::Panels)),
            mouse_area(
                button(text(crate::tr!("menu.options.title", self.ui_lang)).size(11))
                    .on_press(Message::ToggleActiveMenu(Some(ActiveMenu::Options)))
                    .style(if self.active_menu == Some(ActiveMenu::Options) {
                        StudioTheme::secondary_button
                    } else {
                        StudioTheme::ghost_button
                    })
                    .padding([3, 7]),
            )
            .on_enter(Message::MenuHover(ActiveMenu::Options)),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        let scrollable_tools = scrollable(
            container(
                row![
                    text("FerritePLC").size(15),
                    menu_bar,
                    telemetry_pill,
                    forces_banner,
                    iced::widget::Space::with_width(12),
                    run_btn,
                    step_btn,
                    reset_warm_btn,
                    reset_cold_btn,
                    iced::widget::Space::with_width(6),
                    speed_group,
                    iced::widget::Space::with_width(8),
                    check_btn,
                    undo_btn,
                    redo_btn,
                    scenarios_btn,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(iced::Padding {
                top: 0.0,
                right: 4.0,
                bottom: 8.0,
                left: 0.0,
            }),
        )
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1),
        ))
        .width(Length::Fill);

        let trailing_controls = row![lang_btn,].spacing(6).align_y(Alignment::Center);

        container(
            row![scrollable_tools, trailing_controls,]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(iced::Padding {
            top: 6.0,
            right: 16.0,
            bottom: 4.0,
            left: 16.0,
        })
        .style(StudioTheme::header_container_style)
        .width(Length::Fill)
        .into()
    }

    /// Small chevron button used to collapse or expand a docked panel.
    fn panel_toggle_arrow(
        &self,
        icon: &'static str,
        tooltip_key: &'static str,
        message: Message,
    ) -> Element<'_, Message> {
        iced::widget::tooltip(
            button(
                text(icon)
                    .size(10.5)
                    .shaping(iced::widget::text::Shaping::Advanced),
            )
            .on_press(message)
            .style(StudioTheme::ghost_button)
            .padding([1, 4]),
            container(text(crate::tr!(tooltip_key, self.ui_lang)).size(11))
                .padding([4, 7])
                .style(StudioTheme::card_style),
            iced::widget::tooltip::Position::Bottom,
        )
        .gap(4)
        .into()
    }

    fn view_left_explorer(&self) -> Element<'_, Message> {
        let header = row![
            text(self.ui_lang.tr("EXPLORER", "EXPLORATEUR"))
                .size(11)
                .color(StudioTheme::TEXT_MUTED),
            iced::widget::Space::with_width(Length::Fill),
            self.panel_toggle_arrow(
                crate::icons::icon_chevron_left(),
                "menu.panels.collapse",
                Message::ToggleLeftExplorer,
            ),
            button(text(self.ui_lang.tr("Detach", "Détacher")).size(10.5))
                .on_press(Message::DetachLeftExplorer)
                .style(StudioTheme::ghost_button)
                .padding([1, 4]),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        container(
            column![header, self.view_left_explorer_body(),]
                .spacing(10)
                .padding(14),
        )
        .width(260)
        .height(Length::Fill)
        .style(StudioTheme::sidebar_container_style)
        .into()
    }

    /// Narrow rail left behind when the Explorer panel is collapsed.
    fn view_collapsed_left(&self) -> Element<'_, Message> {
        container(self.panel_toggle_arrow(
            crate::icons::icon_chevron_right(),
            "menu.panels.expand",
            Message::ToggleLeftExplorer,
        ))
        .width(24)
        .height(Length::Fill)
        .padding([8, 2])
        .align_x(Alignment::Center)
        .style(StudioTheme::sidebar_container_style)
        .into()
    }

    fn view_detached_left(&self) -> Element<'_, Message> {
        let header = row![
            text(self.ui_lang.tr("Project Explorer", "Explorateur de Projet")).size(15),
            iced::widget::Space::with_width(Length::Fill),
            button(text(self.ui_lang.tr("Reattach", "Réattacher")).size(11))
                .on_press(Message::DockLeftExplorer)
                .style(StudioTheme::secondary_button)
                .padding([4, 8]),
        ]
        .padding([8, 14])
        .align_y(Alignment::Center);

        let content = container(self.view_left_explorer_body())
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill);

        container(column![header, content].spacing(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_panel(theme))),
                ..Default::default()
            })
            .into()
    }

    fn view_left_explorer_body(&self) -> Element<'_, Message> {
        let filter_row: Element<'_, Message> = if self.pou_filter_text.is_empty() {
            text_input(
                self.ui_lang.tr("Filter POUs...", "Filtrer POU..."),
                &self.pou_filter_text,
            )
            .on_input(Message::PouFilterTextChanged)
            .padding(8)
            .style(StudioTheme::styled_input)
            .into()
        } else {
            row![
                text_input(
                    self.ui_lang.tr("Filter POUs...", "Filtrer POU..."),
                    &self.pou_filter_text,
                )
                .on_input(Message::PouFilterTextChanged)
                .padding(8)
                .width(Length::Fill)
                .style(StudioTheme::styled_input),
                button(
                    text(crate::icons::icon_close())
                        .size(11)
                        .shaping(iced::widget::text::Shaping::Advanced),
                )
                .on_press(Message::PouFilterTextChanged(String::new()))
                .style(StudioTheme::ghost_button)
                .padding([6, 8]),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        };

        let query = self.pou_filter_text.to_lowercase();
        let mut pou_list = column![].spacing(4);
        let mut matched_pous = 0usize;

        for p in &self.project.manifest.pous {
            if !query.is_empty() && !p.name.to_lowercase().contains(&query) {
                continue;
            }
            matched_pous += 1;
            let is_active = self.active_tab == WorkspaceTab::Pou(p.name.clone());
            let (badge_txt, badge_color) = match p.language {
                LanguageKind::Ld => ("LD", StudioTheme::ACCENT_CYAN),
                LanguageKind::Sfc => ("SFC", StudioTheme::ACCENT_AMBER),
                LanguageKind::St => ("ST", StudioTheme::ACCENT_PURPLE),
                LanguageKind::Fbd => ("FBD", StudioTheme::ACCENT_EMERALD),
            };

            if self
                .renaming_pou
                .as_ref()
                .map(|(orig, _)| orig == &p.name)
                .unwrap_or(false)
            {
                let current_val = self
                    .renaming_pou
                    .as_ref()
                    .map(|(_, val)| val.as_str())
                    .unwrap_or("");
                let rename_row = row![
                    container(text(badge_txt).size(10).color(badge_color))
                        .padding([2, 5])
                        .style(StudioTheme::subtle_pill_style),
                    text_input("POU Name", current_val)
                        .on_input(Message::PouRenameInputChanged)
                        .on_submit(Message::ConfirmRenamePou)
                        .width(Length::Fill)
                        .padding([2, 5])
                        .style(StudioTheme::styled_input),
                    button(
                        text(crate::icons::icon_check())
                            .size(11)
                            .shaping(iced::widget::text::Shaping::Advanced),
                    )
                    .on_press(Message::ConfirmRenamePou)
                    .style(StudioTheme::primary_button)
                    .padding([2, 5]),
                    button(
                        text(crate::icons::icon_close())
                            .size(11)
                            .shaping(iced::widget::text::Shaping::Advanced),
                    )
                    .on_press(Message::CancelRenamePou)
                    .style(StudioTheme::ghost_button)
                    .padding([2, 5]),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                pou_list = pou_list.push(rename_row);
            } else {
                let is_dirty = self.is_pou_modified(&p.name);
                let display_name = if is_dirty {
                    format!("*{}", p.name)
                } else {
                    p.name.clone()
                };
                let base_font = crate::resolve_app_font();
                let name_font = if is_dirty {
                    iced::Font {
                        style: iced::font::Style::Italic,
                        ..base_font
                    }
                } else {
                    base_font
                };

                let is_dragging =
                    self.dragging_pou.as_ref() == Some(&p.name) && self.drag_hover_pou.is_some();
                let is_hovered = self.drag_hover_pou.as_ref() == Some(&p.name);

                let pou_card = container(
                    row![
                        container(text(badge_txt).size(10).color(badge_color))
                            .padding([2, 6])
                            .style(StudioTheme::subtle_pill_style),
                        text(display_name)
                            .size(12)
                            .font(name_font)
                            .shaping(iced::widget::text::Shaping::Advanced),
                        iced::widget::Space::with_width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(move |theme: &Theme| {
                    let is_dark = StudioTheme::is_dark(theme);
                    let (bg, border_col, border_w) = if is_hovered {
                        (StudioTheme::bg_hover(theme), StudioTheme::ACCENT_CYAN, 1.5)
                    } else if is_dragging {
                        (StudioTheme::bg_hover(theme), StudioTheme::ACCENT_AMBER, 1.0)
                    } else if is_active {
                        (
                            StudioTheme::bg_surface(theme),
                            if is_dark {
                                StudioTheme::ACCENT_CYAN
                            } else {
                                Color::from_rgb(0.008, 0.518, 0.780)
                            },
                            1.5,
                        )
                    } else {
                        (Color::TRANSPARENT, Color::TRANSPARENT, 0.0)
                    };
                    container::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            color: border_col,
                            width: border_w,
                            radius: Radius::from(6.0),
                        },
                        ..Default::default()
                    }
                });

                let p_drag_start = p.name.clone();
                let p_drag_hover = p.name.clone();
                let p_ctx = p.name.clone();

                let pou_item = mouse_area(pou_card)
                    .on_press(Message::PouDragStarted(p_drag_start))
                    .on_enter(Message::PouDragHovered(p_drag_hover))
                    .on_release(Message::PouDragDropped)
                    .on_right_press(Message::OpenPouContextMenu(p_ctx));

                let tip_text = format!(
                    "{} ({}){}",
                    p.name,
                    badge_txt,
                    if is_dirty { " *" } else { "" }
                );
                let tooltip_item = iced::widget::tooltip(
                    pou_item,
                    container(text(tip_text).size(11))
                        .padding([4, 8])
                        .style(StudioTheme::tooltip_style),
                    iced::widget::tooltip::Position::Right,
                )
                .gap(6);

                if self.pou_context_menu.as_deref() == Some(&p.name) {
                    let p_save = p.name.clone();
                    let p_ren = p.name.clone();
                    let p_del = p.name.clone();
                    let ctx_card = container(
                        column![
                            button(
                                row![
                                    text(self.ui_lang.tr("Save", "Enregistrer")).size(11),
                                    iced::widget::Space::with_width(Length::Fill),
                                    text("Ctrl+S").size(10).color(StudioTheme::TEXT_MUTED),
                                ]
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::SavePou(p_save))
                            .style(StudioTheme::ghost_button)
                            .width(Length::Fill)
                            .padding([4, 8]),
                            button(
                                row![
                                    text(self.ui_lang.tr("Rename", "Renommer")).size(11),
                                    iced::widget::Space::with_width(Length::Fill),
                                ]
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::StartRenamePou(p_ren))
                            .style(StudioTheme::ghost_button)
                            .width(Length::Fill)
                            .padding([4, 8]),
                            button(
                                row![
                                    text(self.ui_lang.tr("Delete", "Supprimer")).size(11),
                                    iced::widget::Space::with_width(Length::Fill),
                                ]
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::DeletePou(p_del))
                            .style(StudioTheme::danger_button)
                            .width(Length::Fill)
                            .padding([4, 8]),
                        ]
                        .spacing(4),
                    )
                    .padding(6)
                    .width(Length::Fill)
                    .style(move |theme: &Theme| container::Style {
                        background: Some(Background::Color(StudioTheme::bg_elevated(theme))),
                        border: Border {
                            color: StudioTheme::border_card(theme),
                            width: 1.0,
                            radius: Radius::from(6.0),
                        },
                        ..Default::default()
                    });

                    pou_list = pou_list.push(column![tooltip_item, ctx_card].spacing(4));
                } else {
                    pou_list = pou_list.push(tooltip_item);
                }
            }
        }

        if matched_pous == 0 {
            pou_list = pou_list.push(
                container(
                    text(self.ui_lang.tr("No matching POUs", "Aucun POU correspondant"))
                        .size(11)
                        .style(StudioTheme::text_muted_style),
                )
                .padding([8, 6]),
            );
        }

        // Add POU Section
        let add_pou_row = row![
            text_input("Name", &self.new_pou_name)
                .on_input(Message::NewPouNameChanged)
                .on_submit(Message::AddPouClicked)
                .width(Length::Fill)
                .padding([4, 6])
                .style(StudioTheme::styled_input),
            pick_list(
                &[
                    LanguageKind::Ld,
                    LanguageKind::Sfc,
                    LanguageKind::St,
                    LanguageKind::Fbd
                ][..],
                Some(self.new_pou_lang),
                Message::NewPouLangSelected,
            )
            .style(StudioTheme::styled_pick_list),
            button(text("+").size(13))
                .on_press(Message::AddPouClicked)
                .style(StudioTheme::primary_button)
                .padding([6, 12]),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        // System Configuration Tabs
        let is_sym_active = self.active_tab == WorkspaceTab::SymbolsAndConfig;
        let sym_btn = button(
            row![
                container(text("CFG").size(9).color(StudioTheme::ACCENT_CYAN))
                    .padding([2, 5])
                    .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                        0.220, 0.741, 0.973, 0.12
                    ))),
                text(crate::tr!("explorer.symbols", self.ui_lang)).size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SelectTab(WorkspaceTab::SymbolsAndConfig))
        .style(StudioTheme::tab_button(is_sym_active))
        .width(Length::Fill)
        .padding([6, 10]);

        let is_twin_active =
            self.digital_twin_window_id.is_some() || self.active_tab == WorkspaceTab::DigitalTwin;
        let twin_btn = button(
            row![
                container(text("2D").size(9).color(StudioTheme::ACCENT_EMERALD))
                    .padding([2, 5])
                    .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                        0.063, 0.725, 0.506, 0.15
                    ))),
                text(crate::tr!("menu.panels.twin", self.ui_lang)).size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(Message::OpenDigitalTwinWindow)
        .style(StudioTheme::tab_button(is_twin_active))
        .width(Length::Fill)
        .padding([6, 10]);

        column![
            filter_row,
            scrollable(pou_list).height(Length::Fill),
            text(self.ui_lang.tr("+ Add POU", "+ Ajouter POU"))
                .size(11)
                .color(StudioTheme::TEXT_MUTED),
            add_pou_row,
            iced::widget::Space::with_height(8),
            sym_btn,
            twin_btn,
        ]
        .spacing(8)
        .into()
    }

    fn view_right_io(&self) -> Element<'_, Message> {
        let header = row![
            text(self.ui_lang.tr("Memory & I/O", "Mémoire & E/S"))
                .size(11)
                .color(StudioTheme::TEXT_MUTED),
            iced::widget::Space::with_width(Length::Fill),
            self.panel_toggle_arrow(
                crate::icons::icon_chevron_right(),
                "menu.panels.collapse",
                Message::ToggleRightIo,
            ),
            button(text(self.ui_lang.tr("Detach", "Détacher")).size(10.5))
                .on_press(Message::DetachRightIo)
                .style(StudioTheme::ghost_button)
                .padding([1, 4]),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        container(
            column![header, self.view_right_io_body(),]
                .spacing(10)
                .padding([12, 12]),
        )
        .width(295)
        .height(Length::Fill)
        .style(StudioTheme::sidebar_container_style)
        .into()
    }

    /// Narrow rail left behind when the Memory & I/O panel is collapsed.
    fn view_collapsed_right(&self) -> Element<'_, Message> {
        container(self.panel_toggle_arrow(
            crate::icons::icon_chevron_left(),
            "menu.panels.expand",
            Message::ToggleRightIo,
        ))
        .width(24)
        .height(Length::Fill)
        .padding([8, 2])
        .align_x(Alignment::Center)
        .style(StudioTheme::sidebar_container_style)
        .into()
    }

    fn view_detached_right(&self) -> Element<'_, Message> {
        let header = row![
            text(self.ui_lang.tr(
                "Virtual I/O Rack & Watch Table",
                "Baie E/S Virtuelle & Table de Forçage"
            ))
            .size(15),
            iced::widget::Space::with_width(Length::Fill),
            button(text(self.ui_lang.tr("Reattach", "Réattacher")).size(11))
                .on_press(Message::DockRightIo)
                .style(StudioTheme::secondary_button)
                .padding([4, 8]),
        ]
        .padding([8, 14])
        .align_y(Alignment::Center);

        let content = container(self.view_right_io_body())
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill);

        container(column![header, content].spacing(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_panel(theme))),
                ..Default::default()
            })
            .into()
    }

    fn view_right_io_body(&self) -> Element<'_, Message> {
        let filter_row: Element<'_, Message> = if self.io_filter_text.is_empty() {
            text_input(
                self.ui_lang.tr("Filter tags...", "Filtrer variables..."),
                &self.io_filter_text,
            )
            .on_input(Message::IoFilterTextChanged)
            .padding(8)
            .style(StudioTheme::styled_input)
            .into()
        } else {
            row![
                text_input(
                    self.ui_lang.tr("Filter tags...", "Filtrer variables..."),
                    &self.io_filter_text,
                )
                .on_input(Message::IoFilterTextChanged)
                .padding(8)
                .width(Length::Fill)
                .style(StudioTheme::styled_input),
                button(
                    text(crate::icons::icon_close())
                        .size(11)
                        .shaping(iced::widget::text::Shaping::Advanced),
                )
                .on_press(Message::IoFilterTextChanged(String::new()))
                .style(StudioTheme::ghost_button)
                .padding([6, 8]),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        };

        let area_selectors = row![
            button(text("ALL").size(10))
                .on_press(Message::IoFilterAreaSelected(None))
                .style(StudioTheme::tab_button(
                    self.io_filter_area.is_none() && !self.io_filter_sfc
                ))
                .padding([4, 6]),
            button(text("%I").size(10))
                .on_press(Message::IoFilterAreaSelected(Some(MemoryArea::Input)))
                .style(StudioTheme::tab_button(
                    self.io_filter_area == Some(MemoryArea::Input) && !self.io_filter_sfc
                ))
                .padding([4, 6]),
            button(text("%Q").size(10))
                .on_press(Message::IoFilterAreaSelected(Some(MemoryArea::Output)))
                .style(StudioTheme::tab_button(
                    self.io_filter_area == Some(MemoryArea::Output) && !self.io_filter_sfc
                ))
                .padding([4, 6]),
            button(text("%M").size(10))
                .on_press(Message::IoFilterAreaSelected(Some(MemoryArea::Marker)))
                .style(StudioTheme::tab_button(
                    self.io_filter_area == Some(MemoryArea::Marker) && !self.io_filter_sfc
                ))
                .padding([4, 6]),
            button(text("SFC").size(10))
                .on_press(Message::IoFilterSfcSelected)
                .style(StudioTheme::tab_button(self.io_filter_sfc))
                .padding([4, 6]),
        ]
        .spacing(4);

        let analog_force_row = column![
            text(self.ui_lang.tr("Force val:", "Val forçage :"))
                .size(10.5)
                .color(StudioTheme::TEXT_MUTED),
            text_input("e.g. 85.0", &self.force_analog_input)
                .on_input(Message::SetForceAnalogInput)
                .width(Length::Fill)
                .padding([4, 8])
                .style(StudioTheme::styled_input),
        ]
        .spacing(4);

        let mut tags_list = column![].spacing(4);
        let mut matched_tags = 0usize;

        if let Some(ref rt) = self.runtime {
            let query = self.io_filter_text.to_lowercase();
            for tag in rt.tags.tags() {
                if self.io_filter_sfc {
                    let is_sfc_var = tag.name.ends_with(".state")
                        || tag.name.ends_with(".t")
                        || tag.name.contains(".state");
                    if !is_sfc_var {
                        continue;
                    }
                } else if let Some(selected_area) = self.io_filter_area
                    && tag.address.map(|a| a.area) != Some(selected_area)
                {
                    continue;
                }
                if !query.is_empty() && !tag.name.to_lowercase().contains(&query) {
                    continue;
                }
                matched_tags += 1;

                let val = if let Some(addr) = tag.address {
                    rt.process_image
                        .read(addr, tag.data_type)
                        .unwrap_or_else(|_| tag.current_value().clone())
                } else {
                    tag.current_value().clone()
                };

                let addr_str = tag
                    .address
                    .map(|a| a.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let t_name = tag.name.clone();

                let interactive_val: Element<'_, Message> = match &val {
                    IecValue::Bool(b) => {
                        let is_forced = tag.forced.is_some();
                        let label = if is_forced {
                            format!(
                                "{} {}",
                                if *b { "TRUE" } else { "FALSE" },
                                crate::icons::icon_lock()
                            )
                        } else if *b {
                            "TRUE".to_string()
                        } else {
                            "FALSE".to_string()
                        };
                        button(
                            text(label)
                                .size(10.5)
                                .shaping(iced::widget::text::Shaping::Advanced),
                        )
                        .on_press(Message::ToggleForceTag(t_name))
                        .style(if is_forced {
                            StudioTheme::danger_button
                        } else if *b {
                            StudioTheme::success_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([2, 6])
                        .into()
                    }
                    _ => {
                        let is_forced = tag.forced.is_some();
                        let display_val = match &val {
                            IecValue::Byte(b) => format!("16#{b:02X}"),
                            IecValue::Word(w) => format!("16#{w:04X}"),
                            IecValue::Dword(d) => format!("16#{d:08X}"),
                            IecValue::Lword(l) => format!("16#{l:016X}"),
                            IecValue::Real(r) => format!("{r:.2}"),
                            IecValue::Lreal(lr) => format!("{lr:.2}"),
                            _ => val.to_string(),
                        };
                        let btn_text = if is_forced {
                            format!("{display_val} {}", crate::icons::icon_lock())
                        } else {
                            display_val
                        };
                        button(
                            text(btn_text)
                                .size(10.5)
                                .shaping(iced::widget::text::Shaping::Advanced),
                        )
                        .on_press(Message::ToggleForceTag(t_name))
                        .style(if is_forced {
                            StudioTheme::danger_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([2, 6])
                        .into()
                    }
                };

                let tag_row = container(
                    row![
                        column![
                            text(&tag.name).size(11.5),
                            text(addr_str).size(9.5).color(StudioTheme::TEXT_MUTED),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        interactive_val,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([4, 6])
                .style(StudioTheme::card_style)
                .width(Length::Fill);

                tags_list = tags_list.push(tag_row);
            }
        }

        if matched_tags == 0 {
            tags_list = tags_list.push(
                container(
                    text(
                        self.ui_lang
                            .tr("No matching tags", "Aucune variable correspondante"),
                    )
                    .size(11)
                    .style(StudioTheme::text_muted_style),
                )
                .padding([8, 6]),
            );
        }

        column![
            filter_row,
            area_selectors,
            analog_force_row,
            scrollable(
                container(tags_list)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 10.0,
                        bottom: 0.0,
                        left: 0.0
                    })
                    .width(Length::Fill)
            )
            .height(Length::Fill),
        ]
        .spacing(8)
        .into()
    }

    fn view_center_workspace(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match &self.active_tab {
            WorkspaceTab::Pou(name) => {
                if let Some(pou) = self.project.pous.get(name) {
                    match pou {
                        PouSource::Ld(ld) => {
                            let sel = self
                                .ld_selected
                                .as_ref()
                                .and_then(|(p, k)| if p == name { Some(k) } else { None });
                            let sel_elems = if self.ld_selected.as_ref().map(|(p, _)| p.as_str())
                                == Some(name)
                                || !self.ld_selected_elements.is_empty()
                            {
                                &self.ld_selected_elements
                            } else {
                                &[][..]
                            };
                            let pan = self
                                .ld_canvas_pan
                                .get(name)
                                .copied()
                                .unwrap_or(Vector::new(0.0, 0.0));
                            let zoom = self.ld_canvas_zoom.get(name).copied().unwrap_or(1.0);
                            render_ld_editor(
                                ld,
                                self.runtime.as_ref(),
                                sel,
                                sel_elems,
                                self.ui_lang,
                                pan,
                                zoom,
                            )
                        }
                        PouSource::Sfc(sfc) => {
                            let drill_stack = self.sfc_drill_down_path.get(name);
                            let (active_sfc, breadcrumb_info) = if let Some(stack) = drill_stack
                                && !stack.is_empty()
                            {
                                let mut curr = sfc;
                                let mut valid_crumb = Vec::new();
                                for step_id in stack {
                                    if let Some(s) = curr.steps.iter().find(|s| &s.id == step_id)
                                        && let Some(ref sub) = s.macro_sfc
                                    {
                                        curr = sub;
                                        valid_crumb.push(step_id.clone());
                                    }
                                }
                                (curr, Some((name.clone(), valid_crumb)))
                            } else {
                                (sfc, None)
                            };

                            let sel = self
                                .sfc_selected
                                .as_ref()
                                .and_then(|(p, k)| if p == name { Some(k) } else { None });
                            render_sfc_editor(
                                active_sfc,
                                self.runtime.as_ref(),
                                self.ui_lang,
                                sel,
                                &self.sfc_selected_elements,
                                breadcrumb_info,
                            )
                        }
                        PouSource::St(_) => {
                            if let Some(content) = self.st_contents.get(name) {
                                render_st_editor(name, content, self.runtime.as_ref(), self.ui_lang)
                            } else {
                                container(text("ST source loading...").size(13)).into()
                            }
                        }
                        PouSource::Fbd(fbd) => render_fbd_editor(
                            fbd,
                            self.runtime.as_ref(),
                            self.ui_lang,
                            self.fbd_selected_block.as_deref(),
                        ),
                    }
                } else {
                    container(text("POU not found").size(14)).into()
                }
            }
            WorkspaceTab::SymbolsAndConfig => render_symbols_editor(&self.project, self.ui_lang),
            WorkspaceTab::DigitalTwin => {
                let snapshot = if let Ok(lock) = self.shared_io.read() {
                    lock.snapshot()
                } else {
                    Default::default()
                };
                render_digital_twin(&self.digital_twin_workspace, snapshot, self.ui_lang)
            }
        };

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_bottom_dock_tabs(&self, is_detached: bool) -> Element<'_, Message> {
        let detach_btn = if is_detached {
            button(text(self.ui_lang.tr("Reattach", "Réattacher")).size(11))
                .on_press(Message::DockBottomDock)
                .style(StudioTheme::secondary_button)
                .padding([4, 8])
        } else {
            button(text(self.ui_lang.tr("Detach", "Détacher")).size(10.5))
                .on_press(Message::DetachBottomDock)
                .style(StudioTheme::ghost_button)
                .padding([2, 5])
        };

        let mut tabs = row![
            button(text(self.ui_lang.tr("Diagnostics", "Diagnostics")).size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Diagnostics))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Diagnostics
                ))
                .padding([4, 10]),
            button(text(self.ui_lang.tr("Trend Oscilloscope", "Oscilloscope")).size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::TrendPlotter))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::TrendPlotter
                ))
                .padding([4, 10]),
            button(text(self.ui_lang.tr("ISA-18.2 Alarms", "Alarmes ISA-18.2")).size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Alarms))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Alarms
                ))
                .padding([4, 10]),
            button(text("Modbus TCP").size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Modbus))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Modbus
                ))
                .padding([4, 10]),
            button(text("PROFIBUS DP").size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Profibus))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Profibus
                ))
                .padding([4, 10]),
            button(text("GPIO / HAL").size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Gpio))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Gpio
                ))
                .padding([4, 10]),
            button(text(self.ui_lang.tr("In-Scan Trace", "Trace Synchrone")).size(11))
                .on_press(Message::SelectBottomTab(BottomDockTab::Trace))
                .style(StudioTheme::tab_button(
                    self.bottom_dock_tab == BottomDockTab::Trace
                ))
                .padding([4, 10]),
            iced::widget::Space::with_width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if !is_detached {
            tabs = tabs.push(self.panel_toggle_arrow(
                crate::icons::icon_chevron_down(),
                "menu.panels.collapse",
                Message::ToggleBottomDock,
            ));
        }

        tabs.push(detach_btn).into()
    }

    fn view_bottom_dock(&self) -> Element<'_, Message> {
        let tabs = self.view_bottom_dock_tabs(false);
        container(
            column![
                tabs,
                container(self.view_bottom_dock_content())
                    .width(Length::Fill)
                    .height(Length::Fixed(215.0)),
            ]
            .spacing(8)
            .padding([8, 16]),
        )
        .style(StudioTheme::header_container_style)
        .width(Length::Fill)
        .height(Length::Shrink)
        .into()
    }

    /// Thin bar left behind when the bottom dock is collapsed.
    fn view_collapsed_bottom(&self) -> Element<'_, Message> {
        container(self.panel_toggle_arrow(
            crate::icons::icon_chevron_up(),
            "menu.panels.expand",
            Message::ToggleBottomDock,
        ))
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding([4, 16])
        .align_x(Alignment::Center)
        .style(StudioTheme::header_container_style)
        .into()
    }

    fn view_detached_bottom(&self) -> Element<'_, Message> {
        let tabs = self.view_bottom_dock_tabs(true);
        let content = container(self.view_bottom_dock_content())
            .padding([8, 16])
            .width(Length::Fill)
            .height(Length::Fill);

        container(column![tabs, content,].spacing(10).padding([8, 16]))
            .style(move |theme: &Theme| container::Style {
                background: Some(Background::Color(StudioTheme::bg_base(theme))),
                ..Default::default()
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn rpi_pin_style(
        info: &RPiPinInfo,
        cfg: &GpioHalConfig,
        levels: &HashMap<u32, bool>,
    ) -> (String, Color, bool) {
        if info.name.starts_with("3V3") || info.name.starts_with("3.3V") {
            return (
                info.name.to_string(),
                Color::from_rgb(0.96, 0.62, 0.04),
                false,
            );
        }
        if info.name.starts_with("5V") {
            return (
                info.name.to_string(),
                Color::from_rgb(0.94, 0.27, 0.27),
                false,
            );
        }
        if info.name.starts_with("Ground") || info.name.starts_with("GND") {
            return ("GND".to_string(), Color::from_rgb(0.47, 0.53, 0.60), false);
        }

        if let Some(bcm) = info.bcm {
            let is_high = levels.get(&bcm).copied().unwrap_or(false);
            let state_sym = if is_high { "●" } else { "○" };
            if let Some(m) = cfg.mappings.iter().find(|m| m.bcm_pin == bcm) {
                let col = match m.direction {
                    PinDirection::Input => Color::from_rgb(0.34, 0.71, 0.76),
                    PinDirection::Output => Color::from_rgb(0.18, 0.84, 0.45),
                };
                let txt = format!("{state_sym} {} [{}]", info.name, m.address);
                (txt, col, m.direction == PinDirection::Input)
            } else {
                let txt = format!("{state_sym} {}", info.name);
                (txt, Color::from_rgb(0.71, 0.75, 0.80), false)
            }
        } else {
            (
                info.name.to_string(),
                Color::from_rgb(0.60, 0.65, 0.70),
                false,
            )
        }
    }

    fn view_status_bar(&self) -> Element<'_, Message> {
        let lower = self.status_banner.to_lowercase();
        let dot_color = if lower.contains("fail")
            || lower.contains("error")
            || lower.contains("invalid")
            || lower.contains("erreur")
            || lower.contains("échec")
        {
            StudioTheme::ACCENT_ROSE
        } else if lower.contains("warn") || lower.contains("reset") {
            StudioTheme::ACCENT_AMBER
        } else if lower.contains("ready")
            || lower.contains("prêt")
            || lower.contains("saved")
            || lower.contains("enregistr")
            || lower.contains("valid")
            || lower.contains("pass")
            || lower.contains("ok")
        {
            StudioTheme::ACCENT_EMERALD
        } else {
            StudioTheme::ACCENT_CYAN
        };

        let status_dot = container(iced::widget::Space::with_width(Length::Fixed(7.0)))
            .height(Length::Fixed(7.0))
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(dot_color)),
                border: Border {
                    radius: Radius::from(4.0),
                    ..Default::default()
                },
                ..Default::default()
            });

        let diag_count = self.diagnostics.len();
        let diag_label = if diag_count == 0 {
            self.ui_lang.tr("0 issues", "0 problème").to_string()
        } else if diag_count == 1 {
            self.ui_lang.tr("1 issue", "1 problème").to_string()
        } else {
            match self.ui_lang {
                UiLanguage::Fr => format!("{diag_count} problèmes"),
                _ => format!("{diag_count} issues"),
            }
        };
        let diag_color = if diag_count == 0 {
            StudioTheme::ACCENT_EMERALD
        } else {
            StudioTheme::ACCENT_ROSE
        };
        let diag_btn = button(text(diag_label).size(10.5).color(diag_color))
            .on_press(Message::SelectBottomTab(BottomDockTab::Diagnostics))
            .style(StudioTheme::ghost_button)
            .padding([1, 6]);

        let save_badge = if self.modified {
            container(
                text(self.ui_lang.tr("Modified", "Modifié"))
                    .size(10.0)
                    .color(StudioTheme::ACCENT_AMBER),
            )
            .padding([1, 7])
            .style(StudioTheme::subtle_badge_style(Color::from_rgba(
                0.961, 0.620, 0.043, 0.16,
            )))
        } else {
            container(
                text(self.ui_lang.tr("Saved", "Enregistré"))
                    .size(10.0)
                    .style(StudioTheme::text_muted_style),
            )
            .padding([1, 7])
            .style(StudioTheme::subtle_pill_style)
        };

        container(
            row![
                status_dot,
                text(&self.status_banner)
                    .size(11)
                    .style(StudioTheme::text_secondary_style),
                iced::widget::Space::with_width(Length::Fill),
                diag_btn,
                save_badge,
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([3, 14])
        .width(Length::Fill)
        .height(Length::Fixed(24.0))
        .style(StudioTheme::header_container_style)
        .into()
    }

    fn view_bottom_dock_content(&self) -> Element<'_, Message> {
        match self.bottom_dock_tab {
            BottomDockTab::Diagnostics => {
                let mut diag_list = column![].spacing(6);
                if self.diagnostics.is_empty() && self.scenario_logs.is_empty() {
                    diag_list = diag_list.push(
                        text(self.ui_lang.tr(
                            "No syntax or type errors. Zero combinational loops.",
                            "Aucune erreur de syntaxe ou de type. Zéro boucle combinatoire.",
                        ))
                        .size(12)
                        .color(StudioTheme::ACCENT_EMERALD),
                    );
                } else {
                    for d in &self.diagnostics {
                        let row_item = row![
                            container(
                                text(format!("{:?}", d.severity))
                                    .size(10)
                                    .color(StudioTheme::ACCENT_ROSE)
                            )
                            .padding([2, 6])
                            .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                                0.957, 0.247, 0.369, 0.15
                            ))),
                            text(&d.message).size(12),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center);
                        diag_list = diag_list.push(row_item);
                    }
                    for log in &self.scenario_logs {
                        diag_list = diag_list.push(text(log).size(12).color(
                            if log.contains("[PASS]") || log.contains("[SUCCÈS]") {
                                StudioTheme::ACCENT_EMERALD
                            } else {
                                StudioTheme::ACCENT_ROSE
                            },
                        ));
                    }
                }

                // Breakpoints subsection
                let mut bp_items = column![].spacing(4);
                let bp_count = self
                    .runtime
                    .as_ref()
                    .map(|rt| rt.breakpoints.len())
                    .unwrap_or(0);

                let count_badge =
                    container(text(format!("{bp_count}")).size(10).color(if bp_count > 0 {
                        StudioTheme::ACCENT_CYAN
                    } else {
                        StudioTheme::TEXT_MUTED
                    }))
                    .padding([1, 5])
                    .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                        0.220, 0.741, 0.973, 0.15,
                    )));

                let mut header_row: iced::widget::Row<'_, Message> = row![
                    text(self.ui_lang.tr(
                        "Commissioning Breakpoints",
                        "Points d'Arrêt de Mise en Service",
                    ))
                    .size(11.5)
                    .style(StudioTheme::text_primary_style),
                    count_badge,
                    iced::widget::Space::with_width(Length::Fill),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                if bp_count > 0 {
                    header_row = header_row.push(
                        button(text(self.ui_lang.tr("Clear All", "Tout Effacer")).size(10))
                            .on_press(Message::ClearAllBreakpoints)
                            .style(StudioTheme::danger_button)
                            .padding([2, 6]),
                    );
                }

                if let Some(ref rt) = self.runtime {
                    if rt.breakpoints.is_empty() {
                        bp_items = bp_items.push(
                            text(self.ui_lang.tr("No breakpoints set. Simulation runs continuously.", "Aucun point d'arrêt configuré. La simulation s'exécute en continu."))
                                .size(10.5)
                                .color(StudioTheme::TEXT_MUTED)
                        );
                    } else {
                        for (idx, bp) in rt.breakpoints.iter().enumerate() {
                            let desc = match bp {
                                ferrite_runtime::Breakpoint::ScanCount(n) => format!("Scan #{}", n),
                                ferrite_runtime::Breakpoint::SymbolTrue(s) => {
                                    format!("Symbol '{}' == TRUE", s)
                                }
                                ferrite_runtime::Breakpoint::Pou(id) => format!("POU '{}'", id),
                            };
                            let bp_row = row![
                                container(
                                    text(format!("#{}", idx + 1))
                                        .size(10)
                                        .color(StudioTheme::ACCENT_CYAN)
                                )
                                .padding([1, 4])
                                .style(
                                    StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                                        0.220, 0.741, 0.973, 0.15
                                    ))
                                ),
                                text(desc).size(11).width(Length::Fill),
                                button(text(self.ui_lang.tr("Remove", "Supprimer")).size(10))
                                    .on_press(Message::RemoveBreakpoint(idx))
                                    .style(StudioTheme::danger_button)
                                    .padding([2, 6]),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center);
                            bp_items = bp_items.push(bp_row);
                        }
                    }
                }

                let mode_selector = row![
                    text(self.ui_lang.tr("Type:", "Type :"))
                        .size(11)
                        .color(StudioTheme::TEXT_SECONDARY),
                    button(text(self.ui_lang.tr("Scan #", "N° Cycle")).size(10))
                        .on_press(Message::SetBpMode(BreakpointMode::ScanCount))
                        .style(if self.bp_mode == BreakpointMode::ScanCount {
                            StudioTheme::primary_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([2, 8]),
                    button(text(self.ui_lang.tr("Symbol == TRUE", "Symbole == VRAI")).size(10))
                        .on_press(Message::SetBpMode(BreakpointMode::SymbolTrue))
                        .style(if self.bp_mode == BreakpointMode::SymbolTrue {
                            StudioTheme::primary_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([2, 8]),
                    button(text(self.ui_lang.tr("POU Exec", "Exéc POU")).size(10))
                        .on_press(Message::SetBpMode(BreakpointMode::Pou))
                        .style(if self.bp_mode == BreakpointMode::Pou {
                            StudioTheme::primary_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([2, 8]),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                let input_label_str = match self.bp_mode {
                    BreakpointMode::ScanCount => self.ui_lang.tr("Cycle #:", "N° Cycle :"),
                    BreakpointMode::SymbolTrue => self.ui_lang.tr("Tag:", "Symbole :"),
                    BreakpointMode::Pou => self.ui_lang.tr("POU:", "POU :"),
                };
                let input_placeholder_str = match self.bp_mode {
                    BreakpointMode::ScanCount => self
                        .ui_lang
                        .tr("e.g. 500 (Scan count)", "ex. 500 (N° cycle)"),
                    BreakpointMode::SymbolTrue => self
                        .ui_lang
                        .tr("e.g. EStop_OK (Boolean tag)", "ex. EStop_OK (Tag booléen)"),
                    BreakpointMode::Pou => self
                        .ui_lang
                        .tr("e.g. main_safety (POU ID)", "ex. main_safety (ID POU)"),
                };

                let can_add = self.parse_breakpoint_input();
                let is_valid = can_add.is_some();
                let bp_input = text_input(input_placeholder_str, &self.bp_input_val)
                    .size(12)
                    .on_input(Message::SetBpInputVal)
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(StudioTheme::styled_input);

                let add_btn = button(text(self.ui_lang.tr("+ Add", "+ Ajouter")).size(10.5))
                    .on_press_maybe(can_add.map(Message::AddBreakpoint))
                    .style(if is_valid {
                        StudioTheme::primary_button
                    } else {
                        StudioTheme::secondary_button
                    })
                    .padding([4, 10]);

                let bp_add_form = row![
                    text(input_label_str)
                        .size(11)
                        .color(StudioTheme::TEXT_SECONDARY),
                    bp_input,
                    add_btn,
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                let bp_card = container(
                    column![
                        header_row,
                        scrollable(bp_items).height(Length::Fill),
                        mode_selector,
                        bp_add_form,
                    ]
                    .spacing(6)
                    .height(Length::Fill),
                )
                .padding([8, 12])
                .width(Length::FillPortion(1))
                .height(Length::Fill)
                .style(StudioTheme::card_style);

                let main_row: iced::widget::Row<'_, Message> = row![
                    scrollable(diag_list)
                        .width(Length::FillPortion(1))
                        .height(Length::Fill),
                    iced::widget::Space::with_width(12),
                    bp_card,
                ]
                .spacing(8)
                .height(Length::Fill);

                Element::from(main_row)
            }
            BottomDockTab::TrendPlotter => {
                let mut toolbar = row![
                    button(
                        text(if self.trend_plotter.paused {
                            self.ui_lang.tr("Resume", "Reprendre")
                        } else {
                            self.ui_lang.tr("Pause", "Pause")
                        })
                        .size(11)
                    )
                    .on_press(Message::TrendTogglePause)
                    .style(StudioTheme::secondary_button)
                    .padding([4, 8]),
                    button(text(self.ui_lang.tr("Clear", "Effacer")).size(11))
                        .on_press(Message::TrendClear)
                        .style(StudioTheme::secondary_button)
                        .padding([4, 8]),
                    text("|").size(11).style(StudioTheme::divider_text_style),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                for win_s in [10.0_f64, 30.0, 60.0] {
                    let active = (self.trend_plotter.time_window_s - win_s).abs() < 0.5;
                    toolbar = toolbar.push(
                        button(text(format!("{win_s:.0}s")).size(10.5))
                            .on_press(Message::TrendSetWindow(win_s))
                            .style(StudioTheme::tab_button(active))
                            .padding([3, 7]),
                    );
                }

                toolbar = toolbar.push(iced::widget::Space::with_width(Length::Fill));

                let mut channel_keys: Vec<&String> = self.trend_plotter.channels.keys().collect();
                channel_keys.sort();
                for key in channel_keys {
                    if let Some(ch) = self.trend_plotter.channels.get(key) {
                        let dot_col = if ch.enabled {
                            ch.color
                        } else {
                            Color { a: 0.25, ..ch.color }
                        };
                        let latest_str = ch
                            .points
                            .back()
                            .map(|&[_, v]| format!(" {v:.1}"))
                            .unwrap_or_default();
                        let chip_dot = container(iced::widget::Space::with_width(Length::Fixed(7.0)))
                            .height(Length::Fixed(7.0))
                            .style(move |_theme: &Theme| container::Style {
                                background: Some(Background::Color(dot_col)),
                                border: Border {
                                    radius: Radius::from(4.0),
                                    ..Default::default()
                                },
                                ..Default::default()
                            });
                        let label_txt = format!("{key}{latest_str}");
                        toolbar = toolbar.push(
                            button(
                                row![
                                    chip_dot,
                                    text(label_txt).size(10.5).color(if ch.enabled {
                                        ch.color
                                    } else {
                                        StudioTheme::TEXT_MUTED
                                    }),
                                ]
                                .spacing(4)
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::TrendToggleChannel(key.clone()))
                            .style(StudioTheme::ghost_button)
                            .padding([2, 6]),
                        );
                    }
                }

                let canvas = iced::widget::canvas::Canvas::new(TrendCanvas {
                    channels: &self.trend_plotter.channels,
                    time_window_s: self.trend_plotter.time_window_s,
                    now_s: self.trend_plotter.current_time_s(),
                })
                .width(Length::Fill)
                .height(Length::Fill);

                column![toolbar, canvas]
                    .spacing(6)
                    .height(Length::Fill)
                    .into()
            }
            BottomDockTab::Alarms => render_alarms_panel(self.runtime.as_ref(), self.ui_lang),
            BottomDockTab::Modbus => {
                let status_str = if self.modbus_server.is_some() {
                    format!("[RUNNING] on port {}", self.modbus_port)
                } else {
                    "[STOPPED]".to_string()
                };

                let res_log = self
                    .modbus_last_test_result
                    .as_deref()
                    .unwrap_or("No tests executed yet.");

                let telem_row: Element<'_, Message> = if let Some(ref srv) = self.modbus_server {
                    let telem = srv.telemetry();
                    row![
                        container(
                            text(format!("Requests: {}", telem.requests_total))
                                .size(11)
                                .color(StudioTheme::ACCENT_CYAN)
                        )
                        .padding([2, 6])
                        .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                            0.28, 0.79, 0.89, 0.15,
                        ))),
                        container(
                            text(format!("Active Clients: {}", telem.active_clients))
                                .size(11)
                                .color(StudioTheme::ACCENT_EMERALD)
                        )
                        .padding([2, 6])
                        .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                            0.18, 0.84, 0.45, 0.15,
                        ))),
                        container(
                            text(format!("Exceptions: {}", telem.exceptions_total))
                                .size(11)
                                .color(StudioTheme::ACCENT_ROSE)
                        )
                        .padding([2, 6])
                        .style(StudioTheme::subtle_badge_style(iced::Color::from_rgba(
                            0.96, 0.25, 0.37, 0.15,
                        ))),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
                } else {
                    row![
                        container(
                            text("Server Inactive")
                                .size(11)
                                .style(StudioTheme::text_muted_style)
                        )
                        .padding([2, 8])
                        .style(StudioTheme::subtle_pill_style)
                    ]
                    .into()
                };

                let controls_row = row![
                    column![
                        row![
                            text(format!("Modbus TCP Server ({status_str})"))
                                .size(12)
                                .color(StudioTheme::ACCENT_CYAN),
                            telem_row,
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                        row![
                            text("Port:").size(12),
                            text_input("5020", &self.modbus_port_input)
                                .on_input(Message::ModbusPortChanged)
                                .width(70)
                                .padding([4, 6])
                                .style(StudioTheme::styled_input),
                            button(
                                text(if self.modbus_server.is_some() {
                                    "Stop Server"
                                } else {
                                    "Start Server"
                                })
                                .size(11)
                            )
                            .on_press(Message::ToggleModbusServer)
                            .style(if self.modbus_server.is_some() {
                                StudioTheme::danger_button
                            } else {
                                StudioTheme::success_button
                            })
                            .padding([4, 10]),
                            button(text("Test Ping").size(11))
                                .on_press(Message::TestModbusPing)
                                .style(StudioTheme::secondary_button)
                                .padding([4, 10]),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(8)
                    .width(Length::FillPortion(1)),
                    column![
                        text("Modbus Log:").size(11).color(StudioTheme::TEXT_MUTED),
                        text(res_log).size(12).color(StudioTheme::TEXT_SECONDARY),
                    ]
                    .spacing(6)
                    .width(Length::FillPortion(1)),
                ]
                .spacing(16);

                let mapping_rows = [
                    (
                        "00001 - 01000 (0..999)",
                        "FC01, FC05, FC15",
                        "%QX0.0 .. %QX124.7",
                        "Read / Write",
                        StudioTheme::ACCENT_CYAN,
                    ),
                    (
                        "01001 - 02000 (1000..1999)",
                        "FC01, FC05, FC15",
                        "%MX0.0 .. %MX124.7",
                        "Read / Write",
                        StudioTheme::ACCENT_AMBER,
                    ),
                    (
                        "10001 - 11000 (0..999)",
                        "FC02",
                        "%IX0.0 .. %IX124.7",
                        "Read Only",
                        StudioTheme::ACCENT_EMERALD,
                    ),
                    (
                        "30001 - 30512 (0..511)",
                        "FC04",
                        "%IW0 .. %IW511",
                        "Read Only",
                        StudioTheme::TEXT_SECONDARY,
                    ),
                    (
                        "40001 - 40512 (0..511)",
                        "FC03, FC06, FC16",
                        "%MW0 .. %MW511",
                        "Read / Write",
                        StudioTheme::ACCENT_AMBER,
                    ),
                    (
                        "41001 - 41512 (1000..1511)",
                        "FC03, FC06, FC16",
                        "%QW0 .. %QW511",
                        "Read / Write",
                        StudioTheme::ACCENT_CYAN,
                    ),
                ];

                let table_header = row![
                    text("Modbus Register Range")
                        .size(10.5)
                        .color(StudioTheme::TEXT_MUTED)
                        .width(Length::FillPortion(2)),
                    text("Function Codes")
                        .size(10.5)
                        .color(StudioTheme::TEXT_MUTED)
                        .width(Length::FillPortion(2)),
                    text("FerritePLC Address")
                        .size(10.5)
                        .color(StudioTheme::TEXT_MUTED)
                        .width(Length::FillPortion(2)),
                    text("Access Mode")
                        .size(10.5)
                        .color(StudioTheme::TEXT_MUTED)
                        .width(Length::FillPortion(1)),
                ]
                .spacing(8);

                let mut table_col = column![table_header].spacing(3);
                for (rng, fc, addr, mode, col) in mapping_rows {
                    let r = row![
                        text(rng).size(10).width(Length::FillPortion(2)),
                        text(fc).size(10).width(Length::FillPortion(2)),
                        text(addr).size(10).color(col).width(Length::FillPortion(2)),
                        text(mode)
                            .size(10)
                            .color(StudioTheme::TEXT_MUTED)
                            .width(Length::FillPortion(1)),
                    ]
                    .spacing(8);
                    table_col = table_col.push(r);
                }

                let table_card = container(table_col)
                    .padding([6, 12])
                    .style(StudioTheme::canvas_container_style)
                    .width(Length::Fill);

                column![controls_row, table_card].spacing(8).into()
            }
            BottomDockTab::Profibus => {
                let is_running = self.profibus_service.is_some();
                let is_simulated = self
                    .profibus_service
                    .as_ref()
                    .is_some_and(|svc| svc.is_simulated());
                let snap = self
                    .profibus_bridge
                    .as_ref()
                    .and_then(|b| b.telemetry_snapshot());

                let mut target_options = vec![ProfibusTarget::VirtualDemo];
                for p in &self.profibus_ports {
                    target_options.push(ProfibusTarget::SerialPort(p.port_name.clone()));
                }
                let can_auto_connect = self
                    .profibus_discovery_report
                    .as_ref()
                    .is_some_and(|r| r.operational_count() > 0);

                let target_picker = pick_list(
                    target_options,
                    Some(self.profibus_target.clone()),
                    Message::ProfibusSelectTarget,
                )
                .text_size(11.0)
                .padding([3, 6])
                .style(StudioTheme::styled_pick_list);

                let refresh_btn = button(text("Refresh").size(10.5))
                    .on_press(Message::ProfibusRefreshPorts)
                    .style(StudioTheme::secondary_button)
                    .padding([4, 8]);

                let baud_picker = pick_list(
                    ProfibusBaudChoice::ALL.as_slice(),
                    Some(self.profibus_baud_choice),
                    Message::ProfibusSelectBaud,
                )
                .text_size(11.0)
                .padding([3, 6])
                .style(StudioTheme::styled_pick_list);

                let mut scan_btn = button(
                    text(if self.profibus_scanning {
                        self.ui_lang.tr("Scanning...", "Analyse...")
                    } else {
                        self.ui_lang.tr("Scan Bus", "Scanner Bus")
                    })
                    .size(11.0),
                )
                .style(StudioTheme::secondary_button)
                .padding([4, 10]);
                if !self.profibus_scanning {
                    scan_btn = scan_btn.on_press(Message::ProfibusStartScan);
                }

                let mut connect_btn = button(
                    text(self.ui_lang.tr("Auto-Connect", "Auto-Connexion")).size(11.0),
                )
                .style(StudioTheme::primary_button)
                .padding([4, 10]);
                if can_auto_connect && !self.profibus_scanning {
                    connect_btn = connect_btn.on_press(Message::ProfibusAutoConnect);
                }

                let start_stop_btn = button(
                    text(if is_running {
                        self.ui_lang.tr("Stop Master", "Arrêter Maître")
                    } else {
                        self.ui_lang
                            .tr("Start Demo", "Démarrer Démo")
                    })
                    .size(11.0),
                )
                .on_press(Message::ToggleProfibusMaster)
                .style(if is_running {
                    StudioTheme::danger_button
                } else {
                    StudioTheme::success_button
                })
                .padding([4, 10]);

                let discovery_row = row![
                    text("Bus:").size(11).color(StudioTheme::TEXT_MUTED),
                    target_picker,
                    refresh_btn,
                    baud_picker,
                    scan_btn,
                    connect_btn,
                    start_stop_btn,
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                let mut controls_row = row![].spacing(10).align_y(Alignment::Center);
                if let Some(ref s) = snap {
                    let state_color = if s.bus_fault {
                        StudioTheme::ACCENT_ROSE
                    } else if s.active_slaves > 0 {
                        StudioTheme::ACCENT_EMERALD
                    } else {
                        StudioTheme::ACCENT_AMBER
                    };
                    let mode_lbl = if is_simulated { "SIM" } else { "LIVE" };
                    controls_row = controls_row.push(
                        text(format!(
                            "[{mode_lbl}] {:?} | {} | Cycles: {} | Err: {}",
                            s.master_state,
                            s.baud_rate.label(),
                            s.cycle_count,
                            s.frame_errors
                        ))
                        .size(11)
                        .color(state_color),
                    );
                    if s.bus_fault {
                        controls_row = controls_row.push(
                            container(
                                text("BUS FAULT")
                                    .size(10.5)
                                    .color(StudioTheme::ACCENT_ROSE),
                            )
                            .padding([2, 8])
                            .style(StudioTheme::subtle_badge_style(Color::from_rgba(
                                0.957, 0.247, 0.369, 0.16,
                            ))),
                        );
                    }
                } else {
                    controls_row = controls_row.push(
                        text(self.ui_lang.tr(
                            "Offline — select Virtual Demo Bus or a USB-RS485 COM port, then click Scan Bus.",
                            "Hors ligne — choisissez Bus Virtuel Démo ou un port COM USB-RS485, puis cliquez Scanner Bus.",
                        ))
                        .size(11)
                        .color(StudioTheme::TEXT_MUTED),
                    );
                }

                let mut body = column![discovery_row, controls_row].spacing(6);

                if let Some(ref log) = self.profibus_last_log {
                    body = body.push(
                        text(log.as_str())
                            .size(11)
                            .color(StudioTheme::TEXT_SECONDARY),
                    );
                }

                if let Some(ref report) = self.profibus_discovery_report
                    && !report.stations.is_empty()
                {
                    let mut disc_col = column![
                        text(format!(
                            "Discovered on {} @ {} ({} operational / {} total)",
                            report.interface_label,
                            report.baud_rate.label(),
                            report.operational_count(),
                            report.stations.len()
                        ))
                        .size(10.5)
                        .color(StudioTheme::ACCENT_CYAN)
                    ]
                    .spacing(2);
                    for d in &report.stations {
                        let ident_txt = d
                            .ident_number
                            .map(|id| format!("0x{id:04X}"))
                            .unwrap_or_else(|| "n/a".to_string());
                        let model_txt = d
                            .matched_gsd_model
                            .as_deref()
                            .unwrap_or("Unknown (Get_Cfg)");
                        let badge = if d.is_unaddressed_126 {
                            " [UNADDRESSED 126]"
                        } else {
                            ""
                        };
                        let col = if d.is_unaddressed_126 {
                            StudioTheme::ACCENT_AMBER
                        } else {
                            StudioTheme::TEXT_SECONDARY
                        };
                        disc_col = disc_col.push(
                            text(format!(
                                "  #{:<3} Ident={} | {} | {}B IN / {}B OUT ({}){badge}",
                                d.station_address,
                                ident_txt,
                                model_txt,
                                d.input_bytes,
                                d.output_bytes,
                                d.cfg_source.label()
                            ))
                            .size(10.5)
                            .color(col),
                        );
                    }
                    body = body.push(
                        container(disc_col)
                            .padding([6, 10])
                            .style(StudioTheme::card_style)
                            .width(Length::Fill),
                    );
                }

                if let Some(ref s) = snap {
                    let mut table_col = column![
                        row![
                            text("Addr").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::Fixed(42.0)),
                            text("Station").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::FillPortion(2)),
                            text("State").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::FillPortion(2)),
                            text("I/O Map").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::FillPortion(2)),
                            text("IN / OUT (Hex)").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::FillPortion(2)),
                            text("Actions").size(10.5).color(StudioTheme::TEXT_MUTED).width(Length::FillPortion(3)),
                        ]
                        .spacing(8)
                    ]
                    .spacing(4);

                    for st in &s.slaves {
                        let st_color = if st.state.is_ok() {
                            StudioTheme::ACCENT_EMERALD
                        } else if st.state.is_faulted() {
                            StudioTheme::ACCENT_ROSE
                        } else {
                            StudioTheme::ACCENT_AMBER
                        };
                        let in_hex = st
                            .input_data
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let out_hex = st
                            .output_data
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let is_dropped = matches!(
                            st.state,
                            ferrite_fieldbus_profibus::SlaveState::Faulted(
                                ferrite_fieldbus_profibus::BusFaultReason::SlaveDropout
                            )
                        );
                        let addr = st.station_address;
                        let mut actions_row = row![].spacing(4).width(Length::FillPortion(3));
                        if is_simulated {
                            actions_row = actions_row
                                .push(
                                    button(
                                        text(if is_dropped { "Restore" } else { "Drop" }).size(10),
                                    )
                                    .on_press(Message::ProfibusToggleSlaveOnline(addr))
                                    .style(StudioTheme::secondary_button)
                                    .padding([2, 6]),
                                )
                                .push(
                                    button(text("FCS Err").size(10))
                                        .on_press(Message::ProfibusInjectFcsError(addr))
                                        .style(StudioTheme::secondary_button)
                                        .padding([2, 6]),
                                );
                        }
                        actions_row = actions_row.push(
                            button(text("Diag").size(10))
                                .on_press(Message::ProfibusReadDiagnostics(addr))
                                .style(StudioTheme::secondary_button)
                                .padding([2, 6]),
                        );
                        let r = row![
                            text(format!("#{addr}")).size(11).color(StudioTheme::ACCENT_CYAN).width(Length::Fixed(42.0)),
                            text(st.name.clone()).size(11).style(StudioTheme::text_primary_style).width(Length::FillPortion(2)),
                            text(st.state.label()).size(11).color(st_color).width(Length::FillPortion(2)),
                            text(format!(
                                "%IB{}..{} / %QB{}..{}",
                                st.input_offset,
                                st.input_offset + st.input_data.len().saturating_sub(1),
                                st.output_offset,
                                st.output_offset + st.output_data.len().saturating_sub(1)
                            ))
                            .size(10.5)
                            .color(StudioTheme::TEXT_SECONDARY)
                            .width(Length::FillPortion(2)),
                            text(format!("{in_hex} | {out_hex}"))
                                .size(10.5)
                                .color(StudioTheme::TEXT_SECONDARY)
                                .width(Length::FillPortion(2)),
                            actions_row,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center);
                        table_col = table_col.push(r);
                    }

                    body = body.push(
                        container(table_col)
                            .padding([6, 12])
                            .style(StudioTheme::canvas_container_style)
                            .width(Length::Fill),
                    );
                }

                body.into()
            }
            BottomDockTab::Gpio => {
                let hal_status = if self.hal_enabled {
                    "ENABLED"
                } else {
                    "DISABLED"
                };

                let header_row = row![
                    text("Raspberry Pi 40-Pin GPIO Hardware Interface")
                        .size(12)
                        .color(StudioTheme::ACCENT_CYAN),
                    text("|").size(12).style(StudioTheme::divider_text_style),
                    button(text(format!("HAL: {hal_status}")).size(11))
                        .on_press(Message::ToggleHalEnabled)
                        .style(if self.hal_enabled {
                            StudioTheme::success_button
                        } else {
                            StudioTheme::secondary_button
                        })
                        .padding([3, 8]),
                    text(format!("Active Driver: {}", self.hal_driver.name()))
                        .size(11)
                        .color(StudioTheme::TEXT_MUTED),
                ]
                .spacing(10)
                .align_y(Alignment::Center);

                let live_levels = self.hal_driver.pin_levels();
                let mut grid_col = column![].spacing(3);

                for pair_idx in 0..20 {
                    let odd = &RPI_40PIN_HEADER[pair_idx * 2];
                    let even = &RPI_40PIN_HEADER[pair_idx * 2 + 1];

                    let (odd_txt, odd_col, odd_clickable) =
                        Self::rpi_pin_style(odd, &self.hal_config, &live_levels);
                    let (even_txt, even_col, even_clickable) =
                        Self::rpi_pin_style(even, &self.hal_config, &live_levels);

                    let odd_widget: Element<'_, Message> =
                        if odd_clickable && let Some(bcm) = odd.bcm {
                            button(text(odd_txt).size(10.5).color(odd_col))
                                .on_press(Message::MockGpioPinToggled(bcm))
                                .style(StudioTheme::ghost_button)
                                .padding([1, 6])
                                .into()
                        } else {
                            container(text(odd_txt).size(10.5).color(odd_col))
                                .padding([1, 6])
                                .into()
                        };

                    let even_widget: Element<'_, Message> =
                        if even_clickable && let Some(bcm) = even.bcm {
                            button(text(even_txt).size(10.5).color(even_col))
                                .on_press(Message::MockGpioPinToggled(bcm))
                                .style(StudioTheme::ghost_button)
                                .padding([1, 6])
                                .into()
                        } else {
                            container(text(even_txt).size(10.5).color(even_col))
                                .padding([1, 6])
                                .into()
                        };

                    let center_pin_badge = container(
                        text(format!("{:>2} | {:<2}", odd.pin_number, even.pin_number))
                            .size(10)
                            .style(StudioTheme::text_muted_style),
                    )
                    .padding([1, 6])
                    .style(StudioTheme::subtle_pill_style);

                    let pin_row = row![
                        container(odd_widget)
                            .width(Length::FillPortion(1))
                            .align_x(iced::alignment::Horizontal::Right),
                        center_pin_badge,
                        container(even_widget)
                            .width(Length::FillPortion(1))
                            .align_x(iced::alignment::Horizontal::Left),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center);

                    grid_col = grid_col.push(pin_row);
                }

                let pin_map_card = container(scrollable(grid_col).height(Length::Fill))
                    .padding([6, 12])
                    .style(StudioTheme::canvas_container_style)
                    .width(Length::Fill)
                    .height(Length::Fill);

                column![header_row, pin_map_card].spacing(8).into()
            }
            BottomDockTab::Trace => {
                let tags_input = text_input(
                    self.ui_lang.tr(
                        "Tags (e.g. Tank_Level, Motor_Speed)",
                        "Variables (ex: Tank_Level, Motor_Speed)",
                    ),
                    &self.trace_tags_input,
                )
                .on_input(Message::TraceTagsInputChanged)
                .width(Length::FillPortion(4))
                .padding([4, 8])
                .style(StudioTheme::styled_input);

                let cap_input = text_input("100", &self.trace_capacity_input)
                    .on_input(Message::TraceCapacityInputChanged)
                    .width(Length::Fixed(70.0))
                    .padding([4, 8])
                    .style(StudioTheme::styled_input);

                let toggle_btn = if self.trace_active {
                    button(text(self.ui_lang.tr("Stop Trace", "Arrêter Trace")).size(11))
                        .on_press(Message::TraceStop)
                        .style(StudioTheme::danger_button)
                        .padding([4, 10])
                } else {
                    button(text(self.ui_lang.tr("Start Trace", "Démarrer Trace")).size(11))
                        .on_press(Message::TraceStart)
                        .style(StudioTheme::primary_button)
                        .padding([4, 10])
                };

                let drain_btn = button(
                    text(self.ui_lang.tr("Drain Samples", "Récupérer Échantillons")).size(11),
                )
                .on_press(Message::TraceDrain)
                .style(StudioTheme::secondary_button)
                .padding([4, 10]);

                let clear_btn = button(text(self.ui_lang.tr("Clear", "Effacer")).size(11))
                    .on_press(Message::TraceClear)
                    .style(StudioTheme::secondary_button)
                    .padding([4, 10]);

                let buffered_in_rt = self
                    .runtime
                    .as_ref()
                    .map(|r| r.trace_buffer.samples.len())
                    .unwrap_or(0);
                let rt_cap = self
                    .runtime
                    .as_ref()
                    .map(|r| r.trace_buffer.capacity)
                    .unwrap_or(0);

                let status_text = text(format!(
                    "{} {} | RT: {}/{}",
                    self.ui_lang.tr("Drained:", "Récupérés :"),
                    self.trace_drained_samples.len(),
                    buffered_in_rt,
                    rt_cap,
                ))
                .size(11)
                .color(StudioTheme::TEXT_MUTED);

                let toolbar = row![
                    tags_input,
                    text(self.ui_lang.tr("Cap:", "Cap :"))
                        .size(11)
                        .color(StudioTheme::TEXT_SECONDARY),
                    cap_input,
                    toggle_btn,
                    drain_btn,
                    clear_btn,
                    iced::widget::Space::with_width(Length::Fill),
                    status_text,
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                let mut sample_rows = column![].spacing(3);
                sample_rows = sample_rows.push(
                    row![
                        text(self.ui_lang.tr("Scan #", "Scan N°"))
                            .size(11)
                            .color(StudioTheme::TEXT_MUTED)
                            .width(Length::Fixed(80.0)),
                        text(self.ui_lang.tr("Time (ms)", "Temps (ms)"))
                            .size(11)
                            .color(StudioTheme::TEXT_MUTED)
                            .width(Length::Fixed(100.0)),
                        text(self.ui_lang.tr("Traced Values", "Valeurs Tracées"))
                            .size(11)
                            .color(StudioTheme::TEXT_MUTED)
                            .width(Length::Fill),
                    ]
                    .spacing(12),
                );

                if self.trace_drained_samples.is_empty() {
                    sample_rows = sample_rows.push(
                        text(self.ui_lang.tr(
                            "No trace samples drained yet. Enter tag names, start trace, and click 'Drain Samples'.",
                            "Aucun échantillon récupéré. Saisissez des variables, démarrez la trace et cliquez sur 'Récupérer Échantillons'."
                        ))
                        .size(11)
                        .color(StudioTheme::TEXT_MUTED)
                    );
                } else {
                    for sample in self.trace_drained_samples.iter().rev().take(50) {
                        let values_str = if let Some(ref rt) = self.runtime {
                            sample
                                .values
                                .iter()
                                .map(|(id, v)| {
                                    let tag_name = rt
                                        .tags
                                        .get_tag_by_id(*id)
                                        .map(|t| t.name.as_str())
                                        .unwrap_or("?");
                                    format!("{tag_name} = {v}")
                                })
                                .collect::<Vec<_>>()
                                .join(", ")
                        } else {
                            sample
                                .values
                                .iter()
                                .map(|(id, v)| format!("#{}: {v}", id.0))
                                .collect::<Vec<_>>()
                                .join(", ")
                        };

                        let row_widget = row![
                            text(format!("#{}", sample.scan_count))
                                .size(11)
                                .color(StudioTheme::ACCENT_CYAN)
                                .width(Length::Fixed(80.0)),
                            text(format!("{} ms", sample.virtual_time_ms))
                                .size(11)
                                .color(StudioTheme::TEXT_SECONDARY)
                                .width(Length::Fixed(100.0)),
                            text(values_str).size(11).width(Length::Fill),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center);

                        sample_rows = sample_rows.push(row_widget);
                    }
                }

                let samples_card = container(scrollable(sample_rows).height(Length::Fill))
                    .padding([6, 12])
                    .style(StudioTheme::canvas_container_style)
                    .width(Length::Fill)
                    .height(Length::Fill);

                column![toolbar, samples_card].spacing(8).into()
            }
        }
    }
}

pub fn menu_dropdown_x_offset(active: ActiveMenu, lang: crate::i18n::UiLanguage) -> f32 {
    let base_x = 88.0_f32;
    let btn_width = |key: &str| -> f32 {
        let label = crate::tr!(key, lang);
        (label.chars().count() as f32 * 6.8).max(20.0) + 18.0
    };
    let file_w = btn_width("menu.file.title");
    let plc_w = btn_width("menu.plc.title");
    let panels_w = btn_width("menu.panels.title");
    match active {
        ActiveMenu::File => base_x,
        ActiveMenu::Plc => base_x + file_w,
        ActiveMenu::Panels => base_x + file_w + plc_w,
        ActiveMenu::Options => base_x + file_w + plc_w + panels_w,
    }
}

#[cfg(test)]
mod menu_alignment_tests {
    use super::*;

    #[test]
    fn test_dynamic_menu_dropdown_offsets_adapt_to_language() {
        let en_panels = menu_dropdown_x_offset(ActiveMenu::Panels, crate::i18n::UiLanguage::En);
        let fr_panels = menu_dropdown_x_offset(ActiveMenu::Panels, crate::i18n::UiLanguage::Fr);
        assert!(
            fr_panels > en_panels,
            "French 'Fichier'/'Automate' buttons are wider than English 'File'/'PLC', expected offset shift"
        );
        assert_eq!(
            menu_dropdown_x_offset(ActiveMenu::File, crate::i18n::UiLanguage::De),
            88.0
        );
    }

    #[test]
    fn test_panel_toggle_messages_collapse_independently() {
        let mut app = FerriteStudioApp::new_test_app();
        assert!(app.show_left_explorer);
        assert!(app.show_right_io);
        assert!(app.show_bottom_dock);

        let _ = app.update(Message::ToggleLeftExplorer);
        assert!(!app.show_left_explorer);
        assert!(app.show_right_io);
        assert!(app.show_bottom_dock);

        let _ = app.update(Message::ToggleRightIo);
        assert!(!app.show_right_io);

        let _ = app.update(Message::ToggleBottomDock);
        assert!(!app.show_bottom_dock);

        // A second click on the same arrow expands the panel again.
        let _ = app.update(Message::ToggleLeftExplorer);
        assert!(app.show_left_explorer);
    }
}

