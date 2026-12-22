//! Choosing a file to open or save.
//!
//! Where the desktop offers a file-chooser program (zenity, kdialog, yad, qarma) we ask it, so the
//! person gets the normal system dialog with folders and a name box. Where none of those exist, the
//! app shows its own simple chooser instead, so opening and saving always work.

use std::path::PathBuf;
use std::sync::OnceLock;

/// Which helper program, if any, can show a system file dialog here.
fn helper() -> Option<&'static str> {
    static H: OnceLock<Option<String>> = OnceLock::new();
    H.get_or_init(|| {
        for name in ["zenity", "kdialog", "yad", "qarma"] {
            if std::process::Command::new(name)
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Some(name.to_string());
            }
        }
        None
    })
    .as_deref()
}

pub fn native_available() -> bool {
    helper().is_some()
}

fn extensions(pats: &[&str]) -> String {
    pats.iter()
        .map(|p| format!("*.{p}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ask for a file to read. `patterns` are the file endings to offer, e.g. &["plotcraft","svg"].
pub fn pick_open(title: &str, patterns: &[&str]) -> Option<PathBuf> {
    let h = helper()?;
    let out = match h {
        "zenity" => std::process::Command::new(h)
            .arg("--file-selection")
            .arg(format!("--title={title}"))
            .arg("--file-filter")
            .arg(format!("{}|{}", title, extensions(patterns)))
            .output()
            .ok()?,
        "yad" => std::process::Command::new(h)
            .arg("--file")
            .arg(format!("--title={title}"))
            .output()
            .ok()?,
        "qarma" => std::process::Command::new(h)
            .arg("--file-selection")
            .arg(format!("--title={title}"))
            .output()
            .ok()?,
        "kdialog" => std::process::Command::new(h)
            .arg("--getopenfilename")
            .arg(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .arg(
                patterns
                    .iter()
                    .map(|p| format!("*.{}", p))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .output()
            .ok()?,
        _ => return None,
    };
    if !out.status.success() {
        return None; // the person pressed cancel
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

/// Ask where to save a file. `suggested` is the name put in the box to start with.
pub fn pick_save(title: &str, suggested: &str, patterns: &[&str]) -> Option<PathBuf> {
    let h = helper()?;
    let out = match h {
        "zenity" => std::process::Command::new(h)
            .arg("--file-selection")
            .arg("--save")
            .arg("--confirm-overwrite")
            .arg(format!("--title={title}"))
            .arg(format!("--filename={suggested}"))
            .arg("--file-filter")
            .arg(format!("{}|{}", title, extensions(patterns)))
            .output()
            .ok()?,
        "yad" => std::process::Command::new(h)
            .arg("--file")
            .arg("--save")
            .arg(format!("--title={title}"))
            .arg(format!("--filename={suggested}"))
            .output()
            .ok()?,
        "qarma" => std::process::Command::new(h)
            .arg("--file-selection")
            .arg("--save")
            .arg(format!("--title={title}"))
            .arg(format!("--filename={suggested}"))
            .output()
            .ok()?,
        "kdialog" => std::process::Command::new(h)
            .arg("--getsavefilename")
            .arg(suggested)
            .arg(
                patterns
                    .iter()
                    .map(|p| format!("*.{}", p))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .output()
            .ok()?,
        _ => return None,
    };
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

// ---------------------------------------------------------------- the built-in chooser

/// The window the app shows when there is no system file dialog. It is a plain list of folders and
/// files with a name box, which is enough to reach any file on the machine.
pub struct Browser {
    pub open: bool,
    pub save: bool,
    pub dir: PathBuf,
    pub name: String,
    pub entry: String,
    pub status: String,
    pub scroll: egui::Id,
}

impl Browser {
    pub fn new() -> Self {
        Browser {
            open: false,
            save: false,
            dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
            name: String::new(),
            entry: String::new(),
            status: String::new(),
            scroll: egui::Id::new("filebrowser"),
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        patterns: &[&str],
    ) -> Option<(PathBuf, bool)> {
        if !self.open && !self.save {
            return None;
        }
        let save = self.save;
        let mut picked: Option<PathBuf> = None;
        let mut done = false;
        let title = if save { "Save file" } else { "Open file" };
        egui::Window::new(title)
            .id(egui::Id::new("filebrowserwin"))
            .default_width(460.0)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("up one level").clicked() {
                        if let Some(p) = self.dir.parent() {
                            self.dir = p.to_path_buf();
                            self.entry.clear();
                        }
                    }
                    ui.label(self.dir.to_string_lossy().to_string());
                });
                ui.separator();
                let mut entries: Vec<(String, bool)> = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&self.dir) {
                    for e in rd.flatten() {
                        let is_dir = e.path().is_dir();
                        let n = e.file_name().to_string_lossy().to_string();
                        if is_dir || matches_ext(&n, patterns) {
                            entries.push((n, is_dir));
                        }
                    }
                } else {
                    self.status = "cannot read this folder".to_string();
                }
                entries.sort_by(|a, b| {
                    if a.1 != b.1 {
                        b.1.cmp(&a.1)
                    } else {
                        a.0.to_lowercase().cmp(&b.0.to_lowercase())
                    }
                });
                let mut goto: Option<PathBuf> = None;
                egui::ScrollArea::vertical()
                    .id_source("filelist")
                    .max_height(280.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (n, is_dir) in entries {
                            let label = if is_dir { format!("{n}/") } else { n.clone() };
                            if ui.selectable_label(false, label).clicked() {
                                if is_dir {
                                    goto = Some(self.dir.join(&n));
                                } else {
                                    self.name = n;
                                    self.entry = self.name.clone();
                                }
                            }
                        }
                    });
                if let Some(g) = goto {
                    self.dir = g;
                    self.entry.clear();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("name");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.entry)
                            .desired_width(260.0)
                            .hint_text("file name"),
                    );
                });
                if save && !self.entry.is_empty() && !matches_ext(&self.entry, patterns) {
                    if ui
                        .button(format!("add .{}", patterns.first().copied().unwrap_or("txt")))
                        .clicked()
                    {
                        self.entry = format!(
                            "{}.{}",
                            self.entry,
                            patterns.first().copied().unwrap_or("txt")
                        );
                    }
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(if save { "Save here" } else { "Open this" })
                        .clicked()
                    {
                        if self.entry.is_empty() {
                            self.status = "type or pick a file name first".to_string();
                        } else {
                            picked = Some(self.dir.join(&self.entry));
                            done = true;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        done = true;
                    }
                    if !self.status.is_empty() {
                        ui.label(&self.status);
                    }
                });
            });
        if done {
            self.open = false;
            self.save = false;
            self.status.clear();
        }
        picked.map(|p| (p, save))
    }
}

fn matches_ext(name: &str, patterns: &[&str]) -> bool {
    let l = name.to_lowercase();
    patterns.iter().any(|p| l.ends_with(&format!(".{p}")))
}
