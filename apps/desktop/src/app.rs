use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Color32, Sense, Stroke, StrokeKind, Vec2};
use serde_json::json;
use inspector_engine::Session;
use inspector_ui_egui::Services;
use inspector_ui_egui::SolveApp;
use inspector_ui_egui::icons;
use inspector_ui_egui::ui_kit::{Container, Edge, Surface};

use crate::analysis::AnalysisPopup;
use crate::discover;
use crate::error::Error;
use crate::features::{Analysis, FileStatus};
use crate::report;
use crate::style::{self, INK};

type AnalysisResult = (usize, Analysis);

/// A neo-brutalist toolbar button: candy fill, hard black shadow, thick border, icon art.
fn icon_button(ui: &mut egui::Ui, icon: &'static str, tip: &str, accent: Color32, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::click());
    let fill = if !enabled {
        style::GREY
    } else if response.hovered() {
        style::SUNNY
    } else if response.is_pointer_button_down_on() {
        style::CORAL
    } else {
        accent
    };
    ui.painter().rect_filled(rect.translate(Vec2::new(3.0, 3.0)), 0.0, INK);
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.5, INK), StrokeKind::Inside);
    icons::paint_icon(ui.painter(), rect.shrink(8.0), icon, if enabled { 0.9 } else { 0.28 });
    response.on_hover_text(tip).clicked()
}

/// Fill a side panel with its own candy colour, outlined in ink.
fn panel_background(ui: &mut egui::Ui, fill: Color32) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.0, INK), StrokeKind::Inside);
}

/// A small colour chip used as a legend bullet.
fn color_chip(ui: &mut egui::Ui, color: Color32) {
    let (chip, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(chip, 0.0, color);
    ui.painter().rect_stroke(chip, 0.0, Stroke::new(1.5, INK), StrokeKind::Inside);
}

/// Shorten `text` to fit `max_width` at a fixed font size, appending "..." when clipped.
fn ellipsize(ui: &egui::Ui, text: &str, size: f32, max_width: f32) -> (String, bool) {
    let font = egui::FontId::proportional(size);
    let width = |s: String| ui.painter().layout_no_wrap(s, font.clone(), INK).size().x;
    if width(text.to_owned()) <= max_width {
        return (text.to_owned(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let candidate = format!("{}...", chars[..mid].iter().collect::<String>());
        if width(candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (format!("{}...", chars[..low].iter().collect::<String>()), true)
}

/// A fixed-width selectable row: clipped name with "...", full name on hover.
fn clipped_selectable(ui: &mut egui::Ui, text: &str, width: f32, selected: bool) -> egui::Response {
    let (short, clipped) = ellipsize(ui, text, 13.0, width - 12.0);
    let response = ui.add_sized(Vec2::new(width, 22.0), egui::Button::selectable(selected, egui::RichText::new(short).size(13.0)));
    if clipped { response.on_hover_text(text) } else { response }
}

/// One fixed-size line, clipped with "..." and showing the full text on hover.
fn clipped_line(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) -> egui::Response {
    let width = ui.available_width();
    let (short, clipped) = ellipsize(ui, text, size, width - 8.0);
    let response = ui.add_sized(Vec2::new(width, size + 6.0), egui::Label::new(egui::RichText::new(short).size(size).color(color)).truncate());
    if clipped { response.on_hover_text(text) } else { response }
}

pub struct InspectorApp {
    solve: SolveApp,
    files: Vec<PathBuf>,
    analyses: Vec<Analysis>,
    selected: Option<usize>,
    out_path: PathBuf,
    message: String,
    busy: bool,
    done: usize,
    total: usize,
    rx: Option<Receiver<AnalysisResult>>,
    xray: bool,
    analysis_popup: AnalysisPopup,
    toast: Option<(String, f64)>,
}

impl InspectorApp {
    pub fn new(solve: SolveApp) -> Self {
        Self {
            solve,
            files: Vec::new(),
            analyses: Vec::new(),
            selected: None,
            out_path: PathBuf::from("step-feature-report.xlsx"),
            message: "打开或拖入 STEP / STL 文件以开始。".to_string(),
            busy: false,
            done: 0,
            total: 0,
            rx: None,
            xray: false,
            analysis_popup: AnalysisPopup::default(),
            toast: None,
        }
    }

    /// Show a short-lived notice floating at the top of the screen.
    fn notify(&mut self, ctx: &egui::Context, text: &str) {
        let now = ctx.input(|i| i.time);
        self.toast = Some((text.to_string(), now + 3.5));
    }

    fn open_input(&mut self, path: PathBuf) {
        match discover::discover(&path) {
            Ok(files) => {
                let stl = files.iter().filter(|p| discover::is_stl(p)).count();
                self.files = files;
                self.analyses.clear();
                self.selected = if self.files.is_empty() { None } else { Some(0) };
                self.message = format!("已发现 {} 个模型文件（STEP {} · STL {}，STL 仅可查看）。", self.files.len(), self.files.len() - stl, stl);
                if let Some(i) = self.selected {
                    self.show_in_viewer(i);
                }
            }
            Err(e) => self.message = format!("错误：{e}"),
        }
    }

    fn show_in_viewer(&mut self, index: usize) {
        let Some(path) = self.files.get(index).cloned() else { return };
        let path_s = path.to_string_lossy().to_string();
        let stl = discover::is_stl(&path);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Err(e) = self.solve.run("file.new", json!({})) {
            self.message = format!("新建文档失败：{e}");
            return;
        }
        self.solve.set_origin_shown(false);
        self.solve.ui.visual_style = if self.xray { 2 } else { 0 };
        self.solve.ui.show_grid = false;
        let command = if stl { "file.insert_mesh" } else { "file.insert_step" };
        if let Err(e) = self.solve.run(command, json!({ "path": path_s })) {
            self.message = format!("导入失败：{e}");
        } else if stl {
            self.message = format!("正在查看 {name}（STL 仅可查看，不支持特征识别）");
        } else {
            self.message = format!("正在查看 {name}");
        }
        self.selected = Some(index);
    }

    fn toggle_view_mode(&mut self) {
        self.xray = !self.xray;
        self.solve.ui.visual_style = if self.xray { 2 } else { 0 };
        self.solve.set_origin_shown(false);
        self.solve.ui.show_grid = false;
        self.message = if self.xray { "X 光模式（网格）".to_string() } else { "实体模式（带边线）".to_string() };
    }

    fn analyse_all(&mut self, ctx: &egui::Context) {
        if self.busy || self.files.is_empty() {
            return;
        }
        // STL meshes have no analytic surfaces: viewing is allowed, detection and analysis are not.
        let step_files: Vec<(usize, PathBuf)> =
            self.files.iter().enumerate().filter(|(_, p)| !discover::is_stl(p)).map(|(i, p)| (i, p.clone())).collect();
        if step_files.is_empty() {
            self.notify(ctx, "STL 网格仅支持查看，无法提取或分析特征。");
            return;
        }
        self.busy = true;
        self.analyses.clear();
        self.done = 0;
        self.total = step_files.len();
        self.message = format!("正在识别特征，请稍候… 0/{}", self.total);

        let (tx, rx): (Sender<AnalysisResult>, Receiver<AnalysisResult>) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for (i, path) in step_files {
                let mut session = Session::default();
                let path_s = path.to_string_lossy().to_string();
                let analysis = match session.execute("file.insert_step", &json!({ "path": path_s })) {
                    Ok(_) => match crate::features::analyse(&mut session, path.clone()) {
                        Ok(a) => a,
                        Err(e) => crate::features::failure(path.clone(), e.to_string()),
                    },
                    Err(e) => crate::features::failure(path.clone(), e.to_string()),
                };
                if tx.send((i, analysis)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }

    fn poll_results(&mut self) {
        let mut batch = Vec::new();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(item) => batch.push(item),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.busy = false;
                        break;
                    }
                }
            }
        }
        if !batch.is_empty() {
            batch.sort_by_key(|(i, _)| *i);
            for (_, analysis) in batch {
                self.analyses.push(analysis);
            }
            self.done = self.analyses.len();
            if self.done >= self.total {
                self.busy = false;
                self.rx = None;
                let ok = self.analyses.iter().filter(|a| a.summary.status != FileStatus::Failed).count();
                self.message = format!("已分析 {} 个文件，成功 {} 个。", self.total, ok);
            } else {
                self.message = format!("正在识别特征，请稍候… {}/{}", self.done, self.total);
            }
        }
    }

    fn export(&mut self) {
        if self.analyses.is_empty() {
            self.message = "没有可导出的分析结果。".to_string();
            return;
        }
        let Some(path) =
            rfd::FileDialog::new().set_title("保存 Excel 报表").add_filter("Excel", &["xlsx"]).set_file_name("step-feature-report.xlsx").save_file()
        else {
            return;
        };
        self.out_path = path.clone();
        match report::write_report(&path, &self.analyses) {
            Ok(()) => self.message = format!("报表已保存到 {}", path.display()),
            Err(e) => self.message = format!("导出失败：{e}"),
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
            let ctx = ui.ctx().clone();
            let has_files = !self.files.is_empty();
            // Only the two import buttons are usable before any model has been loaded.
            let no_models = "请先导入模型";
            let no_models_notice = "请先导入模型，再使用该功能。";
            if icon_button(ui, "open", "打开 STEP / STL 文件", style::WHITE, true)
                && let Some(p) = rfd::FileDialog::new().add_filter("STEP / STL", &["step", "stp", "STEP", "STP", "stl", "STL"]).pick_file()
            {
                self.open_input(p);
            }
            if icon_button(ui, "folder", "打开文件夹（批量）", style::SEAFOAM, true)
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                self.open_input(p);
            }
            ui.separator();
            let can_analyse = has_files && !self.busy && self.files.iter().any(|p| !discover::is_stl(p));
            let inspect_tip = if !has_files {
                no_models
            } else if self.busy {
                "正在识别特征…"
            } else if !can_analyse {
                "当前仅有 STL 网格，无法提取特征"
            } else {
                "识别特征"
            };
            if icon_button(ui, "inspect", inspect_tip, style::CORAL, can_analyse) {
                if has_files {
                    self.analyse_all(&ctx);
                } else {
                    self.notify(&ctx, no_models_notice);
                }
            }
            let mode_icon = if self.xray { "grid" } else { "mesh_body" };
            let mode_tip = if !has_files {
                no_models
            } else if self.xray {
                "当前：X 光（网格）。切换到实体模式"
            } else {
                "当前：实体（带边线）。切换到 X 光模式"
            };
            if icon_button(ui, mode_icon, mode_tip, style::MINT, has_files) {
                if has_files {
                    self.toggle_view_mode();
                } else {
                    self.notify(&ctx, no_models_notice);
                }
            }
            let ready = !self.analyses.is_empty();
            let stl_only = has_files && self.files.iter().all(|p| discover::is_stl(p));
            let graph_tip = if !has_files {
                no_models
            } else if ready {
                "特征分析图表"
            } else if stl_only {
                "STL 网格无法参与特征分析"
            } else {
                "请先进行特征识别"
            };
            if icon_button(ui, "graph", graph_tip, style::LAVENDER, ready) {
                if !has_files {
                    self.notify(&ctx, no_models_notice);
                } else if ready {
                    self.analysis_popup.open = true;
                } else {
                    let notice = if stl_only {
                        "STL 网格仅支持查看，无法提取或分析特征。"
                    } else {
                        "请先进行特征识别，再查看特征分析。"
                    };
                    self.notify(&ctx, notice);
                }
            }
            let export_tip = if has_files { "导出 Excel 报表" } else { no_models };
            if icon_button(ui, "export_tray", export_tip, style::SUNNY, has_files) {
                if has_files {
                    self.export();
                } else {
                    self.notify(&ctx, no_models_notice);
                }
            }
            ui.separator();
            let clear_tip = if has_files { "清空列表和视口" } else { no_models };
            if icon_button(ui, "delete", clear_tip, style::PEACH, has_files) {
                if has_files {
                    if let Err(e) = self.solve.run("file.new", json!({})) {
                        let msg = format!("清空视口失败：{e}");
                        self.notify(&ctx, &msg);
                    }
                    self.files.clear();
                    self.analyses.clear();
                    self.selected = None;
                    self.message.clear();
                } else {
                    self.notify(&ctx, no_models_notice);
                }
            }
        });
    }

    fn file_list(&mut self, ui: &mut egui::Ui) {
        panel_background(ui, style::MINT);
        let mut to_open = None;
        let files_snapshot = self.files.clone();
        let selected = self.selected;
        let statuses: Vec<(PathBuf, &'static str)> = files_snapshot
            .iter()
            .map(|p| {
                let s = if discover::is_stl(p) {
                    "仅查看"
                } else {
                    self.analyses.iter().find(|a| a.summary.path == *p).map(|a| a.summary.status.as_str()).unwrap_or("—")
                };
                (p.clone(), s)
            })
            .collect();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.label(egui::RichText::new("模型列表").size(17.0).strong().color(INK));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, path) in files_snapshot.iter().enumerate() {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
                    ui.horizontal(|ui| {
                        let status_w = 48.0;
                        let name_w = (ui.available_width() - status_w - ui.spacing().item_spacing.x).max(40.0);
                        if clipped_selectable(ui, &name, name_w, selected == Some(i)).clicked() {
                            to_open = Some(i);
                        }
                        let status = statuses.get(i).map(|(_, s)| *s).unwrap_or("—");
                        let color = match status {
                            "正常" => INK,
                            "警告" => style::CORAL,
                            "失败" => style::PEACH,
                            _ => INK,
                        };
                        ui.add_sized(Vec2::new(status_w, 22.0), egui::Label::new(egui::RichText::new(status).size(12.0).color(color)));
                    });
                    ui.add_space(2.0);
                }
            });
        });
        if let Some(i) = to_open {
            self.show_in_viewer(i);
        }
    }

    fn feature_panel(&mut self, ui: &mut egui::Ui) {
        panel_background(ui, style::SUNNY);
        let has_selection = self.selected.is_some();
        let stl_selected = self.selected.is_some_and(|i| discover::is_stl(&self.files[i]));
        let analysis = self.selected.and_then(|i| self.analyses.iter().find(|a| a.summary.path == self.files[i]));
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.label(egui::RichText::new("特征").size(17.0).strong().color(INK));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let Some(analysis) = analysis else {
                    let hint = if stl_selected {
                        "STL 网格仅支持查看，无法提取或分析特征。"
                    } else if has_selection {
                        "点击工具栏的识别按钮提取特征。"
                    } else {
                        "在左侧列表中选择一个模型。"
                    };
                    clipped_line(ui, hint, 13.0, INK);
                    return;
                };
                let s = &analysis.summary;
                let rows = [
                    ("孔", s.hole_count, style::KIND_COLORS[0]),
                    ("凸台", s.boss_count, style::KIND_COLORS[1]),
                    ("圆角", s.fillet_count, style::KIND_COLORS[2]),
                    ("倒角", s.chamfer_count, style::KIND_COLORS[3]),
                    ("球面", s.sphere_count, style::KIND_COLORS[4]),
                    ("自由曲面", s.freeform_count, style::KIND_COLORS[5]),
                ];
                for (name, value, color) in rows {
                    ui.horizontal(|ui| {
                        color_chip(ui, color);
                        ui.label(egui::RichText::new(name).size(14.0).color(INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(value.to_string()).size(14.0).strong().color(INK));
                        });
                    });
                }
                ui.separator();
                ui.label(egui::RichText::new("特征类型").size(14.0).strong().color(INK));
                ui.add_space(4.0);
                for detail in &analysis.details {
                    let line = format!(
                        "{} · 尺寸 {:.3} · 深度 {:.3} · ×{} · {}",
                        detail.kind.as_zh(),
                        detail.size,
                        detail.depth,
                        detail.count,
                        detail.hole_type.map(|h| h.as_zh()).unwrap_or("")
                    );
                    clipped_line(ui, &line, 13.0, INK);
                    ui.add_space(2.0);
                }
                if let Some(e) = &analysis.summary.error {
                    clipped_line(ui, e, 13.0, style::CORAL);
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if self.busy && self.total > 0 {
                let fraction = self.done as f32 / self.total as f32;
                ui.add(egui::ProgressBar::new(fraction).desired_width(140.0));
            }
            ui.label(&self.message);
            if !self.analyses.is_empty() {
                ui.label(format!("| {} 条分析结果", self.analyses.len()));
            }
        });
    }

    /// A short-lived neo-brutalist notice floating at the top of the screen.
    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((text, expires)) = self.toast.clone() else { return };
        if ctx.input(|i| i.time) >= expires {
            self.toast = None;
            return;
        }
        Container::new(ctx, Surface::Panel)
            .area(egui::Id::unique("inspector_toast"))
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE.fill(style::SUNNY).stroke(Stroke::new(3.0, INK)).inner_margin(12.0).show(ui, |ui| {
                    ui.label(egui::RichText::new(text).size(16.0).strong().color(INK));
                });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
}

impl eframe::App for InspectorApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.solve.logic(ctx);
        self.poll_results();
        if self.busy {
            ctx.request_repaint();
        }
        let _ = frame;
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| PathBuf::from(f.path())).collect());
        for path in dropped {
            self.open_input(path);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _language = inspector_ui_text::scope("zh");
        let host = Container::new(ui.ctx(), Surface::Panel);
        host.edge("inspector_top", Edge::Top).show(ui, |ui| self.top_bar(ui));
        host.edge("inspector_left", Edge::Left).exact_size(210.0).resizable(false).show(ui, |ui| self.file_list(ui));
        host.edge("inspector_right", Edge::Right).exact_size(250.0).resizable(false).show(ui, |ui| self.feature_panel(ui));
        host.edge("inspector_bottom", Edge::Bottom).show(ui, |ui| self.status_bar(ui));
        host.central().show(ui, |ui| self.solve.ui(ui));
        // SolveApp applies the shared theme on its first frame; keep our look on top of it.
        style::apply(ui.ctx());
        self.toast_ui(ui.ctx());
        let Self { analysis_popup, analyses, selected, files, .. } = self;
        // STL files produce no analysis, so match the selected file by path, not by index.
        let picked = selected.and_then(|i| files.get(i)).and_then(|p| analyses.iter().find(|a| a.summary.path == *p));
        analysis_popup.show(ui.ctx(), analyses, picked);
    }
}

pub fn create_app(cc: &eframe::CreationContext<'_>) -> InspectorApp {
    inspector_ui_egui::fonts::setup_bundled_fonts(&cc.egui_ctx);
    style::apply(&cc.egui_ctx);
    let mut solve = SolveApp::new(Session::default(), Services::default());
    solve.embed_viewport = true;
    solve.context_menu_enabled = false; // inspection only: no CAD editing via right-click
    solve.preferences.language = "zh".into();
    solve.ui.visual_style = 0; // shaded with edges: solid is the default
    solve.ui.show_grid = false; // hide the ground grid
    solve.set_origin_shown(false); // hide origin axes and planes
    if let Some(rs) = &cc.wgpu_render_state {
        solve.set_wgpu_split(rs, 24, 8, 4);
        inspector_ui_egui::gpu::install_picture_renderer(rs);
    }
    InspectorApp::new(solve)
}

#[allow(dead_code)]
fn _unused_error_type(e: Error) -> String {
    e.to_string()
}
