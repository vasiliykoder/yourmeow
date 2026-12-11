// the device lab: the machines worth trying a build on, what Brighton can boot today, and the
// shortest path from the newest package to a running guest.

use crate::app::App;
use crate::icons::{self, Icon};
use crate::theme::Palette;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke};
use std::path::{Path, PathBuf};

pub struct Device {
    pub name: &'static str,
    pub chip: &'static str,
    pub os: &'static str,
    pub detail: &'static str,
    pub ready: bool,
}

pub const DEVICES: [Device; 4] = [
    Device {
        name: "iPod touch (4th generation)",
        chip: "Apple A4 · ARMv7",
        os: "iOS 6.1.6",
        detail: "Brighton boots this guest today. The closest thing to the iPhone 4S that runs on a desktop.",
        ready: true,
    },
    Device {
        name: "iPod touch (3rd generation)",
        chip: "S5L8922 · ARMv7",
        os: "iOS 5.1.1",
        detail: "Also emulated by Brighton. Useful for checking a build below iOS 6.",
        ready: true,
    },
    Device {
        name: "iPad (1st generation)",
        chip: "Apple A4 · ARMv7",
        os: "iOS 5.1.1",
        detail: "The tablet shape of the same SoC family, for a layout with more room.",
        ready: true,
    },
    Device {
        name: "iPhone 4S",
        chip: "Apple A5 · ARMv7",
        os: "iOS 6.1.3",
        detail: "The classicradar target. Install the IPA on the real phone: Brighton emulates up to iOS 6.1.6 but not the A5.",
        ready: false,
    },
];

#[derive(Default)]
pub struct DeviceLab {
    pub open: bool,
    pub selected: usize,
}

// the package to hand to Brighton: the newest built deb or ipa in the project, else any package in
// the build folder. only files that are actually there are considered.
pub fn newest_package(project: Option<&crate::project::Project>) -> Option<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Some(project) = project {
        for (_, _, path) in project.package_paths() {
            if let Ok(meta) = std::fs::metadata(&path) {
                if meta.is_file() {
                    found.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), path));
                }
            }
        }
        if found.is_empty() {
            for dir in [project.root.join("build"), project.root.join("packages")] {
                collect_packages(&dir, 0, &mut found);
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().next().map(|(_, path)| path)
}

fn collect_packages(dir: &Path, depth: usize, out: &mut Vec<(std::time::SystemTime, PathBuf)>) {
    if depth > 4 || out.len() >= 64 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            collect_packages(&path, depth + 1, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("deb" | "ipa")) {
            if let Ok(meta) = entry.metadata() {
                out.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), path));
            }
        }
    }
}

impl App {
    pub fn device_lab(&mut self, ctx: &egui::Context) {
        if !self.device_lab.open {
            return;
        }
        let available = crate::brighton::Brighton::available();
        let newest = newest_package(self.work.project.as_ref());
        let mut close = false;
        let mut boot = false;
        let mut install = false;
        let mut selected = self.device_lab.selected.min(DEVICES.len() - 1);
        let id = egui::Id::unique("yourmeow-device-lab");
        let width = (ctx.content_rect().width() - 140.0).clamp(460.0, 660.0);
        let modal = crate::overlay::show(ctx, id, 22, |ui| {
            let p = Palette::of(ui);
            ui.set_width(width);
            ui.horizontal(|ui| {
                icons::paint(ui.painter(), Icon::Computer, Rect::from_center_size(ui.cursor().left_center() + vec2(13.0, 0.0), vec2(22.0, 22.0)), p.accent);
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Device Lab").size(19.0).strong());
                    ui.label(RichText::new("where the build can run, and what Brighton can boot").size(11.5).color(p.dim));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(12.0);
            for (i, device) in DEVICES.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
                let chosen = selected == i;
                ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius(12)), if chosen { p.accent_soft } else if resp.hovered() { p.hover } else { p.field });
                ui.painter().rect_stroke(rect, CornerRadius::same(crate::theme::radius(12)), Stroke::new(if chosen { 1.4 } else { 1.0 }, if chosen { p.accent.gamma_multiply(0.65) } else { p.border }), egui::StrokeKind::Inside);
                let icon_rect = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(28.0, 28.0));
                icons::paint(ui.painter(), if device.ready { Icon::Computer } else { Icon::Memory }, icon_rect, if device.ready { p.accent } else { p.dim });
                ui.painter().text(pos2(rect.left() + 56.0, rect.top() + 14.0), Align2::LEFT_CENTER, device.name, FontId::proportional(13.0), p.text);
                ui.painter().text(pos2(rect.left() + 56.0, rect.top() + 31.0), Align2::LEFT_CENTER, format!("{} · {}", device.chip, device.os), FontId::proportional(10.5), p.dim);
                ui.painter().text(pos2(rect.left() + 56.0, rect.bottom() - 16.0), Align2::LEFT_CENTER, device.detail, FontId::proportional(10.0), p.faint);
                let (label, tint) = if device.ready { ("Brighton ready", p.success) } else { ("real device", p.warning) };
                ui.painter().text(pos2(rect.right() - 14.0, rect.top() + 14.0), Align2::RIGHT_CENTER, label, FontId::proportional(10.5), tint);
                ui.painter().circle_filled(pos2(rect.right() - 112.0, rect.top() + 14.0), 3.0, tint);
                if resp.clicked() {
                    selected = i;
                }
                resp.on_hover_text(device.detail);
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
            let device = &DEVICES[selected];
            ui.label(RichText::new(if device.ready {
                "Brighton installs the package over SSH after the guest boots; the first boot prepares the disk."
            } else {
                "classicradar stays universal (armv7 + arm64) and keeps a 6.0 deployment target for this phone."
            }).size(11.0).color(p.faint));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let boot_text = if available { "Open Brighton" } else { "Brighton is not available here" };
                if ui.add_enabled(available, egui::Button::new(RichText::new(boot_text).size(12.5).color(if available { p.on_accent } else { p.faint })).fill(if available { p.accent } else { p.field }).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                    boot = true;
                }
                ui.add_space(6.0);
                let has = newest.is_some();
                if ui.add_enabled(has, egui::Button::new(RichText::new("Install newest package").size(12.5)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).on_disabled_hover_text("build a deb or ipa first").clicked() {
                    install = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match &newest {
                        Some(path) => ui.label(RichText::new(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).size(10.5).color(p.dim)),
                        None => ui.label(RichText::new("no package built yet").size(10.5).color(p.faint)),
                    };
                });
            });
            if !available {
                ui.add_space(8.0);
                ui.label(RichText::new("Brighton needs x86-64 or arm64 on Linux, macOS or Windows. The CLI can still build the IPA for a real phone.").size(11.0).color(p.warning));
            }
        });
        self.device_lab.selected = selected;
        if install {
            if let Some(path) = &newest {
                self.brighton.queue_package(path);
                self.say(format!("queued {} for Brighton", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), false);
            }
        }
        if boot {
            self.brighton.open = true;
            self.device_lab.open = false;
        } else if modal.should_close() || close {
            self.device_lab.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lab_lists_the_guests_brighton_can_boot() {
        assert!(DEVICES.iter().filter(|d| d.ready).count() >= 3);
        assert!(DEVICES.iter().any(|d| d.name.contains("iPhone 4S") && !d.ready));
    }

    #[test]
    fn a_missing_project_finds_no_package() {
        assert!(newest_package(None).is_none());
    }
}
