//! Original line icons for the toolbar, drawn directly with egui shapes.

use egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Open,
    Folder,
    Inspect,
    Export,
    Chart,
    Xray,
    Reset,
    Clear,
}

fn line(points: [Pos2; 2], stroke: Stroke) -> Shape {
    Shape::line(points.to_vec(), stroke)
}

fn poly(points: &[Pos2], stroke: Stroke) -> Shape {
    Shape::line(points.to_vec(), stroke)
}

/// Paint `icon` inside `rect`. All paths are generated here; no external assets are used.
pub fn paint(ui: &mut egui::Ui, rect: Rect, icon: Icon, ink: Color32) {
    let p = ui.painter();
    let s = Stroke::new(2.0, ink);
    let x0 = rect.min.x;
    let y0 = rect.min.y;
    let x1 = rect.max.x;
    let y1 = rect.max.y;
    let w = rect.width();
    let h = rect.height();
    let mid = rect.center();

    match icon {
        Icon::Folder => {
            p.add(poly(
                &[
                    Pos2::new(x0, y0 + h * 0.28),
                    Pos2::new(x0 + w * 0.36, y0 + h * 0.28),
                    Pos2::new(x0 + w * 0.46, y0 + h * 0.44),
                    Pos2::new(x1, y0 + h * 0.44),
                    Pos2::new(x1, y1),
                    Pos2::new(x0, y1),
                    Pos2::new(x0, y0 + h * 0.28),
                ],
                s,
            ));
        }
        Icon::Open => {
            p.add(poly(
                &[
                    Pos2::new(x0, y0 + h * 0.34),
                    Pos2::new(x0 + w * 0.34, y0 + h * 0.34),
                    Pos2::new(x0 + w * 0.44, y0 + h * 0.5),
                    Pos2::new(x0 + w * 0.72, y0 + h * 0.5),
                    Pos2::new(x0 + w * 0.72, y1),
                    Pos2::new(x0, y1),
                    Pos2::new(x0, y0 + h * 0.34),
                ],
                s,
            ));
            p.add(line([Pos2::new(x0 + w * 0.48, y0 + h * 0.62), Pos2::new(x1, y0 + h * 0.12)], s));
            p.add(line([Pos2::new(x1 - w * 0.28, y0 + h * 0.12), Pos2::new(x1, y0 + h * 0.12)], s));
            p.add(line([Pos2::new(x1, y0 + h * 0.12), Pos2::new(x1, y0 + h * 0.4)], s));
        }
        Icon::Inspect => {
            let r = w * 0.32;
            let c = Pos2::new(x0 + w * 0.4, y0 + h * 0.4);
            p.add(Shape::circle_stroke(c, r, s));
            p.add(line([Pos2::new(c.x + r * 0.7, c.y + r * 0.7), Pos2::new(x1, y1)], s));
            p.add(line([Pos2::new(c.x - r * 0.45, c.y), Pos2::new(c.x + r * 0.45, c.y)], Stroke::new(1.2, ink)));
            p.add(line([Pos2::new(c.x, c.y - r * 0.45), Pos2::new(c.x, c.y + r * 0.45)], Stroke::new(1.2, ink)));
        }
        Icon::Export => {
            p.add(Shape::rect_stroke(Rect::from_min_max(Pos2::new(x0, y0 + h * 0.45), Pos2::new(x1, y1)), 0.0, s, StrokeKind::Outside));
            p.add(line([Pos2::new(mid.x, y1), Pos2::new(mid.x, y0)], s));
            p.add(line([Pos2::new(mid.x - w * 0.18, y0 + h * 0.22), Pos2::new(mid.x, y0)], s));
            p.add(line([Pos2::new(mid.x + w * 0.18, y0 + h * 0.22), Pos2::new(mid.x, y0)], s));
        }
        Icon::Chart => {
            p.add(line([Pos2::new(x0, y0), Pos2::new(x0, y1)], s));
            p.add(line([Pos2::new(x0, y1), Pos2::new(x1, y1)], s));
            let bw = w * 0.18;
            for (i, frac) in [0.45_f32, 0.75, 0.6].into_iter().enumerate() {
                let bx = x0 + w * (0.18 + i as f32 * 0.28);
                p.add(Shape::rect_filled(Rect::from_min_max(Pos2::new(bx, y1 - h * frac), Pos2::new(bx + bw, y1)), 0.0, ink));
            }
        }
        Icon::Xray => {
            p.add(poly(
                &[
                    Pos2::new(x0, mid.y),
                    Pos2::new(x0 + w * 0.3, y0 + h * 0.18),
                    Pos2::new(x0 + w * 0.7, y0 + h * 0.18),
                    Pos2::new(x1, mid.y),
                    Pos2::new(x0 + w * 0.7, y1 - h * 0.18),
                    Pos2::new(x0 + w * 0.3, y1 - h * 0.18),
                    Pos2::new(x0, mid.y),
                ],
                s,
            ));
            p.add(Shape::circle_stroke(mid, w * 0.12, s));
        }
        Icon::Reset => {
            let r = w * 0.38;
            let c = Pos2::new(mid.x, mid.y + h * 0.04);
            p.add(Shape::circle_stroke(c, r, Stroke::new(1.6, ink.gamma_multiply(0.55))));
            let a = Pos2::new(c.x + r * 0.72, c.y - r * 0.72);
            p.add(line([a, Pos2::new(a.x - w * 0.22, a.y)], s));
            p.add(line([a, Pos2::new(a.x, a.y + h * 0.22)], s));
        }
        Icon::Clear => {
            p.add(line([Pos2::new(x0 + w * 0.18, y0 + h * 0.24), Pos2::new(x1 - w * 0.18, y0 + h * 0.24)], s));
            p.add(line([Pos2::new(mid.x, y0 + h * 0.08), Pos2::new(mid.x, y0 + h * 0.24)], s));
            p.add(Shape::rect_stroke(
                Rect::from_min_max(Pos2::new(x0 + w * 0.24, y0 + h * 0.34), Pos2::new(x1 - w * 0.24, y1)),
                0.0,
                s,
                StrokeKind::Outside,
            ));
            for i in 0..3 {
                let x = x0 + w * (0.38 + i as f32 * 0.12);
                p.add(line([Pos2::new(x, y0 + h * 0.46), Pos2::new(x, y1 - h * 0.08)], Stroke::new(1.2, ink)));
            }
        }
    }
}
