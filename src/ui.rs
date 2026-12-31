//! Graphical interface: entry list and the form to add new ones.

use std::io;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Layout, RichText};

use crate::command::{SUPPORTED_EXTENSIONS, build_command};
use crate::startup::{self, Entry};
use crate::widgets::{self, ACCENT, DANGER};

#[derive(Default)]
struct NewEntry {
    path: PathBuf,
    name: String,
    arguments: String,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum StatusFilter {
    #[default]
    All,
    Enabled,
    Disabled,
}

impl StatusFilter {
    /// `search` must be lowercase.
    fn matches(self, entry: &Entry, search: &str) -> bool {
        let status = match self {
            Self::All => true,
            Self::Enabled => entry.enabled,
            Self::Disabled => !entry.enabled,
        };
        status
            && (entry.name.to_lowercase().contains(search)
                || entry.command.to_lowercase().contains(search))
    }
}

enum Action {
    Toggle(Entry, bool),
    AskRemoval(Entry),
}

#[derive(Default)]
pub struct BootDeckApp {
    entries: Vec<Entry>,
    search: String,
    status: StatusFilter,
    new_entry: Option<NewEntry>,
    pending_removal: Option<Entry>,
    error: Option<String>,
}

impl BootDeckApp {
    pub fn new() -> Self {
        let mut app = Self::default();
        app.reload();
        app
    }

    fn reload(&mut self) {
        match startup::list() {
            Ok(entries) => self.entries = entries,
            Err(error) => self.error = Some(describe(&error)),
        }
    }

    /// Shows the error, if any, and reads the real system state again.
    fn finish(&mut self, result: io::Result<()>) {
        self.error = result.err().map(|error| describe(&error));
        self.reload();
    }

    fn pick_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Programs and scripts", SUPPORTED_EXTENSIONS)
            .pick_file()
        {
            self.start_adding(path);
        }
    }

    /// Opens the add form if the file is of a runnable type.
    fn start_adding(&mut self, path: PathBuf) {
        if let Err(error) = build_command(Path::new(&path), "") {
            self.error = Some(error);
            return;
        }
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.error = None;
        self.new_entry = Some(NewEntry {
            path,
            name,
            arguments: String::new(),
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let enabled = self.entries.iter().filter(|entry| entry.enabled).count();
        let total = self.entries.len();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading("Startup programs");
                ui.weak(format!("{enabled} of {total} start with Windows"));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::filled_button(ui, "➕ Add", ACCENT).clicked() {
                    self.pick_file();
                }
                if ui.button("🔄 Refresh").clicked() {
                    self.error = None;
                    self.reload();
                }
            });
        });

        ui.horizontal(|ui| {
            for (status, label) in [
                (StatusFilter::All, "All"),
                (StatusFilter::Enabled, "Enabled"),
                (StatusFilter::Disabled, "Disabled"),
            ] {
                ui.selectable_value(&mut self.status, status, label);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("🔍 Search by name or command")
                    .desired_width(f32::INFINITY),
            );
        });
    }

    fn error_banner(&mut self, ui: &mut egui::Ui) {
        let Some(error) = &self.error else {
            return;
        };
        let mut dismissed = false;
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(1.0, DANGER))
            .corner_radius(8)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        dismissed = ui.button("Dismiss").clicked();
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let text = RichText::new(error).color(ui.visuals().error_fg_color);
                            ui.add(egui::Label::new(text).wrap());
                        });
                    });
                });
            });
        if dismissed {
            self.error = None;
        }
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let search = self.search.to_lowercase();
        let visible: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| self.status.matches(entry, &search))
            .collect();
        let mut action = None;

        if visible.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.weak(if self.entries.is_empty() {
                    "No startup programs.\nAdd one or drag a file here."
                } else {
                    "No program matches the filter."
                });
            });
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    for (index, entry) in visible.into_iter().enumerate() {
                        ui.push_id(index, |ui| card(ui, entry, &mut action));
                    }
                });
        }

        match action {
            Some(Action::Toggle(entry, enabled)) => {
                self.finish(startup::set_enabled(&entry, enabled));
            }
            Some(Action::AskRemoval(entry)) => self.pending_removal = Some(entry),
            None => {}
        }
    }

    /// Lets the user add an entry by dropping a file on the window.
    fn handle_drop(&mut self, ui: &egui::Ui) {
        let dropped = ui.input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        });
        if let Some(path) = dropped {
            self.start_adding(path);
        }

        if ui.input(|input| !input.raw.hovered_files.is_empty()) {
            egui::Modal::new(egui::Id::unique("drop")).show(ui.ctx(), |ui| {
                ui.heading("Drop the file to add it to startup");
            });
        }
    }

    fn add_dialog(&mut self, ctx: &egui::Context) {
        let Some(new_entry) = &mut self.new_entry else {
            return;
        };
        let mut confirmed = false;
        let mut cancelled = false;

        let response = egui::Modal::new(egui::Id::unique("add")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading("Add to startup");
            ui.add(
                egui::Label::new(RichText::new(new_entry.path.display().to_string()).weak()).wrap(),
            );
            ui.add_space(6.0);
            let label = ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut new_entry.name).desired_width(f32::INFINITY))
                .labelled_by(label.id);
            let label = ui.label("Arguments (optional)");
            ui.add(
                egui::TextEdit::singleline(&mut new_entry.arguments).desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                confirmed = widgets::filled_button(ui, "Add", ACCENT).clicked();
                cancelled = ui.button("Cancel").clicked();
            });
        });

        if confirmed {
            let result = build_command(&new_entry.path, &new_entry.arguments)
                .map_err(io::Error::other)
                .and_then(|command| startup::add(&new_entry.name, &command));
            // On failure the dialog stays open so the data can be fixed.
            if result.is_ok() {
                self.new_entry = None;
            }
            self.finish(result);
        } else if cancelled || response.should_close() {
            self.new_entry = None;
            self.error = None;
        }
    }

    fn removal_dialog(&mut self, ctx: &egui::Context) {
        let Some(entry) = &self.pending_removal else {
            return;
        };
        let mut confirmed = false;
        let mut cancelled = false;

        let response = egui::Modal::new(egui::Id::unique("remove")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(format!("Delete \"{}\"?", entry.name));
            ui.label("Deletion is permanent. To just stop it from starting, disable it instead.");
            ui.add(egui::Label::new(RichText::new(&entry.command).monospace().weak()).wrap());
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                confirmed = widgets::filled_button(ui, "Delete", DANGER).clicked();
                cancelled = ui.button("Cancel").clicked();
            });
        });

        if confirmed {
            let result = startup::remove(entry);
            self.pending_removal = None;
            self.finish(result);
        } else if cancelled || response.should_close() {
            self.pending_removal = None;
        }
    }
}

/// Program card: identity on the left, controls on the right.
fn card(ui: &mut egui::Ui, entry: &Entry, action: &mut Option<Action>) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::avatar(ui, &entry.name);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut enabled = entry.enabled;
                    let label = format!("Start {} with Windows", entry.name);
                    if widgets::toggle(ui, &mut enabled, &label).changed() {
                        *action = Some(Action::Toggle(entry.clone(), enabled));
                    }
                    if entry.source.is_removable()
                        && ui.button("🗑").on_hover_text("Delete").clicked()
                    {
                        *action = Some(Action::AskRemoval(entry.clone()));
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let name = RichText::new(&entry.name).strong();
                        ui.add(egui::Label::new(name).truncate());
                        let command = RichText::new(&entry.command).monospace().weak();
                        ui.add(egui::Label::new(command).truncate());
                        ui.label(RichText::new(entry.source.label()).small().weak());
                    });
                });
            });
        });
}

impl eframe::App for BootDeckApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let margin = egui::Frame::central_panel(ui.style()).inner_margin(16);
        egui::Panel::top("header")
            .frame(margin)
            .show(ui, |ui| self.header(ui));
        egui::CentralPanel::default().frame(margin).show(ui, |ui| {
            self.error_banner(ui);
            self.list(ui);
        });
        self.handle_drop(ui);
        self.add_dialog(ui.ctx());
        self.removal_dialog(ui.ctx());
    }
}

fn describe(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::PermissionDenied {
        "Access denied: run BootDeck as administrator to change machine-wide entries.".into()
    } else {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::Source;

    #[test]
    fn filters_by_status_and_text() {
        let entry = Entry {
            name: "Steam".into(),
            command: r"C:\Games\steam.exe".into(),
            source: Source::UserRegistry,
            enabled: false,
        };
        assert!(StatusFilter::All.matches(&entry, "games"));
        assert!(StatusFilter::Disabled.matches(&entry, "steam"));
        assert!(!StatusFilter::Enabled.matches(&entry, ""));
        assert!(!StatusFilter::All.matches(&entry, "discord"));
    }
}
