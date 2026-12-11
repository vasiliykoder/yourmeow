// the command palette: one field over the commands, the files, the build plan, the issues and the
// text of the project. ctrl+k opens it, the keyboard drives it, and every row is an action.

use crate::app::App;
use crate::icons::{self, Icon};
use crate::theme::Palette as Colors;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Id, Key, Modifiers, Rect, RichText, Sense, Stroke, Ui};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    All,
    Commands,
    Files,
    Text,
}

impl Mode {
    fn word(self) -> &'static str {
        match self {
            Mode::All => "All",
            Mode::Commands => "Commands",
            Mode::Files => "Files",
            Mode::Text => "Text",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Build,
    Stop,
    Clean,
    Save,
    SaveAll,
    ToggleNavigator,
    ToggleInspector,
    ToggleLog,
    ToggleTerminal,
    NextProject,
    OpenProject,
    OpenFiles,
    Settings(usize),
    Theater,
    Graph,
    Studio,
    Release,
    SizeMap,
    DeviceLab,
    About,
    Scheme(String),
    BuildScheme(String),
}

impl Command {
    fn title(&self) -> String {
        match self {
            Command::Build => "Build the scheme".into(),
            Command::Stop => "Stop the build".into(),
            Command::Clean => "Clean the build folder".into(),
            Command::Save => "Save the open file".into(),
            Command::SaveAll => "Save every file".into(),
            Command::ToggleNavigator => "Show or hide the navigator".into(),
            Command::ToggleInspector => "Show or hide the inspector".into(),
            Command::ToggleLog => "Show or hide the bottom panel".into(),
            Command::ToggleTerminal => "Show or hide the terminal".into(),
            Command::NextProject => "Switch to the next project".into(),
            Command::OpenProject => "Open a project".into(),
            Command::OpenFiles => "Open files".into(),
            Command::Settings(tab) => format!("Settings: {}", SETTINGS_TABS.get(*tab).copied().unwrap_or("Settings")),
            Command::Theater => "Build Theater".into(),
            Command::Graph => "Dependency graph".into(),
            Command::Studio => "Theme Studio".into(),
            Command::Release => "Release Center".into(),
            Command::SizeMap => "Size map".into(),
            Command::DeviceLab => "Device Lab".into(),
            Command::About => "About yourmeow".into(),
            Command::Scheme(name) => format!("Make {name} the active scheme"),
            Command::BuildScheme(name) => format!("Build {name}"),
        }
    }

    fn group(&self) -> &'static str {
        match self {
            Command::Build | Command::Stop | Command::Clean | Command::Scheme(_) | Command::BuildScheme(_) => "Build",
            Command::Save | Command::SaveAll => "File",
            Command::ToggleNavigator | Command::ToggleInspector | Command::ToggleLog | Command::ToggleTerminal => "View",
            Command::Settings(_) => "Settings",
            Command::Theater | Command::Graph | Command::Studio | Command::Release | Command::SizeMap | Command::DeviceLab => "Tools",
            _ => "Application",
        }
    }

    fn icon(&self) -> Icon {
        match self {
            Command::Build | Command::BuildScheme(_) => Icon::Build,
            Command::Stop => Icon::Stop,
            Command::Clean => Icon::Clean,
            Command::Save | Command::SaveAll => Icon::Doc,
            Command::ToggleNavigator => Icon::SidebarLeft,
            Command::ToggleInspector => Icon::SidebarRight,
            Command::ToggleLog => Icon::PanelBottom,
            Command::ToggleTerminal => Icon::Terminal,
            Command::NextProject | Command::OpenProject | Command::OpenFiles => Icon::Folder,
            Command::Settings(_) => Icon::Settings,
            Command::Theater => Icon::Bolt,
            Command::Graph => Icon::Hub,
            Command::Studio => Icon::Palette,
            Command::Release => Icon::Public,
            Command::SizeMap => Icon::Data,
            Command::DeviceLab => Icon::Computer,
            Command::About => Icon::Info,
            Command::Scheme(_) => Icon::Target,
        }
    }
}

const SETTINGS_TABS: [&str; 9] = ["General", "Appearance", "Text Editing", "Fonts", "Key Bindings", "Terminal", "Build", "Environment", "Brighton"];

#[derive(Clone)]
pub enum Hit {
    Command(Command),
    File(PathBuf),
    Step { id: usize, label: String },
    Issue { id: usize, text: String },
    Line { path: PathBuf, line: u32, text: String },
}

pub struct Palette {
    pub open: bool,
    pub query: String,
    pub mode: Mode,
    pub selected: usize,
    files: Vec<PathBuf>,
    root: Option<PathBuf>,
    scanned: Option<Instant>,
    text_for: String,
    text: Vec<Hit>,
    // the palette asks for the keyboard when it opens and after a click outside
    focus: bool,
}

impl Default for Palette {
    fn default() -> Self {
        Palette { open: false, query: String::new(), mode: Mode::All, selected: 0, files: Vec::new(), root: None, scanned: None, text_for: String::new(), text: Vec::new(), focus: false }
    }
}

impl Palette {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.query.clear();
            self.selected = 0;
            self.mode = Mode::All;
            self.focus = true;
        }
    }

    pub fn search(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.mode = Mode::Text;
        self.focus = true;
        self.text.clear();
        self.text_for.clear();
    }

    fn rescan(&mut self, root: &Path) {
        let stale = self.root.as_deref() != Some(root) || self.scanned.is_none_or(|t| t.elapsed().as_secs() > 8);
        if !stale {
            return;
        }
        self.root = Some(root.to_path_buf());
        self.scanned = Some(Instant::now());
        self.files.clear();
        walk(root, 0, &mut self.files);
        self.files.sort();
        self.text.clear();
        self.text_for.clear();
    }

    fn search_text(&mut self, root: &Path, query: &str) {
        let key = format!("{}\u{0}{}", root.display(), query);
        if self.text_for == key {
            return;
        }
        self.text_for = key;
        self.text.clear();
        if query.chars().count() < 2 {
            return;
        }
        let needle = query.to_lowercase();
        let mut hits = 0;
        for path in &self.files {
            if hits >= 120 {
                break;
            }
            let Ok(meta) = std::fs::metadata(path) else { continue };
            if meta.len() > 400_000 {
                continue;
            }
            let Ok(bytes) = std::fs::read(path) else { continue };
            if bytes.iter().take(8192).any(|b| *b == 0) {
                continue;
            }
            let Ok(text) = String::from_utf8(bytes) else { continue };
            for (i, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    self.text.push(Hit::Line { path: path.clone(), line: i as u32 + 1, text: line.trim().chars().take(160).collect() });
                    hits += 1;
                    if hits >= 120 {
                        break;
                    }
                }
            }
        }
    }
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 14 || out.len() >= 5000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            // build folders hold thousands of objects and are never what a person searches
            if matches!(name.as_ref(), ".git" | ".svn" | ".hg" | "build" | "target" | "node_modules" | "DerivedData" | ".build") {
                continue;
            }
            walk(&path, depth + 1, out);
        } else if kind.is_file() {
            out.push(path);
        }
    }
}

fn score(hay: &str, query: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(50);
    }
    let hay = hay.to_lowercase();
    let q = query.to_lowercase();
    if hay == q {
        return Some(0);
    }
    if hay.starts_with(&q) {
        return Some(4);
    }
    if hay.split(['/', ' ', ':', '.', '_', '-']).any(|w| w.starts_with(&q)) {
        return Some(8);
    }
    hay.find(&q).map(|at| 20 + at.min(200) as u32)
}

impl App {
    pub fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open {
            return;
        }
        let root = self.work.project.as_ref().map(|p| p.root.clone());
        if let Some(root) = &root {
            self.palette.rescan(root);
            if matches!(self.palette.mode, Mode::All | Mode::Text) {
                let query = self.palette.query.clone();
                self.palette.search_text(root, &query);
            }
        }
        let p = Colors::of_ctx(ctx);
        let screen = ctx.content_rect();
        let width = (screen.width() - 80.0).clamp(360.0, 680.0);
        let height = (screen.height() - 160.0).clamp(220.0, 470.0);
        let at = pos2(screen.center().x - width / 2.0, (screen.top() + screen.height() * 0.16).min(screen.bottom() - height - 20.0).max(screen.top() + 20.0));
        let mut chosen: Option<Hit> = None;
        let mut close = false;
        let mut reopen_focus = self.palette.focus;

        // a click anywhere else closes the palette, like a menu
        egui::Area::new(Id::unique("meow-palette-scrim")).order(egui::Order::Foreground).fixed_pos(screen.min).interactable(true).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(if p.dark { 70 } else { 34 }));
            if resp.clicked() {
                close = true;
            }
        });

        let mut hits = self.palette_hits();
        let query = self.palette.query.clone();
        // best match first, the groups are a second key so the list reads in blocks
        hits.sort_by_key(|(s, _)| *s);
        let count = hits.len().min(160);
        hits.truncate(count);
        self.palette.selected = self.palette.selected.min(count.saturating_sub(1));
        let selected = self.palette.selected;
        let mode = self.palette.mode;

        egui::Area::new(Id::unique("meow-palette")).order(egui::Order::Tooltip).fixed_pos(at).show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(p.raised_high)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(crate::theme::radius(16)))
                .shadow(egui::epaint::Shadow { offset: [0, 14], blur: 44, spread: 0, color: Color32::from_black_alpha(if p.dark { 150 } else { 60 }) })
                .inner_margin(egui::Margin::same(10));
            frame.show(ui, |ui| {
                ui.set_width(width - 20.0);
                ui.horizontal(|ui| {
                    ui.label(icons::text(Icon::Search, 20.0).color(p.accent));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.palette.query)
                            .id(Id::unique("meow-palette-field"))
                            .hint_text(if mode == Mode::Text { "Search the text of every file" } else { "Type a command, a file, a target or an issue" })
                            .desired_width(ui.available_width() - 70.0)
                            .font(FontId::proportional(16.0)),
                    );
                    if reopen_focus || !field.has_focus() {
                        field.request_focus();
                        reopen_focus = false;
                        self.palette.focus = false;
                        // the arrow keys belong to the list, not to the text cursor
                        ui.ctx().memory_mut(|m| m.request_focus(field.id));
                    }
                    let hint = self.keymap.label(crate::keymap::Action::CommandPalette);
                    ui.label(RichText::new(hint).size(10.5).monospace().color(p.faint));
                });
                if self.palette.query != query {
                    self.palette.selected = 0;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for m in [Mode::All, Mode::Commands, Mode::Files, Mode::Text] {
                        let on = mode == m;
                        let b = egui::Button::new(RichText::new(m.word()).size(11.0).color(if on { p.on_accent } else { p.dim }))
                            .fill(if on { p.accent } else { Color32::TRANSPARENT })
                            .corner_radius(CornerRadius::same(crate::theme::radius(8)));
                        if ui.add(b).clicked() {
                            self.palette.mode = m;
                            self.palette.selected = 0;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{} results", hits.len())).size(10.5).color(p.faint));
                    });
                });
                ui.add_space(3.0);
                ui.separator();

                if hits.is_empty() {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, if self.palette.query.trim().is_empty() { "Type to search" } else { "Nothing matches" }, FontId::proportional(13.0), p.faint);
                } else {
                    egui::ScrollArea::vertical().id_salt("meow-palette-list").max_height(height - 106.0).auto_shrink([false, true]).show(ui, |ui| {
                        let mut current_group = "";
                        for (i, (_score, hit)) in hits.iter().enumerate() {
                            let group = hit_group(hit);
                            if group != current_group {
                                current_group = group;
                                ui.add_space(4.0);
                                ui.label(RichText::new(group.to_uppercase()).size(9.5).strong().color(p.faint));
                            }
                            if ui.push_id(i, |ui| palette_row(ui, &p, hit, i == selected, root.as_deref())).inner.clicked() {
                                chosen = Some(hit.clone());
                            }
                        }
                    });
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("↑↓ choose").size(10.0).color(p.faint));
                    ui.label(RichText::new("Enter run").size(10.0).color(p.faint));
                    ui.label(RichText::new("Esc close").size(10.0).color(p.faint));
                    if self.palette.mode == Mode::Text {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{} files indexed", self.palette.files.len())).size(10.0).color(p.faint));
                        });
                    }
                });
            });
        });

        // the list keys are read after the field so a typed letter is never taken for a shortcut
        let (up, down) = ctx.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
        ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::ArrowUp);
            i.consume_key(Modifiers::NONE, Key::ArrowDown);
        });
        if down {
            self.palette.selected = (self.palette.selected + 1).min(count.saturating_sub(1));
        } else if up {
            self.palette.selected = self.palette.selected.saturating_sub(1);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            if let Some((_, hit)) = hits.get(self.palette.selected) {
                chosen = Some(hit.clone());
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) || ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            close = true;
        }
        if let Some(hit) = chosen {
            self.palette.open = false;
            self.palette.query.clear();
            self.run_hit(ctx, hit);
        } else if close {
            self.palette.open = false;
            self.palette.query.clear();
        }
    }

    fn palette_hits(&self) -> Vec<(u32, Hit)> {
        let query = self.palette.query.trim().to_string();
        let mut out: Vec<(u32, Hit)> = Vec::new();
        let mode = self.palette.mode;
        if matches!(mode, Mode::All | Mode::Commands) {
            for command in self.palette_commands() {
                let title = command.title();
                if let Some(s) = score(&format!("{} {}", title, command.group()), &query) {
                    out.push((s, Hit::Command(command)));
                }
            }
        }
        if matches!(mode, Mode::All | Mode::Files) {
            let root = self.work.project.as_ref().map(|p| p.root.as_path());
            for path in &self.palette.files {
                let shown = root.and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path);
                let name = shown.to_string_lossy();
                if let Some(s) = score(&name, &query) {
                    // the name of the file counts more than the folders above it
                    let bonus = if path.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase().contains(&query.to_lowercase())) { 0 } else { 6 };
                    out.push((s + bonus + shown.components().count() as u32, Hit::File(path.clone())));
                }
            }
        }
        if matches!(mode, Mode::All) || (mode == Mode::Text && query.is_empty()) {
            if let Some(view) = &self.work.plan.view {
                for (i, step) in view.steps.iter().enumerate() {
                    if let Some(s) = score(&step.label, &query) {
                        out.push((s + 10, Hit::Step { id: i, label: step.label.clone() }));
                    }
                }
            }
            for (i, issue) in self.work.issues.iter().enumerate() {
                if let Some(s) = score(&issue.message, &query) {
                    out.push((s + 14, Hit::Issue { id: i, text: issue.message.clone() }));
                }
            }
        }
        if mode == Mode::Text {
            for hit in &self.palette.text {
                if let Hit::Line { path, text, .. } = hit {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if let Some(s) = score(&format!("{} {}", name, text), &query) {
                        out.push((s, hit.clone()));
                    }
                }
            }
        }
        out
    }

    fn palette_commands(&self) -> Vec<Command> {
        let mut out = vec![
            Command::Build,
            Command::Stop,
            Command::Clean,
            Command::Save,
            Command::SaveAll,
            Command::ToggleNavigator,
            Command::ToggleInspector,
            Command::ToggleLog,
            Command::ToggleTerminal,
            Command::NextProject,
            Command::OpenProject,
            Command::OpenFiles,
            Command::Theater,
            Command::Graph,
            Command::Studio,
            Command::Release,
            Command::SizeMap,
            Command::DeviceLab,
            Command::About,
        ];
        for tab in 0..SETTINGS_TABS.len() {
            out.push(Command::Settings(tab));
        }
        if let Some(project) = &self.work.project {
            for name in project.names(crate::project::Kind::Target) {
                out.push(Command::Scheme(name.to_string()));
                out.push(Command::BuildScheme(name.to_string()));
            }
            for kind in [crate::project::Kind::Deb, crate::project::Kind::Ipa] {
                for name in project.names(kind) {
                    out.push(Command::BuildScheme(name.to_string()));
                }
            }
        }
        out
    }

    fn run_hit(&mut self, ctx: &egui::Context, hit: Hit) {
        match hit {
            Hit::File(path) => self.open_file(&path, None),
            Hit::Line { path, line, .. } => self.open_file(&path, Some(line)),
            Hit::Issue { id, .. } => {
                if let Some(issue) = self.work.issues.get(id).cloned() {
                    if let Some(file) = issue.file {
                        self.open_file(&file, (issue.line > 0).then_some(issue.line));
                    }
                }
            }
            Hit::Step { id, .. } => {
                self.work.selection = crate::app::Selection::Step(id);
                self.work.nav_tab = crate::app::NavTab::Plan;
                self.work.show_nav = true;
            }
            Hit::Command(command) => match command {
                Command::Build => self.start_build(ctx),
                Command::Stop => self.stop_build(),
                Command::Clean => self.clean(ctx),
                Command::Save => self.save_doc(ctx, self.work.active),
                Command::SaveAll => self.save_all(ctx),
                Command::ToggleNavigator => self.work.show_nav = !self.work.show_nav,
                Command::ToggleInspector => self.work.show_inspector = !self.work.show_inspector,
                Command::ToggleLog => self.work.show_console = !self.work.show_console,
                Command::ToggleTerminal => self.run_action(crate::keymap::Action::ToggleTerminal, ctx),
                Command::NextProject => self.run_action(crate::keymap::Action::NextProject, ctx),
                Command::OpenProject => self.file_dialog = Some(crate::welcome::FileDialog::Project),
                Command::OpenFiles => self.file_dialog = Some(crate::welcome::FileDialog::Files),
                Command::Settings(tab) => {
                    self.settings_tab = tab;
                    self.show_settings = true;
                }
                Command::Theater => {
                    self.theater.selected = None;
                    self.theater.open = true;
                }
                Command::Graph => {
                    self.graph.selected = None;
                    self.graph.open = true;
                    self.graph.fitted = false;
                    self.graph.zoom = 1.0;
                    self.graph.pan = egui::Vec2::ZERO;
                }
                Command::Studio => self.studio.begin(self.settings.appearance),
                Command::Release => {
                    if let Some(project) = &self.work.project {
                        self.release.begin(project);
                    }
                }
                Command::SizeMap => {
                    self.sizemap.scanned = None;
                    self.sizemap.open = true;
                }
                Command::DeviceLab => self.device_lab.open = true,
                Command::About => self.show_about = true,
                Command::Scheme(name) => self.set_scheme(ctx, name, None),
                Command::BuildScheme(name) => {
                    self.set_scheme(ctx, name, None);
                    self.start_build(ctx);
                }
            },
        }
    }
}

fn hit_group(hit: &Hit) -> &'static str {
    match hit {
        Hit::Command(c) => c.group(),
        Hit::File(_) => "Files",
        Hit::Step { .. } => "Plan",
        Hit::Issue { .. } => "Issues",
        Hit::Line { .. } => "Text",
    }
}

fn hit_title(hit: &Hit, root: Option<&Path>) -> (String, String) {
    match hit {
        Hit::Command(c) => (c.title(), String::new()),
        Hit::File(path) => {
            let shown = root.and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path);
            (path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), shown.display().to_string())
        }
        Hit::Step { label, .. } => (label.clone(), "build step".to_string()),
        Hit::Issue { text, .. } => ("Issue".to_string(), text.clone()),
        Hit::Line { path, line, text } => {
            let shown = root.and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path);
            (format!("{}:{}", shown.display(), line), text.clone())
        }
    }
}

fn palette_row(ui: &mut Ui, p: &Colors, hit: &Hit, selected: bool, root: Option<&Path>) -> egui::Response {
    let (title, detail) = hit_title(hit, root);
    let height = if matches!(hit, Hit::Line { .. }) { 40.0 } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let radius = CornerRadius::same(crate::theme::radius(9));
    if selected {
        ui.painter().rect_filled(rect, radius, p.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, radius, p.hover);
    }
    let icon = match hit {
        Hit::Command(c) => c.icon(),
        Hit::File(_) => Icon::Doc,
        Hit::Step { .. } => Icon::Bolt,
        Hit::Issue { .. } => Icon::Warning,
        Hit::Line { .. } => Icon::Search,
    };
    icons::paint(ui.painter(), icon, Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(17.0, 17.0)), if selected { p.accent } else { p.dim });
    let color = p.text;
    let title_galley = ui.painter().layout_job(crate::widgets::single_line(title, FontId::proportional(13.0), color, rect.width() - 60.0));
    ui.painter().galley(pos2(rect.left() + 34.0, rect.top() + 6.0), title_galley, color);
    if !detail.is_empty() {
        let dim = ui.painter().layout_job(crate::widgets::single_line(detail, FontId::proportional(10.5), p.faint, rect.width() - 60.0));
        ui.painter().galley(pos2(rect.left() + 34.0, rect.bottom() - 15.0), dim, p.faint);
    }
    if selected {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, p.accent.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    }
    resp
}
