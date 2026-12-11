// the release center: the packages of the project in one list, their hashes, the notes, and the one
// button that hands them to gh. everything is visible before anything is uploaded.

use crate::app::App;
use crate::icons::{self, Icon};
use crate::theme::Palette;
use crate::widgets;
use eframe::egui::{self, vec2, Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

#[derive(Clone)]
pub struct Asset {
    pub path: PathBuf,
    pub name: String,
    pub kind: String,
    pub bytes: u64,
    pub sha: Option<String>,
}

pub struct Release {
    pub open: bool,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub assets: Vec<Asset>,
    pub include: Vec<bool>,
    pub draft: bool,
    pub running: bool,
    pub status: String,
    pub error: Option<String>,
    root: PathBuf,
    rx: Option<Receiver<Result<String, String>>>,
}

impl Default for Release {
    fn default() -> Self {
        Release {
            open: false,
            tag: String::new(),
            title: String::new(),
            notes: String::new(),
            assets: Vec::new(),
            include: Vec::new(),
            draft: false,
            running: false,
            status: String::new(),
            error: None,
            root: PathBuf::new(),
            rx: None,
        }
    }
}

impl Release {
    pub fn begin(&mut self, project: &crate::project::Project) {
        self.open = true;
        self.root = project.root.clone();
        let version = project
            .package_version()
            .map(str::to_string)
            .or_else(|| project.cfg.vars.get("VERSION").cloned())
            .unwrap_or_else(|| "1.0.0".to_string());
        self.tag = if version.starts_with('v') { version.clone() } else { format!("v{version}") };
        self.title = format!("{} {}", project.name(), self.tag);
        self.notes = changelog(&project.root).unwrap_or_else(|| format!("{} {}", project.name(), self.tag));
        self.error = None;
        self.status.clear();
        self.running = false;
        self.rx = None;
        self.refresh(project);
    }

    pub fn refresh(&mut self, project: &crate::project::Project) {
        let mut assets = Vec::new();
        for (kind, _name, path) in project.package_paths() {
            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let sha = if bytes > 0 { std::fs::read(&path).ok().map(|b| meow::sha::sha256_hex(&b)) } else { None };
            assets.push(Asset {
                name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string()),
                path,
                kind: kind.singular().to_string(),
                bytes,
                sha,
            });
        }
        self.include = assets.iter().map(|a| a.bytes > 0).collect();
        self.assets = assets;
    }

    pub fn checksum_text(&self) -> String {
        let mut out = String::new();
        for (i, asset) in self.assets.iter().enumerate() {
            if self.include.get(i).copied().unwrap_or(false) {
                if let Some(sha) = &asset.sha {
                    out.push_str(&format!("{}  {}\n", sha, asset.name));
                }
            }
        }
        out
    }

    pub fn included(&self) -> Vec<&Asset> {
        self.assets.iter().enumerate().filter(|(i, _)| self.include.get(*i).copied().unwrap_or(false)).map(|(_, a)| a).collect()
    }

    pub fn command(&self) -> Vec<String> {
        let mut args = vec![
            "gh".to_string(),
            "release".to_string(),
            "create".to_string(),
            self.tag.clone(),
            "--title".to_string(),
            self.title.clone(),
            "--notes".to_string(),
            self.notes.clone(),
        ];
        if self.draft {
            args.push("--draft".to_string());
        }
        for asset in self.included() {
            args.push(asset.path.display().to_string());
        }
        args.push(self.root.join("SHA256SUMS").display().to_string());
        args
    }

    fn write_sums(&self) -> Result<PathBuf, String> {
        if self.checksum_text().is_empty() {
            return Err("no built package to hash".to_string());
        }
        let path = self.root.join("SHA256SUMS");
        std::fs::write(&path, self.checksum_text()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    fn start(&mut self) {
        if self.tag.trim().is_empty() || self.title.trim().is_empty() {
            self.error = Some("a tag and a title are required".to_string());
            return;
        }
        if self.included().is_empty() {
            self.error = Some("select at least one built artifact".to_string());
            return;
        }
        if let Err(e) = self.write_sums() {
            self.error = Some(e);
            return;
        }
        if std::process::Command::new("gh").arg("--version").output().is_err() {
            self.error = Some("gh is not installed. The command below can be run where it is.".to_string());
            self.status = shell_line(&self.command());
            return;
        }
        let args = self.command();
        let root = self.root.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.running = true;
        self.error = None;
        self.status = "uploading…".to_string();
        std::thread::spawn(move || {
            let output = std::process::Command::new(&args[0]).args(&args[1..]).current_dir(&root).output();
            let result = match output {
                Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).trim().to_string()),
                Ok(out) => {
                    let mut text = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    if text.is_empty() {
                        text = format!("gh exited with {}", out.status);
                    }
                    Err(text)
                }
                Err(e) => Err(format!("could not run gh: {e}")),
            };
            let _ = tx.send(result);
        });
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(Ok(out)) => {
                self.running = false;
                self.rx = None;
                self.status = if out.is_empty() { "release created".to_string() } else { out };
                self.error = None;
            }
            Ok(Err(e)) => {
                self.running = false;
                self.rx = None;
                self.error = Some(e);
                self.status = shell_line(&self.command());
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.running = false;
                self.rx = None;
                self.error = Some("the upload ended without an answer".to_string());
            }
        }
    }
}

pub fn shell_line(args: &[String]) -> String {
    args.iter().map(|a| if a.contains(char::is_whitespace) { format!("{:?}", a) } else { a.clone() }).collect::<Vec<_>>().join(" ")
}

// the newest heading of the changelog, up to the next heading: the notes a release usually wants
pub fn changelog(root: &Path) -> Option<String> {
    for name in ["CHANGELOG.md", "CHANGELOG", "CHANGES.md"] {
        let Ok(text) = std::fs::read_to_string(root.join(name)) else { continue };
        let mut lines = text.lines().skip_while(|l| !l.trim_start().starts_with('#'));
        let Some(heading) = lines.next() else { continue };
        let mut body = String::new();
        for line in lines {
            if line.trim_start().starts_with('#') {
                break;
            }
            body.push_str(line);
            body.push('\n');
        }
        let body = body.trim();
        let notes = if body.is_empty() { heading.trim().to_string() } else { format!("{}\n\n{}", heading.trim(), body) };
        return Some(notes);
    }
    None
}

fn repo_releases(root: &Path) -> Option<String> {
    let out = std::process::Command::new("git").args(["-C", &root.display().to_string(), "remote", "get-url", "origin"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let remote = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if remote.is_empty() {
        return None;
    }
    let web = remote.trim_end_matches(".git").trim_start_matches("git@").replace(':', "/");
    if web.starts_with("http") {
        Some(format!("{web}/releases"))
    } else if web.contains('/') {
        Some(format!("https://github.com/{web}/releases"))
    } else {
        None
    }
}

fn open_url(url: &str) {
    let (program, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        ("open", vec![url])
    } else if cfg!(target_os = "windows") {
        ("cmd", vec!["/C", "start", "", url])
    } else {
        ("xdg-open", vec![url])
    };
    let _ = std::process::Command::new(program).args(args).spawn();
}

impl App {
    pub fn release_center(&mut self, ctx: &egui::Context) {
        if !self.release.open {
            return;
        }
        self.release.poll();
        let mut close = false;
        let mut create = false;
        let mut sums = false;
        let mut rescan = false;
        let mut page = false;
        let id = egui::Id::unique("yourmeow-release-center");
        let width = (ctx.content_rect().width() - 120.0).clamp(520.0, 780.0);
        let height = (ctx.content_rect().height() - 100.0).clamp(460.0, 720.0);
        let modal = crate::overlay::show(ctx, id, 22, |ui| {
            let p = Palette::of(ui);
            ui.set_width(width);
            ui.set_height(height);
            ui.horizontal(|ui| {
                icons::paint(ui.painter(), Icon::Public, Rect::from_center_size(ui.cursor().left_center() + vec2(13.0, 0.0), vec2(22.0, 22.0)), p.accent);
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Release Center").size(19.0).strong());
                    ui.label(RichText::new("the packages, the hashes, the notes and one upload").size(11.5).color(p.dim));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().id_salt("release-center-body").max_height(height - 30.0).auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Tag").size(11.0).strong().color(p.faint));
                        ui.add(egui::TextEdit::singleline(&mut self.release.tag).desired_width(150.0));
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Title").size(11.0).strong().color(p.faint));
                        ui.add(egui::TextEdit::singleline(&mut self.release.title).desired_width(ui.available_width() - 90.0));
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Draft").size(11.0).strong().color(p.faint));
                        ui.checkbox(&mut self.release.draft, "");
                    });
                });
                ui.add_space(8.0);
                widgets::caption(ui, "Notes");
                ui.add(egui::TextEdit::multiline(&mut self.release.notes).desired_rows(5).desired_width(ui.available_width()).font(FontId::monospace(11.5)));
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    widgets::caption(ui, "Artifacts");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Open releases page").size(11.5)).corner_radius(CornerRadius::same(crate::theme::radius(8)))).clicked() {
                            page = true;
                        }
                        if ui.add(egui::Button::new(RichText::new("Rescan").size(11.5)).corner_radius(CornerRadius::same(crate::theme::radius(8)))).clicked() {
                            rescan = true;
                        }
                    });
                });
                if self.release.assets.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("meow.toml defines no deb or ipa, or none of them has been built yet.").size(12.0).color(p.dim));
                }
                for (i, asset) in self.release.assets.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius(7)), p.hover);
                    }
                    let mut on = self.release.include.get(i).copied().unwrap_or(false);
                    let box_rect = Rect::from_center_size(egui::pos2(rect.left() + 12.0, rect.center().y), vec2(15.0, 15.0));
                    ui.painter().rect_filled(box_rect, CornerRadius::same(4), if on { p.accent } else { p.field });
                    ui.painter().rect_stroke(box_rect, CornerRadius::same(4), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                    if on {
                        icons::paint(ui.painter(), Icon::Check, box_rect.shrink(2.0), p.on_accent);
                    }
                    ui.painter().text(egui::pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, &asset.name, FontId::proportional(12.5), if asset.bytes > 0 { p.text } else { p.faint });
                    ui.painter().text(egui::pos2(rect.right() - 210.0, rect.center().y), Align2::RIGHT_CENTER, &asset.kind, FontId::proportional(10.5), p.dim);
                    ui.painter().text(egui::pos2(rect.right() - 150.0, rect.center().y), Align2::RIGHT_CENTER, if asset.bytes > 0 { crate::sizemap::human(asset.bytes) } else { "not built".to_string() }, FontId::proportional(10.5), if asset.bytes > 0 { p.text } else { p.faint });
                    if let Some(sha) = &asset.sha {
                        ui.painter().text(egui::pos2(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, &sha[..sha.len().min(12)], FontId::monospace(10.0), p.faint);
                    }
                    if resp.clicked() && asset.bytes > 0 {
                        on = !on;
                        if let Some(slot) = self.release.include.get_mut(i) {
                            *slot = on;
                        }
                    }
                    if asset.bytes == 0 {
                        let _ = resp.on_hover_text("this package has not been built, run a build first");
                    }
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.release.included().is_empty(), egui::Button::new(RichText::new("Write SHA256SUMS").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        sums = true;
                    }
                    let go = egui::Button::new(RichText::new(if self.release.running { "Uploading…" } else { "Create release" }).size(12.5).color(p.on_accent)).fill(p.accent).corner_radius(CornerRadius::same(crate::theme::radius(9)));
                    if ui.add_enabled(!self.release.running && !self.release.included().is_empty(), go).clicked() {
                        create = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{} selected", self.release.included().len())).size(10.5).color(p.faint));
                    });
                });
                ui.add_space(8.0);
                if let Some(error) = &self.release.error {
                    ui.label(RichText::new(error).size(11.5).color(p.error));
                }
                if !self.release.status.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&self.release.status).monospace().size(10.5).color(p.dim));
                }
                ui.add_space(8.0);
                ui.label(RichText::new("the upload runs from the project folder, so gh finds the repository itself").size(10.5).color(p.faint));
            });
        });
        if rescan {
            if let Some(project) = &self.work.project {
                self.release.refresh(project);
            }
        }
        if sums {
            match self.release.write_sums() {
                Ok(path) => self.release.status = format!("wrote {}", path.display()),
                Err(e) => self.release.error = Some(e),
            }
        }
        if page {
            let url = repo_releases(&self.release.root).unwrap_or_else(|| "https://github.com/vasiliykoder/yourmeow/releases".to_string());
            open_url(&url);
        }
        if create {
            self.release.start();
        }
        if modal.should_close() || close {
            self.release.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, sha: &str) -> Asset {
        Asset { path: PathBuf::from("/p").join(name), name: name.to_string(), kind: "Debian package".to_string(), bytes: 4, sha: Some(sha.to_string()) }
    }

    #[test]
    fn the_checksum_file_lists_the_chosen_artifacts() {
        let mut r = Release::default();
        r.assets = vec![asset("a.deb", "aa"), asset("b.ipa", "bb")];
        r.include = vec![true, false];
        assert_eq!(r.checksum_text(), "aa  a.deb\n");
    }

    #[test]
    fn the_command_hands_gh_every_chosen_path_and_the_sums() {
        let mut r = Release::default();
        r.root = PathBuf::from("/p");
        r.tag = "v1.2.3".to_string();
        r.title = "Demo v1.2.3".to_string();
        r.notes = "notes".to_string();
        r.assets = vec![asset("a.deb", "aa")];
        r.include = vec![true];
        let cmd = r.command();
        assert_eq!(cmd[0], "gh");
        assert!(cmd.contains(&"v1.2.3".to_string()));
        assert!(cmd.contains(&"/p/a.deb".to_string()));
        assert!(cmd.contains(&"/p/SHA256SUMS".to_string()));
    }

    #[test]
    fn the_newest_changelog_section_is_taken() {
        let dir = std::env::temp_dir().join(format!("yourmeow-changelog-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("CHANGELOG.md"), "# 3.1.0\n\n- one\n- two\n\n# 3.0.4\n\n- old\n").unwrap();
        let notes = changelog(&dir).unwrap();
        assert!(notes.contains("3.1.0") && notes.contains("- one") && !notes.contains("old"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
