// the build theater: the finished build as a timeline. every step is a bar on the same clock, so the
// parts that ran side by side and the one chain that held the rest up are visible at a glance.

use crate::app::{App, BuildState, StepState};
use crate::icons::{self, Icon};
use crate::runner::PlanView;
use crate::theme::Palette;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, Ui};

#[derive(Default)]
pub struct Theater {
    pub open: bool,
    pub selected: Option<usize>,
}

#[derive(Clone)]
pub struct Bar {
    pub label: String,
    pub start: f32,
    pub len: f32,
    pub state: StepState,
    pub fresh: bool,
    pub why: String,
    pub deps: Vec<usize>,
    pub commands: Vec<String>,
    pub outputs: Vec<String>,
}

pub struct Snapshot {
    pub bars: Vec<Bar>,
    pub wall: f32,
    pub busy: f32,
    pub done: u32,
    pub fresh: u32,
    pub cached: u32,
    pub ok: bool,
    pub stopped: bool,
    pub running: bool,
    pub critical: Vec<usize>,
}

impl Snapshot {
    pub fn critical_secs(&self) -> f32 {
        self.critical.iter().filter_map(|i| self.bars.get(*i)).map(|b| b.len).sum()
    }

    pub fn parallelism(&self) -> f32 {
        if self.wall > 0.0 {
            self.busy / self.wall
        } else {
            0.0
        }
    }
}

const NONE: &str = "no timings yet";

// the state of a step in the last build. a plan refresh after the build resets the live states, so
// the record the build kept is what the theater and the graph show.
pub fn resolved_state(build: &BuildState, states: &[StepState], i: usize) -> StepState {
    let state = states.get(i).copied().unwrap_or(StepState::Idle);
    if state != StepState::Idle {
        return state;
    }
    if build.failed.get(i).copied().unwrap_or(false) {
        return StepState::Failed;
    }
    match build.ran.get(i).copied().flatten() {
        Some(true) => StepState::Built,
        Some(false) => StepState::Fresh,
        None => StepState::Idle,
    }
}

pub fn snapshot(view: Option<&PlanView>, build: &BuildState, states: &[StepState]) -> Snapshot {
    let wall = if build.running {
        build.began.map_or(0.0, |t| t.elapsed().as_secs_f32())
    } else {
        build.result.as_ref().map_or(0.0, |o| o.secs as f32)
    };
    let mut bars = Vec::new();
    if let Some(view) = view {
        for (i, step) in view.steps.iter().enumerate() {
            let state = resolved_state(build, states, i);
            let mut len = build.times.get(i).copied().flatten().unwrap_or(0.0);
            if state == StepState::Running {
                if let Some(started) = build.started.get(i).and_then(|s| *s) {
                    len = started.elapsed().as_secs_f32();
                }
            }
            bars.push(Bar {
                label: step.label.clone(),
                start: build.offsets.get(i).copied().flatten().unwrap_or(0.0),
                len,
                state,
                fresh: step.fresh || state == StepState::Fresh,
                why: step.why.clone(),
                deps: step.deps.clone(),
                commands: step.commands.clone(),
                outputs: step.outputs.clone(),
            });
        }
    }
    let busy: f32 = bars.iter().map(|b| b.len).sum();
    let times: Vec<f32> = bars.iter().map(|b| b.len).collect();
    let deps: Vec<Vec<usize>> = bars.iter().map(|b| b.deps.clone()).collect();
    Snapshot {
        bars,
        wall,
        busy,
        done: build.built as u32,
        fresh: build.fresh as u32,
        cached: build.cached as u32,
        ok: build.result.as_ref().is_some_and(|o| o.ok),
        stopped: build.result.as_ref().is_some_and(|o| o.stopped),
        running: build.running,
        critical: critical_path(&deps, &times),
    }
}

// the longest chain of steps that depend on one another, the one a build cannot finish before.
// a plan is a dag, but a hand written config can still point a step at a later one, so the
// relaxation runs a bounded number of rounds instead of trusting the order of the list.
pub fn critical_path(deps: &[Vec<usize>], times: &[f32]) -> Vec<usize> {
    let n = deps.len();
    let mut best = vec![0.0_f32; n];
    let mut from: Vec<Option<usize>> = vec![None; n];
    for (i, value) in best.iter_mut().enumerate() {
        *value = times.get(i).copied().unwrap_or(0.0);
    }
    for _ in 0..n {
        for i in 0..n {
            for &d in deps.get(i).map(Vec::as_slice).unwrap_or(&[]) {
                if d >= n || d == i {
                    continue;
                }
                let candidate = best[d] + times.get(i).copied().unwrap_or(0.0);
                if candidate > best[i] + 0.0001 {
                    best[i] = candidate;
                    from[i] = Some(d);
                }
            }
        }
    }
    let Some(mut last) = (0..n).max_by(|a, b| best[*a].total_cmp(&best[*b])) else {
        return Vec::new();
    };
    let mut chain = vec![last];
    let mut guard = 0;
    while let Some(previous) = from[last] {
        guard += 1;
        if guard > n || chain.contains(&previous) {
            break;
        }
        chain.push(previous);
        last = previous;
    }
    chain.reverse();
    chain
}

fn secs(v: f32) -> String {
    if v >= 10.0 {
        format!("{v:.1}s")
    } else if v >= 1.0 {
        format!("{v:.2}s")
    } else {
        format!("{:.0}ms", v * 1000.0)
    }
}

fn state_color(p: &Palette, state: StepState, fresh: bool) -> Color32 {
    match state {
        StepState::Built => p.accent,
        StepState::Running => p.warning,
        StepState::Fresh => p.faint,
        StepState::Failed => p.error,
        StepState::Idle => {
            if fresh {
                p.faint
            } else {
                p.dim
            }
        }
    }
}

fn stat(ui: &mut Ui, p: &Palette, label: &str, value: &str, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius(12)), p.field);
    ui.painter().text(pos2(rect.left() + 12.0, rect.top() + 14.0), Align2::LEFT_CENTER, label, FontId::proportional(10.5), p.dim);
    ui.painter().text(pos2(rect.left() + 12.0, rect.bottom() - 15.0), Align2::LEFT_CENTER, value, FontId::proportional(16.0), tint);
}

impl App {
    pub fn build_theater(&mut self, ctx: &egui::Context) {
        if !self.theater.open {
            return;
        }
        let snap = snapshot(self.work.plan.view.as_ref(), &self.work.build, &self.work.plan.states);
        let mut close = false;
        let mut selected = self.theater.selected;
        let id = Id::unique("yourmeow-build-theater");
        let width = (ctx.content_rect().width() - 80.0).clamp(360.0, 760.0);
        let modal = crate::overlay::show(ctx, id, 22, |ui| {
            let p = Palette::of(ui);
            ui.set_width(width);
            ui.horizontal(|ui| {
                icons::paint(ui.painter(), Icon::Bolt, Rect::from_center_size(ui.cursor().left_center() + vec2(13.0, 0.0), vec2(22.0, 22.0)), p.accent);
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Build Theater").size(19.0).strong());
                    ui.label(RichText::new("every step of the build on one clock").size(11.5).color(p.dim));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(12.0)).corner_radius(CornerRadius::same(crate::theme::radius(9)))).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(12.0);

            let (title, tint) = if snap.running {
                ("Building now", p.warning)
            } else if snap.stopped {
                ("Build stopped", p.warning)
            } else if snap.ok {
                ("Build succeeded", p.success)
            } else if snap.bars.is_empty() {
                ("No build yet", p.dim)
            } else {
                ("Build failed", p.error)
            };
            ui.horizontal(|ui| {
                let (pill, _) = ui.allocate_exact_size(vec2(150.0, 28.0), Sense::hover());
                ui.painter().rect_filled(pill, CornerRadius::same(14), if snap.ok { p.accent_soft } else { p.field });
                ui.painter().text(pill.center(), Align2::CENTER_CENTER, title, FontId::proportional(12.5), tint);
                ui.add_space(8.0);
                ui.label(RichText::new(if snap.wall > 0.0 { format!("{} wall", secs(snap.wall)) } else { NONE.to_string() }).size(12.0).color(p.text));
                if snap.busy > 0.0 {
                    ui.label(RichText::new(format!("· {} of step time", secs(snap.busy))).size(12.0).color(p.dim));
                }
            });
            ui.add_space(10.0);
            let cols = 4;
            let gap = 8.0;
            let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(vec2(w, 48.0), egui::Layout::top_down(egui::Align::Min), |ui| stat(ui, &p, "steps built", &snap.done.to_string(), p.accent));
                ui.allocate_ui_with_layout(vec2(w, 48.0), egui::Layout::top_down(egui::Align::Min), |ui| stat(ui, &p, "reused", &snap.fresh.to_string(), p.text));
                ui.allocate_ui_with_layout(vec2(w, 48.0), egui::Layout::top_down(egui::Align::Min), |ui| stat(ui, &p, "from cache", &snap.cached.to_string(), p.text));
                ui.allocate_ui_with_layout(vec2(w, 48.0), egui::Layout::top_down(egui::Align::Min), |ui| stat(ui, &p, "parallelism", &format!("{:.1}x", snap.parallelism()), p.accent));
            });
            ui.add_space(12.0);

            if snap.bars.is_empty() || (snap.wall == 0.0 && !snap.running && snap.busy == 0.0) {
                ui.add_space(26.0);
                ui.vertical_centered(|ui| {
                    ui.label(icons::text(Icon::Bolt, 30.0).color(p.faint));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Build the scheme to see its timeline").size(13.0).color(p.dim));
                    ui.label(RichText::new("the theater records each step, the parts that ran together and the critical chain").size(11.0).color(p.faint));
                });
                ui.add_space(26.0);
                return;
            }

            let label_w = 186.0;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
            let track = Rect::from_min_max(pos2(rect.left() + label_w, rect.top()), rect.max);
            let span = snap.bars.iter().map(|b| b.start + b.len).fold(snap.wall.max(0.01), f32::max);
            for i in 0..=4 {
                let t = i as f32 / 4.0;
                let x = track.left() + track.width() * t;
                ui.painter().line_segment([pos2(x, rect.top() + 4.0), pos2(x, rect.bottom() - 2.0)], Stroke::new(1.0, p.border));
                ui.painter().text(pos2(x, rect.top()), Align2::CENTER_TOP, secs(span * t), FontId::proportional(9.5), p.faint);
            }

            egui::ScrollArea::vertical().id_salt("meow-theater-bars").max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, bar) in snap.bars.iter().enumerate() {
                    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                    let chosen = selected == Some(i);
                    if chosen {
                        ui.painter().rect_filled(row, CornerRadius::same(crate::theme::radius(6)), p.hover);
                    }
                    let color = state_color(&p, bar.state, bar.fresh);
                    icons::paint(ui.painter(), if bar.state == StepState::Failed { Icon::Error } else if bar.fresh { Icon::Check } else { Icon::Dot }, Rect::from_center_size(pos2(row.left() + 9.0, row.center().y), vec2(13.0, 13.0)), color);
                    let name = ui.painter().layout_job(crate::widgets::single_line(bar.label.clone(), FontId::proportional(11.5), if chosen { p.text } else { p.dim }, label_w - 22.0));
                    ui.painter().galley(pos2(row.left() + 20.0, row.center().y - name.size().y / 2.0), name, p.text);
                    let band = Rect::from_min_max(pos2(row.left() + label_w, row.top() + 5.0), pos2(row.right() - 3.0, row.bottom() - 5.0));
                    ui.painter().rect_filled(band, CornerRadius::same(3), p.field);
                    if bar.len > 0.0 {
                        let x0 = band.left() + band.width() * (bar.start / span).clamp(0.0, 1.0);
                        let x1 = band.left() + band.width() * ((bar.start + bar.len) / span).clamp(0.0, 1.0);
                        let bar_rect = Rect::from_min_max(pos2(x0, band.top()), pos2(x1.max(x0 + 2.0), band.bottom()));
                        let fill = match bar.state {
                            StepState::Built | StepState::Running => color,
                            StepState::Failed => p.error,
                            _ => color.gamma_multiply(0.75),
                        };
                        ui.painter().rect_filled(bar_rect, CornerRadius::same(3), fill);
                        if bar_rect.width() > 46.0 {
                            ui.painter().text(pos2(bar_rect.left() + 5.0, bar_rect.center().y), Align2::LEFT_CENTER, secs(bar.len), FontId::proportional(9.5), if bar.state == StepState::Built || bar.state == StepState::Running { p.on_accent } else { p.text });
                        }
                    } else {
                        let at = band.left() + band.width() * (bar.start / span).clamp(0.0, 1.0);
                        ui.painter().line_segment([pos2(at, band.top()), pos2(at, band.bottom())], Stroke::new(2.0, color));
                    }
                    if resp.clicked() {
                        selected = Some(i);
                    }
                    resp.on_hover_text(if bar.len > 0.0 { format!("{} · {} at {}", bar.label, secs(bar.len), secs(bar.start)) } else { bar.label.clone() });
                }
            });

            if !snap.critical.is_empty() && snap.critical_secs() > 0.0 {
                ui.add_space(6.0);
                let chain: Vec<&str> = snap.critical.iter().filter_map(|i| snap.bars.get(*i)).map(|b| b.label.as_str()).collect();
                ui.horizontal(|ui| {
                    icons::paint(ui.painter(), Icon::Hub, Rect::from_center_size(ui.cursor().left_center() + vec2(8.0, 0.0), vec2(15.0, 15.0)), p.accent);
                    ui.add_space(20.0);
                    ui.label(RichText::new(format!("critical path {} · {}", secs(snap.critical_secs()), chain.join(" -> "))).size(10.5).color(p.dim));
                });
            }

            if let Some(bar) = selected.and_then(|i| snap.bars.get(i)) {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(RichText::new(&bar.label).size(13.5).strong());
                ui.label(RichText::new(if bar.why.is_empty() { "the step ran in this build".to_string() } else { bar.why.clone() }).size(11.5).color(p.dim));
                if !bar.deps.is_empty() {
                    let names: Vec<String> = bar.deps.iter().filter_map(|i| snap.bars.get(*i)).map(|b| b.label.clone()).collect();
                    ui.label(RichText::new(format!("needs {}", names.join(", "))).size(11.0).color(p.faint));
                }
                for command in bar.commands.iter().take(4) {
                    ui.label(RichText::new(command).monospace().size(10.5).color(p.faint));
                }
                if !bar.outputs.is_empty() {
                    ui.label(RichText::new(format!("writes {}", bar.outputs.join(", "))).size(10.5).color(p.faint));
                }
            }
        });
        self.theater.selected = selected;
        if modal.should_close() || close {
            self.theater.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_critical_path_follows_the_longest_chain() {
        // 0 -> 1 -> 3 is 6s, 0 -> 2 is 4s, so 3 is the tail
        let deps = vec![vec![], vec![0], vec![0], vec![1]];
        let times = vec![2.0, 3.0, 2.0, 1.0];
        assert_eq!(critical_path(&deps, &times), vec![0, 1, 3]);
    }

    #[test]
    fn a_cycle_does_not_hang_the_chain() {
        let deps = vec![vec![1], vec![0]];
        let times = vec![1.0, 1.0];
        let chain = critical_path(&deps, &times);
        assert_eq!(chain.len(), 2);
    }

    #[test]
    fn an_empty_plan_has_no_chain() {
        assert!(critical_path(&[], &[]).is_empty());
    }

    #[test]
    fn the_last_build_outlives_a_plan_refresh() {
        let mut build = BuildState::default();
        build.ran = vec![Some(true), Some(false), None];
        build.failed = vec![false, false, true];
        let refreshed = vec![StepState::Idle; 3];
        assert!(matches!(resolved_state(&build, &refreshed, 0), StepState::Built));
        assert!(matches!(resolved_state(&build, &refreshed, 1), StepState::Fresh));
        assert!(matches!(resolved_state(&build, &refreshed, 2), StepState::Failed));
    }
}
