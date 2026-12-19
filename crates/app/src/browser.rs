//! Built-in file browser (no native dialog crates needed).

use std::path::{Path, PathBuf};

use egui::{Align, Context, Layout, RichText, ScrollArea, TextEdit, Ui};

use mp_audio::is_supported_audio;

/// Maximum number of audio files collected from one directory tree.
const MAX_RECURSIVE_FILES: usize = 5000;
/// Maximum recursion depth when adding a folder.
const MAX_DEPTH: usize = 12;

/// Action requested by the file browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserAction {
    /// Replace the queue with this file and play it.
    Play(PathBuf),
    /// Append files to the queue.
    Add(Vec<PathBuf>),
}

#[derive(Clone, Debug)]
struct EntryItem {
    name: String,
    path: PathBuf,
    is_dir: bool,
    is_audio: bool,
    size: u64,
}

/// State of the file browser window.
pub struct FileBrowser {
    pub cwd: PathBuf,
    pub show_all: bool,
    path_input: String,
    entries: Vec<EntryItem>,
    error: Option<String>,
}

impl Default for FileBrowser {
    fn default() -> Self {
        Self {
            cwd: home_dir(),
            show_all: false,
            path_input: String::new(),
            entries: Vec::new(),
            error: None,
        }
    }
}

impl FileBrowser {
    /// Starts browsing in `dir` (falls back to home / root).
    pub fn open_in(&mut self, dir: Option<PathBuf>) {
        let target = dir.filter(|p| p.is_dir()).unwrap_or_else(home_dir);
        self.navigate(target);
    }

    fn navigate(&mut self, dir: PathBuf) {
        let dir = if dir.is_dir() { dir } else { home_dir() };
        self.cwd = dir;
        self.path_input = self.cwd.display().to_string();
        self.reload();
    }

    fn reload(&mut self) {
        self.entries.clear();
        self.error = None;
        let read = match std::fs::read_dir(&self.cwd) {
            Ok(read) => read,
            Err(e) => {
                self.error = Some(format!("Не удалось открыть папку: {e}"));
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
            let is_audio = !is_dir && is_supported_audio(&path);
            if !is_dir && !is_audio && !self.show_all {
                continue;
            }
            let size = if is_dir {
                0
            } else {
                entry.metadata().map(|m| m.len()).unwrap_or(0)
            };
            self.entries.push(EntryItem {
                name,
                path,
                is_dir,
                is_audio,
                size,
            });
        }
        self.entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    /// Draws the browser window; returns the requested action, if any.
    pub fn show(&mut self, ctx: &Context, open: &mut bool) -> Option<BrowserAction> {
        let mut action = None;
        egui::Window::new("Файлы")
            .open(open)
            .default_size([660.0, 500.0])
            .min_width(520.0)
            .collapsible(false)
            .show(ctx, |ui| {
                action = self.ui(ui);
            });
        action
    }

    fn ui(&mut self, ui: &mut Ui) -> Option<BrowserAction> {
        let mut action = None;
        let mut navigate: Option<PathBuf> = None;

        ui.horizontal_wrapped(|ui| {
            if ui.button("Домой").clicked() {
                navigate = Some(home_dir());
            }
            if ui.button("Музыка").clicked() {
                navigate = Some(music_dir());
            }
            if ui.button("Загрузки").clicked() {
                navigate = Some(downloads_dir());
            }
            if ui.button("Вверх").clicked() {
                if let Some(parent) = self.cwd.parent() {
                    navigate = Some(parent.to_path_buf());
                }
            }
            if ui.button("/").clicked() {
                navigate = Some(PathBuf::from("/"));
            }
        });

        ui.horizontal(|ui| {
            let edit = ui.add(
                TextEdit::singleline(&mut self.path_input)
                    .desired_width(ui.available_width() - 86.0),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Перейти").clicked() || enter {
                let typed = PathBuf::from(self.path_input.trim());
                if typed.is_dir() {
                    navigate = Some(typed);
                } else {
                    self.error = Some(format!("Папка не найдена: {}", typed.display()));
                }
            }
        });

        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut self.show_all, "Показывать все файлы")
                .changed()
            {
                self.reload();
            }
            if ui
                .button("Добавить папку целиком")
                .on_hover_text("Рекурсивно добавить все аудиофайлы текущей папки в очередь")
                .clicked()
            {
                let files = collect_audio_recursive(&self.cwd);
                if files.is_empty() {
                    self.error = Some("В этой папке нет поддерживаемых аудиофайлов".to_string());
                } else {
                    action = Some(BrowserAction::Add(files));
                }
            }
            ui.label(
                RichText::new("mp3 · ogg · flac · wav · mp4 · m4a")
                    .small()
                    .weak(),
            );
        });

        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }

        ui.separator();

        // Path breadcrumbs (clickable parents).
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Путь:").weak());
            for (i, ancestor) in self
                .cwd
                .ancestors()
                .collect::<Vec<_>>()
                .iter()
                .rev()
                .enumerate()
            {
                if i > 0 {
                    ui.label(RichText::new("/").weak());
                }
                let name = if ancestor.as_os_str().is_empty() {
                    "/"
                } else {
                    ancestor.file_name().and_then(|n| n.to_str()).unwrap_or("/")
                };
                if ui.link(name).clicked() {
                    navigate = Some(ancestor.to_path_buf());
                }
            }
        });

        ui.separator();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(300.0)
            .show(ui, |ui| {
                if self.entries.is_empty() {
                    ui.label(RichText::new("Папка пуста").weak());
                }
                for item in &self.entries {
                    ui.horizontal(|ui| {
                        if item.is_dir {
                            let label = format!("{}/", item.name);
                            if ui.selectable_label(false, label).clicked() {
                                navigate = Some(item.path.clone());
                            }
                            if ui
                                .small_button("+ всё")
                                .on_hover_text("Добавить все аудиофайлы из этой папки")
                                .clicked()
                            {
                                let files = collect_audio_recursive(&item.path);
                                if files.is_empty() {
                                    self.error = Some(format!(
                                        "В папке «{}» нет поддерживаемых аудиофайлов",
                                        item.name
                                    ));
                                } else {
                                    action = Some(BrowserAction::Add(files));
                                }
                            }
                        } else {
                            let text = if item.is_audio {
                                item.name.clone()
                            } else {
                                format!("{}  (не аудио)", item.name)
                            };
                            ui.label(if item.is_audio {
                                RichText::new(text)
                            } else {
                                RichText::new(text).weak()
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if item.is_audio {
                                    if ui
                                        .small_button("+")
                                        .on_hover_text("Добавить в очередь")
                                        .clicked()
                                    {
                                        action = Some(BrowserAction::Add(vec![item.path.clone()]));
                                    }
                                    if ui
                                        .small_button("Играть")
                                        .on_hover_text("Играть этот файл")
                                        .clicked()
                                    {
                                        action = Some(BrowserAction::Play(item.path.clone()));
                                    }
                                }
                                if item.size > 0 {
                                    ui.label(RichText::new(format_size(item.size)).small().weak());
                                }
                            });
                        }
                    });
                }
            });

        if let Some(dir) = navigate {
            self.navigate(dir);
        }
        action
    }
}

/// Home directory of the current user (POSIX `$HOME` or Windows profile).
pub fn home_dir() -> PathBuf {
    if let Some(dirs) = directories::BaseDirs::new() {
        let home = dirs.home_dir();
        if home.is_dir() {
            return home.to_path_buf();
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// User's music folder (`~/Music` on Linux, the known Music folder on Windows).
pub fn music_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|dirs| dirs.audio_dir().map(Path::to_path_buf))
        .unwrap_or_else(|| home_dir().join("Music"))
}

/// User's downloads folder (`~/Downloads` on Linux, the known folder on Windows).
pub fn downloads_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
        .unwrap_or_else(|| home_dir().join("Downloads"))
}

/// User's pictures folder (`~/Pictures` on Linux, the known folder on Windows).
pub fn pictures_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|dirs| dirs.picture_dir().map(Path::to_path_buf))
        .unwrap_or_else(|| home_dir().join("Pictures"))
}

/// Recursively collects supported audio files under `dir` (sorted, bounded).
pub fn collect_audio_recursive(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((current, depth)) = stack.pop() {
        if depth > MAX_DEPTH || files.len() >= MAX_RECURSIVE_FILES {
            continue;
        }
        let Ok(read) = std::fs::read_dir(&current) else {
            continue;
        };
        let mut subdirs = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                subdirs.push(path);
            } else if file_type.is_file() && is_supported_audio(&path) {
                files.push(path);
            }
        }
        // Push in reverse so directories are visited alphabetically.
        subdirs.sort();
        for sub in subdirs.into_iter().rev() {
            stack.push((sub, depth + 1));
        }
    }
    files.sort();
    files.truncate(MAX_RECURSIVE_FILES);
    files
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} Б")
    } else if b < KB * KB {
        format!("{:.0} КБ", b / KB)
    } else {
        format!("{:.1} МБ", b / (KB * KB))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recursive_collect_finds_audio() {
        let base = std::env::temp_dir().join(format!("mp-browser-test-{}", std::process::id()));
        let nested = base.join("nested");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(base.join("b.mp3"), b"x").unwrap();
        std::fs::write(base.join("a.txt"), b"x").unwrap();
        std::fs::write(nested.join("c.flac"), b"x").unwrap();
        std::fs::write(nested.join("d.ogg"), b"x").unwrap();
        let files = collect_audio_recursive(&base);
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["b.mp3", "c.flac", "d.ogg"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn size_formatting() {
        assert_eq!(format_size(10), "10 Б");
        assert_eq!(format_size(2048), "2 КБ");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 МБ");
    }
}
