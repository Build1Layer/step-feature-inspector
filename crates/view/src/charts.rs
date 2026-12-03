//! Hard-edged bar and pie charts drawn directly with egui shapes.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use inspector_features::{Analysis, FileStatus};

use crate::style::{INK, KIND_COLORS, MINT, PEACH, WHITE};

const KIND_NAMES: [&str; 6] = ["孔", "凸台", "圆角", "倒角", "球面", "自由曲面"];

pub fn counts(analyses: &[Analysis]) -> [usize; 6] {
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

fn panel(ui: &mut egui::Ui, rect: Rect, fill: Color32, shadow: Color32) {
    let offset = Vec2::new(6.0, 6.0);
    let shadow_rect = Rect::from_min_size(rect.min + offset, rect.size());
    ui.painter().rect_filled(shadow_rect, 0.0, shadow);
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(3.0, INK), StrokeKind::Inside);
}

fn bar_chart(ui: &mut egui::Ui, width: f32, values: &[usize; 6]) {
    let height = 180.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height + 44.0), egui::Sense::hover());
    let plot = Rect::from_min_size(rect.min + Vec2::new(8.0, 16.0), Vec2::new(width - 24.0, height - 24.0));
    panel(ui, plot, WHITE, MINT);
    let max = values.iter().copied().max().unwrap_or(1).max(1);
    let group = plot.width() / values.len() as f32;
    let bar_w = group * 0.55;
    let base = plot.max.y - 4.0;
    let scale = (plot.height() - 20.0) / max as f32;
    for (i, value) in values.iter().enumerate() {
        let h = (*value as f32) * scale;
        let x = plot.min.x + group * i as f32 + (group - bar_w) / 2.0;
        let bar = Rect::from_min_size(Pos2::new(x, base - h), Vec2::new(bar_w, h));
        ui.painter().rect_filled(bar, 0.0, KIND_COLORS[i]);
        ui.painter().rect_stroke(bar, 0.0, Stroke::new(2.5, INK), StrokeKind::Inside);
        ui.painter().text(Pos2::new(x + bar_w / 2.0, base - h - 8.0), Align2::CENTER_BOTTOM, value.to_string(), FontId::proportional(14.0), INK);
        ui.painter().text(Pos2::new(x + bar_w / 2.0, plot.max.y + 12.0), Align2::CENTER_CENTER, KIND_NAMES[i], FontId::proportional(13.0), INK);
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
    ui.painter().text(Pos2::new(rect.min.x + size / 2.0, rect.max.y - 4.0), Align2::CENTER_CENTER, "按特征类型占比", FontId::proportional(13.0), INK);
}

/// Chart dialog showing either all analyses or only the selected file.
pub struct AnalysisDialog {
    pub open: bool,
    pub all: bool,
}

impl Default for AnalysisDialog {
    fn default() -> Self {
        Self { open: false, all: true }
    }
}

impl AnalysisDialog {
    pub fn show(&mut self, ctx: &egui::Context, analyses: &[Analysis], selected: Option<&Analysis>) {
        if !self.open {
            return;
        }
        let scope: &[Analysis] = match (self.all, selected) {
            (false, Some(one)) => std::slice::from_ref(one),
            _ => analyses,
        };
        let values = counts(scope);
        let files = scope.iter().filter(|a| a.summary.status != FileStatus::Failed).count();
        let mut open = self.open;
        let mut all = self.all;
        egui::Window::new("特征分析").open(&mut open).resizable(true).default_size(Vec2::new(760.0, 420.0)).collapsible(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let all_button = ui.add_sized(Vec2::new(130.0, 34.0), egui::Button::selectable(all, "全部导入模型"));
                if all_button.clicked() {
                    all = true;
                }
                let one_button = ui.add_sized(Vec2::new(130.0, 34.0), egui::Button::selectable(!all, "当前选中模型"));
                if one_button.clicked() {
                    all = false;
                }
                ui.label(format!("{files} 个文件 · 特征总数 {}", values.iter().sum::<usize>()));
            });
            ui.separator();
            ui.horizontal(|ui| {
                bar_chart(ui, ui.available_width() * 0.62, &values);
                pie_chart(ui, ui.available_width().min(220.0), &values);
            });
            ui.label(egui::RichText::new("结果为候选特征，规则为保守启发式，仅供开发排期参考。").size(12.0));
        });
        self.open = open;
        self.all = all;
    }
}
