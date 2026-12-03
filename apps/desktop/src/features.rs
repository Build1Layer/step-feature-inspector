use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use inspector_engine::Session;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DetectedFeatureKind {
    Hole,
    Boss,
    Fillet,
    Chamfer,
    Sphere,
    Freeform,
}

impl DetectedFeatureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hole => "hole",
            Self::Boss => "boss",
            Self::Fillet => "fillet",
            Self::Chamfer => "chamfer",
            Self::Sphere => "sphere",
            Self::Freeform => "freeform",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Hole => "孔",
            Self::Boss => "凸台",
            Self::Fillet => "圆角",
            Self::Chamfer => "倒角",
            Self::Sphere => "球面",
            Self::Freeform => "自由曲面",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoleType {
    Through,
    Blind,
    Counterbore,
    Countersink,
    Unknown,
}

impl HoleType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Through => "through",
            Self::Blind => "blind",
            Self::Counterbore => "counterbore",
            Self::Countersink => "countersink",
            Self::Unknown => "unknown",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Through => "通孔",
            Self::Blind => "盲孔",
            Self::Counterbore => "沉孔",
            Self::Countersink => "锪孔",
            Self::Unknown => "未知",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureGroup {
    pub kind: DetectedFeatureKind,
    pub size: f64,
    pub depth: f64,
    pub count: usize,
    pub faces: Vec<usize>,
    pub hole_type: Option<HoleType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileStatus {
    Ok,
    Warning,
    Failed,
}

impl FileStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "正常",
            Self::Warning => "警告",
            Self::Failed => "失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileSummary {
    pub path: PathBuf,
    pub status: FileStatus,
    pub hole_count: usize,
    pub boss_count: usize,
    pub fillet_count: usize,
    pub chamfer_count: usize,
    pub sphere_count: usize,
    pub freeform_count: usize,
    pub feature_total: usize,
    pub warning_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureDetail {
    pub file: PathBuf,
    pub body: String,
    pub kind: DetectedFeatureKind,
    pub size: f64,
    pub depth: f64,
    pub count: usize,
    pub faces: Vec<usize>,
    pub hole_type: Option<HoleType>,
    pub confidence: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    pub summary: FileSummary,
    pub groups: Vec<(String, Vec<FeatureGroup>)>,
    pub details: Vec<FeatureDetail>,
}

fn parse_kind(s: &str) -> Option<DetectedFeatureKind> {
    match s {
        "hole" => Some(DetectedFeatureKind::Hole),
        "boss" => Some(DetectedFeatureKind::Boss),
        "fillet" => Some(DetectedFeatureKind::Fillet),
        "chamfer" => Some(DetectedFeatureKind::Chamfer),
        "sphere" => Some(DetectedFeatureKind::Sphere),
        "freeform" => Some(DetectedFeatureKind::Freeform),
        _ => None,
    }
}

/// Infer a hole type from the bore depth and the body's overall size. This is deliberately
/// conservative: unknown cases stay `Unknown` rather than guessing a counterbore.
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

fn parse_groups(body: &str, value: &Value) -> Result<Vec<FeatureGroup>> {
    let mut out = Vec::new();
    let Some(groups) = value.get("groups").and_then(Value::as_array) else {
        return Ok(out);
    };
    for g in groups {
        let Some(kind_s) = g.get("kind").and_then(Value::as_str) else { continue };
        let Some(kind) = parse_kind(kind_s) else { continue };
        let number = |key: &str| -> f64 { g.get(key).and_then(Value::as_f64).unwrap_or(0.0) };
        let count = g.get("count").and_then(Value::as_u64).unwrap_or(1) as usize;
        let faces =
            g.get("faces").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|v| v as usize).collect()).unwrap_or_default();
        let _ = body;
        out.push(FeatureGroup { kind, size: number("size"), depth: number("depth"), count, faces, hole_type: None });
    }
    Ok(out)
}

/// One file counts a feature kind as present (1) or absent (0), regardless of how many
/// times that kind actually occurs. Four fillets and one fillet both score 1.
fn present(groups: &[FeatureGroup], kind: DetectedFeatureKind) -> usize {
    usize::from(groups.iter().any(|g| g.kind == kind))
}

/// `inspect.features` skips analytic spheres; add them, plus a freeform-surface signal, from
/// each body's exact surfaces. Freeform faces (lofts, sweeps, imported patches) are reported as
/// one group per body — a weak signal, not a claimed modeling operation.
fn sphere_groups(session: &Session) -> Vec<(String, Vec<FeatureGroup>)> {
    let mut out = Vec::new();
    let Ok(state) = session.world_state() else { return out };
    for body in &state.bodies {
        let mut spheres: Vec<(f64, Vec<usize>)> = Vec::new();
        let mut freeform: Vec<usize> = Vec::new();
        // `face_surface` answers `None` both for a mesh body (no B-rep at all) and for each
        // freeform (B-spline) face of a B-rep body; only the latter is the loft/sweep signal.
        let mesh = body.body.is_mesh();
        for face in 0..body.body.face_count() {
            match inspector_kernel::face_surface(&body.body, face) {
                Some(inspector_kernel::FaceSurface::Sphere { radius, .. }) => {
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
                None if !mesh => freeform.push(face),
                _ => {}
            }
        }
        let mut groups: Vec<FeatureGroup> = spheres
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
            groups.push(FeatureGroup {
                kind: DetectedFeatureKind::Freeform,
                size: 0.0,
                depth: 0.0,
                count: freeform.len(),
                faces: freeform,
                hole_type: None,
            });
        }
        if !groups.is_empty() {
            out.push((body.name.clone(), groups));
        }
    }
    out
}

/// Analyse the current session with the engine's `inspect.features` command, then add球面 and
/// hole-type candidates from the body's exact surfaces.
pub fn analyse(session: &mut Session, path: PathBuf) -> Result<Analysis> {
    let value = session.execute("inspect.features", &json!({})).map_err(|e| Error::Engine(e.to_string()))?;
    let mut all: Vec<(String, Vec<FeatureGroup>)> = Vec::new();
    let mut details = Vec::new();
    let mut warnings = 0usize;

    let sphere_map = sphere_groups(session);
    if let Some(bodies) = value.get("bodies").and_then(Value::as_array) {
        for b in bodies {
            let body_name = b.get("body").and_then(Value::as_str).unwrap_or("<body>").to_string();
            let mut groups = parse_groups(&body_name, b)?;
            if let Some((_, extra)) = sphere_map.iter().find(|(name, _)| *name == body_name) {
                groups.extend(extra.iter().cloned());
            }
            for g in &mut groups {
                let confidence = "candidate / heuristic";
                details.push(FeatureDetail {
                    file: path.clone(),
                    body: body_name.clone(),
                    kind: g.kind,
                    size: g.size,
                    depth: g.depth,
                    count: g.count,
                    faces: g.faces.clone(),
                    hole_type: g.hole_type,
                    confidence: confidence.to_string(),
                });
            }
            all.push((body_name, groups));
        }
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
    // Freeform faces are a surface signal, not a machining feature: reported but not counted
    // into the feature total.
    let freeform_count = present(&flat, DetectedFeatureKind::Freeform);
    let feature_total = hole_count + boss_count + fillet_count + chamfer_count + sphere_count;

    Ok(Analysis {
        summary: FileSummary {
            path,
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

pub fn failure(path: PathBuf, message: String) -> Analysis {
    Analysis {
        summary: FileSummary {
            path,
            status: FileStatus::Failed,
            hole_count: 0,
            boss_count: 0,
            fillet_count: 0,
            chamfer_count: 0,
            sphere_count: 0,
            freeform_count: 0,
            feature_total: 0,
            warning_count: 0,
            error: Some(message),
        },
        groups: Vec::new(),
        details: Vec::new(),
    }
}
