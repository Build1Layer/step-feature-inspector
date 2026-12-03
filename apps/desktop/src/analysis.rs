//! Feature analysis popup with hand-drawn bar and pie charts.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::features::{Analysis, FileStatus};
use crate::style::{INK, KIND_COLORS, MINT, PEACH, SUNNY, WHITE};

const KIND_NAMES: [&str; 6] = ["孔", "凸台", "圆角", "倒角", "球面", "自由曲面"];

fn counts(analyses: &[Analysis]) -> [usize; 6] {
    let mut out = [0usize; 6];
    for a in analyses {
        if a.summary.status == FileStatus::Failed {
            continue;
        }
        out[0] += a.summary.hole_count;
        out[1] += a.summary.boss_count;
        out[2] += a.summary.fillet_count;
        out[3] += a.summary.chamfer_count;
        out[4] += a.summary.sphere_count;
        out[5] += a.summary.freeform_count;
    }
    out
}

/// Hard-edged panel: offset black shadow + filled rect + black stroke.
fn panel(ui: &mut egui::Ui, rect: Rect, fill: Color32, shadow: Color32) {
    let offset = Vec2::new(6.0, 6.0);
    let shadow_rect = Rect::from_min_size(rect.min + offset, rect.size());
    ui.painter().rect_filled(shadow_rect, 0.0, shadow);
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(3.0, INK), StrokeKind::Inside);
}

fn bar_chart(ui: &mut egui::Ui, width: f32, values: &[usize; 6]) {
    let height = 200.0;
    // Keep the frame and its shadow inside the allocated band: nothing can paint over the heading.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height + 48.0), egui::Sense::hover());
    let plot = Rect::from_min_size(rect.min + Vec2::new(8.0, 16.0), Vec2::new(width - 24.0, height - 24.0));
    panel(ui, plot, WHITE, MINT);

    let max = values.iter().copied().max().unwrap_or(1).max(1);
    let group = plot.width() / values.len() as f32;
    let bar_w = group * 0.55;
    let base = plot.max.y - 4.0;
    let scale = (plot.height() - 24.0) / max as f32;

    for (i, value) in values.iter().enumerate() {
        let h = (*value as f32) * scale;
        let x = plot.min.x + group * i as f32 + (group - bar_w) / 2.0;
        let bar = Rect::from_min_size(Pos2::new(x, base - h), Vec2::new(bar_w, h));
        ui.painter().rect_filled(bar, 0.0, KIND_COLORS[i]);
        ui.painter().rect_stroke(bar, 0.0, Stroke::new(2.5, INK), StrokeKind::Inside);
        ui.painter().text(Pos2::new(x + bar_w / 2.0, base - h - 8.0), Align2::CENTER_BOTTOM, value.to_string(), FontId::proportional(14.0), INK);
        ui.painter().text(Pos2::new(x + bar_w / 2.0, plot.max.y + 14.0), Align2::CENTER_CENTER, KIND_NAMES[i], FontId::proportional(14.0), INK);
    }
}

fn pie_chart(ui: &mut egui::Ui, size: f32, values: &[usize; 6]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size + 20.0), egui::Sense::hover());
    let square = Rect::from_min_size(rect.min + Vec2::new(6.0, 6.0), Vec2::new(size - 20.0, size - 20.0));
    panel(ui, square, WHITE, PEACH);
    let center = square.center();
    let radius = square.width().min(square.height()) / 2.0 - 12.0;
    let total: usize = values.iter().sum();

    if total == 0 {
        ui.painter().text(center, Align2::CENTER_CENTER, "无特征", FontId::proportional(18.0), INK);
        return;
    }

    let mut start = -std::f32::consts::FRAC_PI_2;
    for (i, value) in values.iter().enumerate() {
        if *value == 0 {
            continue;
        }
        let sweep = (*value as f32 / total as f32) * std::f32::consts::TAU;
        let steps = (sweep / 0.08).ceil().max(2.0) as usize;
        let mut points = Vec::with_capacity(steps + 2);
        points.push(center);
        for s in 0..=steps {
            let a = start + sweep * s as f32 / steps as f32;
            points.push(Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()));
        }
        ui.painter().add(egui::Shape::convex_polygon(points, KIND_COLORS[i], Stroke::new(2.0, INK)));
        let mid = start + sweep / 2.0;
        let label_pos = Pos2::new(center.x + radius * 0.62 * mid.cos(), center.y + radius * 0.62 * mid.sin());
        ui.painter().text(label_pos, Align2::CENTER_CENTER, value.to_string(), FontId::proportional(13.0), INK);
        start += sweep;
    }
    ui.painter().text(Pos2::new(rect.min.x + size / 2.0, rect.max.y - 6.0), Align2::CENTER_CENTER, "按特征类型占比", FontId::proportional(13.0), INK);
}

#[derive(Default)]
pub struct AnalysisPopup {
    pub open: bool,
    /// true: aggregate every imported model; false: only the currently selected one.
    pub all: bool,
}

impl AnalysisPopup {
    pub fn show(&mut self, ctx: &egui::Context, analyses: &[Analysis], selected: Option<&Analysis>) {
        if !self.open {
            return;
        }
        let scope: &[Analysis] = match (self.all || selected.is_none(), selected) {
            (true, _) | (false, None) => analyses,
            (false, Some(one)) => std::slice::from_ref(one),
        };
        let values = counts(scope);
        let total: usize = values.iter().sum();
        let files = scope.iter().filter(|a| a.summary.status != FileStatus::Failed).count();
        let mut is_open = self.open;
        let mut all = self.all;
        let closed =
            inspector_ui_egui::ui_kit::Window::new(egui::Id::unique("step_feature_analysis"), "chart", "特征分析").cards(2.0).show_body(ctx, |ui| {
                // Scope picker: aggregate all models or just the selected one.
                ui.horizontal(|ui| {
                    for (label, flag, fill) in [("全部导入模型", true, MINT), ("当前选中模型", false, SUNNY)] {
                        let active = all == flag;
                        let (rect, response) = ui.allocate_exact_size(Vec2::new(120.0, 34.0), egui::Sense::click());
                        let fill = if active { fill } else { WHITE };
                        panel(ui, rect, fill, INK);
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(15.0), INK);
                        if response.clicked() {
                            all = flag;
                        }
                    }
                    if selected.is_none() {
                        ui.label(egui::RichText::new("（未选中模型，仅统计全部）").size(13.0).color(INK));
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(format!("模型 {} 个 · 特征合计 {} 项", files, total)).size(16.0).strong().color(INK));

                // Stat cards
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in KIND_NAMES.iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(96.0, 62.0), egui::Sense::hover());
                        panel(ui, rect, KIND_COLORS[i], INK);
                        ui.painter().text(rect.center() + Vec2::new(0.0, -10.0), Align2::CENTER_CENTER, *name, FontId::proportional(15.0), INK);
                        ui.painter().text(
                            rect.center() + Vec2::new(0.0, 12.0),
                            Align2::CENTER_CENTER,
                            values[i].to_string(),
                            FontId::proportional(22.0),
                            INK,
                        );
                    }
                });

                ui.add_space(18.0);
                // Fix the heading's row height so the chart below can never clip its glyphs.
                let heading_width = ui.available_width();
                ui.add_sized(
                    Vec2::new(heading_width, 22.0),
                    egui::Label::new(egui::RichText::new("按特征类型统计（模型数）").size(15.0).strong().color(INK)).truncate(),
                );
                ui.add_space(12.0);
                // Fit the chart to the window so the body never grows wider than the header.
                let chart_width = ui.available_width().min(460.0);
                bar_chart(ui, chart_width, &values);

                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    pie_chart(ui, 220.0, &values);
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("图例").size(15.0).strong().color(INK));
                        for (i, name) in KIND_NAMES.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::hover());
                                ui.painter().rect_filled(r, 0.0, KIND_COLORS[i]);
                                ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0, INK), StrokeKind::Inside);
                                let pct = if total == 0 { 0.0 } else { values[i] as f32 * 100.0 / total as f32 };
                                ui.label(egui::RichText::new(format!("{}  {} ({:.2}%)", name, values[i], pct)).size(13.0).color(INK));
                            });
                        }
                    });
                });
            });
        if closed {
            is_open = false;
        }
        self.open = is_open;
        self.all = all;
    }
}
