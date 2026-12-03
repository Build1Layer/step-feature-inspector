//! Candidate feature classification from exact B-rep surfaces and their display mesh.

use brep_geom::{Mesh, Vec3Geom};
use brep_kernel::{Body, FaceSurface, MeshTolerance, cylinder_face, face_surface};
use solidcore_record::Vec3;

use crate::error::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeatureKind {
    Hole,
    Boss,
    Fillet,
    Chamfer,
    Cone,
}

#[derive(Clone, Copy)]
pub struct Bore {
    pub axis_point: [f64; 3],
    pub axis: [f64; 3],
    pub start: f64,
    pub end: f64,
}

struct GeoFeature {
    kind: FeatureKind,
    size: f64,
    depth: f64,
    faces: Vec<usize>,
    bore: Option<Bore>,
}

/// Each face's triangle indices, in one pass over the mesh.
fn triangles_by_face(mesh: &Mesh, faces: usize) -> Vec<Vec<u32>> {
    let mut out: Vec<Vec<u32>> = vec![Vec::new(); faces];
    for (i, &f) in mesh.tri_face.iter().enumerate() {
        if let (Some(v), Ok(i)) = (out.get_mut(f as usize), u32::try_from(i)) {
            v.push(i);
        }
    }
    out
}

/// The share of a full turn covered by a group of cylinder faces. Joining seam-split walls is
/// what keeps a bore a hole instead of two round bands.
fn cylinder_span(mesh: &Mesh, tris_of: &[Vec<u32>], faces: &[usize], origin: Vec3, axis: Vec3) -> Option<f64> {
    let seed = if axis.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let u = seed.cross(axis).unit()?;
    let v = axis.cross(u);
    let mut angles: Vec<f64> = Vec::new();
    for face in faces {
        let Some(list) = tris_of.get(*face) else { continue };
        for &t in list {
            let Some(tri) = mesh.triangles.get(t as usize) else { continue };
            for i in tri {
                let Some(p) = mesh.positions.get(*i as usize) else { continue };
                let w = *p - origin;
                let w = w - axis * w.dot(axis);
                angles.push(v.dot(w).atan2(u.dot(w)));
            }
        }
    }
    if angles.is_empty() {
        return None;
    }
    angles.sort_by(|a, b| a.total_cmp(b));
    let mut max_gap = 0.0f64;
    for pair in angles.windows(2) {
        max_gap = max_gap.max(pair[1] - pair[0]);
    }
    if let (Some(first), Some(last)) = (angles.first(), angles.last()) {
        max_gap = max_gap.max(std::f64::consts::TAU - (last - first));
    }
    Some(std::f64::consts::TAU - max_gap)
}

/// One feature per geometric cylinder: a hole, a boss or a partial round band.
fn cylinder_features(body: &Body, mesh: &Mesh, tris_of: &[Vec<u32>]) -> Vec<GeoFeature> {
    let tol = (body.size() * 1e-4).max(1e-5);
    struct Piece {
        face: usize,
        origin: Vec3,
        axis: Vec3,
        radius: f64,
        internal: bool,
        start: f64,
        end: f64,
    }
    let mut raw: Vec<Piece> = Vec::new();
    for face in 0..body.face_count() {
        let Some(FaceSurface::Cylinder { origin, axis, radius }) = face_surface(body, face) else { continue };
        let Some(c) = cylinder_face(body, mesh, face) else { continue };
        raw.push(Piece {
            face,
            origin: Vec3::new(origin.x, origin.y, origin.z),
            axis: Vec3::new(axis.x, axis.y, axis.z),
            radius,
            internal: c.internal,
            start: c.start,
            end: c.end,
        });
    }
    let mut taken = vec![false; raw.len()];
    let mut out = Vec::new();
    for i in 0..raw.len() {
        if taken[i] {
            continue;
        }
        taken[i] = true;
        let (origin, axis, radius, internal) = (raw[i].origin, raw[i].axis, raw[i].radius, raw[i].internal);
        let (mut lo, mut hi) = (raw[i].start, raw[i].end);
        let mut faces = vec![raw[i].face];
        for j in i + 1..raw.len() {
            if taken[j] {
                continue;
            }
            let same_line = raw[j].axis.dot(axis).abs() >= 0.999 && {
                let d = raw[j].origin - origin;
                (d - axis * d.dot(axis)).len() <= tol * 20.0
            };
            let touches = raw[j].start <= hi + tol * 20.0 && raw[j].end >= lo - tol * 20.0;
            if raw[j].internal == internal && (raw[j].radius - radius).abs() <= tol && same_line && touches {
                taken[j] = true;
                lo = lo.min(raw[j].start);
                hi = hi.max(raw[j].end);
                faces.push(raw[j].face);
            }
        }
        let Some(span) = cylinder_span(mesh, tris_of, &faces, origin, axis) else { continue };
        if span >= std::f64::consts::TAU * 0.9 {
            let kind = if internal { FeatureKind::Hole } else { FeatureKind::Boss };
            let bore = Bore { axis_point: [origin.x, origin.y, origin.z], axis: [axis.x, axis.y, axis.z], start: lo, end: hi };
            out.push(GeoFeature { kind, size: radius * 2.0, depth: hi - lo, faces, bore: Some(bore) });
        } else {
            out.push(GeoFeature { kind: FeatureKind::Fillet, size: radius, depth: 0.0, faces, bore: None });
        }
    }
    out
}

/// Classify one body into feature groups: a full cylinder is a hole or boss, a short band a
/// fillet, a torus a fillet, a cone up to 60 degrees a chamfer.
pub fn classify_body(body: &Body) -> Result<Vec<(FeatureKind, f64, f64, usize, Vec<usize>, Vec<Bore>)>> {
    let mut raw: Vec<GeoFeature> = Vec::new();
    let tol = (body.size() * 1e-3).max(1e-3);
    let mesh = body.mesh(&MeshTolerance::chord(tol)).map_err(|e| Error::Kernel(e.to_string()))?;
    let tris_of = triangles_by_face(&mesh, body.face_count());
    raw.extend(cylinder_features(body, &mesh, &tris_of));
    for face in 0..body.face_count() {
        let Some(surface) = face_surface(body, face) else { continue };
        match surface {
            FaceSurface::Cylinder { .. } => {}
            FaceSurface::Torus { minor, .. } => {
                raw.push(GeoFeature { kind: FeatureKind::Fillet, size: minor, depth: 0.0, faces: vec![face], bore: None });
            }
            FaceSurface::Cone { half_angle, .. } => {
                let deg = half_angle.to_degrees();
                if !(0.5..=89.5).contains(&deg) {
                    continue;
                }
                let kind = if deg <= 60.0 { FeatureKind::Chamfer } else { FeatureKind::Cone };
                raw.push(GeoFeature { kind, size: deg, depth: 0.0, faces: vec![face], bore: None });
            }
            FaceSurface::Plane { .. } | FaceSurface::Sphere { .. } => {}
        }
    }
    let mut groups: Vec<(FeatureKind, f64, f64, usize, Vec<usize>, Vec<Bore>)> = Vec::new();
    for feature in raw {
        let key = (feature.kind, (feature.size * 1000.0).round());
        if let Some(g) = groups.iter_mut().find(|g| (g.0, (g.1 * 1000.0).round()) == key) {
            g.3 += 1;
            g.4.extend(feature.faces);
            if let Some(bore) = feature.bore {
                g.5.push(bore);
            }
        } else {
            let bores = feature.bore.into_iter().collect();
            groups.push((feature.kind, feature.size, feature.depth, 1, feature.faces, bores));
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    Ok(groups)
}
