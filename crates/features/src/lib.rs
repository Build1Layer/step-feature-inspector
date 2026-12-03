#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

//! Recognise candidate manufacturing features from exact B-rep surfaces. Every result is a
//! candidate: the rules are conservative heuristics, not a claim about how a part was made.

pub mod classify;
pub mod error;
pub mod types;

use std::path::Path;

use inspector_brep::{FaceSurface, LoadedBody, face_surface};
pub use types::{Analysis, DetectedFeatureKind, FeatureDetail, FeatureGroup, FileStatus, FileSummary, HoleType};

pub use error::{Error, Result};

fn map_kind(kind: classify::FeatureKind) -> Option<DetectedFeatureKind> {
    match kind {
        classify::FeatureKind::Hole => Some(DetectedFeatureKind::Hole),
        classify::FeatureKind::Boss => Some(DetectedFeatureKind::Boss),
        classify::FeatureKind::Fillet => Some(DetectedFeatureKind::Fillet),
        classify::FeatureKind::Chamfer => Some(DetectedFeatureKind::Chamfer),
        // Steep cones are reported by the classifier but deliberately excluded from the report.
        classify::FeatureKind::Cone => None,
    }
}

/// Infer a hole type from bore depth against body size. Unknown cases stay `Unknown`.
fn infer_hole_type(depth: f64, body_size: f64, sibling: Option<&FeatureGroup>) -> HoleType {
    let ratio = if body_size > 0.0 && depth.is_finite() { depth / body_size } else { 0.0 };
    if ratio > 0.9 {
        HoleType::Through
    } else if ratio > 0.05 {
        HoleType::Blind
    } else if sibling.is_some() {
        HoleType::Counterbore
    } else {
        HoleType::Unknown
    }
}

/// One file counts a feature kind as present or absent, regardless of how many times it occurs.
fn present(groups: &[FeatureGroup], kind: DetectedFeatureKind) -> usize {
    usize::from(groups.iter().any(|g| g.kind == kind))
}

/// Add analytic spheres and a weak freeform-surface signal from each body's exact surfaces.
fn extra_groups(body: &LoadedBody) -> Vec<FeatureGroup> {
    let mut spheres: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut freeform: Vec<usize> = Vec::new();
    let mesh_body = body.body.is_mesh();
    for face in 0..body.body.face_count() {
        match face_surface(&body.body, face) {
            Some(FaceSurface::Sphere { radius, .. }) => {
                if !radius.is_finite() || radius <= 0.0 {
                    continue;
                }
                let key = (radius * 1000.0).round();
                if let Some((_, faces)) = spheres.iter_mut().find(|(r, _)| (r * 1000.0).round() == key) {
                    faces.push(face);
                } else {
                    spheres.push((radius, vec![face]));
                }
            }
            None if !mesh_body => freeform.push(face),
            _ => {}
        }
    }
    let mut out: Vec<FeatureGroup> = spheres
        .into_iter()
        .map(|(radius, faces)| FeatureGroup {
            kind: DetectedFeatureKind::Sphere,
            size: radius * 2.0,
            depth: 0.0,
            count: faces.len(),
            faces,
            hole_type: None,
        })
        .collect();
    if !freeform.is_empty() {
        out.push(FeatureGroup {
            kind: DetectedFeatureKind::Freeform,
            size: 0.0,
            depth: 0.0,
            count: freeform.len(),
            faces: freeform,
            hole_type: None,
        });
    }
    out
}

/// Analyse one file's already-loaded bodies, preserving per-body grouping.
pub fn analyse(path: &Path, bodies: &[LoadedBody]) -> Result<Analysis> {
    let mut all: Vec<(String, Vec<FeatureGroup>)> = Vec::new();
    let mut details = Vec::new();
    let mut warnings = 0usize;

    for loaded in bodies {
        let groups = classify::classify_body(&loaded.body)?;
        let mut groups: Vec<FeatureGroup> = groups
            .into_iter()
            .filter_map(|(kind, size, depth, count, faces, _)| {
                map_kind(kind).map(|kind| FeatureGroup { kind, size, depth, count, faces, hole_type: None })
            })
            .collect();
        groups.extend(extra_groups(loaded));
        for g in &groups {
            details.push(FeatureDetail {
                file: path.to_path_buf(),
                body: loaded.name.clone(),
                kind: g.kind,
                size: g.size,
                depth: g.depth,
                count: g.count,
                faces: g.faces.clone(),
                hole_type: g.hole_type,
                confidence: "candidate / heuristic".into(),
            });
        }
        all.push((loaded.name.clone(), groups));
    }

    let flat: Vec<FeatureGroup> = all.iter().flat_map(|(_, g)| g.iter().cloned()).collect();
    let body_size = flat.iter().map(|g| g.size).fold(0.0f64, f64::max);
    for (_, groups) in &mut all {
        let holes: Vec<FeatureGroup> = groups.iter().filter(|g| g.kind == DetectedFeatureKind::Hole).cloned().collect();
        for g in groups.iter_mut() {
            if g.kind == DetectedFeatureKind::Hole {
                let sibling = holes.iter().find(|h| h.depth > g.depth && h.size > g.size);
                g.hole_type = Some(infer_hole_type(g.depth, body_size, sibling));
            }
        }
    }
    for detail in &mut details {
        if detail.kind == DetectedFeatureKind::Hole
            && let Some((_, groups)) = all.iter().find(|(name, _)| *name == detail.body)
            && let Some(g) = groups.iter().find(|g| g.kind == DetectedFeatureKind::Hole && g.size == detail.size)
        {
            detail.hole_type = g.hole_type;
        }
    }

    if flat.is_empty() {
        warnings += 1;
    }

    let hole_count = present(&flat, DetectedFeatureKind::Hole);
    let boss_count = present(&flat, DetectedFeatureKind::Boss);
    let fillet_count = present(&flat, DetectedFeatureKind::Fillet);
    let chamfer_count = present(&flat, DetectedFeatureKind::Chamfer);
    let sphere_count = present(&flat, DetectedFeatureKind::Sphere);
    let freeform_count = present(&flat, DetectedFeatureKind::Freeform);
    // Freeform faces are a surface signal, not a machining feature: reported, not counted.
    let feature_total = hole_count + boss_count + fillet_count + chamfer_count + sphere_count;

    Ok(Analysis {
        summary: FileSummary {
            path: path.to_path_buf(),
            status: if warnings > 0 { FileStatus::Warning } else { FileStatus::Ok },
            hole_count,
            boss_count,
            fillet_count,
            chamfer_count,
            sphere_count,
            freeform_count,
            feature_total,
            warning_count: warnings,
            error: None,
        },
        groups: all,
        details,
    })
}

/// A failed file is recorded in the report and does not stop the batch.
pub fn failure(path: &Path, message: impl Into<String>) -> Analysis {
    Analysis {
        summary: FileSummary {
            path: path.to_path_buf(),
            status: FileStatus::Failed,
            hole_count: 0,
            boss_count: 0,
            fillet_count: 0,
            chamfer_count: 0,
            sphere_count: 0,
            freeform_count: 0,
            feature_total: 0,
            warning_count: 0,
            error: Some(message.into()),
        },
        groups: Vec::new(),
        details: Vec::new(),
    }
}
