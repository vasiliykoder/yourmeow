// the theme studio: the whole look on one page, with a live preview and a small theme file that can
// be carried between machines. the accent can also be taken from the bundled paw.

use crate::app::App;
use crate::icons::{self, Icon};
use crate::langicons;
use crate::settings::{self, Appearance, Backdrop, Corners, Design, Mode};
use crate::theme::{self, Palette};
use crate::widgets;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, Ui};

#[derive(Default)]
pub struct Studio {
    pub open: bool,
    pub draft: Appearance,
    // what the window looked like when the studio opened, for cancel
    pub base: Appearance,
    pub name: String,
    pub hex: String,
    pub status: String,
    pub logo: Option<Color32>,
}

impl Studio {
    pub fn begin(&mut self, appearance: Appearance) {
        self.open = true;
        self.draft = appearance;
        self.base = appearance;
        self.hex = settings::hex_of(appearance.hue, appearance.saturation, appearance.brightness);
        self.status.clear();
        self.logo = logo_accent();
        if self.name.is_empty() {
            self.name = "yourmeow".to_string();
        }
    }
}

// the average color of the paw, weighted by opacity and saturation so the dark outline does not
// wash the ember out
pub fn logo_accent() -> Option<Color32> {
    let image = meow::png::decode_png(langicons::APP_LARGE).ok()?;
    if image.w == 0 || image.h == 0 || image.px.len() < image.w * image.h * 4 {
        return None;
    }
    let (mut r, mut g, mut b, mut weight) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for px in image.px.chunks_exact(4) {
        let alpha = px[3] as f64 / 255.0;
        if alpha < 0.5 {
            continue;
        }
        let (rf, gf, bf) = (px[0] as f64 / 255.0, px[1] as f64 / 255.0, px[2] as f64 / 255.0);
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
        let w = alpha * (0.15 + saturation * saturation);
        r += rf * w;
        g += gf * w;
        b += bf * w;
        weight += w;
    }
    if weight <= 0.0 {
        return None;
    }
    let (r, g, b) = ((r / weight * 255.0).round().clamp(0.0, 255.0) as u8, (g / weight * 255.0).round().clamp(0.0, 255.0) as u8, (b / weight * 255.0).round().clamp(0.0, 255.0) as u8);
    (r as u16 + g as u16 + b as u16 > 24).then_some(Color32::from_rgb(r, g, b))
}

pub fn render_theme(a: &Appearance) -> String {
    format!(
        "mode={}\ndesign={}\ncorners={}\nbackdrop={}\nhue={:.2}\nsaturation={:.3}\nbrightness={:.3}\nreduce_motion={}\nbackdrop_blur={}\n",
        a.mode.word(), a.design.word(), a.corners.word(), a.backdrop.word(), a.hue, a.saturation, a.brightness, a.reduce_motion, a.backdrop_blur
    )
}

// a theme file holds only what it names; a line with an unknown word is skipped, so a theme from a
// newer yourmeow still loads. a file with no known line is not a theme.
pub fn parse_theme(text: &str) -> Option<Appearance> {
    let mut a = Appearance::default();
    let mut known = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "mode" => {
                if let Some(v) = Mode::parse(value) {
                    a.mode = v;
                    known = true;
                }
            }
            "design" => {
                if let Some(v) = Design::parse(value) {
                    a.design = v;
                    known = true;
                }
            }
            "corners" => {
                if let Some(v) = Corners::parse(value) {
                    a.corners = v;
                    known = true;
                }
            }
            "backdrop" => {
                if let Some(v) = Backdrop::parse(value) {
                    a.backdrop = v;
                    known = true;
                }
            }
            "hue" => {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() {
                        a.hue = v.rem_euclid(360.0);
                        known = true;
                    }
                }
            }
            "saturation" => {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() {
                        a.saturation = v.clamp(0.0, 1.0);
                        known = true;
                    }
                }
            }
            "brightness" => {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() {
                        a.brightness = v.clamp(0.0, 1.0);
                        known = true;
                    }
                }
            }
            "reduce_motion" => {
                if let Some(v) = flag(value) {
                    a.reduce_motion = v;
                    known = true;
                }
            }
            "backdrop_blur" => {
                if let Some(v) = flag(value) {
                    a.backdrop_blur = v;
                    known = true;
                }
            }
            "accent" => {
                if let Some((h, s, b)) = settings::from_hex(value) {
                    a.hue = h;
                    a.saturation = s;
                    a.brightness = b;
                    known = true;
                }
            }
            _ => {}
        }
    }
    known.then_some(a)
}

fn flag(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn swatch(ui: &mut Ui, p: &Palette, color: Color32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(52.0, 42.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 13.0)), CornerRadius::same(crate::theme::radius(8)), color);
    ui.painter().rect_stroke(rect, CornerRadius::same(crate::theme::radius(8)), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, label, FontId::proportional(9.5), p.faint);
}

fn preview(ui: &mut Ui, a: &Appearance, p: &Palette) {
    let width = ui.available_width().min(258.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 168.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(crate::theme::radius(16));
    painter.rect_filled(rect, radius, p.window);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    let inner = rect.shrink(10.0);
    let toolbar = Rect::from_min_size(inner.min, vec2(inner.width(), 20.0));
    painter.rect_filled(toolbar, CornerRadius::same(crate::theme::radius(7)), p.card);
    painter.circle_filled(pos2(toolbar.left() + 9.0, toolbar.center().y), 3.0, p.accent);
    painter.rect_filled(Rect::from_min_size(pos2(toolbar.left() + 18.0, toolbar.center().y - 2.0), vec2(34.0, 4.0)), 2, p.faint);
    let button = Rect::from_min_size(pos2(toolbar.right() - 38.0, toolbar.center().y - 6.0), vec2(30.0, 12.0));
    painter.rect_filled(button, CornerRadius::same(crate::theme::radius(6)), p.accent);
    painter.text(button.center(), Align2::CENTER_CENTER, "Build", FontId::proportional(7.0), p.on_accent);
    let side = Rect::from_min_size(pos2(inner.left(), toolbar.bottom() + 8.0), vec2(inner.width() * 0.27, inner.bottom() - toolbar.bottom() - 8.0));
    painter.rect_filled(side, CornerRadius::same(crate::theme::radius(8)), p.card);
    let body = Rect::from_min_max(pos2(side.right() + 8.0, side.top()), inner.max);
    painter.rect_filled(body, CornerRadius::same(crate::theme::radius(8)), p.card);
    painter.rect_filled(Rect::from_min_size(body.min + vec2(8.0, 6.0), vec2(24.0, 3.0)), 1, p.faint);
    for (i, w) in [0.62f32, 0.44, 0.72, 0.36, 0.55, 0.30].iter().enumerate() {
        let y = body.top() + 18.0 + i as f32 * 11.0;
        let color = if i == 2 { p.accent } else if i == 4 { p.tertiary } else { p.dim };
        painter.rect_filled(Rect::from_min_size(pos2(body.left() + 8.0, y), vec2((body.width() - 16.0) * w, 4.0)), 2, color.gamma_multiply(0.7));
    }
    painter.text(rect.left_bottom() + vec2(12.0, -8.0), Align2::LEFT_BOTTOM, format!("{} · {}", design_name(a.design), if matches!(a.mode, Mode::Light) { "light" } else { "dark" }), FontId::proportional(9.5), p.faint);
}

fn design_name(d: Design) -> &'static str {
    match d {
        Design::Studio => "yourmeow Studio",
        Design::Material => "Material You",
        Design::Xcode => "Xcode",
    }
}

fn segment(ui: &mut Ui, p: &Palette, current: bool, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(11.5).color(if current { p.on_accent } else { p.dim }))
        .fill(if current { p.accent } else { p.field })
        .corner_radius(CornerRadius::same(crate::theme::radius(8)));
    ui.add(button)
}

impl App {
    pub fn theme_studio(&mut self, ctx: &egui::Context) {
        if !self.studio.open {
            return;
        }
        let mut close = false;
        let mut apply = false;
        let mut cancel = false;
        let mut save = false;
        let mut load = false;
        let mut match_logo = false;
        let before = self.studio.draft;
        let id = Id::unique("yourmeow-theme-studio");
        let width = (ctx.content_rect().width() - 120.0).clamp(520.0, 760.0);
        let height = (ctx.content_rect().height() - 110.0).clamp(420.0, 720.0);
        let modal = crate::overlay::show(ctx, id, 22, |ui| {
            let p = Palette::of(ui);
            ui.set_width(width);
            ui.horizontal(|ui| {
                icons::paint(ui.painter(), Icon::Palette, Rect::from_center_size(ui.cursor().left_center() + vec2(13.0, 0.0), vec2(22.0, 22.0)), p.accent);
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Theme Studio").size(19.0).strong());
                    ui.label(RichText::new("shape the whole window, then keep the theme").size(11.5).color(p.dim));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().id_salt("theme-studio-body").max_height(height - 120.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(258.0, 168.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        preview(ui, &self.studio.draft, &p);
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            swatch(ui, &p, p.accent, "accent");
                            swatch(ui, &p, p.accent_soft, "soft");
                            swatch(ui, &p, p.text, "text");
                            swatch(ui, &p, p.card, "card");
                        });
                        ui.add_space(6.0);
                        if self.studio.logo.is_some() {
                            if ui.add(egui::Button::new(RichText::new("Match the logo").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                                match_logo = true;
                            }
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(if self.studio.logo.is_some() {
                            "the bundled paw sets the hue; the rest follows".to_string()
                        } else {
                            "the bundled paw could not be read".to_string()
                        }).size(10.5).color(p.faint));
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                widgets::caption(ui, "Design");
                ui.horizontal_wrapped(|ui| {
                    for d in Design::ALL.iter().copied() {
                        if segment(ui, &p, self.studio.draft.design == d, design_name(d)).clicked() {
                            self.studio.draft.design = d;
                            self.studio.draft.corners = d.corners();
                        }
                    }
                });
                ui.add_space(8.0);
                widgets::caption(ui, "Mode");
                ui.horizontal(|ui| {
                    for m in [Mode::System, Mode::Dark, Mode::Light] {
                        let label = match m { Mode::System => "System", Mode::Dark => "Dark", Mode::Light => "Light" };
                        if segment(ui, &p, self.studio.draft.mode == m, label).clicked() {
                            self.studio.draft.mode = m;
                        }
                    }
                });
                ui.add_space(8.0);
                widgets::caption(ui, "Corners");
                ui.horizontal(|ui| {
                    for c in Corners::ALL.iter().copied() {
                        let label = match c { Corners::Sharp => "Sharp", Corners::Soft => "Soft", Corners::Round => "Round" };
                        if segment(ui, &p, self.studio.draft.corners == c, label).clicked() {
                            self.studio.draft.corners = c;
                        }
                    }
                });
                ui.add_space(8.0);
                widgets::caption(ui, "Backdrop");
                ui.horizontal(|ui| {
                    for b in Backdrop::ALL.iter().copied() {
                        let label = match b { Backdrop::Solid => "Solid", Backdrop::Glow => "Glow", Backdrop::Grid => "Grid" };
                        if segment(ui, &p, self.studio.draft.backdrop == b, label).clicked() {
                            self.studio.draft.backdrop = b;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        widgets::caption(ui, "Accent");
                        widgets::settings_slider(ui, egui::Slider::new(&mut self.studio.draft.hue, 0.0..=360.0).text("Hue"));
                        widgets::settings_slider(ui, egui::Slider::new(&mut self.studio.draft.saturation, 0.0..=1.0).text("Saturation"));
                        widgets::settings_slider(ui, egui::Slider::new(&mut self.studio.draft.brightness, 0.0..=1.0).text("Brightness"));
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        widgets::caption(ui, "Hex");
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                            ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius(6)), self.studio.draft.accent());
                            let field = ui.add(egui::TextEdit::singleline(&mut self.studio.hex).desired_width(92.0).char_limit(7).font(FontId::monospace(12.0)));
                            if field.changed() {
                                if let Some((h, s, b)) = settings::from_hex(&self.studio.hex) {
                                    self.studio.draft.hue = h;
                                    self.studio.draft.saturation = s;
                                    self.studio.draft.brightness = b;
                                }
                            }
                        });
                    });
                });
                ui.add_space(10.0);
                widgets::caption(ui, "Presets");
                let columns = 5;
                let size = 28.0;
                let gap = 8.0;
                for row in 0..2 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for col in 0..columns {
                            let i = row * columns + col;
                            let (h, s) = settings::PRESETS[i];
                            let color = settings::preset_color(i);
                            let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
                            ui.painter().circle_filled(rect.center(), size / 2.0, color);
                            let chosen = (self.studio.draft.hue - h).abs() < 0.5 && (self.studio.draft.saturation - s).abs() < 0.005;
                            if chosen {
                                ui.painter().circle_stroke(rect.center(), size / 2.0, Stroke::new(2.0, p.text));
                            } else if resp.hovered() {
                                ui.painter().circle_stroke(rect.center(), size / 2.0, Stroke::new(1.0, p.border));
                            }
                            if resp.clicked() {
                                self.studio.draft.hue = h;
                                self.studio.draft.saturation = s;
                                self.studio.draft.brightness = 1.0;
                            }
                            resp.on_hover_text(if i == 9 { "grey".to_string() } else { format!("preset {}", i + 1) });
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
                widgets::caption(ui, "Theme file");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.studio.name).hint_text("name").desired_width(150.0));
                    if ui.add(egui::Button::new(RichText::new("Save…").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        save = true;
                    }
                    if ui.add(egui::Button::new(RichText::new("Load…").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        load = true;
                    }
                });
                if !self.studio.status.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&self.studio.status).size(11.0).color(p.dim));
                }
                ui.add_space(6.0);
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Cancel").size(12.5)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                    cancel = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Apply").size(12.5).color(p.on_accent)).fill(p.accent).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        apply = true;
                    }
                    ui.label(RichText::new("the preview already follows every change").size(10.5).color(p.faint));
                });
            });
        });

        // a live preview: the window itself is redrawn with the draft, so sliders feel immediate
        if self.studio.draft != before || match_logo {
            if match_logo {
                if let Some(color) = self.studio.logo {
                    let hex = format!("{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
                    if let Some((h, s, b)) = settings::from_hex(&hex) {
                        self.studio.draft.hue = h;
                        self.studio.draft.saturation = s;
                        self.studio.draft.brightness = b;
                        self.studio.hex = hex;
                    }
                }
            }
            theme::apply(ctx, &self.studio.draft);
            self.settings.appearance = self.studio.draft;
            if !ctx.egui_wants_keyboard_input() {
                self.studio.hex = settings::hex_of(self.studio.draft.hue, self.studio.draft.saturation, self.studio.draft.brightness);
            }
        }

        if save {
            let name = if self.studio.name.trim().is_empty() { "yourmeow" } else { self.studio.name.trim() };
            if let Some(path) = crate::file_dialog::new("Save theme", None).add_filter("Yourmeow theme", &["theme"]).set_file_name(format!("{name}.theme")).save_file() {
                match std::fs::write(&path, render_theme(&self.studio.draft)) {
                    Ok(()) => self.studio.status = format!("saved {}", path.display()),
                    Err(e) => self.studio.status = format!("could not save: {e}"),
                }
            }
        }
        if load {
            if let Some(path) = crate::file_dialog::new("Load theme", None).add_filter("Yourmeow theme", &["theme"]).pick_file() {
                match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| parse_theme(&text).ok_or_else(|| "no theme settings in the file".to_string())) {
                    Ok(a) => {
                        self.studio.draft = a;
                        self.studio.hex = settings::hex_of(a.hue, a.saturation, a.brightness);
                        self.studio.status = format!("loaded {}", path.display());
                    }
                    Err(e) => self.studio.status = format!("could not load: {e}"),
                }
            }
        }

        if cancel {
            theme::apply(ctx, &self.studio.base);
            self.settings.appearance = self.studio.base;
            self.studio.open = false;
        } else if apply {
            let mut new = self.settings.clone();
            new.appearance = self.studio.draft;
            self.apply_settings(ctx, new);
            self.studio.open = false;
        } else if modal.should_close() || close {
            theme::apply(ctx, &self.studio.base);
            self.settings.appearance = self.studio.base;
            self.studio.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_survives_the_file() {
        let a = Appearance { mode: Mode::Light, hue: 212.0, saturation: 0.76, brightness: 0.8, design: Design::Material, corners: Corners::Round, backdrop: Backdrop::Grid, reduce_motion: true, backdrop_blur: false };
        let text = render_theme(&a);
        assert_eq!(parse_theme(&text), Some(a));
    }

    #[test]
    fn a_theme_with_an_accent_hex_and_unknown_lines_loads() {
        let a = parse_theme("# a theme\naccent=FF8800\nfuture_key=1\n").unwrap();
        assert!(a.hue > 20.0 && a.hue < 40.0);
        assert!(a.saturation > 0.9);
    }

    #[test]
    fn a_file_without_theme_words_is_not_a_theme() {
        assert_eq!(parse_theme("hello=world\n"), None);
    }
}
