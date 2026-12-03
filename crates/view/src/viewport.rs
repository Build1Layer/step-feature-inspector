//! Lightweight orbit-camera viewport: shaded triangles projected with egui's painter.
//! It deliberately avoids the full CAD viewport and its command/selection machinery.

use egui::{Color32, Pos2, Sense, Shape, Stroke, StrokeKind, Vec2};
use inspector_brep::{LoadedBody, Mesh};

use crate::style::INK;

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> Option<V3> {
    let len = dot(a, a).sqrt();
    (len > 1e-12).then(|| mul(a, 1.0 / len))
}

#[derive(Clone, Debug, PartialEq)]
struct Bounds {
    center: V3,
    radius: f32,
}

fn bounds_of(bodies: &[LoadedBody]) -> Option<Bounds> {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for body in bodies {
        for p in &body.mesh.positions {
            let p = [p.x as f32, p.y as f32, p.z as f32];
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    if !lo.iter().all(|v| v.is_finite()) {
        return None;
    }
    let center = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let radius = sub(hi, lo).iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0) / 2.0;
    Some(Bounds { center, radius })
}

/// Orbit camera state. Left drag rotates, right drag pans, wheel zooms.
#[derive(Debug)]
pub struct Viewport {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: V3,
    fitted: Option<Bounds>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self { yaw: std::f32::consts::FRAC_PI_4, pitch: 0.35, zoom: 1.0, pan: [0.0; 3], fitted: None }
    }
}

impl Viewport {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn fit(&mut self, bodies: &[LoadedBody]) {
        let bounds = bounds_of(bodies);
        if bounds.as_ref().is_some_and(|b| self.fitted.as_ref() != Some(b)) {
            self.fitted = bounds;
            self.pan = [0.0; 3];
            self.zoom = 1.0;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, bodies: &[LoadedBody], xray: bool) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::drag());
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xF2, 0xF6, 0xF8));

        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = response.drag_delta();
            self.yaw += delta.x * 0.012;
            self.pitch = (self.pitch + delta.y * 0.012).clamp(-1.5, 1.5);
        }
        if response.dragged_by(egui::PointerButton::Secondary) {
            let delta = response.drag_delta();
            self.pan[0] -= delta.x * 0.02;
            self.pan[1] += delta.y * 0.02;
        }
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            self.zoom = (self.zoom * (1.0 + scroll * 0.0015)).clamp(0.05, 40.0);
        }

        if bodies.is_empty() {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "拖入 STEP / STL 文件以查看", egui::FontId::proportional(18.0), INK);
            return;
        }
        self.fit(bodies);
        let Some(bounds) = self.fitted.clone() else { return };
        let target = add(bounds.center, self.pan);
        let distance = bounds.radius * 3.0 / self.zoom;
        let eye =
            add(target, [distance * self.pitch.cos() * self.yaw.sin(), distance * self.pitch.sin(), distance * self.pitch.cos() * self.yaw.cos()]);
        let forward = unit(sub(target, eye)).unwrap_or([0.0, 0.0, 1.0]);
        let right = unit(cross(forward, [0.0, 1.0, 0.0])).unwrap_or([1.0, 0.0, 0.0]);
        let up = cross(right, forward);
        let focal = rect.height().max(1.0) * 0.5 / (std::f32::consts::FRAC_PI_4.tan());
        let light = unit([0.4, 0.85, 0.55]).unwrap_or([0.0, 1.0, 0.0]);
        let center = rect.center();

        struct Projected {
            points: [Pos2; 3],
            shade: f32,
            depth: f32,
            color: Color32,
        }
        let mut faces: Vec<Projected> = Vec::with_capacity(8192);
        for body in bodies {
            let base = body
                .color
                .map(|c| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8))
                .unwrap_or(Color32::from_rgb(0x6E, 0xB9, 0xD8));
            for triangle in &body.mesh.triangles {
                let world = [
                    to_world(body.mesh.positions.get(triangle[0] as usize)),
                    to_world(body.mesh.positions.get(triangle[1] as usize)),
                    to_world(body.mesh.positions.get(triangle[2] as usize)),
                ];
                let Some(normal) = unit(cross(sub(world[1], world[0]), sub(world[2], world[0]))) else { continue };
                let mut projected = [Pos2::ZERO; 3];
                let mut depth = 0.0;
                let mut visible = true;
                for (i, p) in world.iter().enumerate() {
                    let rel = sub(*p, eye);
                    let z = dot(rel, forward);
                    if z <= 1e-4 {
                        visible = false;
                        break;
                    }
                    let x = dot(rel, right);
                    let y = dot(rel, up);
                    projected[i] = Pos2::new(center.x + focal * x / z, center.y - focal * y / z);
                    depth += z / 3.0;
                }
                if !visible || !rect.intersects(egui::Rect::from_points(&projected)) {
                    continue;
                }
                let shade = 0.42 + 0.58 * dot(normal, light).max(0.0);
                faces.push(Projected { points: projected, shade, depth, color: base });
            }
        }
        faces.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        let outline = if xray { Stroke::new(1.0, INK.gamma_multiply(0.35)) } else { Stroke::new(1.0, INK.gamma_multiply(0.7)) };
        for face in faces {
            let fill = if xray { face.color.gamma_multiply(face.shade * 0.45) } else { face.color.gamma_multiply(face.shade) };
            ui.painter().add(Shape::convex_polygon(face.points.to_vec(), fill, outline));
        }

        ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.0, INK), StrokeKind::Inside);
        ui.painter().text(
            rect.min + Vec2::new(10.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("左键旋转 · 右键平移 · 滚轮缩放 · 三角形 {}", mesh_triangle_count(bodies)),
            egui::FontId::proportional(12.0),
            INK,
        );
    }
}

fn to_world(p: Option<&solidcore_record::Vec3>) -> V3 {
    p.map(|p| [p.x as f32, p.y as f32, p.z as f32]).unwrap_or([0.0; 3])
}

fn mesh_triangle_count(bodies: &[LoadedBody]) -> usize {
    bodies.iter().map(|b| b.mesh.triangles.len()).sum()
}

/// Kept for the public API so callers can reason about mesh bounds without drawing.
pub fn mesh_bounds(mesh: &Mesh) -> Option<(V3, V3)> {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in &mesh.positions {
        let p = [p.x as f32, p.y as f32, p.z as f32];
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (!lo.iter().any(|v| !v.is_finite())).then_some((lo, hi))
}
