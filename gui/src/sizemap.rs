// the size map: open a deb or an ipa and see what takes the room, as a treemap of the files inside.
// the sizes are the real ones: a gzip data member is unpacked, a zip is read from its directory.

use crate::app::App;
use crate::icons::{self, Icon};
use crate::settings;
use crate::theme::Palette;
use crate::widgets;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub bytes: u64,
}

#[derive(Clone)]
pub struct Scan {
    pub path: PathBuf,
    pub archive: u64,
    pub total: u64,
    pub entries: Vec<Entry>,
    // how the numbers were read, shown in the header
    pub source: String,
}

#[derive(Default)]
pub struct SizeMap {
    pub open: bool,
    pub target: usize,
    pub selected: Option<usize>,
    pub scanned: Option<Scan>,
    pub error: Option<String>,
}

pub fn human(bytes: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, units[unit])
    } else if value >= 100.0 {
        format!("{value:.0} {}", units[unit])
    } else {
        format!("{value:.1} {}", units[unit])
    }
}

fn octal(field: &[u8]) -> u64 {
    let text: String = field.iter().take_while(|b| **b != 0 && **b != b' ').map(|b| *b as char).collect();
    u64::from_str_radix(text.trim(), 8).unwrap_or(0)
}

fn tar_entries(bytes: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut long_name: Option<String> = None;
    while at + 512 <= bytes.len() && out.len() < 20_000 {
        let header = &bytes[at..at + 512];
        if header.iter().all(|b| *b == 0) {
            break;
        }
        let raw: String = header[..100].iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
        let prefix: String = header[345..500].iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
        let size = octal(&header[124..136]) as usize;
        let kind = header[156];
        let body = at + 512;
        if body + size > bytes.len() {
            break;
        }
        if kind == b'L' {
            long_name = Some(String::from_utf8_lossy(&bytes[body..body + size]).trim_end_matches('\0').to_string());
        } else {
            let name = long_name.take().unwrap_or_else(|| if prefix.is_empty() || prefix.starts_with("././@") { raw.clone() } else { format!("{prefix}/{raw}") });
            if matches!(kind, 0 | b'0' | b'7') && size > 0 {
                out.push(Entry { name: name.trim_start_matches("./").to_string(), bytes: size as u64 });
            }
        }
        at = body + size.div_ceil(512) * 512;
    }
    out
}

fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 18 || bytes[0] != 0x1f || bytes[1] != 0x8b {
        return Err("not a gzip member".to_string());
    }
    let flags = bytes[3];
    let mut at = 10usize;
    if flags & 4 != 0 {
        let xlen = u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
        at += 2 + xlen;
    }
    if flags & 8 != 0 {
        while at < bytes.len() && bytes[at] != 0 {
            at += 1;
        }
        at += 1;
    }
    if flags & 16 != 0 {
        while at < bytes.len() && bytes[at] != 0 {
            at += 1;
        }
        at += 1;
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let end = bytes.len().checked_sub(8).ok_or("truncated gzip trailer")?;
    if at >= end {
        return Err("empty gzip body".to_string());
    }
    meow::png::inflate(&bytes[at..end], 1 << 31)
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<Entry>, depth: usize) {
    if depth > 24 || out.len() >= 20_000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() {
            walk(&path, base, out, depth + 1);
        } else if kind.is_file() {
            if let Ok(meta) = entry.metadata() {
                let name = path.strip_prefix(base).unwrap_or(&path).to_string_lossy().into_owned();
                out.push(Entry { name, bytes: meta.len() });
            }
        }
    }
}

pub fn scan(path: &Path) -> Result<Scan, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let archive = bytes.len() as u64;
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut entries = Vec::new();
    let source;
    match extension.as_str() {
        "deb" => {
            source = "deb archive, data member unpacked".to_string();
            let members = meow::pack::ar_members(&bytes)?;
            let mut at = 8usize;
            for (name, size) in members {
                let body = bytes.get(at + 60..at + 60 + size).unwrap_or(&[]);
                if name.starts_with("data.tar") {
                    if name.ends_with(".gz") {
                        match gunzip(body) {
                            Ok(tar) => entries.extend(tar_entries(&tar)),
                            Err(e) => return Err(format!("{name}: {e}")),
                        }
                    } else if name.ends_with(".tar") {
                        entries.extend(tar_entries(body));
                    } else {
                        // an xz or zstd member is kept whole; the map still says how big it is
                        entries.push(Entry { name, bytes: size as u64 });
                    }
                } else {
                    entries.push(Entry { name, bytes: size as u64 });
                }
                at += 60 + size + size % 2;
            }
        }
        "ipa" | "zip" => {
            source = "zip directory".to_string();
            for item in meow::zip::list(&bytes)? {
                if item.usize_ > 0 && !item.name.ends_with('/') {
                    entries.push(Entry { name: item.name, bytes: item.usize_ as u64 });
                }
            }
        }
        "app" => {
            source = "app bundle".to_string();
            walk(path, path, &mut entries, 0);
        }
        _ => {
            source = "one file".to_string();
            entries.push(Entry { name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string()), bytes: archive });
        }
    }
    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    let total = entries.iter().map(|e| e.bytes).sum();
    Ok(Scan { path: path.to_path_buf(), archive, total, entries, source })
}

// the worst aspect ratio of a row of areas on a side, the number squarify tries to keep small
fn worst(row: &[f64], side: f64) -> f64 {
    let sum: f64 = row.iter().sum();
    if sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let max = row.iter().copied().fold(0.0f64, f64::max);
    let min = row.iter().copied().fold(f64::INFINITY, f64::min);
    (side * side * max / (sum * sum)).max(sum * sum / (side * side * min))
}

fn place(row: &[(usize, f64)], rect: Rect, out: &mut [Rect]) -> Rect {
    let sum: f64 = row.iter().map(|(_, a)| *a).sum();
    if sum <= 0.0 {
        return rect;
    }
    if rect.width() >= rect.height() {
        let width = (sum / rect.height().max(1.0) as f64) as f32;
        let mut y = rect.top();
        for (n, (index, area)) in row.iter().enumerate() {
            let h = if n + 1 == row.len() { rect.bottom() - y } else { (*area / sum) as f32 * rect.height() };
            if let Some(slot) = out.get_mut(*index) {
                *slot = Rect::from_min_size(pos2(rect.left(), y), vec2(width, h.max(0.0)));
            }
            y += h;
        }
        Rect::from_min_max(pos2(rect.left() + width, rect.top()), rect.max)
    } else {
        let height = (sum / rect.width().max(1.0) as f64) as f32;
        let mut x = rect.left();
        for (n, (index, area)) in row.iter().enumerate() {
            let w = if n + 1 == row.len() { rect.right() - x } else { (*area / sum) as f32 * rect.width() };
            if let Some(slot) = out.get_mut(*index) {
                *slot = Rect::from_min_size(pos2(x, rect.top()), vec2(w.max(0.0), height));
            }
            x += w;
        }
        Rect::from_min_max(pos2(rect.left(), rect.top() + height), rect.max)
    }
}

fn run(items: &[(usize, f64)], rect: Rect, out: &mut [Rect]) {
    if items.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let side = rect.width().min(rect.height()) as f64;
    let mut row: Vec<(usize, f64)> = Vec::new();
    let mut best = f64::INFINITY;
    let mut split = items.len();
    for (i, item) in items.iter().enumerate() {
        let mut trial = row.clone();
        trial.push(*item);
        let areas: Vec<f64> = trial.iter().map(|(_, a)| *a).collect();
        let ratio = worst(&areas, side);
        if ratio > best && !row.is_empty() {
            split = i;
            break;
        }
        row = trial;
        best = ratio;
    }
    let rest = place(&row, rect, out);
    if split < items.len() {
        run(&items[split..], rest, out);
    }
}

// the rectangles of a squarified treemap, in the order of the weights
pub fn squarify(weights: &[f64], rect: Rect) -> Vec<Rect> {
    let total: f64 = weights.iter().copied().filter(|w| w.is_finite() && *w > 0.0).sum();
    if total <= 0.0 {
        return vec![Rect::NOTHING; weights.len()];
    }
    let scale = (rect.width() * rect.height()) as f64 / total;
    let mut order: Vec<(usize, f64)> = weights.iter().enumerate().map(|(i, w)| (i, if w.is_finite() && *w > 0.0 { *w * scale } else { 0.0 })).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = vec![Rect::NOTHING; weights.len()];
    // a zero area cannot be laid out, it keeps the nothing rectangle
    order.retain(|(_, a)| *a > 0.0);
    run(&order, rect, &mut out);
    out
}

fn color_for(i: usize, dark: bool, accent: Color32) -> Color32 {
    // the palette is not a hue wheel, so the accent is read back and the files fan out from it
    let hex = format!("{:02X}{:02X}{:02X}", accent.r(), accent.g(), accent.b());
    let base = settings::from_hex(&hex).map_or(24.0, |(h, _, _)| h);
    let hue = (base + 137.508 * i as f32).rem_euclid(360.0);
    let saturation = 0.55 + 0.08 * (i % 3) as f32;
    let value = if dark { 0.52 + 0.07 * (i % 4) as f32 } else { 0.88 };
    let [r, g, b] = settings::hsv_to_rgb(hue, saturation, value);
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

impl App {
    pub fn size_map(&mut self, ctx: &egui::Context) {
        if !self.sizemap.open {
            return;
        }
        let paths = self.work.project.as_ref().map(|p| p.package_paths()).unwrap_or_default();
        // the first package is the natural subject of the map, and an empty list still opens the tool
        if self.sizemap.scanned.is_none() && self.sizemap.error.is_none() {
            if let Some((_, _, path)) = paths.get(self.sizemap.target.min(paths.len().saturating_sub(1))).filter(|(_, _, p)| p.is_file()) {
                match scan(path) {
                    Ok(scan) => self.sizemap.scanned = Some(scan),
                    Err(e) => self.sizemap.error = Some(e),
                }
            }
        }
        let mut close = false;
        let mut selected = self.sizemap.selected;
        let scan = self.sizemap.scanned.clone();
        let error = self.sizemap.error.clone();
        let id = egui::Id::unique("yourmeow-size-map");
        let width = (ctx.content_rect().width() - 100.0).clamp(440.0, 920.0);
        let height = (ctx.content_rect().height() - 120.0).clamp(360.0, 660.0);
        let modal = crate::overlay::show(ctx, id, 22, |ui| {
            let p = Palette::of(ui);
            ui.set_width(width);
            ui.set_height(height);
            ui.horizontal(|ui| {
                icons::paint(ui.painter(), Icon::Data, Rect::from_center_size(ui.cursor().left_center() + vec2(13.0, 0.0), vec2(22.0, 22.0)), p.accent);
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Size map").size(19.0).strong());
                    ui.label(RichText::new("every file of the package, by the room it takes").size(11.5).color(p.dim));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if paths.is_empty() {
                    ui.label(RichText::new("no deb or ipa in meow.toml").size(12.0).color(p.dim));
                } else {
                    let current = paths.get(self.sizemap.target.min(paths.len() - 1));
                    egui::ComboBox::from_id_salt("sizemap-target")
                        .selected_text(current.map(|(kind, name, _)| format!("{} · {}", kind.singular(), name)).unwrap_or_else(|| "package".to_string()))
                        .width(250.0)
                        .show_ui(ui, |ui| {
                            for (i, (kind, name, path)) in paths.iter().enumerate() {
                                let label = format!("{} · {}  {}", kind.singular(), name, if path.is_file() { "" } else { "(not built)" });
                                if ui.selectable_label(self.sizemap.target == i, label).clicked() {
                                    self.sizemap.target = i;
                                    self.sizemap.selected = None;
                                    self.sizemap.scanned = None;
                                    self.sizemap.error = None;
                                }
                            }
                        });
                    if ui.add(egui::Button::new(RichText::new("Rescan").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        self.sizemap.scanned = None;
                        self.sizemap.error = None;
                    }
                }
                if let Some(scan) = &scan {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{} files · {} unpacked", scan.entries.len(), human(scan.total))).size(11.5).color(p.dim));
                        ui.label(RichText::new(human(scan.archive)).size(11.5).color(p.faint));
                    });
                }
            });
            ui.add_space(8.0);

            if let Some(error) = &error {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(icons::text(Icon::Warning, 30.0).color(p.error));
                    ui.add_space(6.0);
                    ui.label(RichText::new("This package could not be read").size(13.5).color(p.text));
                    ui.label(RichText::new(error).size(11.5).color(p.dim));
                });
                ui.add_space(16.0);
                return;
            }
            let Some(scan) = &scan else {
                ui.add_space(46.0);
                ui.vertical_centered(|ui| {
                    ui.label(icons::text(Icon::Data, 32.0).color(p.faint));
                    ui.add_space(6.0);
                    ui.label(RichText::new(if paths.is_empty() { "Build a package first" } else { "Choose a built package" }).size(13.0).color(p.dim));
                    ui.label(RichText::new("a deb is opened down to its data member, an ipa from its zip directory").size(11.0).color(p.faint));
                });
                ui.add_space(46.0);
                return;
            };

            let top: Vec<usize> = (0..scan.entries.len()).take(400).collect();
            let weights: Vec<f64> = top.iter().map(|i| scan.entries[*i].bytes as f64).collect();
            let rects = squarify(&weights, Rect::from_min_size(pos2(0.0, 0.0), vec2(width - 56.0, height - 148.0)));
            let (canvas, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (height - 148.0).max(160.0)), Sense::click());
            ui.painter().rect_filled(canvas, CornerRadius::same(crate::theme::radius(12)), p.field);
            let clip = ui.painter().with_clip_rect(canvas);
            let mut hovered = None;
            let pointer = resp.hover_pos();
            for (n, (i, rect)) in top.iter().zip(rects.iter()).enumerate() {
                let placed = Rect::from_min_size(canvas.min + rect.min.to_vec2(), rect.size());
                let color = color_for(n, p.dark, p.accent);
                let chosen = selected == Some(*i);
                clip.rect_filled(placed.shrink(1.0), CornerRadius::same(crate::theme::radius(4)), if chosen { widgets::mix(color, p.text, 0.24) } else { color });
                if placed.width() > 54.0 && placed.height() > 18.0 {
                    let entry = &scan.entries[*i];
                    let name = entry.name.rsplit('/').next().unwrap_or(&entry.name);
                    let galley = clip.layout_job(widgets::single_line(name.to_string(), FontId::proportional(10.0), p.text, placed.width() - 6.0));
                    clip.galley(pos2(placed.left() + 3.0, placed.top() + 2.0), galley, p.text);
                    if placed.height() > 32.0 {
                        clip.text(pos2(placed.left() + 3.0, placed.top() + 15.0), Align2::LEFT_TOP, human(entry.bytes), FontId::proportional(9.0), p.text.gamma_multiply(0.8));
                    }
                }
                if pointer.is_some_and(|pt| placed.contains(pt)) {
                    hovered = Some(*i);
                }
            }
            if let Some(i) = hovered {
                if let Some(entry) = scan.entries.get(i) {
                    resp.clone().on_hover_text(format!("{}\n{} · {:.1}% of the files", entry.name, human(entry.bytes), entry.bytes as f64 / scan.total.max(1) as f64 * 100.0));
                }
            }
            if resp.clicked() {
                selected = hovered;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if let Some(i) = selected.and_then(|i| scan.entries.get(i)) {
                    ui.label(RichText::new(&i.name).size(11.5).strong());
                    ui.label(RichText::new(format!("{} · {:.1}%", human(i.bytes), i.bytes as f64 / scan.total.max(1) as f64 * 100.0)).size(11.0).color(p.dim));
                } else {
                    ui.label(RichText::new(format!("{} · {}", scan.path.display(), scan.source)).size(11.0).color(p.faint));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("click a block to keep it here").size(10.5).color(p.faint));
                    });
                }
            });
        });
        self.sizemap.selected = selected;
        if modal.should_close() || close {
            self.sizemap.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_treemap_fills_its_rectangle_without_overlap() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
        let rects = squarify(&[100.0, 50.0, 25.0, 25.0], rect);
        assert_eq!(rects.len(), 4);
        let area: f32 = rects.iter().map(|r| r.width() * r.height()).sum();
        assert!((area - 60_000.0).abs() < 1.0, "area {area}");
        for r in &rects {
            assert!(r.left() >= rect.left() - 0.01 && r.right() <= rect.right() + 0.01);
            assert!(r.top() >= rect.top() - 0.01 && r.bottom() <= rect.bottom() + 0.01);
        }
    }

    #[test]
    fn empty_and_zero_weights_are_harmless() {
        assert_eq!(squarify(&[], Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0))).len(), 0);
        let rects = squarify(&[0.0, 0.0], Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)));
        assert_eq!(rects.len(), 2);
        assert!(rects.iter().all(|r| *r == Rect::NOTHING));
    }

    #[test]
    fn a_tar_member_is_read_back() {
        let mut tar = meow::tar::Tar::new(0);
        tar.file("usr/bin/demo", 0o755, b"hello").unwrap();
        tar.file("Library/MobileSubstrate/DynamicLibraries/demo.plist", 0o644, b"x").unwrap();
        let bytes = meow::deflate::gzip(&tar.finish()).unwrap();
        let entries = tar_entries(&gunzip(&bytes).unwrap());
        assert!(entries.iter().any(|e| e.name == "usr/bin/demo" && e.bytes == 5));
        assert!(entries.iter().any(|e| e.name.ends_with("demo.plist")));
    }

    #[test]
    fn sizes_are_readable() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(2048), "2.0 KiB");
        assert_eq!(human(5 * 1024 * 1024), "5.0 MiB");
    }
}
