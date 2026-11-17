use std::ops::ControlFlow;
use std::time::Instant;

use iced::Task;
use iced::widget::text_editor;

use ferrite_core::LanguageKind;
use ferrite_project::{PouSource, Project};
use ferrite_runtime::PlcRuntime;

use crate::app::{
    BottomDockTab, FerriteStudioApp, HISTORY_COALESCE, MAX_HISTORY, Message, WorkspaceTab,
};
use crate::digital_twin::{DigitalTwinWorkspace, TwinMode};

impl FerriteStudioApp {
    pub(crate) fn flush_st_coalesced_history(&mut self) {
        if let Some(pou_name) = self.st_coalesced_pou.take() {
            if let Some(pou) = self.project.pous.get(&pou_name) {
                self.last_committed_project
                    .pous
                    .insert(pou_name, pou.clone());
            } else {
                self.last_committed_project.pous.remove(&pou_name);
            }
        }
    }

    pub fn track_history(&mut self) {
        self.flush_st_coalesced_history();
        if self.project == self.last_committed_project {
            return;
        }
        let now = Instant::now();
        let coalesce = self
            .last_edit_time
            .is_some_and(|t| now.duration_since(t) < HISTORY_COALESCE);
        if !coalesce {
            let prev = std::mem::replace(&mut self.last_committed_project, self.project.clone());
            self.undo_stack.push(prev);
            if self.undo_stack.len() > MAX_HISTORY {
                self.undo_stack.remove(0);
            }
        } else {
            self.last_committed_project = self.project.clone();
        }
        self.redo_stack.clear();
        self.last_edit_time = Some(now);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn is_pou_modified(&self, pou_name: &str) -> bool {
        self.project.pous.get(pou_name) != self.saved_pous.get(pou_name)
    }

    pub fn is_dirty(&self) -> bool {
        self.project.pous != self.saved_pous
            || self.project.global_tags != self.saved_global_tags
            || self.project.fb_instances != self.saved_fb_instances
            || self.project.manifest != self.saved_manifest
    }

    pub fn clear_editor_selections(&mut self) {
        self.ld_selected = None;
        self.ld_selected_elements.clear();
        self.sfc_selected = None;
        self.sfc_selected_elements.clear();
        self.sfc_delete_modal = None;
        self.fbd_selected_block = None;
        self.fbd_inline_editing = false;
        self.dragging_pou = None;
        self.drag_hover_pou = None;
        self.digital_twin_workspace.selected_id = None;
        self.digital_twin_workspace.drag_target_id = None;
        self.digital_twin_workspace.drag_start_mouse = None;
        self.digital_twin_workspace.active_resize = None;
        self.digital_twin_workspace.context_menu = None;
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            let curr = std::mem::replace(&mut self.project, prev);
            self.redo_stack.push(curr);
            self.last_committed_project = self.project.clone();
            self.last_edit_time = None;
            self.st_coalesced_pou = None;
            self.recompile_runtime();
            self.sync_st_contents();
            self.modified = self.is_dirty();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            let curr = std::mem::replace(&mut self.project, next);
            self.undo_stack.push(curr);
            self.last_committed_project = self.project.clone();
            self.last_edit_time = None;
            self.st_coalesced_pou = None;
            self.recompile_runtime();
            self.sync_st_contents();
            self.modified = self.is_dirty();
        }
    }

    pub fn sync_st_contents(&mut self) {
        for pou_meta in &self.project.manifest.pous {
            if pou_meta.language == LanguageKind::St
                && let Some(PouSource::St(st_prog)) = self.project.pous.get(&pou_meta.name)
            {
                self.st_contents.insert(
                    pou_meta.name.clone(),
                    text_editor::Content::with_text(&st_prog.source),
                );
            }
        }
    }

    pub fn recompile_runtime(&mut self) {
        self.diagnostics = self.project.check().unwrap_or_default();
        if let Some(ref mut rt) = self.runtime {
            match rt.reload_from_project_preserving_state(&self.project) {
                Ok(report) => {
                    self.status_banner = self
                        .ui_lang
                        .tr(
                            &format!(
                                "Online reload / recompile successful (updated: {}, added: {}, dropped: {}).",
                                report.updated_pous.len(),
                                report.added_pous.len(),
                                report.dropped_pous.len()
                            ),
                            &format!(
                                "Rechargement en ligne / recompilation réussie (mis à jour : {}, ajoutés : {}, supprimés : {}).",
                                report.updated_pous.len(),
                                report.added_pous.len(),
                                report.dropped_pous.len()
                            ),
                        )
                        .to_string();
                }
                Err(e) => {
                    self.status_banner = format!("Compilation error: {e}");
                }
            }
        } else {
            match PlcRuntime::from_project(&self.project) {
                Ok(rt) => {
                    self.runtime = Some(rt);
                    self.status_banner = self
                        .ui_lang
                        .tr(
                            "Runtime recompiled successfully.",
                            "API recompilée avec succès.",
                        )
                        .to_string();
                }
                Err(e) => {
                    self.status_banner = format!("Compilation error: {e}");
                }
            }
        }
    }

    pub(crate) fn try_update_project(
        &mut self,
        message: Message,
    ) -> ControlFlow<Task<Message>, Message> {
        let task = match message {
            Message::ToggleActiveMenu(menu) => {
                self.active_submenu = None;
                if self.active_menu == menu {
                    self.active_menu = None;
                } else {
                    self.active_menu = menu;
                }
                Task::none()
            }
            Message::MenuHover(menu) => {
                if self.active_menu.is_some() {
                    self.active_menu = Some(menu);
                    self.active_submenu = None;
                }
                Task::none()
            }
            Message::ToggleSubmenu(sub) => {
                if self.active_submenu == sub {
                    self.active_submenu = None;
                } else {
                    self.active_submenu = sub;
                }
                Task::none()
            }
            Message::SubmenuHover(sub) => {
                self.active_submenu = sub;
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.active_menu = None;
                self.clear_editor_selections();
                crate::editor_symbols::clear_all_symbol_buffers();
                self.active_tab = tab;
                Task::none()
            }
            Message::SelectBottomTab(tab) => {
                self.bottom_dock_tab = tab;
                Task::none()
            }
            Message::ToggleLeftExplorer => {
                self.show_left_explorer = !self.show_left_explorer;
                Task::none()
            }
            Message::ToggleRightIo => {
                self.show_right_io = !self.show_right_io;
                Task::none()
            }
            Message::ToggleBottomDock => {
                self.show_bottom_dock = !self.show_bottom_dock;
                Task::none()
            }
            Message::DetachLeftExplorer => {
                self.detach_left_explorer = true;
                let (id, open_task) = iced::window::open(iced::window::Settings {
                    size: iced::Size::new(380.0, 800.0),
                    min_size: Some(iced::Size::new(260.0, 400.0)),
                    exit_on_close_request: false,
                    icon: crate::app_window_icon(),
                    ..Default::default()
                });
                self.detached_left_id = Some(id);
                open_task.map(|_| Message::None)
            }
            Message::DockLeftExplorer => {
                self.show_left_explorer = true;
                self.detach_left_explorer = false;
                if let Some(id) = self.detached_left_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::DetachRightIo => {
                self.detach_right_io = true;
                let (id, open_task) = iced::window::open(iced::window::Settings {
                    size: iced::Size::new(460.0, 800.0),
                    min_size: Some(iced::Size::new(320.0, 400.0)),
                    exit_on_close_request: false,
                    icon: crate::app_window_icon(),
                    ..Default::default()
                });
                self.detached_right_id = Some(id);
                open_task.map(|_| Message::None)
            }
            Message::DockRightIo => {
                self.show_right_io = true;
                self.detach_right_io = false;
                if let Some(id) = self.detached_right_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::DetachBottomDock => {
                self.detach_bottom_dock = true;
                let (id, open_task) = iced::window::open(iced::window::Settings {
                    size: iced::Size::new(1100.0, 420.0),
                    min_size: Some(iced::Size::new(600.0, 250.0)),
                    exit_on_close_request: false,
                    icon: crate::app_window_icon(),
                    ..Default::default()
                });
                self.detached_bottom_id = Some(id);
                open_task.map(|_| Message::None)
            }
            Message::DockBottomDock => {
                self.show_bottom_dock = true;
                self.detach_bottom_dock = false;
                if let Some(id) = self.detached_bottom_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::OpenHelpWindow => {
                if let Some(id) = self.help_window_id.take() {
                    iced::window::close(id)
                } else {
                    let (id, open_task) = iced::window::open(iced::window::Settings {
                        size: iced::Size::new(1040.0, 760.0),
                        min_size: Some(iced::Size::new(720.0, 500.0)),
                        exit_on_close_request: false,
                        icon: crate::app_window_icon(),
                        ..Default::default()
                    });
                    self.help_window_id = Some(id);
                    open_task.map(|_| Message::None)
                }
            }
            Message::CloseHelpWindow => {
                if let Some(id) = self.help_window_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::SelectHelpTopic(topic) => {
                self.help_selected_topic = topic;
                Task::none()
            }
            Message::HelpSearchChanged(query) => {
                self.help_search_query = query;
                Task::none()
            }
            Message::WindowCloseRequested(id) => {
                if Some(id) == self.detached_left_id {
                    self.show_left_explorer = true;
                    self.detach_left_explorer = false;
                    self.detached_left_id = None;
                    iced::window::close(id)
                } else if Some(id) == self.detached_right_id {
                    self.show_right_io = true;
                    self.detach_right_io = false;
                    self.detached_right_id = None;
                    iced::window::close(id)
                } else if Some(id) == self.detached_bottom_id {
                    self.show_bottom_dock = true;
                    self.detach_bottom_dock = false;
                    self.detached_bottom_id = None;
                    iced::window::close(id)
                } else if Some(id) == self.fbd_library_window_id {
                    self.fbd_library_window_id = None;
                    iced::window::close(id)
                } else if Some(id) == self.help_window_id {
                    self.help_window_id = None;
                    iced::window::close(id)
                } else if Some(id) == self.digital_twin_window_id {
                    if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                        self.release_twin_momentary_button(held_id);
                    }
                    self.digital_twin_window_id = None;
                    self.show_digital_twin_window = false;
                    iced::window::close(id)
                } else if Some(id) == self.main_window_id || self.main_window_id.is_none() {
                    if self.modified && !self.allowed_to_close {
                        self.show_close_confirm_modal = true;
                        Task::none()
                    } else {
                        iced::exit()
                    }
                } else {
                    iced::window::close(id)
                }
            }
            Message::ConfirmCloseSaveAndExit => {
                let root = self.project.root_dir.clone();
                if let Err(e) = self.project.save(&root) {
                    self.status_banner = format!("Save failed: {e}");
                    self.show_close_confirm_modal = false;
                    return ControlFlow::Break(Task::none());
                }
                if !self.digital_twin_load_failed
                    && let Err(e) = self.digital_twin_workspace.save_to_project(&root)
                {
                    self.status_banner = format!("Save failed: {e}");
                    self.show_close_confirm_modal = false;
                    return ControlFlow::Break(Task::none());
                }
                self.modified = false;
                self.allowed_to_close = true;
                self.show_close_confirm_modal = false;
                iced::exit()
            }
            Message::ConfirmCloseDiscardAndExit => {
                self.allowed_to_close = true;
                self.show_close_confirm_modal = false;
                iced::exit()
            }
            Message::ConfirmCloseCancel => {
                self.show_close_confirm_modal = false;
                Task::none()
            }
            Message::WindowCreated(_id) => Task::none(),
            Message::SetLanguage(lang) => {
                self.ui_lang = lang;
                let _ = crate::settings::save_language_preference(lang);
                Task::none()
            }
            Message::SetTheme(theme) => {
                self.ui_theme = theme;
                let _ = crate::settings::save_theme_preference(theme);
                Task::none()
            }
            Message::SaveActivePouOrProject => {
                if let WorkspaceTab::Pou(ref pou_name) = self.active_tab {
                    let p = pou_name.clone();
                    self.update(Message::SavePou(p))
                } else {
                    self.update(Message::SaveProject)
                }
            }
            Message::SaveProject => {
                let root = self.project.root_dir.clone();
                let twin_err = if !self.digital_twin_load_failed {
                    self.digital_twin_workspace.save_to_project(&root).err()
                } else {
                    None
                };
                if let Err(e) = self.project.save(&root) {
                    self.status_banner = format!("Save failed: {e}");
                } else if let Some(e) = twin_err {
                    self.status_banner = format!("Save failed: {e}");
                } else {
                    self.saved_pous = self.project.pous.clone();
                    self.saved_manifest = self.project.manifest.clone();
                    self.saved_global_tags = self.project.global_tags.clone();
                    self.saved_fb_instances = self.project.fb_instances.clone();
                    self.modified = false;
                    self.status_banner = self
                        .ui_lang
                        .tr(
                            "Project saved successfully.",
                            "Projet enregistré avec succès.",
                        )
                        .to_string();
                }
                Task::none()
            }
            Message::SavePou(pou_name) => {
                let root = self.project.root_dir.clone();
                match self.project.save_pou(&root, &pou_name) {
                    Ok(_) => {
                        if let Some(pou_src) = self.project.pous.get(&pou_name).cloned() {
                            self.saved_pous.insert(pou_name.clone(), pou_src);
                        }
                        self.modified = self.is_dirty();
                        self.status_banner = format!(
                            "{} '{}'",
                            self.ui_lang.tr("POU saved:", "POU enregistre :"),
                            pou_name
                        );
                    }
                    Err(e) => {
                        self.status_banner = format!("Save POU '{pou_name}' failed: {e}");
                    }
                }
                Task::none()
            }
            Message::LoadProjectFromPath(raw_path) => {
                let path = if raw_path.is_file() {
                    raw_path.parent().unwrap_or(&raw_path).to_path_buf()
                } else {
                    raw_path
                };
                match Project::load(&path) {
                    Ok(loaded) => {
                        let p_name = loaded.manifest.name.clone();
                        self.saved_pous = loaded.pous.clone();
                        self.saved_manifest = loaded.manifest.clone();
                        self.saved_global_tags = loaded.global_tags.clone();
                        self.saved_fb_instances = loaded.fb_instances.clone();
                        self.project = loaded;
                        self.modified = false;
                        self.clear_editor_selections();
                        self.st_contents.clear();
                        self.sync_st_contents();
                        crate::editor_symbols::clear_all_symbol_buffers();
                        let twin_res = DigitalTwinWorkspace::load(&self.project.root_dir);
                        let twin_err = match twin_res {
                            Ok(ws) => {
                                self.digital_twin_workspace = ws;
                                self.digital_twin_load_failed = false;
                                None
                            }
                            Err(e) => {
                                self.digital_twin_workspace =
                                    DigitalTwinWorkspace::with_starter_plant();
                                self.digital_twin_load_failed = true;
                                Some(e)
                            }
                        };
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.last_committed_project = self.project.clone();
                        self.active_tab = self
                            .project
                            .manifest
                            .pous
                            .first()
                            .map(|p| WorkspaceTab::Pou(p.name.clone()))
                            .unwrap_or(WorkspaceTab::SymbolsAndConfig);
                        self.runtime = None;
                        self.recompile_runtime();
                        if let Some(e) = twin_err {
                            self.status_banner = format!("Failed to load digital twin: {e}");
                        } else {
                            self.status_banner = format!(
                                "Project '{}' successfully loaded from {}",
                                p_name,
                                path.display()
                            );
                        }
                    }
                    Err(e) => {
                        self.status_banner =
                            format!("Failed to load project from {}: {e}", path.display());
                    }
                }
                Task::none()
            }
            Message::OpenProjectFolderDialog => {
                let mut dialog = rfd::FileDialog::new().set_title(self.ui_lang.tr(
                    "Select FerritePLC Project Folder",
                    "Sélectionner le Dossier du Projet FerritePLC",
                ));
                if self.project.root_dir.exists() {
                    dialog = dialog.set_directory(&self.project.root_dir);
                }
                if let Some(folder) = dialog.pick_folder() {
                    return ControlFlow::Break(self.update(Message::LoadProjectFromPath(folder)));
                }
                Task::none()
            }
            Message::OpenProjectManifestDialog => {
                let mut dialog = rfd::FileDialog::new()
                    .set_title(self.ui_lang.tr(
                        "Open FerriteProject.fplc Manifest",
                        "Ouvrir le Fichier Manifeste FerriteProject.fplc",
                    ))
                    .add_filter("FerritePLC Manifest (.fplc)", &["fplc"]);
                if self.project.root_dir.exists() {
                    dialog = dialog.set_directory(&self.project.root_dir);
                }
                if let Some(file) = dialog.pick_file()
                    && let Some(parent) = file.parent()
                {
                    return ControlFlow::Break(self.update(Message::LoadProjectFromPath(parent.to_path_buf())));
                }
                Task::none()
            }
            Message::SaveProjectAsDialog => {
                let mut dialog = rfd::FileDialog::new().set_title(self.ui_lang.tr(
                    "Save FerritePLC Project to Folder",
                    "Enregistrer le Projet FerritePLC dans un Dossier",
                ));
                if self.project.root_dir.exists() {
                    dialog = dialog.set_directory(&self.project.root_dir);
                }
                if let Some(folder) = dialog.pick_folder() {
                    match self.project.save(&folder) {
                        Ok(()) => {
                            let twin_err = if !self.digital_twin_load_failed {
                                self.digital_twin_workspace.save_to_project(&folder).err()
                            } else {
                                None
                            };
                            self.project.root_dir = folder.clone();
                            self.saved_pous = self.project.pous.clone();
                            self.saved_manifest = self.project.manifest.clone();
                            self.saved_global_tags = self.project.global_tags.clone();
                            self.saved_fb_instances = self.project.fb_instances.clone();
                            self.modified = false;
                            if let Some(e) = twin_err {
                                self.status_banner = format!("Save As digital twin failed: {e}");
                            } else {
                                self.status_banner =
                                    format!("Project saved to {}", folder.display());
                            }
                        }
                        Err(e) => {
                            self.status_banner = format!("Save As failed: {e}");
                        }
                    }
                }
                Task::none()
            }
            Message::ExportPlcopenXmlDialog => {
                let file = rfd::FileDialog::new()
                    .set_title(
                        self.ui_lang
                            .tr("Export PLCopen TC6 XML", "Exporter PLCopen TC6 XML"),
                    )
                    .add_filter("PLCopen XML (.xml)", &["xml"])
                    .set_file_name("project_plcopen.xml")
                    .save_file();
                if let Some(path) = file {
                    match self.project.export_plcopen_xml() {
                        Ok(xml) => match std::fs::write(&path, xml) {
                            Ok(()) => {
                                self.status_banner =
                                    format!("PLCopen XML exported to {}", path.display());
                            }
                            Err(e) => {
                                self.status_banner = format!("Failed to write XML file: {e}");
                            }
                        },
                        Err(e) => {
                            self.status_banner = format!("PLCopen XML export error: {e}");
                        }
                    }
                }
                Task::none()
            }
            Message::ImportPlcopenXmlDialog => {
                let file = rfd::FileDialog::new()
                    .set_title(
                        self.ui_lang
                            .tr("Import PLCopen TC6 XML", "Importer PLCopen TC6 XML"),
                    )
                    .add_filter("PLCopen XML (.xml)", &["xml"])
                    .pick_file();
                if let Some(xml_path) = file {
                    let target_folder = rfd::FileDialog::new()
                        .set_title(self.ui_lang.tr(
                            "Select Target Directory for Imported Project",
                            "Sélectionner le Répertoire Cible pour le Projet Importé",
                        ))
                        .pick_folder();
                    if let Some(target_dir) = target_folder {
                        match std::fs::read_to_string(&xml_path) {
                            Ok(xml_content) => {
                                match Project::import_plcopen_xml(&xml_content, &target_dir) {
                                    Ok(imported_project) => {
                                        let p_name = imported_project.manifest.name.clone();
                                        self.saved_pous = imported_project.pous.clone();
                                        self.saved_manifest = imported_project.manifest.clone();
                                        self.saved_global_tags =
                                            imported_project.global_tags.clone();
                                        self.saved_fb_instances =
                                            imported_project.fb_instances.clone();
                                        self.project = imported_project;
                                        self.modified = false;
                                        self.clear_editor_selections();
                                        self.st_contents.clear();
                                        self.sync_st_contents();
                                        crate::editor_symbols::clear_all_symbol_buffers();
                                        let twin_res =
                                            DigitalTwinWorkspace::load(&self.project.root_dir);
                                        let twin_err = match twin_res {
                                            Ok(ws) => {
                                                self.digital_twin_workspace = ws;
                                                self.digital_twin_load_failed = false;
                                                None
                                            }
                                            Err(e) => {
                                                self.digital_twin_workspace =
                                                    DigitalTwinWorkspace::with_starter_plant();
                                                self.digital_twin_load_failed = true;
                                                Some(e)
                                            }
                                        };
                                        self.undo_stack.clear();
                                        self.redo_stack.clear();
                                        self.recompile_runtime();
                                        if let Some(e) = twin_err {
                                            self.status_banner =
                                                format!("Failed to load digital twin: {e}");
                                        } else {
                                            self.status_banner = format!(
                                                "Project '{}' successfully imported from PLCopen XML to {}",
                                                p_name,
                                                target_dir.display()
                                            );
                                        }
                                    }
                                    Err(e) => {
                                        self.status_banner = format!("PLCopen import failed: {e}");
                                    }
                                }
                            }
                            Err(e) => {
                                self.status_banner = format!("Failed to read XML file: {e}");
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::CheckProject => {
                self.recompile_runtime();
                self.bottom_dock_tab = BottomDockTab::Diagnostics;
                Task::none()
            }
            Message::Undo => {
                self.undo();
                Task::none()
            }
            Message::Redo => {
                self.redo();
                Task::none()
            }
            Message::CopySelection => {
                let WorkspaceTab::Pou(pou_name) = self.active_tab.clone() else {
                    return ControlFlow::Break(Task::none());
                };
                let Some(pou_src) = self.project.pous.get(&pou_name) else {
                    return ControlFlow::Break(Task::none());
                };
                let clipboard_data = match pou_src {
                    PouSource::Ld(ld) => {
                        let selected_rung_idx = self
                            .ld_selected_elements
                            .iter()
                            .map(|k| match k {
                                crate::canvas_ld::LdElementKey::Rung(r) => *r,
                                crate::canvas_ld::LdElementKey::Contact { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::Coil { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::Branch { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::InlineFb { rung, .. } => *rung,
                            })
                            .next()
                            .or_else(|| {
                                self.ld_selected.as_ref().and_then(|(p, k)| {
                                    if p == &pou_name {
                                        match k {
                                            crate::canvas_ld::LdElementKey::Rung(r) => Some(*r),
                                            crate::canvas_ld::LdElementKey::Contact {
                                                rung,
                                                ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::Coil {
                                                rung, ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::Branch {
                                                rung, ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::InlineFb {
                                                rung,
                                                ..
                                            } => Some(*rung),
                                        }
                                    } else {
                                        None
                                    }
                                })
                            });

                        let rungs_to_copy = if let Some(r_idx) = selected_rung_idx {
                            if r_idx < ld.rungs.len() {
                                vec![ld.rungs[r_idx].clone()]
                            } else {
                                Vec::new()
                            }
                        } else if !ld.rungs.is_empty() {
                            vec![
                                ld.rungs
                                    .last()
                                    .cloned()
                                    .unwrap_or_else(|| ld.rungs[0].clone()),
                            ]
                        } else {
                            Vec::new()
                        };

                        if rungs_to_copy.is_empty() {
                            None
                        } else {
                            Some(crate::clipboard::FerriteClipboardData::Ladder {
                                rungs: rungs_to_copy,
                            })
                        }
                    }
                    PouSource::Sfc(sfc) => {
                        let mut selected_step_ids = std::collections::HashSet::new();
                        let mut selected_trans_ids = std::collections::HashSet::new();

                        for elem in &self.sfc_selected_elements {
                            match elem {
                                crate::canvas_sfc::SfcElementKey::Step(id) => {
                                    selected_step_ids.insert(id.clone());
                                }
                                crate::canvas_sfc::SfcElementKey::Transition(id) => {
                                    selected_trans_ids.insert(id.clone());
                                }
                            }
                        }
                        if let Some((ref p, ref elem)) = self.sfc_selected
                            && p == &pou_name
                        {
                            match elem {
                                crate::canvas_sfc::SfcElementKey::Step(id) => {
                                    selected_step_ids.insert(id.clone());
                                }
                                crate::canvas_sfc::SfcElementKey::Transition(id) => {
                                    selected_trans_ids.insert(id.clone());
                                }
                            }
                        }

                        let steps: Vec<_> = sfc
                            .steps
                            .iter()
                            .filter(|s| selected_step_ids.contains(&s.id))
                            .cloned()
                            .collect();
                        let transitions: Vec<_> = sfc
                            .transitions
                            .iter()
                            .filter(|t| selected_trans_ids.contains(&t.id))
                            .cloned()
                            .collect();

                        if steps.is_empty() && transitions.is_empty() {
                            None
                        } else {
                            Some(crate::clipboard::FerriteClipboardData::Sfc { steps, transitions })
                        }
                    }
                    PouSource::Fbd(fbd) => {
                        let blk = self
                            .fbd_selected_block
                            .as_deref()
                            .and_then(|id| fbd.blocks.iter().find(|b| b.id == id))
                            .or_else(|| fbd.blocks.first());
                        blk.map(|b| crate::clipboard::FerriteClipboardData::Fbd {
                            blocks: vec![b.clone()],
                        })
                    }
                    _ => None,
                };

                if let Some(data) = clipboard_data
                    && let Ok(json) = crate::clipboard::serialize_clipboard(data)
                {
                    return ControlFlow::Break(iced::clipboard::write(json));
                }
                Task::none()
            }
            Message::PasteClipboard => iced::clipboard::read().map(Message::ClipboardPasted),
            Message::ClipboardPasted(content) => {
                let Some(content) = content else {
                    return ControlFlow::Break(Task::none());
                };
                let Some(data) = crate::clipboard::deserialize_clipboard(&content) else {
                    return ControlFlow::Break(Task::none());
                };
                let WorkspaceTab::Pou(pou_name) = self.active_tab.clone() else {
                    return ControlFlow::Break(Task::none());
                };
                let Some(pou_src) = self.project.pous.get_mut(&pou_name) else {
                    return ControlFlow::Break(Task::none());
                };

                match (pou_src, data) {
                    (
                        PouSource::Ld(ld),
                        crate::clipboard::FerriteClipboardData::Ladder { rungs },
                    ) => {
                        if rungs.is_empty() {
                            return ControlFlow::Break(Task::none());
                        }
                        let selected_rung_idx = self
                            .ld_selected_elements
                            .iter()
                            .map(|k| match k {
                                crate::canvas_ld::LdElementKey::Rung(r) => *r,
                                crate::canvas_ld::LdElementKey::Contact { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::Coil { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::Branch { rung, .. } => *rung,
                                crate::canvas_ld::LdElementKey::InlineFb { rung, .. } => *rung,
                            })
                            .next()
                            .or_else(|| {
                                self.ld_selected.as_ref().and_then(|(p, k)| {
                                    if p == &pou_name {
                                        match k {
                                            crate::canvas_ld::LdElementKey::Rung(r) => Some(*r),
                                            crate::canvas_ld::LdElementKey::Contact {
                                                rung,
                                                ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::Coil {
                                                rung, ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::Branch {
                                                rung, ..
                                            } => Some(*rung),
                                            crate::canvas_ld::LdElementKey::InlineFb {
                                                rung,
                                                ..
                                            } => Some(*rung),
                                        }
                                    } else {
                                        None
                                    }
                                })
                            });

                        let insert_pos = if let Some(r_idx) = selected_rung_idx {
                            (r_idx + 1).min(ld.rungs.len())
                        } else {
                            ld.rungs.len()
                        };

                        let first_inserted = insert_pos;
                        for (offset, mut rung) in rungs.into_iter().enumerate() {
                            rung.id = format!("Rung_{}", ld.rungs.len() + 1);
                            ld.rungs.insert(insert_pos + offset, rung);
                        }

                        self.ld_selected = Some((
                            pou_name.clone(),
                            crate::canvas_ld::LdElementKey::Rung(first_inserted),
                        ));
                        self.ld_selected_elements =
                            vec![crate::canvas_ld::LdElementKey::Rung(first_inserted)];
                        self.track_history();
                        self.modified = self.project.pous != self.saved_pous;
                    }
                    (
                        PouSource::Sfc(sfc),
                        crate::clipboard::FerriteClipboardData::Sfc { steps, transitions },
                    ) => {
                        if steps.is_empty() && transitions.is_empty() {
                            return ControlFlow::Break(Task::none());
                        }

                        let mut next_step_idx = sfc
                            .steps
                            .iter()
                            .filter_map(|s| {
                                s.id.strip_prefix("Step_")
                                    .or_else(|| s.id.strip_prefix("X"))
                                    .and_then(|digits| digits.parse::<u32>().ok())
                            })
                            .max()
                            .unwrap_or(0)
                            + 1;

                        let mut next_trans_idx = sfc
                            .transitions
                            .iter()
                            .filter_map(|t| {
                                t.id.strip_prefix("Trans_")
                                    .or_else(|| t.id.strip_prefix("T"))
                                    .and_then(|digits| digits.parse::<u32>().ok())
                            })
                            .max()
                            .unwrap_or(0)
                            + 1;

                        let mut existing_step_ids: std::collections::HashSet<String> =
                            sfc.steps.iter().map(|s| s.id.clone()).collect();
                        let mut existing_trans_ids: std::collections::HashSet<String> =
                            sfc.transitions.iter().map(|t| t.id.clone()).collect();

                        let mut id_map = std::collections::HashMap::new();
                        for s in &steps {
                            let mut new_id = format!("Step_{}", next_step_idx);
                            while existing_step_ids.contains(&new_id) || new_id == s.id {
                                next_step_idx += 1;
                                new_id = format!("Step_{}", next_step_idx);
                            }
                            existing_step_ids.insert(new_id.clone());
                            id_map.insert(s.id.clone(), new_id);
                            next_step_idx += 1;
                        }
                        for t in &transitions {
                            let mut new_id = format!("Trans_{}", next_trans_idx);
                            while existing_trans_ids.contains(&new_id) || new_id == t.id {
                                next_trans_idx += 1;
                                new_id = format!("Trans_{}", next_trans_idx);
                            }
                            existing_trans_ids.insert(new_id.clone());
                            id_map.insert(t.id.clone(), new_id);
                            next_trans_idx += 1;
                        }

                        let mut new_selection = Vec::new();

                        for mut step in steps {
                            let old_id = step.id.clone();
                            if let Some(new_id) = id_map.get(&old_id) {
                                step.id = new_id.clone();
                                step.name = new_id.clone();
                            }
                            step.kind = ferrite_lang_sfc::StepKind::Normal;
                            if let Some((x, y)) = step.grid_pos {
                                step.grid_pos = Some((x + 2, y + 2));
                            }
                            new_selection
                                .push(crate::canvas_sfc::SfcElementKey::Step(step.id.clone()));
                            sfc.steps.push(step);
                        }

                        for mut trans in transitions {
                            let old_id = trans.id.clone();
                            if let Some(new_id) = id_map.get(&old_id) {
                                trans.id = new_id.clone();
                            }
                            trans.from_steps = trans
                                .from_steps
                                .into_iter()
                                .map(|s| id_map.get(&s).cloned().unwrap_or(s))
                                .collect();
                            trans.to_steps = trans
                                .to_steps
                                .into_iter()
                                .map(|s| id_map.get(&s).cloned().unwrap_or(s))
                                .collect();
                            if let Some((x, y)) = trans.grid_pos {
                                trans.grid_pos = Some((x + 2, y + 2));
                            }
                            new_selection.push(crate::canvas_sfc::SfcElementKey::Transition(
                                trans.id.clone(),
                            ));
                            sfc.transitions.push(trans);
                        }

                        if let Some(first_sel) = new_selection.first() {
                            self.sfc_selected = Some((pou_name.clone(), first_sel.clone()));
                        }
                        self.sfc_selected_elements = new_selection;
                        self.track_history();
                        self.modified = self.project.pous != self.saved_pous;
                    }
                    (
                        PouSource::Fbd(fbd),
                        crate::clipboard::FerriteClipboardData::Fbd { blocks },
                    ) => {
                        if blocks.is_empty() {
                            return ControlFlow::Break(Task::none());
                        }

                        let insert_pos = self
                            .fbd_selected_block
                            .as_deref()
                            .and_then(|id| fbd.blocks.iter().position(|b| b.id == id))
                            .map_or(fbd.blocks.len(), |idx| (idx + 1).min(fbd.blocks.len()));

                        let first_inserted = insert_pos;

                        for (offset, mut block) in blocks.into_iter().enumerate() {
                            let existing_ids: std::collections::HashSet<_> =
                                fbd.blocks.iter().map(|b| b.id.as_str()).collect();
                            let base_name = block.id.clone();
                            let mut suffix = 2;
                            let mut new_id = format!("{}_{}", base_name, suffix);
                            while existing_ids.contains(new_id.as_str()) {
                                suffix += 1;
                                new_id = format!("{}_{}", base_name, suffix);
                            }
                            block.id = new_id;
                            // Offset the pasted block on the canvas grid (+2 grid cells of 20 px).
                            if let Some(gp) = block.grid_pos.as_mut() {
                                gp[0] += 2 * 20;
                                gp[1] += 2 * 20;
                            }
                            fbd.blocks.insert(insert_pos + offset, block);
                        }

                        let pasted_id = fbd.blocks[first_inserted].id.clone();
                        self.fbd_selected_block = Some(pasted_id);
                        self.track_history();
                        self.modified = self.project.pous != self.saved_pous;
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::DeletePressed => {
                if self.digital_twin_workspace.mode == TwinMode::Edit
                    && let Some(sel_id) = self.digital_twin_workspace.selected_id
                    && self.ld_selected.is_none()
                    && self.ld_selected_elements.is_empty()
                    && self.sfc_selected.is_none()
                    && self.sfc_selected_elements.is_empty()
                {
                    return ControlFlow::Break(self.update(Message::TwinContextAction {
                        action: "delete".to_string(),
                        id: sel_id,
                    }));
                }
                if let WorkspaceTab::Pou(pou_name) = &self.active_tab
                    && let Some(pou) = self.project.pous.get(pou_name)
                {
                    match pou {
                        PouSource::Ld(_) => {
                            let p = pou_name.clone();
                            return ControlFlow::Break(self.update(Message::LdRequestDeleteSelected(p)));
                        }
                        PouSource::Sfc(_) => {
                            let p = pou_name.clone();
                            return ControlFlow::Break(self.update(Message::SfcRequestDeleteSelected(p)));
                        }
                        PouSource::Fbd(_) => {
                            if self.fbd_inline_editing {
                                // Text field inside the FBD canvas has focus: Delete is
                                // owned by the text editor, not the block list.
                                return ControlFlow::Break(Task::none());
                            }
                            if let Some(id) = self.fbd_selected_block.take() {
                                let p = pou_name.clone();
                                return ControlFlow::Break(self.update(Message::FbdRemoveBlock(p, id)));
                            }
                        }
                        _ => {}
                    }
                }
                Task::none()
            }
            Message::AddPouClicked => {
                if !self.new_pou_name.trim().is_empty() {
                    let name = self.new_pou_name.trim().to_string();
                    let kind = self.new_pou_lang;
                    if self.project.add_pou(&name, kind).is_ok() {
                        if let Some(pou_src) = self.project.pous.get(&name).cloned() {
                            self.saved_pous.insert(name.clone(), pou_src);
                        }
                        self.clear_editor_selections();
                        crate::editor_symbols::clear_all_symbol_buffers();
                        self.track_history();
                        self.active_tab = WorkspaceTab::Pou(name.clone());
                        if kind == LanguageKind::St {
                            self.st_contents.insert(
                                name.clone(),
                                text_editor::Content::with_text("PROGRAM main\n  \nEND_PROGRAM\n"),
                            );
                        }
                        self.new_pou_name.clear();
                        self.recompile_runtime();
                        self.modified = self.is_dirty();
                    }
                }
                Task::none()
            }
            Message::NewPouNameChanged(name) => {
                self.new_pou_name = name;
                Task::none()
            }
            Message::NewPouLangSelected(kind) => {
                self.new_pou_lang = kind;
                Task::none()
            }
            Message::MovePouUp(pou_name) => {
                if self.project.move_pou_up(&pou_name) {
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::MovePouDown(pou_name) => {
                if self.project.move_pou_down(&pou_name) {
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::StartRenamePou(pou_name) => {
                self.renaming_pou = Some((pou_name.clone(), pou_name));
                Task::none()
            }
            Message::PouRenameInputChanged(val) => {
                if let Some((ref orig, _)) = self.renaming_pou {
                    self.renaming_pou = Some((orig.clone(), val));
                }
                Task::none()
            }
            Message::CancelRenamePou => {
                self.renaming_pou = None;
                Task::none()
            }
            Message::OpenPouContextMenu(pou_name) => {
                self.pou_context_menu = Some(pou_name);
                Task::none()
            }
            Message::ClosePouContextMenu => {
                self.pou_context_menu = None;
                self.active_submenu = None;
                Task::none()
            }
            Message::PouDragStarted(pou_name) => {
                self.active_tab = WorkspaceTab::Pou(pou_name.clone());
                self.dragging_pou = Some(pou_name);
                self.drag_hover_pou = None;
                self.pou_context_menu = None;
                self.active_submenu = None;
                Task::none()
            }
            Message::PouDragHovered(pou_name) => {
                if self.dragging_pou.is_some() {
                    self.drag_hover_pou = Some(pou_name);
                }
                Task::none()
            }
            Message::PouDragDropped => {
                if let (Some(from), Some(to)) =
                    (self.dragging_pou.take(), self.drag_hover_pou.take())
                {
                    if from != to {
                        if self.project.reorder_pou(&from, &to) {
                            self.track_history();
                            self.modified = self.project.pous != self.saved_pous;
                            self.recompile_runtime();
                        }
                    } else {
                        self.active_tab = WorkspaceTab::Pou(from);
                    }
                } else if let Some(from) = self.dragging_pou.take() {
                    self.active_tab = WorkspaceTab::Pou(from);
                }
                self.dragging_pou = None;
                self.drag_hover_pou = None;
                Task::none()
            }
            Message::PouDragCancelled => {
                self.dragging_pou = None;
                self.drag_hover_pou = None;
                Task::none()
            }
            Message::ConfirmRenamePou => {
                if let Some((orig, new_name)) = self.renaming_pou.take() {
                    let trimmed = new_name.trim();
                    if trimmed.is_empty() || trimmed == orig {
                        return ControlFlow::Break(Task::none());
                    }
                    match self.project.rename_pou(&orig, trimmed) {
                        Ok(()) => {
                            if self.active_tab == WorkspaceTab::Pou(orig.clone()) {
                                self.active_tab = WorkspaceTab::Pou(trimmed.to_string());
                            }
                            if let Some(st_c) = self.st_contents.remove(&orig) {
                                self.st_contents.insert(trimmed.to_string(), st_c);
                            }
                            if let Some(pan) = self.ld_canvas_pan.remove(&orig) {
                                self.ld_canvas_pan.insert(trimmed.to_string(), pan);
                            }
                            if let Some(zoom) = self.ld_canvas_zoom.remove(&orig) {
                                self.ld_canvas_zoom.insert(trimmed.to_string(), zoom);
                            }
                            if let Some((p, elem)) = self.sfc_selected.take() {
                                let new_p = if p == orig { trimmed.to_string() } else { p };
                                self.sfc_selected = Some((new_p, elem));
                            }
                            if let Some((p, elem)) = self.ld_selected.take() {
                                let new_p = if p == orig { trimmed.to_string() } else { p };
                                self.ld_selected = Some((new_p, elem));
                            }
                            self.saved_pous.remove(&orig);
                            if let Some(pou_src) = self.project.pous.get(trimmed).cloned() {
                                self.saved_pous.insert(trimmed.to_string(), pou_src);
                            }
                            self.track_history();
                            self.modified = self.project.pous != self.saved_pous;
                            self.recompile_runtime();
                        }
                        Err(e) => {
                            self.status_banner = format!("Rename failed: {e}");
                        }
                    }
                }
                Task::none()
            }
            Message::DeletePou(pou_name) => {
                match self.project.delete_pou(&pou_name) {
                    Ok(()) => {
                        self.clear_editor_selections();
                        crate::editor_symbols::clear_all_symbol_buffers();
                        if self.active_tab == WorkspaceTab::Pou(pou_name.clone()) {
                            if let Some(first_pou) = self.project.manifest.pous.first() {
                                self.active_tab = WorkspaceTab::Pou(first_pou.name.clone());
                            } else {
                                self.active_tab = WorkspaceTab::SymbolsAndConfig;
                            }
                        }
                        self.st_contents.remove(&pou_name);
                        self.ld_canvas_pan.remove(&pou_name);
                        self.ld_canvas_zoom.remove(&pou_name);
                        self.saved_pous.remove(&pou_name);
                        self.track_history();
                        self.modified = self.is_dirty();
                        self.recompile_runtime();
                    }
                    Err(e) => {
                        self.status_banner = format!("Delete POU failed: {e}");
                    }
                }
                Task::none()
            }
            Message::ConfirmClearPou(name) => {
                self.confirm_clear_modal = Some(name);
                Task::none()
            }
            Message::CancelClearPou => {
                self.confirm_clear_modal = None;
                Task::none()
            }
            Message::ExecuteClearPou(name) => {
                if let Some(pou) = self.project.pous.get_mut(&name) {
                    match pou {
                        PouSource::Ld(ld) => ld.rungs.clear(),
                        PouSource::Sfc(sfc) => {
                            sfc.steps.clear();
                            sfc.transitions.clear();
                        }
                        PouSource::St(st) => {
                            st.source.clear();
                            st.statements.clear();
                            if let Some(content) = self.st_contents.get_mut(&name) {
                                *content = text_editor::Content::new();
                            }
                        }
                        PouSource::Fbd(fbd) => fbd.blocks.clear(),
                    }
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                self.confirm_clear_modal = None;
                Task::none()
            }
            Message::PouFilterTextChanged(txt) => {
                self.pou_filter_text = txt;
                Task::none()
            }
            other => return ControlFlow::Continue(other),
        };
        ControlFlow::Break(task)
    }
}
