use super::language::Language;
use super::{modal_frame, themed_button, ButtonTone, ACCENT, BORDER, CARD, MUTED, TEXT};
use crate::config::{validate, AppConfig, ClientConfig, DiskGroup};
use eframe::egui::{self, Color32, RichText, ScrollArea, Stroke, Vec2};
use std::path::PathBuf;

pub enum SettingsOutcome {
    Open,
    Close,
    Save(AppConfig),
}

pub struct SettingsEditor {
    config: AppConfig,
    error: Option<String>,
    language: Language,
}

impl SettingsEditor {
    pub fn new(config: AppConfig, language: Language) -> Self {
        Self {
            config,
            error: None,
            language,
        }
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    pub fn show(&mut self, context: &egui::Context) -> SettingsOutcome {
        let mut outcome = SettingsOutcome::Open;
        let mut window_open = true;
        let language = self.language;
        egui::Window::new(RichText::new(language.tr("settings")).size(17.0).strong())
            .open(&mut window_open)
            .title_bar(false)
            .default_size([900.0, 620.0])
            .min_size([760.0, 460.0])
            .frame(modal_frame())
            .show(context, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(language.tr("configuration"))
                            .size(22.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.label(
                        RichText::new(language.tr("configuration_subtitle"))
                            .size(12.0)
                            .color(MUTED),
                    );
                });
                ui.add_space(10.0);

                egui::Panel::bottom("settings_actions")
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::default()
                            .fill(super::PANEL)
                            .inner_margin(egui::Margin::symmetric(0, 6)),
                    )
                    .show(ui, |ui| {
                        if let Some(error) = &self.error {
                            ui.colored_label(Color32::LIGHT_RED, error);
                            ui.add_space(4.0);
                        }
                        ui.horizontal(|ui| {
                            if themed_button(ui, language.tr("save_restart"), ButtonTone::Primary)
                                .clicked()
                            {
                                self.config.normalize();
                                match validate(&self.config) {
                                    Ok(()) => outcome = SettingsOutcome::Save(self.config.clone()),
                                    Err(error) => self.error = Some(format!("{error:#}")),
                                }
                            }
                            if themed_button(
                                ui,
                                language.tr("close_no_save"),
                                ButtonTone::Secondary,
                            )
                            .clicked()
                            {
                                outcome = SettingsOutcome::Close;
                            }
                        });
                    });

                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        section_frame().show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            section_title(
                                ui,
                                language.tr("monitoring"),
                                language.tr("monitoring_subtitle"),
                            );
                            egui::Grid::new("monitor_settings")
                                .num_columns(2)
                                .spacing([16.0, 8.0])
                                .show(ui, |ui| {
                                    ui.label(language.tr("ping_interval"));
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut self.config.settings.ping_interval_seconds,
                                        )
                                        .range(1..=86_400)
                                        .suffix(language.tr("seconds_short")),
                                    );
                                    ui.end_row();
                                    ui.label(language.tr("ping_threshold"));
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut self.config.settings.ping_failure_threshold,
                                        )
                                        .range(1..=1_000)
                                        .suffix(language.tr("attempts_short")),
                                    );
                                    ui.end_row();
                                    ui.label(language.tr("size_interval"));
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut self
                                                .config
                                                .settings
                                                .disk_size_update_interval_seconds,
                                        )
                                        .range(1..=86_400)
                                        .suffix(language.tr("seconds_short")),
                                    );
                                    ui.end_row();
                                });
                        });
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(language.tr("groups_vhdx"))
                                        .size(17.0)
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.label(
                                    RichText::new(language.tr("groups_subtitle"))
                                        .size(12.0)
                                        .color(MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if themed_button(
                                        ui,
                                        language.tr("add_group"),
                                        ButtonTone::Primary,
                                    )
                                    .clicked()
                                    {
                                        let number = self.config.disk_groups.len() + 1;
                                        self.config.disk_groups.push(DiskGroup {
                                            group_name: format!("Group_{number}"),
                                            parent_image_path: PathBuf::from(r"R:\New_Parent.vhdx"),
                                            clients: vec![default_client()],
                                        });
                                    }
                                },
                            );
                        });
                        ui.add_space(8.0);

                        if self.config.disk_groups.is_empty() {
                            section_frame().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(language.tr("no_groups"))
                                            .size(15.0)
                                            .color(MUTED),
                                    );
                                    ui.add_space(8.0);
                                });
                            });
                        }

                        let mut remove_group = None;
                        for (group_index, group) in self.config.disk_groups.iter_mut().enumerate() {
                            section_frame().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {:02}",
                                            language.tr("group"),
                                            group_index + 1
                                        ))
                                        .size(11.0)
                                        .strong()
                                        .color(ACCENT),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if themed_button(
                                                ui,
                                                language.tr("delete_group"),
                                                ButtonTone::Danger,
                                            )
                                            .clicked()
                                            {
                                                remove_group = Some(group_index);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(8.0);
                                egui::Grid::new(("group_settings", group_index))
                                    .num_columns(3)
                                    .spacing([10.0, 8.0])
                                    .show(ui, |ui| {
                                        ui.label(language.tr("name"));
                                        text_input(ui, &mut group.group_name, 220.0);
                                        ui.end_row();
                                        ui.label(language.tr("parent_vhdx"));
                                        path_editor(ui, &mut group.parent_image_path, 360.0);
                                        if themed_button(
                                            ui,
                                            language.tr("browse"),
                                            ButtonTone::Secondary,
                                        )
                                        .clicked()
                                        {
                                            if let Some(path) = browse_vhdx() {
                                                group.parent_image_path = path;
                                            }
                                        }
                                        ui.end_row();
                                    });
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(language.tr("clients"))
                                        .size(14.0)
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.add_space(4.0);

                                egui::Grid::new(("clients", group_index))
                                    .num_columns(6)
                                    .spacing([6.0, 8.0])
                                    .show(ui, |ui| {
                                        for title in [
                                            language.tr("client_name"),
                                            language.tr("ip_address"),
                                            language.tr("iscsi_target"),
                                            language.tr("vhdx_file"),
                                            "",
                                            "",
                                        ] {
                                            ui.label(
                                                RichText::new(title)
                                                    .size(10.0)
                                                    .strong()
                                                    .color(MUTED),
                                            );
                                        }
                                        ui.end_row();
                                        let mut remove_client = None;
                                        for (client_index, client) in
                                            group.clients.iter_mut().enumerate()
                                        {
                                            text_input(ui, &mut client.name, 120.0);
                                            text_input(ui, &mut client.client_ip, 115.0);
                                            text_input(ui, &mut client.target_name, 120.0);
                                            path_editor(ui, &mut client.vhdx_path, 240.0);
                                            if themed_button(ui, "…", ButtonTone::Secondary)
                                                .on_hover_text(language.tr("choose_vhdx"))
                                                .clicked()
                                            {
                                                if let Some(path) = browse_vhdx() {
                                                    client.vhdx_path = path;
                                                }
                                            }
                                            if themed_button(ui, "×", ButtonTone::Danger)
                                                .on_hover_text(language.tr("delete_client"))
                                                .clicked()
                                            {
                                                remove_client = Some(client_index);
                                            }
                                            ui.end_row();
                                        }
                                        if let Some(index) = remove_client {
                                            group.clients.remove(index);
                                        }
                                    });
                                ui.add_space(6.0);
                                if themed_button(
                                    ui,
                                    language.tr("add_client"),
                                    ButtonTone::Secondary,
                                )
                                .clicked()
                                {
                                    group.clients.push(default_client());
                                }
                            });
                            ui.add_space(10.0);
                        }
                        if let Some(index) = remove_group {
                            self.config.disk_groups.remove(index);
                        }
                    });
            });
        if !window_open && matches!(outcome, SettingsOutcome::Open) {
            SettingsOutcome::Close
        } else {
            outcome
        }
    }
}

fn section_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
}

fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(17.0).strong().color(TEXT));
    ui.label(RichText::new(subtitle).size(11.0).color(MUTED));
    ui.add_space(8.0);
}

fn text_input(ui: &mut egui::Ui, value: &mut String, width: f32) {
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(width)
            .min_size(Vec2::new(width, 32.0))
            .background_color(super::PANEL)
            .margin(Vec2::new(8.0, 6.0)),
    );
}

fn path_editor(ui: &mut egui::Ui, path: &mut PathBuf, width: f32) {
    let mut value = path.to_string_lossy().into_owned();
    if ui
        .add(
            egui::TextEdit::singleline(&mut value)
                .desired_width(width)
                .min_size(Vec2::new(width, 32.0))
                .background_color(super::PANEL)
                .margin(Vec2::new(8.0, 6.0)),
        )
        .changed()
    {
        *path = PathBuf::from(value);
    }
}

fn browse_vhdx() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("VHDX files", &["vhdx"])
        .add_filter("All files", &["*"])
        .pick_file()
}

fn default_client() -> ClientConfig {
    ClientConfig {
        name: "NewClient".into(),
        client_ip: "192.168.0.100".into(),
        target_name: "NewTarget".into(),
        vhdx_path: PathBuf::from(r"Z:\NewClient.vhdx"),
    }
}
