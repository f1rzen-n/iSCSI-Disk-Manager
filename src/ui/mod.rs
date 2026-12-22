mod language;
mod settings;

use crate::config::{save, AppConfig, AppPaths};
use crate::controller::Controller;
use crate::model::{AppState, DiskState, DiskStatus, NetworkStatus};
use crate::{APP_TITLE, APP_VERSION};
use eframe::egui::{self, Align2, Color32, FontId, RichText, ScrollArea, Stroke, TextStyle, Vec2};
use language::Language;
use settings::SettingsEditor;
use std::collections::VecDeque;
use std::process::Command;
use std::time::{Duration, Instant};

const DEVELOPER_NAME: &str = "f1rzen-n";
const DEVELOPER_GITHUB: &str = "https://github.com/f1rzen-n/";
const DONATION_URL: &str = "https://dalink.to/n1k225";

pub(crate) const ACCENT: Color32 = Color32::from_rgb(96, 145, 255);
const BACKGROUND: Color32 = Color32::from_rgb(11, 16, 27);
const SIDEBAR: Color32 = Color32::from_rgb(14, 21, 35);
const PANEL: Color32 = Color32::from_rgb(20, 29, 46);
const CARD: Color32 = Color32::from_rgb(24, 34, 53);
const DISK: Color32 = Color32::from_rgb(29, 40, 60);
const BORDER: Color32 = Color32::from_rgb(48, 63, 88);
const TEXT: Color32 = Color32::from_rgb(229, 234, 244);
const MUTED: Color32 = Color32::from_rgb(145, 158, 181);
const SUCCESS: Color32 = Color32::from_rgb(74, 211, 149);
const DANGER: Color32 = Color32::from_rgb(244, 103, 110);
const WARNING: Color32 = Color32::from_rgb(244, 177, 79);

pub struct IscsiApp {
    controller: Controller,
    config: AppConfig,
    paths: AppPaths,
    settings: Option<SettingsEditor>,
    confirmation: Option<Confirmation>,
    error_message: Option<String>,
    show_about: bool,
    show_support: bool,
    language: Language,
    active_tab: WorkspaceTab,
    terminal_lines: VecDeque<String>,
    terminal_log_lines_read: usize,
    terminal_last_refresh: Instant,
}

impl IscsiApp {
    pub fn new(
        creation_context: &eframe::CreationContext<'_>,
        config: AppConfig,
        paths: AppPaths,
    ) -> Self {
        configure_theme(&creation_context.egui_ctx);
        let language = Language::from_code(&config.settings.language);
        Self {
            controller: Controller::new(config.clone(), paths.clone()),
            config,
            paths,
            settings: None,
            confirmation: None,
            error_message: None,
            show_about: false,
            show_support: false,
            language,
            active_tab: WorkspaceTab::Clients,
            terminal_lines: VecDeque::new(),
            terminal_log_lines_read: 0,
            terminal_last_refresh: Instant::now(),
        }
    }

    fn set_language(&mut self, language: Language) {
        self.language = language;
        self.config.settings.language = language.code().into();
        if let Some(editor) = &mut self.settings {
            editor.set_language(language);
        }
        if let Err(error) = save(&self.paths.config, &self.config) {
            self.error_message = Some(format!("{error:#}"));
        }
    }

    fn request_recreate(&mut self, disk: DiskState, snapshot: &AppState) {
        let online = snapshot
            .computers
            .iter()
            .find(|computer| computer.ip == disk.ip)
            .is_some_and(|computer| computer.is_online == Some(true));
        let body = match (self.language, online) {
            (Language::Ru, false) => format!(
                "Диск: {}\nРодительский образ: {}\n\nТекущий разностный VHDX будет удалён.",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
            (Language::Ru, true) => format!(
                "Диск: {}\nРодительский образ: {}\n\nТекущий разностный VHDX будет удалён.\n\nКлиент сейчас в сети: принудительное пересоздание приведёт к BSoD или зависанию клиента.",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
            (Language::En, false) => format!(
                "Disk: {}\nParent image: {}\n\nThe current differencing VHDX will be deleted.",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
            (Language::En, true) => format!(
                "Disk: {}\nParent image: {}\n\nThe current differencing VHDX will be deleted.\n\nThe client is online: forced recreation will cause a BSoD or client freeze.",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
        };
        self.confirmation = Some(Confirmation {
            title: self.language.tr("recreate_title").into(),
            body,
            action: PendingAction::Recreate(disk.id),
        });
    }

    fn request_merge(&mut self, disk: DiskState, snapshot: &AppState) {
        let online_clients: Vec<String> = snapshot
            .computers
            .iter()
            .filter(|computer| {
                computer.is_online == Some(true)
                    && computer.disk_ids.iter().any(|id| {
                        snapshot
                            .disks
                            .get(*id)
                            .is_some_and(|item| item.group_name == disk.group_name)
                    })
            })
            .map(|computer| format!("- {} ({})", computer.name, computer.ip))
            .collect();
        let warning = match (self.language, online_clients.is_empty()) {
            (_, true) => String::new(),
            (Language::Ru, false) => format!(
                "\n\nКлиенты группы в сети:\n{}\nПродолжение приведёт к BSoD или зависанию этих клиентов.",
                online_clients.join("\n")
            ),
            (Language::En, false) => format!(
                "\n\nGroup clients online:\n{}\nContinuing will cause a BSoD or freeze on these clients.",
                online_clients.join("\n")
            ),
        };
        let body = match self.language {
            Language::Ru => format!(
                "Источник: {}\nРодительский образ: {}\n\nВсе разностные диски группы будут отсоединены и пересозданы. Действие необратимо.{warning}",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
            Language::En => format!(
                "Source: {}\nParent image: {}\n\nAll differencing disks in the group will be detached and recreated. This action is irreversible.{warning}",
                disk.vhdx_path.display(),
                disk.parent_image_path.display()
            ),
        };
        self.confirmation = Some(Confirmation {
            title: format!("{} '{}'", self.language.tr("merge_title"), disk.group_name),
            body,
            action: PendingAction::Merge(disk.id),
        });
    }

    fn restart(&mut self, context: &egui::Context) {
        if self.controller.is_busy() {
            self.error_message = Some(self.language.tr("busy_restart").into());
            return;
        }
        match std::env::current_exe()
            .map_err(anyhow::Error::from)
            .and_then(|executable| {
                Command::new(executable)
                    .args(std::env::args_os().skip(1))
                    .current_dir(&self.paths.data_dir)
                    .spawn()
                    .map_err(anyhow::Error::from)
            }) {
            Ok(_) => {
                self.controller.shutdown();
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                self.error_message =
                    Some(format!("{}: {error:#}", self.language.tr("restart_failed")));
            }
        }
    }

    fn show_sidebar(&mut self, root: &mut egui::Ui) {
        let context = root.ctx().clone();
        let language = self.language;
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(196.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::default()
                    .fill(SIDEBAR)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(root, |ui| {
                ui.label(RichText::new("iSCSI").size(25.0).strong().color(ACCENT));
                ui.label(RichText::new("DISK MANAGER · WS").size(10.0).strong().color(MUTED));
                ui.add_space(4.0);
                version_badge(ui, language);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if themed_button(ui, "RU", if language == Language::Ru { ButtonTone::Primary } else { ButtonTone::Secondary }).clicked() {
                        self.set_language(Language::Ru);
                    }
                    if themed_button(ui, "EN", if language == Language::En { ButtonTone::Primary } else { ButtonTone::Secondary }).clicked() {
                        self.set_language(Language::En);
                    }
                });
                ui.add_space(12.0);
                ui.label(RichText::new(language.tr("management")).size(10.0).strong().color(MUTED));
                ui.add_space(4.0);
                if themed_button(ui, language.tr("recreate_ready"), ButtonTone::Primary).clicked() {
                    let ids = self.controller.ready_disk_ids();
                    if ids.is_empty() {
                        self.error_message = Some(language.tr("no_ready_disks").into());
                    } else {
                        let body = match language {
                            Language::Ru => format!(
                                "Будет пересоздано дисков: {}.\n\nТекущие разностные VHDX будут удалены.",
                                ids.len()
                            ),
                            Language::En => format!(
                                "Disks to recreate: {}.\n\nCurrent differencing VHDX files will be deleted.",
                                ids.len()
                            ),
                        };
                        self.confirmation = Some(Confirmation {
                            title: language.tr("mass_recreate_title").into(),
                            body,
                            action: PendingAction::RecreateMany(ids),
                        });
                    }
                }
                ui.add_space(4.0);
                if themed_button(ui, language.tr("settings"), ButtonTone::Secondary).clicked()
                    && self.settings.is_none()
                {
                    self.settings = Some(SettingsEditor::new(self.config.clone(), language));
                }
                if themed_button(ui, language.tr("restart"), ButtonTone::Secondary).clicked() {
                    self.confirmation = Some(Confirmation {
                        title: language.tr("restart_title").into(),
                        body: language.tr("restart_body").into(),
                        action: PendingAction::Restart,
                    });
                }
                if themed_button(ui, language.tr("terminal"), ButtonTone::Secondary).clicked() {
                    self.active_tab = if self.active_tab == WorkspaceTab::Log {
                        WorkspaceTab::Clients
                    } else {
                        WorkspaceTab::Log
                    };
                    self.terminal_last_refresh = Instant::now() - Duration::from_secs(1);
                }
                ui.add_space(12.0);
                ui.label(RichText::new(language.tr("application")).size(10.0).strong().color(MUTED));
                ui.add_space(4.0);
                if themed_button(ui, language.tr("about"), ButtonTone::Ghost).clicked() {
                    self.show_about = true;
                }
                if themed_button(ui, language.tr("support_project"), ButtonTone::Ghost).clicked() {
                    self.show_support = true;
                }

                let height = ui.available_height();
                if height > 48.0 {
                    ui.add_space(height - 48.0);
                }
                ui.separator();
                ui.add_space(4.0);
                if themed_button(ui, language.tr("exit"), ButtonTone::Danger).clicked() {
                    if self.controller.is_busy() {
                        self.error_message = Some(language.tr("busy_exit").into());
                    } else {
                        self.controller.shutdown();
                        context.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
    }

    fn show_status_bar(&mut self, root: &mut egui::Ui) {
        let language = self.language;
        egui::Panel::bottom("status_bar")
            .show_separator_line(false)
            .frame(
                egui::Frame::default()
                    .fill(SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(16, 7)),
            )
            .show(root, |ui| {
                let snapshot = self.controller.snapshot();
                ui.horizontal(|ui| {
                    let (color, text) = if self.controller.is_busy() {
                        (ACCENT, language.tr("operation_active"))
                    } else {
                        (SUCCESS, language.tr("monitoring_active"))
                    };
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter_at(dot_rect)
                        .circle_filled(dot_rect.center(), 4.0, color);
                    ui.label(RichText::new(text).color(TEXT).strong());
                    ui.separator();
                    ui.label(
                        RichText::new(language.status_text(&snapshot.status_bar))
                            .color(MUTED)
                            .size(11.0),
                    );
                });
            });
    }

    fn refresh_terminal_log(&mut self) {
        if self.terminal_last_refresh.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.terminal_last_refresh = Instant::now();
        let Ok(text) = std::fs::read_to_string(&self.paths.log) else {
            return;
        };
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() < self.terminal_log_lines_read {
            self.terminal_log_lines_read = 0;
            self.terminal_lines.clear();
        }
        for line in lines.iter().skip(self.terminal_log_lines_read) {
            self.terminal_lines.push_back((*line).to_owned());
        }
        self.terminal_log_lines_read = lines.len();
        while self.terminal_lines.len() > 300 {
            self.terminal_lines.pop_front();
        }
    }

    fn show_log_view(&mut self, ui: &mut egui::Ui) {
        self.refresh_terminal_log();
        let language = self.language;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(language.tr("terminal"))
                        .size(23.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    RichText::new(language.tr("terminal_hint"))
                        .size(12.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if themed_button(ui, language.tr("back_to_clients"), ButtonTone::Primary).clicked()
                {
                    self.active_tab = WorkspaceTab::Clients;
                }
                if themed_button(ui, language.tr("copy_log"), ButtonTone::Secondary).clicked() {
                    let text = self
                        .terminal_lines
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(text);
                    self.controller.set_status(language.tr("log_copied"));
                }
                if themed_button(ui, language.tr("clear"), ButtonTone::Secondary).clicked() {
                    self.terminal_lines.clear();
                    if let Ok(text) = std::fs::read_to_string(&self.paths.log) {
                        self.terminal_log_lines_read = text.lines().count();
                    }
                }
            });
        });
        ui.add_space(12.0);
        card_frame().show(ui, |ui| {
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.terminal_lines.is_empty() {
                        ui.label(RichText::new(language.tr("log_empty")).color(MUTED));
                    } else {
                        for line in &self.terminal_lines {
                            ui.label(RichText::new(line).monospace().size(12.0).color(MUTED));
                        }
                    }
                });
        });
    }

    fn show_computers(&mut self, root: &mut egui::Ui) {
        let snapshot = self.controller.snapshot();
        let language = self.language;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(BACKGROUND)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    if themed_button(
                        ui,
                        language.tr("clients_disks"),
                        if self.active_tab == WorkspaceTab::Clients {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Ghost
                        },
                    )
                    .clicked()
                    {
                        self.active_tab = WorkspaceTab::Clients;
                    }
                    if themed_button(
                        ui,
                        language.tr("terminal"),
                        if self.active_tab == WorkspaceTab::Log {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Ghost
                        },
                    )
                    .clicked()
                    {
                        self.active_tab = WorkspaceTab::Log;
                        self.terminal_last_refresh = Instant::now() - Duration::from_secs(1);
                    }
                });
                ui.add_space(12.0);
                if self.active_tab == WorkspaceTab::Log {
                    self.show_log_view(ui);
                    return;
                }
                ui.label(
                    RichText::new(language.tr("clients_disks"))
                        .size(23.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    RichText::new(language.tr("infrastructure_subtitle"))
                        .color(MUTED)
                        .size(12.0),
                );
                ui.add_space(12.0);
                show_summary(ui, &snapshot, language);
                ui.add_space(12.0);
                ui.label(
                    RichText::new(language.tr("clients"))
                        .size(10.0)
                        .strong()
                        .color(MUTED),
                );
                ui.add_space(4.0);

                if snapshot.computers.is_empty() {
                    show_empty_state(ui, language);
                    return;
                }
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for computer in &snapshot.computers {
                            card_frame().show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&computer.name)
                                            .size(16.0)
                                            .strong()
                                            .color(TEXT),
                                    );
                                    ui.label(RichText::new(&computer.ip).color(MUTED).size(12.0));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| status_badge(ui, computer.net_status, language),
                                    );
                                });
                                ui.add_space(8.0);
                                for id in &computer.disk_ids {
                                    if let Some(disk) = snapshot.disks.get(*id) {
                                        self.show_disk(ui, disk, &snapshot);
                                    }
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });
            });
    }

    fn show_disk(&mut self, ui: &mut egui::Ui, disk: &DiskState, snapshot: &AppState) {
        let busy = disk.status == DiskStatus::Updating;
        let language = self.language;
        egui::Frame::default()
            .fill(DISK)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(
                            disk.vhdx_path
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or("VHDX"),
                        )
                        .size(15.0)
                        .strong()
                        .color(TEXT),
                    );
                    ui.label(RichText::new(&disk.group_name).size(11.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        disk_status_badge(ui, disk.status, language);
                        ui.label(
                            RichText::new(language.disk_size(&disk.size))
                                .monospace()
                                .color(MUTED),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(language.disk_info(&disk.info))
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                RichText::new(language.tr("recreate"))
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(ACCENT)
                            .min_size(Vec2::new(108.0, 28.0)),
                        )
                        .clicked()
                    {
                        self.request_recreate(disk.clone(), snapshot);
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new(language.tr("merge")).color(WARNING))
                                .fill(Color32::from_rgb(58, 45, 32))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(105, 78, 42)))
                                .min_size(Vec2::new(88.0, 28.0)),
                        )
                        .clicked()
                    {
                        self.request_merge(disk.clone(), snapshot);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut autoupdate = disk.autoupdate;
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Checkbox::new(
                                    &mut autoupdate,
                                    RichText::new(language.tr("automatic")).color(TEXT),
                                ),
                            )
                            .changed()
                        {
                            if let Err(error) = self.controller.toggle_autoupdate(disk.id) {
                                self.error_message = Some(format!("{error:#}"));
                            }
                        }
                    });
                });
            });
    }

    fn show_confirmation(&mut self, context: &egui::Context) {
        let language = self.language;
        let Some(confirmation) = &self.confirmation else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        egui::Window::new(RichText::new(&confirmation.title).size(16.0).strong())
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .frame(modal_frame())
            .show(context, |ui| {
                ui.set_max_width(480.0);
                ui.label(
                    RichText::new(&confirmation.title)
                        .size(16.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.add_space(8.0);
                ui.label(RichText::new(&confirmation.body).size(13.0).color(TEXT));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if themed_button(ui, language.tr("confirm"), ButtonTone::Primary).clicked() {
                        accept = true;
                    }
                    if themed_button(ui, language.tr("cancel"), ButtonTone::Ghost).clicked() {
                        cancel = true;
                    }
                });
            });
        if accept {
            let action = self
                .confirmation
                .take()
                .map(|confirmation| confirmation.action);
            match action {
                Some(PendingAction::Recreate(id)) => {
                    self.controller.start_recreate(id, true);
                }
                Some(PendingAction::RecreateMany(ids)) => {
                    self.controller.start_recreate_many(ids, true);
                }
                Some(PendingAction::Merge(id)) => {
                    self.controller.start_merge(id);
                }
                Some(PendingAction::Restart) => self.restart(context),
                None => {}
            }
        } else if cancel {
            self.confirmation = None;
        }
    }

    fn show_settings(&mut self, context: &egui::Context) {
        let mut close = false;
        let mut save_and_restart = false;
        if let Some(editor) = &mut self.settings {
            match editor.show(context) {
                settings::SettingsOutcome::Open => {}
                settings::SettingsOutcome::Close => close = true,
                settings::SettingsOutcome::Save(mut config) => {
                    config.settings.language = self.language.code().into();
                    match save(&self.paths.config, &config) {
                        Ok(()) => {
                            self.config = config;
                            save_and_restart = true;
                        }
                        Err(error) => self.error_message = Some(format!("{error:#}")),
                    }
                }
            }
        }
        if close || save_and_restart {
            self.settings = None;
        }
        if save_and_restart {
            self.restart(context);
        }
    }

    fn show_about(&mut self, context: &egui::Context) {
        if !self.show_about {
            return;
        }
        let language = self.language;
        let mut close = false;
        egui::Window::new(RichText::new(language.tr("about")).size(17.0).strong())
            .open(&mut self.show_about)
            .title_bar(false)
            .default_size([500.0, 500.0])
            .frame(modal_frame())
            .show(context, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.label(RichText::new(APP_TITLE).size(22.0).strong().color(TEXT));
                    ui.label(
                        RichText::new(language.tr("windows_server"))
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(4.0);
                    version_badge(ui, language);
                    ui.label(
                        RichText::new(format!("{}: {DEVELOPER_NAME}", language.tr("developer")))
                            .color(MUTED),
                    );
                    if themed_button(ui, language.tr("open_github"), ButtonTone::Ghost).clicked() {
                        context.open_url(egui::OpenUrl::new_tab(DEVELOPER_GITHUB));
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(language.tr("app_description"))
                            .size(14.0)
                            .color(TEXT),
                    );
                    ui.add_space(12.0);
                    section_title(ui, language.tr("capabilities"));
                    for key in [
                        "feature_monitoring",
                        "feature_recreate",
                        "feature_merge",
                        "feature_edit",
                    ] {
                        info_row(ui, language.tr(key));
                    }
                    ui.add_space(10.0);
                    section_title(ui, language.tr("system_requirements"));
                    for key in ["req_server", "req_modules", "req_admin", "req_iscsi"] {
                        info_row(ui, language.tr(key));
                    }
                    ui.add_space(12.0);
                    if themed_button(ui, language.tr("close"), ButtonTone::Secondary).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.show_about = false;
        }
    }

    fn show_support(&mut self, context: &egui::Context) {
        if !self.show_support {
            return;
        }
        let language = self.language;
        let mut close = false;
        egui::Window::new(
            RichText::new(language.tr("support_title"))
                .size(17.0)
                .strong(),
        )
        .open(&mut self.show_support)
        .title_bar(false)
        .default_size([480.0, 500.0])
        .frame(modal_frame())
        .show(context, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(
                    RichText::new(language.tr("support_heading"))
                        .size(20.0)
                        .strong()
                        .color(TEXT),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(language.tr("donation_notice"))
                        .size(14.0)
                        .color(WARNING),
                );
                ui.add_space(12.0);
                if themed_button(ui, language.tr("open_donation"), ButtonTone::Primary).clicked() {
                    context.open_url(egui::OpenUrl::new_tab(DONATION_URL));
                }
                if themed_button(ui, language.tr("open_github"), ButtonTone::Secondary).clicked() {
                    context.open_url(egui::OpenUrl::new_tab(DEVELOPER_GITHUB));
                }
                ui.add_space(10.0);
                section_title(ui, language.tr("qr_donation"));
                draw_qr(ui, DONATION_URL);
                ui.add_space(12.0);
                ui.label(RichText::new(language.tr("donation_comment")).color(MUTED));
                ui.add_space(12.0);
                if themed_button(ui, language.tr("close"), ButtonTone::Secondary).clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.show_support = false;
        }
    }

    fn show_error(&mut self, context: &egui::Context) {
        if self.error_message.is_none() {
            return;
        }
        let language = self.language;
        let mut close = false;
        egui::Window::new(RichText::new(language.tr("message")).size(16.0).strong())
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .frame(modal_frame())
            .show(context, |ui| {
                ui.set_max_width(480.0);
                ui.label(
                    RichText::new(self.error_message.as_deref().unwrap_or_default())
                        .size(14.0)
                        .color(TEXT),
                );
                ui.add_space(12.0);
                if themed_button(ui, language.tr("close"), ButtonTone::Secondary).clicked() {
                    close = true;
                }
            });
        if close {
            self.error_message = None;
        }
    }
}

impl eframe::App for IscsiApp {
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        if context.input(|input| input.viewport().close_requested()) && self.controller.is_busy() {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.controller.set_status(self.language.tr("busy_exit"));
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = root.ctx().clone();
        self.show_sidebar(root);
        self.show_status_bar(root);
        self.show_computers(root);
        self.show_settings(&context);
        self.show_about(&context);
        self.show_support(&context);
        self.show_confirmation(&context);
        self.show_error(&context);
        context.request_repaint_after(Duration::from_millis(100));
    }
}

impl Drop for IscsiApp {
    fn drop(&mut self) {
        self.controller.shutdown();
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum WorkspaceTab {
    Clients,
    Log,
}

struct Confirmation {
    title: String,
    body: String,
    action: PendingAction,
}

enum PendingAction {
    Recreate(usize),
    RecreateMany(Vec<usize>),
    Merge(usize),
    Restart,
}

#[derive(Clone, Copy)]
pub(crate) enum ButtonTone {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub(crate) fn themed_button(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    tone: ButtonTone,
) -> egui::Response {
    let (fill, stroke, text_color) = match tone {
        ButtonTone::Primary => (ACCENT, Stroke::NONE, Color32::WHITE),
        ButtonTone::Secondary => (
            Color32::from_rgb(37, 50, 75),
            Stroke::new(1.0, BORDER),
            TEXT,
        ),
        ButtonTone::Ghost => (Color32::TRANSPARENT, Stroke::NONE, MUTED),
        ButtonTone::Danger => (
            Color32::from_rgb(66, 35, 44),
            Stroke::new(1.0, Color32::from_rgb(112, 54, 63)),
            DANGER,
        ),
    };
    let text = text.into();
    let width = (text.chars().count() as f32 * 7.2 + 24.0).clamp(38.0, 190.0);
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(text_color))
            .fill(fill)
            .stroke(stroke)
            .min_size(Vec2::new(width, 32.0)),
    )
}

fn configure_theme(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    let mut style = (*context.style_of(egui::Theme::Dark)).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BACKGROUND;
    style.visuals.window_fill = PANEL;
    style.visuals.window_stroke = Stroke::new(1.0, BORDER);
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.widgets.inactive.bg_fill = CARD;
    style.visuals.widgets.inactive.weak_bg_fill = CARD;
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 64, 92);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 64, 92);
    style.visuals.widgets.active.bg_fill = ACCENT;
    style.visuals.widgets.active.weak_bg_fill = ACCENT;
    style.spacing.item_spacing = Vec2::new(7.0, 7.0);
    style.spacing.button_padding = Vec2::new(8.0, 5.0);
    style.spacing.scroll.bar_width = 7.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(21.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.0));
    context.set_style_of(egui::Theme::Dark, style);
}

fn card_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
}

fn modal_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
}

fn show_summary(ui: &mut egui::Ui, snapshot: &AppState, language: Language) {
    let online = snapshot
        .computers
        .iter()
        .filter(|computer| computer.net_status == NetworkStatus::Online)
        .count();
    let offline = snapshot
        .computers
        .iter()
        .filter(|computer| computer.net_status == NetworkStatus::Offline)
        .count();
    let ready = snapshot
        .disks
        .iter()
        .filter(|disk| disk.status == DiskStatus::Ready)
        .count();
    ui.columns(4, |columns| {
        summary_card(
            &mut columns[0],
            language.tr("clients"),
            snapshot.computers.len(),
            TEXT,
        );
        summary_card(&mut columns[1], language.tr("online"), online, SUCCESS);
        summary_card(&mut columns[2], language.tr("offline"), offline, DANGER);
        summary_card(&mut columns[3], language.tr("ready_disks"), ready, ACCENT);
    });
}

fn summary_card(ui: &mut egui::Ui, title: &str, value: usize, color: Color32) {
    egui::Frame::default()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(10.0).strong().color(MUTED));
            ui.label(
                RichText::new(value.to_string())
                    .size(22.0)
                    .strong()
                    .color(color),
            );
        });
}

fn show_empty_state(ui: &mut egui::Ui, language: Language) {
    let height = ui.available_height();
    ui.add_space((height / 2.0 - 80.0).max(16.0));
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(language.tr("no_clients"))
                .size(21.0)
                .strong()
                .color(TEXT),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(language.tr("no_clients_hint"))
                .size(14.0)
                .color(MUTED),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new(language.tr("settings"))
                .size(13.0)
                .strong()
                .color(ACCENT),
        );
    });
}

fn version_badge(ui: &mut egui::Ui, language: Language) {
    egui::Frame::default()
        .fill(Color32::from_rgb(30, 43, 67))
        .corner_radius(5)
        .inner_margin(egui::Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{} {APP_VERSION}", language.tr("version")))
                    .size(10.0)
                    .strong()
                    .color(ACCENT),
            );
        });
}

fn status_badge(ui: &mut egui::Ui, status: NetworkStatus, language: Language) {
    let color = network_color(status);
    let fill = match status {
        NetworkStatus::Online => Color32::from_rgb(26, 61, 52),
        NetworkStatus::Offline => Color32::from_rgb(66, 35, 44),
        NetworkStatus::Checking => Color32::from_rgb(65, 52, 31),
        NetworkStatus::Error => Color32::from_rgb(66, 35, 44),
        NetworkStatus::Unknown => CARD,
    };
    egui::Frame::default()
        .fill(fill)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(language.network_status(status))
                    .size(11.0)
                    .strong()
                    .color(color),
            );
        });
}

fn disk_status_badge(ui: &mut egui::Ui, status: DiskStatus, language: Language) {
    ui.label(
        RichText::new(language.disk_status(status))
            .size(11.0)
            .strong()
            .color(disk_color(status)),
    );
}

fn network_color(status: NetworkStatus) -> Color32 {
    match status {
        NetworkStatus::Online => SUCCESS,
        NetworkStatus::Offline => DANGER,
        NetworkStatus::Checking => WARNING,
        NetworkStatus::Error => DANGER,
        NetworkStatus::Unknown => MUTED,
    }
}

fn disk_color(status: DiskStatus) -> Color32 {
    match status {
        DiskStatus::InUse => SUCCESS,
        DiskStatus::Ready => MUTED,
        DiskStatus::Updating => ACCENT,
        DiskStatus::Error => DANGER,
        DiskStatus::Unknown => MUTED,
    }
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(14.0).strong().color(ACCENT));
    ui.add_space(4.0);
}

fn info_row(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(ACCENT, "•");
        ui.label(RichText::new(text).size(13.0).color(TEXT));
    });
}

fn draw_qr(ui: &mut egui::Ui, value: &str) {
    match qrcode::QrCode::new(value.as_bytes()) {
        Ok(code) => {
            let colors = code.to_colors();
            let module_count = code.width();
            let quiet_zone = 4;
            let total = module_count + quiet_zone * 2;
            let side = 180.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::WHITE);
            let module_size = side / total as f32;
            for y in 0..module_count {
                for x in 0..module_count {
                    if colors[y * module_count + x] == qrcode::Color::Dark {
                        let min = egui::pos2(
                            rect.left() + (x + quiet_zone) as f32 * module_size,
                            rect.top() + (y + quiet_zone) as f32 * module_size,
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_size(min, Vec2::splat(module_size.ceil())),
                            0.0,
                            Color32::BLACK,
                        );
                    }
                }
            }
        }
        Err(error) => {
            ui.colored_label(DANGER, format!("QR error: {error}"));
        }
    }
}
