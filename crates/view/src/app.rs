//! Desktop shell: toolbar, file list, lightweight viewport, feature panel and report export.

use std::path::{Path, PathBuf};

use egui::{Color32, Sense, Stroke, StrokeKind, Vec2};
use inspector_features::{Analysis, DetectedFeatureKind, failure};
use inspector_model::{Document, analyse_batch, discover};
use inspector_report::write_report;

use crate::charts::AnalysisDialog;
use crate::icons::{self, Icon};
use crate::style::{self, INK, KIND_COLORS, MINT, SUNNY, WHITE};
use crate::viewport::Viewport;

pub struct InspectorApp {
    files: Vec<PathBuf>,
    documents: Vec<Option<Document>>,
    analyses: Vec<Analysis>,
    selected: Option<usize>,
    viewport: Viewport,
    out_path: PathBuf,
    message: String,
    toast: Option<(String, f64)>,
    dialog: AnalysisDialog,
    xray: bool,
    busy: bool,
}

pub fn create_app(cc: &eframe::CreationContext<'_>) -> InspectorApp {
    crate::fonts::install(&cc.egui_ctx);
    style::apply(&cc.egui_ctx);
    InspectorApp {
        files: Vec::new(),
        documents: Vec::new(),
        analyses: Vec::new(),
        selected: None,
        viewport: Viewport::default(),
        out_path: PathBuf::from("step-feature-report.xlsx"),
        message: "打开或拖入 STEP / STL 文件以开始。".into(),
        toast: None,
        dialog: AnalysisDialog::default(),
        xray: false,
        busy: false,
    }
}

impl InspectorApp {
    fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.toast = Some((text.into(), now + 3.5));
        ctx.request_repaint();
    }

    fn open_input(&mut self, path: &Path) {
        match discover::discover(path) {
            Ok(files) => {
                let stl = files.iter().filter(|p| discover::is_stl(p)).count();
                self.files = files;
                self.documents = vec![None; self.files.len()];
                self.analyses.clear();
                self.selected = if self.files.is_empty() { None } else { Some(0) };
                self.message = format!("已发现 {} 个模型文件（STEP {} · STL {}，STL 仅可查看）。", self.files.len(), self.files.len() - stl, stl);
                self.load_selected();
            }
            Err(e) => self.message = format!("错误：{e}"),
        }
    }

    fn load_selected(&mut self) {
        let Some(index) = self.selected else { return };
        if self.documents.get(index).is_some_and(|d| d.is_some()) {
            return;
        }
        let Some(path) = self.files.get(index).cloned() else { return };
        match Document::open(&path) {
            Ok(document) => {
                if let Some(slot) = self.documents.get_mut(index) {
                    *slot = Some(document);
                }
                self.viewport.reset();
                self.message = format!("正在查看 {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            }
            Err(e) => self.message = format!("导入失败：{e}"),
        }
    }

    fn analyse_all(&mut self, ctx: &egui::Context) {
        if self.busy || self.files.is_empty() {
            return;
        }
        self.busy = true;
        let mut loaded: Vec<Option<Document>> = (0..self.files.len()).map(|_| None).collect();
        let mut documents: Vec<Document> = Vec::new();
        let mut indices: Vec<usize> = Vec::new();
        for (i, path) in self.files.iter().enumerate() {
            if let Ok(document) = Document::open(path) {
                documents.push(document.clone());
                indices.push(i);
                loaded[i] = Some(document);
            }
        }
        let results = analyse_batch(&mut documents, 4);
        let mut analyses: Vec<Option<Analysis>> = (0..self.files.len()).map(|_| None).collect();
        for (index, analysis) in indices.iter().zip(results) {
            analyses[*index] = Some(analysis);
        }
        for (index, slot) in analyses.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(failure(&self.files[index], "文件导入失败"));
            }
        }
        self.analyses = analyses.into_iter().flatten().collect();
        self.documents = loaded;
        self.busy = false;
        let ok = self.analyses.iter().filter(|a| a.summary.status != inspector_features::FileStatus::Failed).count();
        self.notify(ctx, format!("识别完成：{ok} / {} 个文件", self.files.len()));
    }

    fn export(&mut self, ctx: &egui::Context) {
        if self.analyses.is_empty() {
            self.notify(ctx, "请先识别特征，再导出 Excel");
            return;
        }
        let Some(path) = rfd::FileDialog::new().set_file_name("step-feature-report.xlsx").add_filter("Excel 工作簿", &["xlsx"]).save_file() else {
            return;
        };
        self.out_path = path.clone();
        match write_report(&path, &self.analyses) {
            Ok(()) => self.notify(ctx, format!("已导出 {}", path.display())),
            Err(e) => self.notify(ctx, format!("导出失败：{e}")),
        }
    }

    fn toolbar_button(ui: &mut egui::Ui, icon: Icon, tip: &str, fill: Color32, enabled: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::click());
        let color = if !enabled {
            style::GREY
        } else if response.hovered() {
            SUNNY
        } else {
            fill
        };
        ui.painter().rect_filled(rect.translate(Vec2::new(3.0, 3.0)), 0.0, INK);
        ui.painter().rect_filled(rect, 0.0, color);
        ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.5, INK), StrokeKind::Inside);
        icons::paint(ui, rect.shrink(8.0), icon, INK);
        response.on_hover_text(tip).clicked() && enabled
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((text, until)) = self.toast.clone() else { return };
        if ctx.input(|i| i.time) > until {
            self.toast = None;
            return;
        }
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 60.0)).show(ctx, |ui| {
            let frame = egui::Frame::new().fill(WHITE).stroke(Stroke::new(3.0, INK)).inner_margin(8.0);
            frame.show(ui, |ui| ui.label(&text));
        });
    }
}

impl eframe::App for InspectorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dropped: Vec<_> = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.into_iter().next() {
            self.open_input(file.path());
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if Self::toolbar_button(ui, Icon::Open, "打开文件", MINT, true)
                    && let Some(path) = rfd::FileDialog::new().add_filter("模型", &["step", "stp", "stl"]).pick_file()
                {
                    self.open_input(&path);
                }
                if Self::toolbar_button(ui, Icon::Folder, "打开文件夹", MINT, true)
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    self.open_input(&path);
                }
                if Self::toolbar_button(ui, Icon::Inspect, "识别特征", SUNNY, !self.files.is_empty() && !self.busy) {
                    self.analyse_all(ui.ctx());
                }
                if Self::toolbar_button(ui, Icon::Export, "导出 Excel", MINT, !self.analyses.is_empty()) {
                    self.export(ui.ctx());
                }
                if Self::toolbar_button(ui, Icon::Chart, "分析图表", style::LAVENDER, !self.analyses.is_empty()) {
                    self.dialog.open = true;
                }
                if Self::toolbar_button(ui, Icon::Xray, if self.xray { "实体模式" } else { "X 光模式" }, style::SEAFOAM, true) {
                    self.xray = !self.xray;
                }
                if Self::toolbar_button(ui, Icon::Reset, "重置视角", WHITE, true) {
                    self.viewport.reset();
                }
                if Self::toolbar_button(ui, Icon::Clear, "清空", style::PEACH, true) {
                    self.files.clear();
                    self.documents.clear();
                    self.analyses.clear();
                    self.selected = None;
                    self.message = "打开或拖入 STEP / STL 文件以开始。".into();
                }
            });
        });

        egui::Panel::left("files").default_size(260.0).show(ui, |ui| {
            ui.heading("模型文件");
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut clicked: Option<usize> = None;
                for (index, path) in self.files.iter().enumerate() {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
                    let status = self.analyses.get(index).map(|a| a.summary.status.as_str()).unwrap_or("未识别");
                    let selected = self.selected == Some(index);
                    let text = format!("{name}\n{status}");
                    if ui.add_sized(Vec2::new(ui.available_width(), 40.0), egui::Button::selectable(selected, text)).clicked() {
                        clicked = Some(index);
                    }
                }
                if let Some(index) = clicked {
                    self.selected = Some(index);
                    self.load_selected();
                }
            });
        });

        egui::Panel::right("features").default_size(300.0).show(ui, |ui| {
            ui.heading("特征统计");
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let Some(index) = self.selected else {
                    ui.label("未选中模型");
                    return;
                };
                let Some(analysis) = self.analyses.get(index) else {
                    ui.label("尚未识别此文件");
                    return;
                };
                ui.label(format!("特征总数 {}", analysis.summary.feature_total));
                ui.label(format!("状态 {}", analysis.summary.status.as_str()));
                if let Some(error) = &analysis.summary.error {
                    ui.colored_label(style::CORAL, error);
                }
                ui.separator();
                for (body, groups) in &analysis.groups {
                    ui.label(egui::RichText::new(body).strong());
                    for group in groups {
                        ui.horizontal(|ui| {
                            let (chip, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                            ui.painter().rect_filled(chip, 0.0, KIND_COLORS[kind_index(group.kind)]);
                            ui.label(format!("{} · {} ×{}", group.kind.as_zh(), format_size(group.size), group.count));
                            if let Some(hole) = group.hole_type {
                                ui.label(format!("({})", hole.as_zh()));
                            }
                        });
                    }
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            let bodies = self.selected.and_then(|i| self.documents.get(i)).and_then(|d| d.as_ref()).map(|d| d.bodies.as_slice()).unwrap_or_default();
            self.viewport.show(ui, bodies, self.xray);
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.message);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("文件 {} · 已识别 {}", self.files.len(), self.analyses.len()));
                });
            });
        });

        let selected = self.selected.and_then(|i| self.analyses.get(i));
        self.dialog.show(ui.ctx(), &self.analyses, selected);
        self.show_toast(ui.ctx());
        if self.busy {
            ui.ctx().request_repaint();
        }
    }
}

fn kind_index(kind: DetectedFeatureKind) -> usize {
    match kind {
        DetectedFeatureKind::Hole => 0,
        DetectedFeatureKind::Boss => 1,
        DetectedFeatureKind::Fillet => 2,
        DetectedFeatureKind::Chamfer => 3,
        DetectedFeatureKind::Sphere => 4,
        DetectedFeatureKind::Freeform => 5,
    }
}

fn format_size(size: f64) -> String {
    if size == 0.0 {
        return "—".into();
    }
    format!("{size:.2} mm")
}
