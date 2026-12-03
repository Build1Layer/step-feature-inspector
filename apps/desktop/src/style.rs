//! Neo-brutalist playful palette and helpers for the inspector UI.

use egui::{Color32, CornerRadius, Stroke, Visuals};

pub const INK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const CORAL: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);
pub const MINT: Color32 = Color32::from_rgb(0x4E, 0xCD, 0xC4);
pub const SUNNY: Color32 = Color32::from_rgb(0xFF, 0xE6, 0x6D);
pub const SEAFOAM: Color32 = Color32::from_rgb(0x95, 0xE1, 0xD3);
pub const PEACH: Color32 = Color32::from_rgb(0xF3, 0x81, 0x81);
pub const PAPER: Color32 = Color32::from_rgb(0xF7, 0xF4, 0xEC);
pub const LAVENDER: Color32 = Color32::from_rgb(0xB5, 0xA6, 0xE3);
pub const GREY: Color32 = Color32::from_rgb(0xDD, 0xDD, 0xDD);

pub const KIND_COLORS: [Color32; 6] = [CORAL, MINT, SUNNY, SEAFOAM, PEACH, LAVENDER];

/// Apply a playful neo-brutalist look across the whole app: black outlines, no rounding,
/// flat candy colours, bold ink text.
pub fn apply(ctx: &egui::Context) {
    ctx.global_style_mut(|style| {
        let visuals: &mut Visuals = &mut style.visuals;
        visuals.panel_fill = PAPER;
        visuals.window_fill = WHITE;
        visuals.extreme_bg_color = WHITE;
        visuals.faint_bg_color = PAPER;
        visuals.override_text_color = Some(INK);
        visuals.window_stroke = Stroke::new(3.0, INK);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(2.0, INK);
        visuals.widgets.inactive.bg_stroke = Stroke::new(2.5, INK);
        visuals.widgets.hovered.bg_stroke = Stroke::new(3.0, INK);
        visuals.widgets.active.bg_stroke = Stroke::new(3.0, INK);
        visuals.widgets.open.bg_stroke = Stroke::new(3.0, INK);
        for (widget, fill) in [
            (&mut visuals.widgets.noninteractive, PAPER),
            (&mut visuals.widgets.inactive, WHITE),
            (&mut visuals.widgets.hovered, SUNNY),
            (&mut visuals.widgets.active, CORAL),
            (&mut visuals.widgets.open, SUNNY),
        ] {
            widget.bg_fill = fill;
            widget.corner_radius = CornerRadius::ZERO;
            widget.fg_stroke.color = INK;
        }
        visuals.selection.bg_fill = MINT;
        visuals.selection.stroke = Stroke::new(2.0, INK);
    });
}
