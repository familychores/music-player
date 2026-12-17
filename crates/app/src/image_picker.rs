//! Small modal image picker (PNG / JPEG / GIF) used for covers and backgrounds.

use std::path::{Path, PathBuf};

use egui::{Context, RichText, ScrollArea, TextEdit, Ui};

use crate::browser::home_dir;
use crate::cover::is_supported_image;

/// Result of the picker modal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImagePick {
    Choose(PathBuf),
    Cancel,
}

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

/// State of the image picker window.
#[derive(Default)]
pub struct ImagePicker {
    pub open: bool,
    pub title: String,
    cwd: PathBuf,
    path_input: String,
    entries: Vec<Entry>,
    error: Option<String>,
}

impl ImagePicker {
    /// Opens the picker in `dir` (or home).
    pub fn open_in(&mut self, title: &str, dir: Option<PathBuf>) {
        self.title = title.to_string();
        self.open = true;
        self.navigate(dir.filter(|p| p.is_dir()).unwrap_or_else(home_dir));
    }

    fn navigate(&mut self, dir: PathBuf) {
        self.cwd = dir;
        self.path_input = self.cwd.display().to_string();
        self.error = None;
        self.entries.clear();
        let read = match std::fs::read_dir(&self.cwd) {
            Ok(read) => read,
            Err(error) => {
                self.error = Some(format!("Не удалось открыть папку: {error}"));
                return;
            }
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let is_dir = file_type.is_dir();
            if !is_dir && !is_supported_image(&path) {
                continue;
            }
            self.entries.push(Entry { name, path, is_dir });
        }
        self.entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    /// Draws the picker; returns the chosen action when the user confirms.
    pub fn show(&mut self, ctx: &Context) -> Option<ImagePick> {
        if !self.open {
            return None;
        }
        let mut result = None;
        let mut open = true;
        egui::Window::new(&self.title)
            .open(&mut open)
            .collapsible(false)
            .default_size([620.0, 440.0])
            .min_width(520.0)
            .show(ctx, |ui| {
                result = self.ui(ui);
            });
        if !open && result.is_none() {
            result = Some(ImagePick::Cancel);
        }
        if result.is_some() {
            self.open = false;
        }
        result
    }

    fn ui(&mut self, ui: &mut Ui) -> Option<ImagePick> {
        let mut navigate: Option<PathBuf> = None;
        let mut chosen: Option<PathBuf> = None;

        ui.horizontal_wrapped(|ui| {
            if ui.button("Домой").clicked() {
                navigate = Some(home_dir());
            }
            if ui.button("Картинки").clicked() {
                let pictures = home_dir().join("Изображения");
                let alt = home_dir().join("Pictures");
                navigate = Some(if pictures.is_dir() { pictures } else { alt });
            }
            if ui.button("Загрузки").clicked() {
                let downloads = home_dir().join("Загрузки");
                let alt = home_dir().join("Downloads");
                navigate = Some(if downloads.is_dir() { downloads } else { alt });
            }
            if ui.button("Вверх").clicked() {
                if let Some(parent) = self.cwd.parent() {
                    navigate = Some(parent.to_path_buf());
                }
            }
        });

        ui.horizontal(|ui| {
            let edit = ui.add(
                TextEdit::singleline(&mut self.path_input)
                    .desired_width(ui.available_width() - 86.0)
                    .hint_text("/путь/к/картинке.png, .jpg или .gif"),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Выбрать").clicked() || enter {
                let typed = PathBuf::from(self.path_input.trim());
                if typed.is_dir() {
                    navigate = Some(typed);
                } else if typed.is_file() && is_supported_image(&typed) {
                    chosen = Some(typed);
                } else {
                    self.error = Some(format!(
                        "Файл не найден или это не PNG/JPEG/GIF: {}",
                        typed.display()
                    ));
                }
            }
        });

        ui.label(
            RichText::new("PNG · JPEG · GIF (анимированный GIF поддерживается)")
                .small()
                .weak(),
        );
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(280.0)
            .show(ui, |ui| {
                if self.entries.is_empty() {
                    ui.label(RichText::new("В папке нет изображений").weak());
                }
                for entry in &self.entries {
                    if entry.is_dir {
                        if ui
                            .selectable_label(false, format!("{}/", entry.name))
                            .clicked()
                        {
                            navigate = Some(entry.path.clone());
                        }
                    } else {
                        let label = format!("{}  ({})", entry.name, format_size(&entry.path));
                        if ui.selectable_label(false, label).clicked() {
                            chosen = Some(entry.path.clone());
                        }
                    }
                }
            });

        if let Some(dir) = navigate {
            self.navigate(dir);
        }
        if let Some(path) = chosen {
            return Some(ImagePick::Choose(path));
        }
        ui.separator();
        let mut cancel = false;
        ui.horizontal(|ui| {
            if ui.button("Отмена").clicked() {
                cancel = true;
            }
        });
        if cancel {
            return Some(ImagePick::Cancel);
        }
        None
    }
}

fn format_size(path: &Path) -> String {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} КБ", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0))
    }
}
