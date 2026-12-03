//! Inspection: measure bodies, describe the document, sketches and model topology.

use inspector_geom::prelude::*;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, Weak};

use serde_json::{Value, json};
use inspector_sketch::CurveKind;

use super::CommandSpec;
use crate::params::{bad, bool_, str_, string_list};
use crate::schema::inspect::{
    BodyFailure, BodyFeaturesParams, BodyFigures, BodyListParams, BodyMeasurement, BodyName, BodyNames, BodyOutcome, BoundingBox, CommandEntry,
    CommandsParams, CurveShape, DocumentBody, DocumentBodyDetail, DocumentInspectParams, DocumentInspectResult, DocumentParam, DocumentSketch,
    FaceCylinder, KernelCounts, ListedMaterial, MaterialAssignParams, MaterialAssignResult, MaterialListParams, MaterialListResult, MeasureParams,
    MeasureResult, MeasureTotal, Measured, MeasuredBodies, MeasuredBody, ModelBodyFeatures, ModelEdge, ModelEdges, ModelFace, ModelFaces,
    ModelThread, ModelThreads, ModelThreadsParams, SketchConstraint, SketchCurve, SketchInspectParams, SketchInspected, SketchPoint, SketchProfile,
    SketchWire, TimelineEntry, WireArcInfo,
};
use crate::schema::{TypedContract, output_schema_for};
use crate::{EngineError, Result, Session};

const BODY_LIST_CONTRACT: TypedContract<BodyListParams> = TypedContract::new();
const THREADS_CONTRACT: TypedContract<ModelThreadsParams> = TypedContract::new();
const BODY_FEATURES_CONTRACT: TypedContract<BodyFeaturesParams> = TypedContract::new();
const MEASURE_CONTRACT: TypedContract<MeasureParams> = TypedContract::new();
const DOCUMENT_INSPECT_CONTRACT: TypedContract<DocumentInspectParams> = TypedContract::new();
const SKETCH_INSPECT_CONTRACT: TypedContract<SketchInspectParams> = TypedContract::new();
const MATERIAL_ASSIGN_CONTRACT: TypedContract<MaterialAssignParams> = TypedContract::new();
const MATERIAL_LIST_CONTRACT: TypedContract<MaterialListParams> = TypedContract::new();
const COMMANDS_CONTRACT: TypedContract<CommandsParams> = TypedContract::new();

#[path = "appearance_chain.rs"]
mod appearance_chain;

#[path = "appearance_gestures.rs"]
pub(super) mod appearance_gestures;

#[path = "body_features.rs"]
mod body_features;

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("inspect.colored_components", "Component Colors", colored_components)
        .at("SOLID", "INSPECT").icon("colored_components").noundo()
        .params("enabled?: bool (omitted: toggle); temporary component colours, without changing appearances"),
    CommandSpec::new("inspect.measure", "Measure", crate::checked!("inspect.measure", measure))
        .at("SOLID", "INSPECT")
        .icon("measure")
        .key("I")
        .noundo()
        .contract(&MEASURE_CONTRACT)
        .output(output_schema_for::<MeasureResult>)
        .params("bodies?: [names] (default all); names_only?: bool (each world body's name and its definition's, nothing measured) → closed per body; volume_mm3, center_of_mass, density_g_cm3 and mass_g only for closed, consistently oriented bodies; area, bbox and counts for all; total.open_bodies_skipped counts bodies excluded from volume/mass totals; or items: [1-2 selections] (face/edge: type, body, point; index optional) → length/area/volume; diameter, radius, circumference or arc_length/angle_deg of circles, arcs and cylinders; slot sizes; min (distance_mm, from, to), max, center_distance (centre to centre, or from an axis) and angle"),
    CommandSpec::new("document.inspect", "Inspect Design", crate::checked!("document.inspect", inspect))
        .icon("inspect")
        .noundo()
        .contract(&DOCUMENT_INSPECT_CONTRACT)
        .output(output_schema_for::<DocumentInspectResult>)
        .params("measure?: bool (include body measurements); sketch_counts?: bool (each sketch also gives its plane and its number of points and constraints)"),
    CommandSpec::new("document.revision", "Design Revision", revision).icon("inspect").noundo().params(
        "→ document_id (this open design's id: kept while it stays open, another for each design started or opened), \
         revision (moves whenever the design, what is hidden or a component's uncaptured position changes, \
         never on a selection or a view; from one counter for the whole run, so it never repeats). Read-only",
    ),
    CommandSpec::new("sketch.inspect", "Inspect Sketch", crate::checked!("sketch.inspect", sketch_inspect))
        .at("SKETCH", "INSPECT")
        .icon("inspect")
        .noundo()
        .contract(&SKETCH_INSPECT_CONTRACT)
        .output(output_schema_for::<SketchInspected>)
        .params("sketch?: id|name (default active)"),
    CommandSpec::new("model.edges", "List Edges", crate::checked!("model.edges", model_edges))
        .icon("inspect")
        .noundo()
        .contract(&BODY_LIST_CONTRACT)
        .output(output_schema_for::<ModelEdges>)
        .params("body: name"),
    CommandSpec::new("model.faces", "List Faces", crate::checked!("model.faces", model_faces))
        .icon("inspect")
        .noundo()
        .contract(&BODY_LIST_CONTRACT)
        .output(output_schema_for::<ModelFaces>)
        .params(
        "body: name → per face: index, name (what face.delete, sheet.convert `face`, solid.shell … take in place of a point), exact, area, centroid (not always on the face), \
         plane_normal, point (a point on the face that picks it), cylinder? ({origin, axis, radius} of a cylindrical face), \
         sheet_face? (a folded sheet's face: `sheet:<body>:<panel>:<side>`, panel base or a flange's tag F<feature>.<k>, side top | bottom | rim.<edge> | bend.inner | bend.outer; \
         taken wherever a face name is, and it holds while sizes change and flanges come and go)",
    ),
    CommandSpec::new("inspect.features", "Extract Features", features)
        .icon("inspect")
        .noundo()
        .params(
            "body?: name (default every visible body) → bodies: [{body, groups: [{kind: hole|boss|fillet|chamfer|cone, size, depth, count, faces, bores?}]}] \
             read off each body's own faces (a whole cylinder a hole or a boss, a band of one a fillet, a torus a fillet, a cone ≤60° a chamfer, a steeper one a cone). Read-only",
        ),
    CommandSpec::new("inspect.rebore", "Re-drill Hole", rebore)
        .icon("hole")
        .params(
            "body: name; faces: [the hole's face indices, from inspect.features]; diameter: the new diameter → body, diameter, rebuilt. \
             Deletes the hole's walls (the body heals shut) and drills the bore back at the same place and axis",
        ),
    CommandSpec::new("inspect.edit_feature", "Edit Feature", edit_feature)
        .icon("edit")
        .params(
            "body: name; faces: [the fillet's face indices, from inspect.features]; radius: the new radius → body, radius, rebuilt. \
             Deletes the fillet's faces (the body heals back to sharp edges) and rounds each sharp edge again at the new radius",
        ),
    CommandSpec::new("inspect.delete_feature", "Delete Feature", delete_feature)
        .icon("delete")
        .params(
            "body: name; faces: [the feature's face indices, from inspect.features] → body, deleted. \
             Deletes the feature's faces (the body heals shut)",
        ),
    CommandSpec::new("model.threads", "List Threads", crate::checked!("model.threads", model_threads))
        .icon("inspect")
        .noundo()
        .contract(&THREADS_CONTRACT)
        .output(output_schema_for::<ModelThreads>),
    CommandSpec::new("model.body_features", "List Body Features", crate::checked!("model.body_features", body_features::model_body_features))
        .icon("inspect")
        .noundo()
        .contract(&BODY_FEATURES_CONTRACT)
        .output(output_schema_for::<ModelBodyFeatures>)
        .params(
            "body?: name (a placed copy's name means the body it shows; default every body) → bodies: [{body, features: [{id, name}]}], \
             in timeline order the feature that created each body, every later one that changed it, and those of bodies consumed into it. Read-only",
        ),
    CommandSpec::new("material.assign", "Physical Material", crate::checked!("material.assign", physical_material))
        .at("SOLID", "MODIFY")
        .icon("material")
        .contract(&MATERIAL_ASSIGN_CONTRACT)
        .output(output_schema_for::<MaterialAssignResult>)
        .params("bodies: [names]; material: name (Steel, Aluminum, ABS Plastic, …, or one made with material.create; `material.list`)"),
    CommandSpec::new("appearance.assign", "Appearance", crate::checked!("appearance.assign", appearance))
        .at("SOLID", "MODIFY")
        .icon("appearance")
        .key("A")
        .contract(&ASSIGN_CONTRACT)
        .output(crate::schema::output_schema_for::<AppearanceAssignResult>)
        .params(
        "bodies?: [names]; faces?: [[x,y,z] on faces] (body?: which body, default the nearest); components?: [names or ids, or occurrence names]; \
             appearance?: library name or stable starter.* ID (appearance.library) | color: \"#rrggbb\" or [r, g, b] (0–255), opacity? (0–1, default 1); \
             name?: inert copied look label (requires color, mutually exclusive with appearance); pbr?: {metallic:0..1, roughness:0.045..1, dielectric_ior:1..3} (requires color/appearance and opacity 1); a starter ID or registered starter name resolves its recipe before color overrides; omitted pbr retains that response and pbr: null explicitly clears it. Unavailable glass recipes refuse through either selector. Other custom labels with an explicit color retain legacy scalar behavior. Neither appearance nor color (or color: null): clear, so the face follows its body, the body its component, the component its material",
    ),
    CommandSpec::new("appearance.copy", "Copy Look", appearance_gestures::copy).icon("copy").noundo().key("Ctrl+Alt+C")
        .params("target: appearance.chain target. Copies its resolved look to a transient session clipboard. No document change or dialogs."),
    CommandSpec::new("appearance.paste", "Paste Look", appearance_gestures::paste).icon("paste").key("Ctrl+Alt+V")
        .params("bodies/faces/components: appearance.assign targets. Applies the copied look atomically in one undo step; no dialogs."),
    CommandSpec::new("appearance.favorite", "Favorite Look", appearance_gestures::favorite).icon("star").noundo().doc_only()
        .params("look: appearance.assign look; favorite: bool → validated look and preference request; UI library preference only, no document change or dialogs."),
    CommandSpec::new("appearance.chain", "Appearance Chain", appearance_chain::chain).icon("inspect").noundo().params(
        "target: {body: name} | {body: name, face: zero-based model.faces index} | {component: name or id}; a placed copy's name (`KB (K:2)`, `K:2`) means the body or component it shows. Returns steps [{step: face|body|component|material, look: {name,color,opacity,pbr?} or null}] in precedence order and active (step or null). Component material is the common default look of its directly owned bodies, null if mixed/empty. Imported paint is a display fallback outside the four steps. Read-only; no dialogs",
    ),
    CommandSpec::new("appearance.replace", "Replace Appearance", appearance_chain::replace).icon("appearance").params(
        "from: library name | saved look {name,color,opacity,pbr?} (copy appearance.list in_design); to: library name | assignment look {appearance? | color, name?, opacity?, pbr?} (appearance.assign rules; no clear). Matches the full look including name and PBR. scope?: {bodies?: [names], components?: [names or ids]} (a placed copy's name means the body or component it shows), at most 10000 targets; body scope includes face overrides, component scope selects only the component override. Omitted scope means all overrides, including hidden/suppressed ones; physical defaults are unchanged. Duplicate targets count once. Returns count of rewritten overrides; zero adds no history. One undo step, atomic; no dialogs. Designs above 100000 overrides refuse",
    ),
    CommandSpec::new("appearance.library", "Appearance Library", crate::checked!("appearance.library", appearance_library))
        .icon("library")
        .noundo()
        .contract(&LIBRARY_CONTRACT)
        .output(crate::schema::output_schema_for::<AppearanceLibraryResult>)
        .params("→ 20 legacy scalar appearances, six opaque PBR finishes and 40 starter recipes with IDs, categories, provenance, requirements and availability; six starter glass recipes are unavailable"),
    CommandSpec::new("appearance.list", "List Appearances", crate::checked!("appearance.list", appearance_list))
        .icon("list")
        .noundo()
        .contract(&LIST_CONTRACT)
        .output(crate::schema::output_schema_for::<AppearanceListResult>)
        .params("body?: name (or a placed copy's, `KB (K:2)`: the body it shows) → assigned appearances; with body, its resolved look and its faces' (face index, look)"),
    CommandSpec::new("material.list", "List Materials", crate::checked!("material.list", material_list))
        .icon("list")
        .noundo()
        .doc_only()
        .contract(&MATERIAL_LIST_CONTRACT)
        .output(output_schema_for::<MaterialListResult>)
        .params("→ built-in and design-owned materials (user: true, look, optional physical_card/physical_validation/density_comparison). Read-only; candidate engineering records do not certify sources or supply a solver"),
    CommandSpec::new("engine.commands", "List Commands", crate::checked!("engine.commands", commands))
        .icon("list")
        .noundo()
        .contract(&COMMANDS_CONTRACT)
        .output(output_schema_for::<Vec<CommandEntry>>),
    CommandSpec::new("engine.describe", "Describe Command", crate::checked!("engine.describe", describe))
        .icon("list")
        .noundo()
        .doc_only()
        .contract(&DESCRIBE_CONTRACT)
        .output(crate::schema::output_schema_for::<crate::schema::inspect::DescribeResult>)
        .params("command: a command id. Returns {id, label, params, input, output} (and param_warnings in the warn parameter-check mode): the command's parameter documentation and, once the command has a typed contract, the JSON Schemas (2020-12) of its parameters and of a successful result (null otherwise). Read-only."),
];

/// Does `body` enclose a volume? A B-rep body does when every shell is closed and consistently
/// oriented (not a surface body), a mesh body when every triangle side is shared by exactly two
/// triangles. Only that is asked: other findings of a full validity check (faces that don't
/// mesh, tolerance gaps of an imported solid) don't take a closed body's volume away, and the
/// check stays cheap for designs with many bodies.
pub(crate) fn encloses_volume(body: &inspector_kernel::Body) -> bool {
    if body.is_mesh() { body.is_closed_mesh() } else { !body.is_surface() }
}

pub fn measure_json(b: &inspector_doc::ModelBody) -> Value {
    serde_json::to_value(measure_sheet(b, None)).unwrap_or_default()
}

pub(super) fn measure_body(
    b: &inspector_doc::ModelBody,
    definitions: Option<&inspector_doc::ModelState>,
) -> Result<inspector_kernel::BodyMeasure> {
    let mut measured = b.measure()?;
    if let Some(state) = definitions
        && let Some(sheet) = state.sheets.iter().find(|sheet| sheet.body == b.definition_name() && !sheet.perforations.is_empty())
    {
        let definition = state.body(b.definition_name()).ok_or_else(|| EngineError::Other(format!("missing sheet body `{}`", sheet.body)))?;
        // A body transfer moves the geometry and sheet metadata together. Apply only
        // the placement relative to the current definition, so holes move once.
        let inverse = inspector_doc::mat_inverse(&definition.source_transform)
            .ok_or_else(|| EngineError::Other(format!("invalid sheet placement for `{}`", sheet.body)))?;
        let placement = inspector_doc::mat_mul(&b.source_transform, &inverse);
        sheet.correct_perforation_properties(&mut measured, &placement)?;
    }
    Ok(measured)
}

fn measure_sheet(b: &inspector_doc::ModelBody, definitions: Option<&inspector_doc::ModelState>) -> BodyMeasurement {
    let name = b.name.clone();
    match measure_body(b, definitions) {
        Ok(m) => {
            let closed = encloses_volume(&b.body);
            let outcome = BodyOutcome::Measured(BodyFigures {
                closed,
                volume_mm3: closed.then_some(m.volume),
                area_mm2: m.area,
                center_of_mass: closed.then(|| m.centroid.into()),
                bbox: BoundingBox { min: m.bbox.min.into(), max: m.bbox.max.into() },
                faces: count(m.merged.faces),
                edges: count(m.merged.edges),
                vertices: count(m.merged.vertices),
                face_types: m.merged.face_types,
                kernel: KernelCounts { faces: m.faces, edges: m.edges, vertices: m.vertices, shells: m.shells },
                measured_by: m.measured_by.to_string(),
                notes: m.notes,
            });
            BodyMeasurement { name, outcome }
        }
        Err(e) => measure_failed(name, e.to_string()),
    }
}

fn measure_failed(name: String, error: String) -> BodyMeasurement {
    BodyMeasurement { name, outcome: BodyOutcome::Failed(BodyFailure { error, faces: None, edges: None, vertices: None }) }
}

/// A topology count as the replies give it.
fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(0)
}

/// A reply as JSON: the commands build their replies from the types their output schemas
/// describe, so the two can't drift apart.
fn typed_reply(cmd: &str, reply: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(reply).map_err(|e| bad(cmd, e.to_string()))
}

impl BodyMeasurement {
    /// The volume, when the body has one that is a number.
    fn volume(&self) -> Option<f64> {
        match &self.outcome {
            BodyOutcome::Measured(f) => f.volume_mm3.filter(|v| v.is_finite()),
            BodyOutcome::Failed(_) => None,
        }
    }
}

fn measure(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "inspect.measure";
    if let Some(items) = p.get("items") {
        return super::measure_sel::measure_items(s, items);
    }
    let want = string_list(cmd, p, "bodies")?;
    let definitions = s.model.state();
    let st = s.world_state()?;
    let selected: Vec<_> = st.bodies.iter().filter(|b| want.is_empty() || want.contains(&b.name)).collect();
    if !want.is_empty() && selected.len() != want.len() {
        return Err(bad(cmd, "unknown body name"));
    }
    if bool_(p, "names_only").unwrap_or(false) {
        let bodies: Vec<_> = selected.iter().map(|b| BodyName { name: b.name.clone(), definition: b.definition_name().to_string() }).collect();
        let measured = Measured::Names(BodyNames { body_count: bodies.len(), bodies });
        return typed_reply(cmd, MeasureResult { measured, param_warnings: Vec::new() });
    }
    // Each body is measured on its own: on all cores, in body order.
    let measurements: Vec<BodyMeasurement> = inspector_kernel::map_on_threads(&selected, 16, |b| measure_sheet(b, Some(&definitions)))
        .into_iter()
        .zip(&selected)
        .map(|(m, b)| m.unwrap_or_else(|| measure_failed(b.name.clone(), "measuring this body failed".into())))
        .collect();
    // Mass from each body's material.
    let mut bodies: Vec<MeasuredBody> = Vec::with_capacity(measurements.len());
    for (measurement, body) in measurements.into_iter().zip(selected) {
        let source = body.definition_name();
        // Every body's material, measured or not: naming it takes no measuring.
        let mut b = MeasuredBody { measurement, material: s.doc.body_material(source), density_g_cm3: None, mass_g: None, sheet_metal: None };
        if let Some(v) = b.measurement.volume() {
            let rho = s.doc.density(source);
            b.density_g_cm3 = Some(rho);
            b.mass_g = Some(v * rho / 1000.0);
        }
        // Only Measure exposes sheet boundary counts; document.inspect keeps kernel counts.
        if let Some(sheet) = definitions.sheets.iter().find(|sheet| sheet.body == source) {
            let (df, de, dv) = sheet.round_hole_correction();
            match &mut b.measurement.outcome {
                BodyOutcome::Measured(f) => {
                    f.faces = count(f.kernel.faces) + df;
                    f.edges = count(f.kernel.edges) + de;
                    f.vertices = count(f.kernel.vertices) + dv;
                }
                BodyOutcome::Failed(x) => (x.faces, x.edges, x.vertices) = (Some(df), Some(de), Some(dv)),
            }
            b.sheet_metal = Some(true);
        }
        bodies.push(b);
    }
    fn figures(b: &MeasuredBody) -> Option<&BodyFigures> {
        match &b.measurement.outcome {
            BodyOutcome::Measured(f) => Some(f),
            BodyOutcome::Failed(_) => None,
        }
    }
    let counted = |n: Option<i64>| n.and_then(|n| u64::try_from(n).ok());
    let faces = |b: &MeasuredBody| match &b.measurement.outcome {
        BodyOutcome::Measured(f) => (counted(Some(f.faces)), counted(Some(f.edges)), counted(Some(f.vertices))),
        BodyOutcome::Failed(x) => (counted(x.faces), counted(x.edges), counted(x.vertices)),
    };
    let total = MeasureTotal {
        open_bodies_skipped: bodies.iter().filter(|b| figures(b).is_some_and(|f| !f.closed)).count(),
        volume_mm3: bodies.iter().filter_map(|b| b.measurement.volume()).sum(),
        area_mm2: bodies.iter().filter_map(|b| figures(b)).map(|f| f.area_mm2).filter(|a| a.is_finite()).sum(),
        mass_g: bodies.iter().filter_map(|b| b.mass_g).filter(|m| m.is_finite()).sum(),
        faces: bodies.iter().filter_map(|b| faces(b).0).sum(),
        edges: bodies.iter().filter_map(|b| faces(b).1).sum(),
        vertices: bodies.iter().filter_map(|b| faces(b).2).sum(),
    };
    typed_reply(
        cmd,
        MeasureResult { measured: Measured::Bodies(MeasuredBodies { body_count: bodies.len(), bodies, total }), param_warnings: Vec::new() },
    )
}

/// A 2D position as the replies give it.
fn at2(p: solidcore_record::Vec2) -> [f64; 2] {
    [p.x, p.y]
}

/// Sketch `id`, placed where the placed model `world` has it (its component's placement).
fn sketch_json(s: &Session, world: &inspector_doc::ModelState, id: u64) -> Option<SketchInspected> {
    let state = s.model.state();
    let ss = state.sketch(id)?;
    let plane = world.sketch(id).map(|w| w.plane).unwrap_or(ss.plane);
    let sk = &ss.sketch;
    let curves: Vec<SketchCurve> = sk
        .curves
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let det = ss.report.curve_determined.get(i).copied().unwrap_or(false);
            let pid = |k: usize| sk.points.get(k).map(|p| p.id.clone()).unwrap_or_default();
            let at = |k: usize| sk.point(k).map(at2);
            let shape = match c.kind {
                CurveKind::Line { a, b } => CurveShape::Line { start: pid(a), end: pid(b), start_at: at(a), end_at: at(b) },
                CurveKind::Circle { c: cc, r } => CurveShape::Circle { center: pid(cc), center_at: at(cc), radius: r },
                CurveKind::Arc { c: cc, a, b } => CurveShape::Arc {
                    center: pid(cc),
                    start: pid(a),
                    end: pid(b),
                    center_at: at(cc),
                    start_at: at(a),
                    end_at: at(b),
                    radius: sk.radius(i),
                },
                CurveKind::Ellipse { c: cc, m, r } => {
                    CurveShape::Ellipse { center: pid(cc), major: pid(m), center_at: at(cc), major_at: at(m), minor_radius: r }
                }
                CurveKind::Spline { ref pts, control, degree, periodic, ref nurbs } => CurveShape::Spline {
                    points: pts.iter().map(|q| pid(*q)).collect(),
                    points_at: pts.iter().map(|q| at(*q)).collect(),
                    control,
                    degree,
                    periodic,
                    // A control spline with its own knots (a projected free-form edge) says them.
                    knots: nurbs.as_ref().map(|n| n.knots.clone()),
                    weights: nurbs.as_ref().filter(|n| !n.weights.is_empty()).map(|n| n.weights.clone()),
                },
                CurveKind::Conic { a, b, apex, rho } => {
                    CurveShape::Conic { start: pid(a), end: pid(b), apex: pid(apex), start_at: at(a), end_at: at(b), apex_at: at(apex), rho }
                }
            };
            SketchCurve {
                id: c.id.clone(),
                shape,
                construction: c.construction,
                fixed: sk.curve_locked(i),
                fully_constrained: det,
                link: c.link.clone(),
            }
        })
        .collect();
    let locked = sk.locked_points();
    let points: Vec<SketchPoint> = sk
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| SketchPoint {
            id: p.id.clone(),
            at: at2(p.pos),
            world: plane.to_world(p.pos).into(),
            fixed: locked.get(i).copied().unwrap_or(false),
            link: p.link.clone(),
            fully_constrained: ss.report.point_determined.get(i).copied().unwrap_or(false),
        })
        .collect();
    let constraints: Vec<SketchConstraint> = sk
        .constraints
        .iter()
        .map(|c| {
            let mut kind = match serde_json::to_value(&c.kind) {
                Ok(Value::Object(kind)) => kind,
                _ => Default::default(),
            };
            // The constraint's own keys win over any of the kind's.
            for key in ["id", "name", "param", "expression"] {
                kind.remove(key);
            }
            SketchConstraint {
                id: c.id.clone(),
                name: c.kind.name().to_string(),
                param: c.param.clone(),
                expression: c.param.as_ref().map(|p| s.doc.param(p).map(|x| x.expr.clone())),
                kind,
            }
        })
        .collect();
    let profiles: Vec<SketchProfile> = ss
        .profiles
        .iter()
        .enumerate()
        // A loop records one entry per piece it walks, and a conic or spline is walked as many
        // short pieces: each loop names a curve once, in loop order.
        .map(|(i, p)| SketchProfile {
            index: i,
            area_mm2: p.area,
            centroid_sketch: at2(p.centroid),
            curves: inspector_sketch::distinct_curves(&p.outer_curves),
            holes: p.hole_curves.iter().map(|h| inspector_sketch::distinct_curves(h)).collect(),
        })
        .collect();
    let wires = sk
        .wires
        .iter()
        .map(|w| SketchWire {
            id: w.id.clone(),
            points: w.pts.len(),
            start: w.pts.first().map(|&p| p.into()),
            end: w.pts.last().map(|&p| p.into()),
            link: w.link.clone(),
            arc: w.arc.map(|a| WireArcInfo {
                center: a.center.into(),
                radius: a.radius,
                start: a.start.into(),
                end: a.end.into(),
                sweep_deg: inspector_sketch::arc_sweep(&a).to_degrees(),
            }),
        })
        .collect();
    Some(SketchInspected {
        id,
        name: ss.name.clone(),
        plane: serde_json::to_value(ss.plane).unwrap_or_default(),
        status: ss.report.status.into(),
        dof: ss.report.dof,
        fully_constrained: ss.report.fully_constrained(),
        failing: ss.report.failing.clone(),
        curves,
        points,
        constraints,
        profiles,
        links: serde_json::to_value(&sk.links).unwrap_or_default(),
        wires,
        visible: crate::view::sketch_shown(s, id),
        param_warnings: Vec::new(),
    })
}

fn sketch_inspect(s: &mut Session, p: &Value) -> Result<Value> {
    let id = super::sketch_store::target(s, p, "sketch.inspect")?;
    let inspected = sketch_json(s, &*s.world_state()?, id)
        .ok_or_else(|| EngineError::Other("that sketch is not evaluated (rolled back or not a sketch)".into()))?;
    typed_reply("sketch.inspect", inspected)
}

/// Revisions of every design of this run (#6646).
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// The design as `document.revision` last saw it, which its revision names.
pub(crate) struct Followed {
    /// Held weakly: a design something holds weakly is never changed in place (`Arc::make_mut`
    /// moves it), and its address can't go to another design meanwhile.
    doc: Weak<inspector_doc::Document>,
    visibility: crate::Visibility,
    pending_moves: BTreeMap<u64, inspector_doc::Mat>,
    revision: u64,
}

/// A new design's id: one for this run, then a number, so no two designs of one run, or of two
/// runs, have the same.
pub(crate) fn new_document_id() -> String {
    static RUN: OnceLock<u64> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let run = RUN.get_or_init(|| {
        let started = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        // Hashed with this process's random keys (where the system has them), so two runs differ
        // even with the clock set back.
        RandomState::new().hash_one(started)
    });
    format!("{run:016x}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

impl Session {
    /// The revision of what the design holds now (`document.revision`), a new one when it changed
    /// since last asked. Changes between two asks that end where they began (an edit undone) need
    /// no new one: the design is the one that revision named.
    pub fn design_revision(&mut self) -> u64 {
        let seen = |f: &Followed| {
            std::ptr::eq(f.doc.as_ptr(), Arc::as_ptr(&self.doc)) && f.visibility == self.visibility && f.pending_moves == self.pending_moves
        };
        match self.followed.as_ref().filter(|f| seen(f)) {
            Some(f) => f.revision,
            None => {
                let revision = NEXT_REVISION.fetch_add(1, Ordering::Relaxed);
                let (doc, visibility, pending_moves) = (Arc::downgrade(&self.doc), self.visibility.clone(), self.pending_moves.clone());
                self.followed = Some(Followed { doc, visibility, pending_moves, revision });
                revision
            }
        }
    }
}

/// `document.revision`: the design's id and [`Session::design_revision`].
fn revision(s: &mut Session, _p: &Value) -> Result<Value> {
    let revision = s.design_revision();
    Ok(json!({"document_id": s.document_id, "revision": revision}))
}

fn inspect(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.model.state();
    let (vals, perr) = s.doc.param_values();
    let params: Vec<DocumentParam> = s
        .doc
        .params
        .iter()
        .map(|p| DocumentParam {
            name: p.name.clone(),
            expression: p.expr.clone(),
            unit: p.unit.clone(),
            value: vals.get(&p.name).map(|v| v.v),
            model: p.model,
            comment: p.comment.clone(),
            error: perr.get(&p.name).cloned(),
        })
        .collect();
    let marker = s.doc.marker.unwrap_or(s.doc.features.len());
    let timeline: Vec<TimelineEntry> = s
        .doc
        .features
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let r = s.model.result(f.id);
            TimelineEntry {
                id: f.id,
                name: f.name.clone(),
                kind: f.kind.type_name().to_string(),
                suppressed: f.suppressed,
                rolled_back: i >= marker,
                error: r.and_then(|r| r.error.clone()),
                warning: r.and_then(|r| r.warning.clone()),
                ms: r.map(|r| r.ms),
            }
        })
        .collect();
    let definitions = s.model.state();
    let with_measure = bool_(p, "measure").unwrap_or(false);
    let with_counts = bool_(p, "sketch_counts").unwrap_or(false);
    // Each body is measured on its own: on all cores, in body order (as `inspect.measure`).
    let mut measured =
        if with_measure { inspector_kernel::map_on_threads(&st.bodies, 16, |b| measure_sheet(b, Some(&definitions))) } else { Vec::new() }
            .into_iter();
    let bodies: Vec<DocumentBody> = st
        .bodies
        .iter()
        .map(|b| {
            let detail = match measured.next() {
                Some(m) => {
                    DocumentBodyDetail::Measured(Box::new(m.unwrap_or_else(|| measure_failed(b.name.clone(), "measuring this body failed".into()))))
                }
                None => DocumentBodyDetail::Listed { name: b.name.clone(), feature: b.feature },
            };
            // Editing a sketch rolls the timeline back; a body deleted further on is `removed_later`.
            DocumentBody { detail, visible: s.body_visible(&b.name), removed_later: s.body_removed_later(&b.name).then_some(true) }
        })
        .collect();
    let sketches: Vec<DocumentSketch> = st
        .sketches
        .iter()
        .map(|ss| {
            let mut v = DocumentSketch {
                id: ss.feature,
                name: ss.name.clone(),
                dof: ss.report.dof,
                status: ss.report.status.into(),
                curves: ss.sketch.curves.len(),
                profiles: ss.profiles.len(),
                visible: crate::view::sketch_shown(s, ss.feature),
                plane: None,
                points: None,
                constraints: None,
            };
            // A summary that stands in for the sketch's contents (the compact MCP inspect_design).
            if with_counts {
                v.plane = Some(serde_json::to_value(ss.plane).unwrap_or_default());
                v.points = Some(ss.sketch.points.len());
                v.constraints = Some(ss.sketch.constraints.len());
            }
            v
        })
        .collect();
    typed_reply(
        "document.inspect",
        DocumentInspectResult {
            name: s.doc.name.clone(),
            units: s.doc.units.clone(),
            metadata: s.doc.metadata.0.clone(),
            path: s.path.clone(),
            dirty: s.is_dirty(),
            revision: s.revision,
            active_sketch: s.active_sketch,
            marker,
            params,
            timeline,
            bodies,
            sketches,
            selection: serde_json::to_value(&s.selection).unwrap_or_default(),
            undo: s.undo.len(),
            redo: s.redo.len(),
            hidden_origin: s.visibility.hidden_origin.clone(),
            param_warnings: Vec::new(),
        },
    )
}

fn body_of<'a>(st: &'a inspector_doc::ModelState, p: &Value, cmd: &str) -> Result<&'a inspector_doc::ModelBody> {
    let n = str_(p, "body").ok_or_else(|| bad(cmd, "`body` is required"))?;
    st.body(n).ok_or_else(|| bad(cmd, format!("no body `{n}`")))
}

fn model_edges(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.world_state()?;
    let b = body_of(&st, p, "model.edges")?;
    let tol = (b.body.size() * 2e-3).max(1e-3);
    let names = inspector_doc::naming::edge_names(b);
    let edges = b
        .body
        .edges(tol)?
        .iter()
        .map(|e| ModelEdge {
            index: e.index,
            name: names.get(e.index).cloned(),
            mid: e.mid.into(),
            length: e.length,
            start: e.points.first().map(|&p| p.into()),
            end: e.points.last().map(|&p| p.into()),
        })
        .collect();
    reply("model.edges", ModelEdges { body: b.name.clone(), edges, param_warnings: Vec::new() })
}

fn reply(cmd: &str, reply: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(reply).map_err(|e| bad(cmd, e.to_string()))
}

fn model_faces(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.world_state()?;
    let b = body_of(&st, p, "model.faces")?;
    let names = inspector_doc::naming::face_names(b);
    let tol = (b.body.size() * 2e-3).max(1e-3);
    let spots = inspector_doc::naming::face_spots(b);
    // A folded sheet's faces also have the readable names its sheet gives them, worked out in
    // the body's own coordinates.
    let model = s.model.state();
    let sheet_names = model.body(&b.name).map(|own| inspector_doc::sheet::body_sheet_face_names(&model, own)).unwrap_or_default();
    let faces = b
        .body
        .faces(tol)?
        .iter()
        .map(|f| {
            let spot = spots.get(f.index).copied().flatten();
            let cylinder = match spot.and_then(|x| x.surface) {
                Some(inspector_kernel::FaceSurface::Cylinder { origin, axis, radius }) => {
                    Some(FaceCylinder { origin: origin.into(), axis: solidcore_record::Vec3::from(axis).into(), radius })
                }
                _ => None,
            };
            ModelFace {
                index: f.index,
                name: names.get(f.index).cloned(),
                exact: inspector_doc::naming::face_name_exact(b, f.index),
                area: f.area,
                centroid: f.centroid.into(),
                plane_normal: f.plane_normal.map(Into::into),
                point: spot.map(|x| x.point.into()),
                cylinder,
                sheet_face: sheet_names.get(f.index).and_then(|n| n.as_ref().map(|n| n.to_string())),
            }
        })
        .collect();
    reply("model.faces", ModelFaces { body: b.name.clone(), faces, param_warnings: Vec::new() })
}

/// The five feature families Extract Features names on a body's faces, in tree order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FeatureKind {
    Hole,
    Boss,
    Fillet,
    Chamfer,
    Cone,
}

impl FeatureKind {
    fn as_str(self) -> &'static str {
        match self {
            FeatureKind::Hole => "hole",
            FeatureKind::Boss => "boss",
            FeatureKind::Fillet => "fillet",
            FeatureKind::Chamfer => "chamfer",
            FeatureKind::Cone => "cone",
        }
    }
}

/// The axis a hole or boss runs on: a point on it, its direction, and the cylinder's extent
/// along it — what re-drilling the bore at a new diameter needs.
#[derive(Clone, Copy)]
struct Bore {
    axis_point: [f64; 3],
    axis: [f64; 3],
    start: f64,
    end: f64,
}

/// A recognised feature with the figures an editor needs to rebuild it.
struct GeoFeature {
    kind: FeatureKind,
    size: f64,
    depth: f64,
    faces: Vec<usize>,
    bore: Option<Bore>,
}

/// Each face's triangles (indices into `mesh.triangles`), in one pass over the mesh.
fn triangles_by_face(mesh: &inspector_geom::Mesh, faces: usize) -> Vec<Vec<u32>> {
    let mut out: Vec<Vec<u32>> = vec![Vec::new(); faces];
    for (i, &f) in mesh.tri_face.iter().enumerate() {
        if let (Some(v), Ok(i)) = (out.get_mut(f as usize), u32::try_from(i)) {
            v.push(i);
        }
    }
    out
}

/// The share of a full turn a set of cylinder faces' triangles cover: the whole circle minus its
/// biggest empty stretch, so a 90° corner band reads as a quarter turn and a bore split at its
/// seam (several faces) still reads as a whole one.
fn cylinder_span(
    mesh: &inspector_geom::Mesh,
    tris_of: &[Vec<u32>],
    faces: &[usize],
    origin: solidcore_record::Vec3,
    axis: solidcore_record::Vec3,
) -> Option<f64> {
    let av = axis;
    let seed = if av.x.abs() < 0.9 { solidcore_record::Vec3::X } else { solidcore_record::Vec3::Y };
    let u = seed.cross(av).unit()?;
    let v = av.cross(u);
    let mut angs: Vec<f64> = Vec::new();
    for face in faces {
        let Some(list) = tris_of.get(*face) else { continue };
        for &t in list {
            let Some(tri) = mesh.triangles.get(t as usize) else { continue };
            for i in tri {
                let Some(p) = mesh.positions.get(*i as usize) else { continue };
                let w = *p - origin;
                let w = w - av * w.dot(av);
                angs.push(v.dot(w).atan2(u.dot(w)));
            }
        }
    }
    if angs.is_empty() {
        return None;
    }
    angs.sort_by(|a, b| a.total_cmp(b));
    let mut max_gap = 0.0f64;
    for w in angs.windows(2) {
        max_gap = max_gap.max(w[1] - w[0]);
    }
    if let (Some(first), Some(last)) = (angs.first(), angs.last()) {
        max_gap = max_gap.max(std::f64::consts::TAU - (last - first));
    }
    Some(std::f64::consts::TAU - max_gap)
}

/// One feature per *geometric* cylinder: a hole, a boss, or a round band. An importer may split
/// one cylinder's wall at its seam; read together, the turn it covers is the whole circle and it
/// stays a hole instead of turning into two round bands.
fn cylinder_features(
    body: &crate::kernel::Body,
    mesh: &inspector_geom::Mesh,
    tris_of: &[Vec<u32>],
) -> Vec<GeoFeature> {
    let tol = (body.size() * 1e-4).max(1e-5);
    struct Piece {
        face: usize,
        origin: solidcore_record::Vec3,
        axis: solidcore_record::Vec3,
        radius: f64,
        internal: bool,
        start: f64,
        end: f64,
    }
    let mut raw: Vec<Piece> = Vec::new();
    for face in 0..body.face_count() {
        let Some(crate::kernel::FaceSurface::Cylinder { origin, axis, radius }) = crate::kernel::face_surface(body, face) else {
            continue;
        };
        let Some(c) = crate::kernel::cylinder_face(body, mesh, face) else { continue };
        raw.push(Piece {
            face,
            origin: solidcore_record::Vec3::new(origin.x, origin.y, origin.z),
            axis: solidcore_record::Vec3::new(axis.x, axis.y, axis.z),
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
            // Same line, same figure, and the same stretch along it: a wall split at its seam
            // joins up, while two rounds on one axis but apart along it stay apart.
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
        // A tessellated full turn measures short of 2π by its own step, while a round band is a
        // quarter or half turn: 90 % of the circle separates the two without calling a 270°
        // concave band a hole.
        if span >= std::f64::consts::TAU * 0.9 {
            let kind = if internal { FeatureKind::Hole } else { FeatureKind::Boss };
            let bore = Bore {
                axis_point: [origin.x, origin.y, origin.z],
                axis: [axis.x, axis.y, axis.z],
                start: lo,
                end: hi,
            };
            out.push(GeoFeature { kind, size: radius * 2.0, depth: hi - lo, faces, bore: Some(bore) });
        } else {
            out.push(GeoFeature { kind: FeatureKind::Fillet, size: radius, depth: 0.0, faces, bore: None });
        }
    }
    out
}

/// Classify one body's faces into feature groups (a whole cylinder a hole or a boss, a band of
/// one a fillet, a torus a fillet, a cone ≤60° a chamfer, a steeper one a cone). Each group keeps
/// the faces that make it (for selection) and, for holes and bosses, each bore's axis (for
/// re-drilling at a new size).
fn classify_body(body: &crate::kernel::Body) -> Result<Vec<(FeatureKind, f64, f64, usize, Vec<usize>, Vec<Bore>)>> {
    let mut raw: Vec<GeoFeature> = Vec::new();
    let tol = (body.size() * 1e-3).max(1e-3);
    let mesh = body.mesh(&crate::kernel::MeshTolerance::chord(tol)).map_err(|e| EngineError::Other(e.to_string()))?;
    let tris_of = triangles_by_face(&mesh, body.face_count());
    raw.extend(cylinder_features(body, &mesh, &tris_of));
    for face in 0..body.face_count() {
        let Some(surface) = crate::kernel::face_surface(body, face) else { continue };
        match surface {
            crate::kernel::FaceSurface::Cylinder { .. } => {}
            crate::kernel::FaceSurface::Torus { minor, .. } => {
                raw.push(GeoFeature { kind: FeatureKind::Fillet, size: minor, depth: 0.0, faces: vec![face], bore: None })
            }
            crate::kernel::FaceSurface::Cone { half_angle, .. } => {
                let deg = half_angle.to_degrees();
                // A cone of nearly no angle is a cylinder dressed as one, and nearly a right angle
                // is a plane wearing a cone's clothes: neither is a feature with a name.
                if !(0.5..=89.5).contains(&deg) {
                    continue;
                }
                let kind = if deg <= 60.0 { FeatureKind::Chamfer } else { FeatureKind::Cone };
                raw.push(GeoFeature { kind, size: deg, depth: 0.0, faces: vec![face], bore: None });
            }
            crate::kernel::FaceSurface::Plane { .. } | crate::kernel::FaceSurface::Sphere { .. } => {}
        }
    }
    // Same kind and same size (to a thousandth) are one row: `Hole ⌀8 ×2`, not two rows.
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

/// `inspect.features`: name the feature families (hole, boss, fillet, chamfer, cone) every visible
/// body's faces make. Read-only — nothing is changed and no undo step is taken.
fn features(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "inspect.features";
    let st = s.world_state()?;
    let bodies: Vec<&inspector_doc::ModelBody> = match str_(p, "body") {
        Some(name) => vec![st.body(name).ok_or_else(|| bad(cmd, format!("no body `{name}`")))?],
        None => st.bodies.iter().filter(|b| s.body_visible(&b.name)).collect(),
    };
    if bodies.is_empty() {
        return Err(bad(cmd, "no visible body to recognise: name a `body`"));
    }
    let bodies: Vec<Value> = bodies
        .into_iter()
        .map(|b| {
            let groups = classify_body(&b.body).map_err(|e| bad(cmd, e.to_string()))?;
            let groups: Vec<Value> = groups
                .into_iter()
                .map(|(kind, size, depth, count, faces, bores)| {
                    let mut group = json!({ "kind": kind.as_str(), "size": size, "depth": depth, "count": count, "faces": faces });
                    if !bores.is_empty() {
                        group["bores"] = json!(bores
                            .iter()
                            .map(|bore| json!({
                                "axis_point": bore.axis_point,
                                "axis": bore.axis,
                                "start": bore.start,
                                "end": bore.end,
                            }))
                            .collect::<Vec<_>>());
                    }
                    group
                })
                .collect();
            Ok(json!({ "body": b.name, "groups": groups }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({ "bodies": bodies }))
}

/// `inspect.rebore`: re-drill a hole (or holes) at a new diameter. The hole's own walls are
/// deleted (the body heals shut), then each bore is drilled back at the same place and axis.
fn rebore(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "inspect.rebore";
    let st = s.world_state()?;
    let body_name = str_(p, "body").ok_or_else(|| bad(cmd, "`body` is required"))?;
    let b = st.body(body_name).ok_or_else(|| bad(cmd, format!("no body `{body_name}`")))?;
    let faces: Vec<usize> = p
        .get("faces")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(cmd, "`faces` must list the hole's face indices"))?
        .iter()
        .map(|v| v.as_u64().map(|x| x as usize).ok_or_else(|| bad(cmd, "`faces` must be face indices")))
        .collect::<Result<_>>()?;
    let diameter = p
        .get("diameter")
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or_else(|| bad(cmd, "`diameter` must be a positive number"))?;
    if faces.is_empty() {
        return Err(bad(cmd, "`faces` is empty"));
    }

    // Read each face's cylinder so the new bore is drilled at the same place and axis.
    let tol = (b.body.size() * 1e-3).max(1e-3);
    let mesh = b.body.mesh(&crate::kernel::MeshTolerance::chord(tol)).map_err(|e| bad(cmd, e.to_string()))?;
    use crate::kernel::PointClass;
    // (entry point, drill direction, original depth when the hole is blind)
    let mut bores: Vec<([f64; 3], [f64; 3], Option<f64>)> = Vec::new();
    let mut points: Vec<Value> = Vec::new();
    for &face in &faces {
        let c = crate::kernel::cylinder_face(&b.body, &mesh, face).ok_or_else(|| bad(cmd, format!("face {face} is not a cylinder")))?;
        if !c.internal {
            return Err(bad(cmd, format!("face {face} is a boss wall, not a hole")));
        }
        let spot = inspector_doc::naming::face_spot(b, face).ok_or_else(|| bad(cmd, format!("face {face} has no point")))?;

        let av = [c.axis.x, c.axis.y, c.axis.z];
        let at = |t: f64| solidcore_record::Vec3::new(
            c.axis_point.x + av[0] * t,
            c.axis_point.y + av[1] * t,
            c.axis_point.z + av[2] * t,
        );
        // A blind hole has material just past its bottom and air just past its mouth; a
        // through hole has air on both sides. Classify both ends while the hole still exists
        // so the new bore keeps the old depth instead of defaulting to through-all.
        let delta = (c.radius * 0.25).max(tol * 2.0);
        let before = b.body.classify_point(at(c.start - delta)).ok();
        let after = b.body.classify_point(at(c.end + delta)).ok();
        let (entry_t, sign, depth, bottom_t) = match (before, after) {
            (Some(PointClass::Outside), Some(PointClass::Inside)) => (c.start, 1.0, Some(c.end - c.start), Some(c.end)),
            (Some(PointClass::Inside), Some(PointClass::Outside)) => (c.end, -1.0, Some(c.end - c.start), Some(c.start)),
            _ => (c.start, 1.0, None, None),
        };
        let entry = [
            c.axis_point.x + av[0] * entry_t,
            c.axis_point.y + av[1] * entry_t,
            c.axis_point.z + av[2] * entry_t,
        ];
        let direction = [av[0] * sign, av[1] * sign, av[2] * sign];
        bores.push((entry, direction, depth));
        points.push(json!([spot.point.x, spot.point.y, spot.point.z]));
        // A blind hole's bottom cap must go with its wall: deleting only the wall leaves the
        // cap's whole boundary on deleted faces and Delete Face refuses the gap. The point on
        // the axis at the far end resolves to that cap.
        if let Some(t) = bottom_t {
            let bottom = at(t);
            points.push(json!([bottom.x, bottom.y, bottom.z]));
        }
    }

    // Delete the hole's walls (the body heals shut), then drill each bore back in.
    s.execute("face.delete", &json!({ "faces": points, "body": body_name }))?;
    for (entry, direction, depth) in &bores {
        let mut args = json!({ "position": entry, "direction": direction, "diameter": diameter });
        if let Some(d) = depth {
            args["depth"] = json!(d);
        }
        s.execute("solid.hole", &args)?;
    }

    Ok(json!({ "body": body_name, "diameter": diameter, "rebuilt": bores.len() }))
}

/// The sharp edge a round came from, found from the cylinder face's angular coverage. A fillet
/// connecting two planes sweeps an arc; its two ends are where the round is tangent to those
/// planes, and the original sharp edge sits on the arc's bisector at `radius / cos(span/2)` from
/// the axis. For a 90° corner that is `radius * √2`, but the spot point alone does not tell us
/// where on the arc it lies — the whole face does.
fn round_sharp_edges(s: &mut Session, cmd: &str, body_name: &str, faces: &[usize]) -> Result<Vec<Value>> {
    let st = s.world_state()?;
    let b = st.body(body_name).ok_or_else(|| bad(cmd, format!("no body `{body_name}`")))?;
    let tol = (b.body.size() * 1e-3).max(1e-3);
    let mesh = b.body.mesh(&crate::kernel::MeshTolerance::chord(tol)).map_err(|e| bad(cmd, e.to_string()))?;
    let mut edges: Vec<Value> = Vec::new();
    for &face in faces {
        let c = crate::kernel::cylinder_face(&b.body, &mesh, face)
            .ok_or_else(|| bad(cmd, format!("face {face} is not a round (cylinder)")))?;
        let spot = inspector_doc::naming::face_spot(b, face).ok_or_else(|| bad(cmd, format!("face {face} has no point")))?;
        let av = solidcore_record::Vec3::new(c.axis.x, c.axis.y, c.axis.z);
        let axis_point = c.axis_point;

        let seed = if av.x.abs() < 0.9 { solidcore_record::Vec3::X } else { solidcore_record::Vec3::Y };
        let Some(u) = seed.cross(av).unit() else { continue };
        let v = av.cross(u);

        let mut angs: Vec<f64> = Vec::new();
        for (t, &f) in mesh.tri_face.iter().enumerate() {
            if f as usize != face {
                continue;
            }
            let Some(tri) = mesh.triangles.get(t) else { continue };
            for &vi in tri {
                let Some(p) = mesh.positions.get(vi as usize) else { continue };
                let w = *p - axis_point;
                let radial = w - av * w.dot(av);
                if radial.len() > 1e-9 {
                    angs.push(v.dot(radial).atan2(u.dot(radial)));
                }
            }
        }
        if angs.len() < 3 {
            continue;
        }
        angs.sort_by(|a, b| a.total_cmp(b));

        let n = angs.len();
        let mut max_gap = 0.0f64;
        let mut gap_at = 0usize;
        for i in 0..n {
            let next = if i + 1 < n { angs[i + 1] } else { angs[0] + std::f64::consts::TAU };
            let gap = next - angs[i];
            if gap > max_gap {
                max_gap = gap;
                gap_at = i;
            }
        }
        let before = angs[gap_at];
        let start = if gap_at + 1 < n { angs[gap_at + 1] } else { angs[0] + std::f64::consts::TAU };
        let mut end = before;
        if end < start {
            end += std::f64::consts::TAU;
        }
        let span = end - start;
        if span <= 0.0 || span >= std::f64::consts::PI * 1.8 {
            continue;
        }
        let mid = start + span * 0.5;
        let reach = c.radius / (span * 0.5).cos().max(1e-6);
        let along = (spot.point - axis_point).dot(av);
        let dir = u * mid.cos() + v * mid.sin();
        let edge_point = axis_point + av * along + dir * reach;
        let edge = [edge_point.x, edge_point.y, edge_point.z];
        let duplicate = edges.iter().any(|v| {
            let a = match v.as_array() {
                Some(a) => a,
                None => return false,
            };
            let (x, y, z) = match (
                a.first().and_then(Value::as_f64),
                a.get(1).and_then(Value::as_f64),
                a.get(2).and_then(Value::as_f64),
            ) {
                (Some(x), Some(y), Some(z)) => (x, y, z),
                _ => return false,
            };
            (x - edge[0]).powi(2) + (y - edge[1]).powi(2) + (z - edge[2]).powi(2) < (tol * 10.0).powi(2)
        });
        if !duplicate {
            edges.push(json!(edge));
        }
    }
    Ok(edges)
}

/// Re-round a fillet at a new radius. The first path re-binds an existing timeline fillet to the
/// current sharp edges (imported rounds carry edge references into the import's old topology, so
/// both `edges` and `radius` must be set in one edit). If no fillet feature can be re-bound, the
/// round's faces are deleted so the body heals back to sharp edges, then re-filleted geometrically.
fn refillet(s: &mut Session, cmd: &str, body_name: &str, faces: &[usize], radius: f64) -> Result<Value> {
    let edges = round_sharp_edges(s, cmd, body_name, faces)?;
    if edges.is_empty() {
        return Err(bad(cmd, "the round has no usable sharp edge"));
    }
    let features = s.execute("model.body_features", &json!({ "body": body_name }))?;
    let list = features["bodies"][0]["features"].as_array().cloned().unwrap_or_default();
    for f in list {
        let Some(id) = f["id"].as_u64() else { continue };
        let Ok(insp) = s.execute("timeline.inspect", &json!({ "feature": id })) else { continue };
        if insp["definition"].get("radius").is_none() {
            continue;
        }
        let set = json!({ "edges": edges, "radius": radius.to_string() });
        if s.execute("timeline.edit", &json!({ "feature": id, "set": set })).is_ok() {
            return Ok(json!({ "body": body_name, "radius": radius, "rebuilt": edges.len() }));
        }
    }

    // No usable timeline fillet (a plain imported round): remove the round's faces so the body
    // heals back to its sharp edges, then fillet those edges at the new radius.
    let points = {
        let st = s.world_state()?;
        let b = st.body(body_name).ok_or_else(|| bad(cmd, format!("no body `{body_name}`")))?;
        faces
            .iter()
            .map(|f| {
                let spot = inspector_doc::naming::face_spot(b, *f).ok_or_else(|| bad(cmd, format!("face {f} has no point")))?;
                Ok(json!([spot.point.x, spot.point.y, spot.point.z]))
            })
            .collect::<Result<Vec<_>>>()?
    };
    s.execute("face.delete", &json!({ "faces": points, "body": body_name }))?;
    s.execute("solid.fillet", &json!({ "edges": edges, "radius": radius, "body": body_name }))?;
    Ok(json!({ "body": body_name, "radius": radius, "rebuilt": edges.len() }))
}

/// `inspect.edit_feature`: edit a recognised feature's figure. A fillet's radius is the first
/// editable figure: a timeline fillet is edited in place (edges kept, undo intact); an imported
/// round with no timeline feature is re-made geometrically at the new radius.
fn edit_feature(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "inspect.edit_feature";
    let st = s.world_state()?;
    let body_name = str_(p, "body").ok_or_else(|| bad(cmd, "`body` is required"))?;
    let b = st.body(body_name).ok_or_else(|| bad(cmd, format!("no body `{body_name}`")))?;
    let faces: Vec<usize> = p
        .get("faces")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(cmd, "`faces` must list the feature's face indices"))?
        .iter()
        .map(|v| v.as_u64().map(|x| x as usize).ok_or_else(|| bad(cmd, "`faces` must be face indices")))
        .collect::<Result<_>>()?;
    let radius = p
        .get("radius")
        .and_then(Value::as_f64)
        .filter(|r| r.is_finite() && *r > 0.0)
        .ok_or_else(|| bad(cmd, "`radius` must be a positive number"))?;
    if faces.is_empty() {
        return Err(bad(cmd, "`faces` is empty"));
    }

    // The round's current radius, read off its own faces, tells the fillets that made it apart
    // from other rounds on the same body.
    let tol = (b.body.size() * 1e-3).max(1e-3);
    let mesh = b.body.mesh(&crate::kernel::MeshTolerance::chord(tol)).map_err(|e| bad(cmd, e.to_string()))?;
    let current: Option<f64> = faces.iter().find_map(|&f| crate::kernel::cylinder_face(&b.body, &mesh, f).map(|c| c.radius));

    // First try a timeline fillet: the feature keeps its edges, re-rounding them at the new
    // radius, so undo and parameters stay intact. Imported rounds have no such feature, or one
    // whose face references no longer resolve after a re-round — either way we fall back to the
    // geometric path.
    let timeline_edit = (|| -> Result<usize> {
        let features = s.execute("model.body_features", &json!({ "body": body_name }))?;
        let list = features["bodies"][0]["features"].as_array().cloned().unwrap_or_default();
        let mut edited = 0usize;
        for f in list {
            let Some(id) = f["id"].as_u64() else { continue };
            let Ok(insp) = s.execute("timeline.inspect", &json!({ "feature": id })) else { continue };
            let Some(def) = insp["definition"]["radius"].as_str() else { continue };
            let def_value = def
                .trim()
                .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            if let (Some(cur), Some(dv)) = (current, def_value)
                && (dv - cur).abs() > tol * 10.0
            {
                continue;
            }
            s.execute("timeline.edit", &json!({ "feature": id, "set": { "radius": radius.to_string() } }))?;
            edited += 1;
        }
        Ok(edited)
    })();
    let failed = timeline_edit.is_err();
    let edited_count = timeline_edit.unwrap_or(0);
    if edited_count > 0 {
        return Ok(json!({ "body": body_name, "radius": radius, "edited": edited_count }));
    }
    // No usable timeline fillet (an imported STEP round): re-make it geometrically. A failed
    // timeline.edit may have left a broken feature in the timeline; undo it before re-making.
    if failed {
        let _ = s.execute("edit.undo", &json!({}));
    }
    refillet(s, cmd, body_name, &faces, radius)
}

/// `inspect.delete_feature`: remove a recognised feature's faces (the body heals shut). The
/// tree's Delete on an extracted feature uses this.
fn delete_feature(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "inspect.delete_feature";
    let st = s.world_state()?;
    let body_name = str_(p, "body").ok_or_else(|| bad(cmd, "`body` is required"))?;
    let b = st.body(body_name).ok_or_else(|| bad(cmd, format!("no body `{body_name}`")))?;
    let faces: Vec<usize> = p
        .get("faces")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(cmd, "`faces` must list the feature's face indices"))?
        .iter()
        .map(|v| v.as_u64().map(|x| x as usize).ok_or_else(|| bad(cmd, "`faces` must be face indices")))
        .collect::<Result<_>>()?;
    if faces.is_empty() {
        return Err(bad(cmd, "`faces` is empty"));
    }
    let points: Vec<Value> = faces
        .iter()
        .map(|f| {
            let spot = inspector_doc::naming::face_spot(b, *f).ok_or_else(|| bad(cmd, format!("face {f} has no point")))?;
            Ok(json!([spot.point.x, spot.point.y, spot.point.z]))
        })
        .collect::<Result<_>>()?;
    s.execute("face.delete", &json!({ "faces": points, "body": body_name }))?;
    Ok(json!({ "body": body_name, "deleted": faces.len() }))
}

const DESCRIBE_CONTRACT: crate::schema::TypedContract<crate::schema::inspect::DescribeParams> = crate::schema::TypedContract::new();

/// A command's prose documentation and, for converted commands, its schemas.
fn describe(_s: &mut Session, p: &Value) -> Result<Value> {
    let id = p.get("command").and_then(Value::as_str).ok_or_else(|| crate::params::bad("engine.describe", "`command` must be a command id"))?;
    let spec = super::find_command(id).ok_or_else(|| crate::EngineError::UnknownCommand(id.to_string()))?;
    let reply = crate::schema::inspect::DescribeResult {
        id: spec.id.to_string(),
        label: spec.label.to_string(),
        params: spec.params.to_string(),
        input: spec.contract.map(|c| c.input_schema().to_value()),
        output: spec.output.map(|f| f().to_value()),
        param_warnings: Vec::new(),
    };
    serde_json::to_value(reply).map_err(|e| crate::EngineError::Other(e.to_string()))
}

fn commands(s: &mut Session, _p: &Value) -> Result<Value> {
    let list: Vec<CommandEntry> = crate::command_specs().iter().map(|c| c.info(s).into()).collect();
    typed_reply("engine.commands", list)
}

fn model_threads(s: &mut Session, _p: &Value) -> Result<Value> {
    let st = s.world_state()?;
    reply("model.threads", ModelThreads { threads: st.threads.iter().map(ModelThread::from).collect(), param_warnings: Vec::new() })
}

fn physical_material(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "material.assign";
    let bodies = string_list(cmd, p, "bodies")?;
    let material = str_(p, "material").ok_or_else(|| bad(cmd, "`material` must be a material name"))?;
    let canonical = s.doc.material_name(material).ok_or_else(|| bad(cmd, format!("unknown material `{material}` (see material.list)")))?;
    let st = s.model.state();
    if bodies.is_empty() || bodies.iter().any(|b| st.body(b).is_none()) {
        return Err(bad(cmd, "`bodies` must list existing bodies"));
    }
    for b in &bodies {
        if canonical == inspector_doc::DEFAULT_MATERIAL {
            s.doc_mut().materials.remove(b);
        } else {
            s.doc_mut().materials.insert(b.clone(), canonical.clone());
        }
    }
    typed_reply(cmd, MaterialAssignResult { bodies, material: canonical, param_warnings: Vec::new() })
}

/// A colour parameter: `"#rrggbb"` or `[r, g, b]` (0–255).
pub(crate) fn color_param(v: &Value) -> Option<[u8; 3]> {
    if let Some(t) = v.as_str() {
        let h = t.trim().trim_start_matches('#');
        if h.len() != 6 || !h.is_ascii() {
            return None;
        }
        let byte = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
        return Some([byte(0)?, byte(2)?, byte(4)?]);
    }
    let a = v.as_array().filter(|a| a.len() == 3)?;
    let c = |i: usize| a.get(i).and_then(Value::as_f64).filter(|x| x.is_finite() && (0.0..=255.0).contains(x)).map(|x| x.round() as u8);
    Some([c(0)?, c(1)?, c(2)?])
}

use crate::schema::appearance::{
    AppearanceAssignParams, AppearanceAssignResult, AppearanceLibraryParams, AppearanceLibraryResult, AppearanceListParams, AppearanceListResult,
    BodyLooks, ComponentLookReply, FaceIndexLook, FaceLookReply, FaceSpot, LibraryAppearance, LookInDesign, LookReply, PbrReply, PlainAppearance,
    StarterAppearance,
};

const ASSIGN_CONTRACT: TypedContract<AppearanceAssignParams> = TypedContract::new();
const LIBRARY_CONTRACT: TypedContract<AppearanceLibraryParams> = TypedContract::new();
const LIST_CONTRACT: TypedContract<AppearanceListParams> = TypedContract::new();

/// An appearance command's reply, built from its schema's type so the two can't drift apart.
fn appearance_reply(cmd: &str, r: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(r).map_err(|e| bad(cmd, e.to_string()))
}

pub(super) fn appearance(s: &mut Session, p: &Value) -> Result<Value> {
    use inspector_doc::appearance::FaceLook;
    let cmd = "appearance.assign";
    let look = appearance_look(cmd, p)?;
    let bodies = string_list(cmd, p, "bodies")?;
    let st = s.model.state();
    if bodies.iter().any(|b| st.body(b).is_none()) {
        return Err(bad(cmd, "`bodies` must list existing bodies"));
    }
    // Faces: a point on each, on the named body or the nearest one.
    let mut faces: Vec<(String, solidcore_record::Vec3)> = Vec::new();
    if let Some(list) = p.get("faces") {
        let list = list.as_array().filter(|a| a.len() <= 10_000).ok_or_else(|| bad(cmd, "`faces` must list points [x, y, z]"))?;
        for v in list {
            let pt = crate::params::vec3(v)
                .or_else(|| v.get("point").and_then(crate::params::vec3))
                .ok_or_else(|| bad(cmd, "`faces` must list points [x, y, z]"))?;
            let on = |b: &inspector_doc::ModelBody| inspector_doc::appearance::face_index_at(b, pt).is_some();
            let body = match v.get("body").and_then(Value::as_str).or_else(|| str_(p, "body")) {
                Some(n) => st.body(n).filter(|b| on(b)).map(|b| b.name.clone()),
                None => st.bodies.iter().filter(|b| on(b)).min_by(|a, b| dist_to(a, pt).total_cmp(&dist_to(b, pt))).map(|b| b.name.clone()),
            };
            faces.push((body.ok_or_else(|| bad(cmd, format!("no face at {pt:?}")))?, pt));
        }
    }
    let mut comps: Vec<u64> = Vec::new();
    for c in string_list(cmd, p, "components")? {
        let id = s.component_or_placement(&c).ok_or_else(|| bad(cmd, format!("no component `{c}`")))?;
        comps.push(id);
    }
    if bodies.is_empty() && faces.is_empty() && comps.is_empty() {
        return Err(bad(cmd, "give `bodies`, `faces` or `components`"));
    }
    // Persistent names of the picked faces.
    let st_names: Vec<(String, solidcore_record::Vec3, Option<String>)> = faces
        .iter()
        .map(|(b, pt)| {
            let n = st.body(b).and_then(|mb| {
                inspector_doc::appearance::face_index_at(mb, *pt).and_then(|i| inspector_doc::naming::face_names(mb).get(i).cloned())
            });
            (b.clone(), *pt, n)
        })
        .collect();
    let a = &mut s.doc_mut().appearances;
    for b in &bodies {
        match &look {
            Some(l) => a.bodies.insert(b.clone(), l.clone()),
            None => a.bodies.remove(b),
        };
    }
    for (body, pt) in &faces {
        // One entry per face: a new one replaces any at the same spot.
        a.faces.retain(|f| !(f.body == *body && f.point.dist(*pt) < 1e-9));
        if let Some(l) = &look {
            if a.faces.len() >= 100_000 {
                return Err(bad(cmd, "too many face appearances"));
            }
            let name = st_names.iter().find(|(b, p, _)| b == body && p.dist(*pt) < 1e-12).and_then(|(_, _, n)| n.clone());
            a.faces.push(FaceLook { body: body.clone(), point: *pt, look: l.clone(), name, strict_name: false, certificate: None });
        }
    }
    for c in &comps {
        match &look {
            Some(l) => a.components.insert(*c, l.clone()),
            None => a.components.remove(c),
        };
    }
    // Clearing a face: drop every entry on that face, not just at the same point.
    if look.is_none() && !faces.is_empty() {
        let st = s.model.state();
        let doc = s.doc_mut();
        let picked: Vec<(String, Option<usize>, Option<String>)> = faces
            .iter()
            .map(|(b, pt)| {
                (
                    b.clone(),
                    st.body(b).and_then(|mb| inspector_doc::appearance::face_index_at(mb, *pt)),
                    st_names.iter().find(|(name, p, _)| name == b && p.dist(*pt) < 1e-12).and_then(|(_, _, name)| name.clone()),
                )
            })
            .collect();
        doc.appearances.faces.retain(|f| {
            let idx = st.body(&f.body).and_then(|mb| inspector_doc::appearance::face_index_at(mb, f.point));
            !picked.iter().any(|(b, i, name)| {
                *b == f.body
                    && (f
                        .name
                        .as_ref()
                        .zip(name.as_ref())
                        .is_some_and(|(a, b)| inspector_doc::naming::strip_piece(a) == inspector_doc::naming::strip_piece(b))
                        || (!f.strict_name && i.is_some() && *i == idx))
            })
        });
    }
    let faces = faces.iter().map(|(body, p)| FaceSpot { body: body.clone(), point: [p.x, p.y, p.z] }).collect();
    let appearance = look.as_ref().map(LookReply::from);
    appearance_reply(cmd, AppearanceAssignResult { bodies, faces, components: comps, appearance, param_warnings: Vec::new() })
}

/// Shared look parser for assignment and atomic replacement.
pub(super) fn appearance_look(cmd: &str, p: &Value) -> Result<Option<inspector_doc::appearance::Look>> {
    use inspector_doc::appearance::{Look, library};
    // A saved label is data, not a request to resolve a recipe. Keep the explicit
    // appearance selector separate so an owned look may have any recipe's ID as its name.
    let copied_name = match p.get("name") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) if !name.is_empty() && name.chars().count() <= 128 && !name.chars().any(char::is_control) => Some(name),
        _ => return Err(bad(cmd, "`name` must be a nonempty label of at most 128 characters without controls")),
    };
    if copied_name.is_some() && (p.get("color").is_none_or(Value::is_null) || p.get("appearance").is_some_and(|value| !value.is_null())) {
        return Err(bad(cmd, "`name` requires an explicit color and cannot be combined with `appearance`"));
    }
    // Both the stable ID and a registered display name explicitly select a recipe.
    // Copied labels use `name`, so color overrides cannot bypass unsupported optics.
    let preset = str_(p, "appearance").and_then(inspector_doc::appearance_pack::find);
    let mut look: Option<Look> = if let Some(preset) = preset {
        // Refuse unsupported optics before any color/PBR/opacity override.
        let mut look = preset.opaque_look().map_err(|e| bad(cmd, e.to_string()))?;
        if let Some(color) = p.get("color").filter(|v| !v.is_null()) {
            look.color = color_param(color).ok_or_else(|| bad(cmd, "invalid preset color override"))?;
        }
        if let Some(opacity) = p.get("opacity").and_then(Value::as_f64).filter(|x| x.is_finite()) {
            look.opacity = opacity.clamp(0.0, 1.0);
        }
        Some(look)
    } else {
        match (str_(p, "appearance"), p.get("color")) {
            // A colour with a name: that colour, called that (a name not in the library is fine).
            (Some(n), Some(v)) if !v.is_null() => {
                let c = color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255"))?;
                let o = p.get("opacity").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(1.0);
                let mut l = Look::custom(c, o);
                l.name = n.chars().take(128).collect();
                Some(l)
            }
            (Some(n), _) => {
                let mut l = if let Some(preset) = inspector_doc::appearance_pack::find(n) {
                    preset.opaque_look().map_err(|e| bad(cmd, e.to_string()))?
                } else {
                    library(n).ok_or_else(|| bad(cmd, format!("no appearance `{n}` in the library (appearance.library)")))?
                };
                if let Some(o) = p.get("opacity").and_then(Value::as_f64).filter(|x| x.is_finite()) {
                    l.opacity = o.clamp(0.0, 1.0);
                }
                Some(l)
            }
            (None, None | Some(Value::Null)) => None,
            (None, Some(v)) => {
                let c = color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255"))?;
                let o = match p.get("opacity") {
                    Some(o) => o.as_f64().filter(|x| x.is_finite() && (0.0..=1.0).contains(x)).ok_or_else(|| bad(cmd, "`opacity` must be 0…1"))?,
                    None => 1.0,
                };
                Some(Look::custom(c, o))
            }
        }
    };
    if let Some(l) = &mut look {
        if let Some(name) = copied_name {
            l.name = name.clone();
        }
        attach_pbr(cmd, p, l)?;
    } else if p.get("pbr").is_some_and(|v| !v.is_null()) {
        return Err(bad(cmd, "`pbr` requires a color or appearance"));
    }
    Ok(look)
}

fn dist_to(b: &inspector_doc::ModelBody, p: solidcore_record::Vec3) -> f64 {
    let bb = b.mesh().bounds();
    let c = solidcore_record::Vec3::new(p.x.clamp(bb.min.x, bb.max.x), p.y.clamp(bb.min.y, bb.max.y), p.z.clamp(bb.min.z, bb.max.z));
    c.dist(p)
}

pub(super) fn look_json(l: &inspector_doc::appearance::Look) -> Value {
    let mut value = json!({"name": l.name, "color": l.hex(), "opacity": l.opacity});
    if let Some(pbr) = l.pbr {
        value["pbr"] = json!(pbr);
    }
    value
}

#[cfg(test)]
#[path = "pbr_appearance_tests.rs"]
mod pbr_tests;

pub(super) fn attach_pbr(cmd: &str, params: &Value, look: &mut inspector_doc::appearance::Look) -> Result<()> {
    if let Some(value) = params.get("pbr") {
        look.pbr = if value.is_null() {
            None
        } else {
            let object = value
                .as_object()
                .filter(|o| o.len() == 3 && o.keys().all(|k| matches!(k.as_str(), "metallic" | "roughness" | "dielectric_ior")))
                .ok_or_else(|| bad(cmd, "`pbr` requires exactly metallic, roughness and dielectric_ior"))?;
            let number = |key: &str| object.get(key).and_then(Value::as_f64).ok_or_else(|| bad(cmd, format!("`pbr.{key}` must be a finite number")));
            Some(
                inspector_doc::pbr_appearance::PbrParameters::new(number("metallic")?, number("roughness")?, number("dielectric_ior")?)
                    .map_err(|e| bad(cmd, e.to_string()))?,
            )
        };
    }
    // Validate the final look, including a named preset's inherited response.
    // Both appearance assignments and physical-material defaults use this path.
    if look.pbr.is_some() {
        if let Some(opacity) = params.get("opacity")
            && opacity.as_f64().filter(|v| v.is_finite() && *v == 1.0).is_none()
        {
            return Err(bad(cmd, "opaque PBR requires numeric opacity 1"));
        }
        if look.opacity != 1.0 {
            return Err(bad(cmd, "opaque PBR requires opacity 1; refraction/transmission is not supported"));
        }
    }
    Ok(())
}

fn appearance_library(_s: &mut Session, _p: &Value) -> Result<Value> {
    let category = |name: &str| name.split(" - ").next().unwrap_or(name).to_string();
    let mut list: Vec<LibraryAppearance> = inspector_doc::appearance::LIBRARY
        .iter()
        .map(|(n, c, o)| {
            let look = LookReply { name: n.to_string(), color: format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]), opacity: *o, pbr: None };
            LibraryAppearance::Plain(PlainAppearance { look, category: category(n) })
        })
        .collect();
    list.extend(inspector_doc::appearance::OPAQUE_FINISHES.iter().filter_map(|(name, ..)| {
        let look = inspector_doc::appearance::library(name)?;
        Some(LibraryAppearance::Plain(PlainAppearance { look: LookReply::from(&look), category: category(name) }))
    }));
    for preset in inspector_doc::appearance_pack::STARTER_PACK {
        let c = preset.preview_color();
        list.push(LibraryAppearance::Starter(StarterAppearance {
            id: preset.id.to_string(),
            name: preset.name.to_string(),
            category: json!(preset.category),
            revision: preset.revision,
            color: format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]),
            opacity: 1.0,
            pbr: preset.opaque_look().ok().and_then(|look| look.pbr).map(PbrReply::from),
            available: preset.is_opaque(),
            requirements: json!(preset.requirements),
            provenance: json!(preset.provenance),
            recipe: json!(preset.recipe),
            preview_note: preset.preview_note.to_string(),
            future_texture_recipe: json!(preset.future_texture_recipe),
        }));
    }
    appearance_reply("appearance.library", AppearanceLibraryResult { appearances: list, param_warnings: Vec::new() })
}

fn appearance_list(s: &mut Session, p: &Value) -> Result<Value> {
    let a = &s.doc.appearances;
    // "In this design": each look used, with where.
    type Used = Vec<(inspector_doc::appearance::Look, Vec<String>, Vec<FaceSpot>, Vec<u64>)>;
    let mut used: Used = Vec::new();
    fn slot(used: &mut Used, l: &inspector_doc::appearance::Look) -> usize {
        match used.iter().position(|(u, ..)| u == l) {
            Some(i) => i,
            None => {
                used.push((l.clone(), Vec::new(), Vec::new(), Vec::new()));
                used.len() - 1
            }
        }
    }
    for (b, l) in &a.bodies {
        let i = slot(&mut used, l);
        if let Some(u) = used.get_mut(i) {
            u.1.push(b.clone());
        }
    }
    for f in &a.faces {
        let i = slot(&mut used, &f.look);
        if let Some(u) = used.get_mut(i) {
            u.2.push(FaceSpot { body: f.body.clone(), point: [f.point.x, f.point.y, f.point.z] });
        }
    }
    for (c, l) in &a.components {
        let i = slot(&mut used, l);
        if let Some(u) = used.get_mut(i) {
            u.3.push(*c);
        }
    }
    let in_design =
        used.into_iter().map(|(l, bodies, faces, components)| LookInDesign { look: LookReply::from(&l), bodies, faces, components }).collect();
    let mut out = AppearanceListResult {
        in_design,
        bodies: a.bodies.iter().map(|(b, l)| (b.clone(), LookReply::from(l))).collect(),
        faces: a
            .faces
            .iter()
            .map(|f| FaceLookReply { body: f.body.clone(), point: [f.point.x, f.point.y, f.point.z], appearance: LookReply::from(&f.look) })
            .collect(),
        components: a.components.iter().map(|(c, l)| ComponentLookReply { component: *c, appearance: LookReply::from(l) }).collect(),
        body: None,
        param_warnings: Vec::new(),
    };
    if let Some(name) = str_(p, "body") {
        let st = s.model.state();
        // A placed copy's name (`KB (K:2)`) means the body it shows, as appearance.assign takes
        // it (#9740): the reply names that body.
        let own = s.own_body_name(name);
        let b = own.as_deref().and_then(|n| st.body(n)).ok_or_else(|| bad("appearance.list", format!("no body `{name}`")))?;
        out.body = Some(BodyLooks {
            name: b.name.clone(),
            appearance: s.doc.model_body_look(b).as_ref().map(LookReply::from),
            color: s.doc.body_color(b),
            faces: s.doc.face_colors(b).iter().map(|(i, l)| FaceIndexLook { face: *i, appearance: LookReply::from(l) }).collect(),
        });
    }
    appearance_reply("appearance.list", out)
}

fn material_list(s: &mut Session, _p: &Value) -> Result<Value> {
    let built_in = inspector_doc::MATERIALS.iter().map(|(n, d)| ListedMaterial::BuiltIn { name: n.to_string(), density_g_cm3: *d });
    let user = s
        .doc
        .user_materials
        .iter()
        .map(|m| {
            let mut out = super::materials::listed_material(m)?;
            out.appearance = s.doc.material_look(&m.name).as_ref().map(LookReply::from);
            Ok(ListedMaterial::Design(Box::new(out)))
        })
        .collect::<Result<Vec<_>>>()?;
    typed_reply("material.list", MaterialListResult { materials: built_in.chain(user).collect(), param_warnings: Vec::new() })
}

fn colored_components(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("enabled").is_some_and(|v| !v.is_boolean()) {
        return Err(bad("inspect.colored_components", "enabled must be a boolean"));
    }
    let enabled = bool_(p, "enabled").unwrap_or(s.colored_components.is_none());
    if enabled && s.colored_components.is_none() {
        s.colored_components = Some(());
    } else if !enabled {
        s.colored_components = None;
    }
    Ok(json!({"enabled": enabled}))
}

#[cfg(test)]
mod features_tests {
    use super::*;

    fn groups(s: &mut Session) -> Value {
        s.execute("inspect.features", &json!({})).unwrap()["bodies"][0]["groups"].clone()
    }

    #[test]
    fn a_round_corner_reads_as_a_fillet() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        s.execute("solid.fillet", &json!({"edges": [[40, 15, 20]], "radius": 5})).unwrap();
        let g = groups(&mut s);
        let fillets: Vec<_> = g.as_array().unwrap().iter().filter(|x| x["kind"] == "fillet").collect();
        assert!(!fillets.is_empty(), "{g}");
        let f = fillets[0];
        assert!((f["size"].as_f64().unwrap() - 5.0).abs() < 0.1, "{f}");
    }

    #[test]
    fn a_through_hole_reads_as_a_hole() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 50, "width": 30, "height": 10, "body_name": "Plate"})).unwrap();
        s.execute("solid.cylinder", &json!({"base": [25, 15, -1], "radius": 4, "height": 12, "body_name": "Drill"})).unwrap();
        s.execute("solid.combine", &json!({"target": "Plate", "tools": ["Drill"], "operation": "cut"})).unwrap();
        let g = groups(&mut s);
        let holes: Vec<_> = g.as_array().unwrap().iter().filter(|x| x["kind"] == "hole").collect();
        assert!(!holes.is_empty(), "{g}");
        let h = holes[0];
        assert!((h["size"].as_f64().unwrap() - 8.0).abs() < 0.1, "{h}");
    }

    #[test]
    fn a_plane_written_as_a_near_right_angle_cone_is_not_a_chamfer() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        let g = groups(&mut s);
        let chams: Vec<_> = g.as_array().unwrap().iter().filter(|x| x["kind"] == "chamfer").collect();
        assert!(chams.is_empty(), "{g}");
    }

    /// The geometric recipe for "edit this hole to a new diameter": read the hole's axis off one
    /// of its faces, delete the faces (the plate heals shut), then drill the new bore back in at
    /// the same place.
    #[test]
    fn a_hole_rebores_to_a_new_diameter() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 50, "width": 30, "height": 10, "body_name": "Plate"})).unwrap();
        s.execute("solid.cylinder", &json!({"base": [25, 15, -1], "radius": 4, "height": 12, "body_name": "Drill"})).unwrap();
        s.execute("solid.combine", &json!({"target": "Plate", "tools": ["Drill"], "operation": "cut"})).unwrap();

        let hole = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "hole").unwrap()
        };
        let first = hole(&mut s);
        assert!((first["size"].as_f64().unwrap() - 8.0).abs() < 0.1, "{first}");
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let st = s.world_state().unwrap();
        let b = st.body("Plate").unwrap();
        let tol = (b.body.size() * 1e-3).max(1e-3);
        let mesh = b.body.mesh(&crate::kernel::MeshTolerance::chord(tol)).unwrap();
        let c = crate::kernel::cylinder_face(&b.body, &mesh, faces[0]).unwrap();
        let av = [c.axis.x, c.axis.y, c.axis.z];

        // Delete the hole's faces (the plate heals shut).
        let points: Vec<Value> = faces
            .iter()
            .map(|f| {
                let p = inspector_doc::naming::face_spot(b, *f).unwrap().point;
                json!([p.x, p.y, p.z])
            })
            .collect();
        s.execute("face.delete", &json!({"faces": points, "body": "Plate"})).unwrap();

        // Drill the new bore at the hole's own entry point, along its axis.
        let entry = [
            c.axis_point.x + av[0] * c.start,
            c.axis_point.y + av[1] * c.start,
            c.axis_point.z + av[2] * c.start,
        ];
        s.execute("solid.hole", &json!({"position": entry, "direction": av, "diameter": 12.0})).unwrap();

        let rebored = hole(&mut s);
        assert!((rebored["size"].as_f64().unwrap() - 12.0).abs() < 0.1, "{rebored}");
    }

    /// Reboring a blind hole must keep its depth: without the original depth `solid.hole`
    /// defaults to through-all and turns the blind hole into a through hole.
    #[test]
    fn a_blind_hole_rebores_without_becoming_through() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 50, "width": 30, "height": 20, "body_name": "Plate"})).unwrap();
        s.execute(
            "solid.hole",
            &json!({"position": [25, 15, 20], "direction": [0, 0, -1], "diameter": 8, "depth": 8}),
        )
        .unwrap();

        let hole = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "hole").unwrap()
        };
        let first = hole(&mut s);
        assert!((first["size"].as_f64().unwrap() - 8.0).abs() < 0.2, "{first}");
        let original_depth = first["depth"].as_f64().unwrap();
        assert!((original_depth - 8.0).abs() < 0.5, "{first}");
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        s.execute("inspect.rebore", &json!({"body": "Plate", "faces": faces, "diameter": 12})).unwrap();

        let rebored = hole(&mut s);
        assert!((rebored["size"].as_f64().unwrap() - 12.0).abs() < 0.2, "{rebored}");
        let kept_depth = rebored["depth"].as_f64().unwrap();
        assert!((kept_depth - original_depth).abs() < 0.6, "blind hole became through: {rebored}");

        // The material below the hole's bottom must still be there.
        let st = s.world_state().unwrap();
        let b = st.body("Plate").unwrap();
        assert_eq!(
            b.body.classify_point(solidcore_record::Vec3::new(25.0, 15.0, 10.0)).unwrap(),
            crate::kernel::PointClass::Inside
        );
    }

    /// `inspect.delete_feature`: the tree's Delete on an extracted feature removes its faces and
    /// the body heals shut, so the feature no longer reads back.
    #[test]
    fn a_feature_deletes_and_the_body_heals_shut() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 50, "width": 30, "height": 10, "body_name": "Plate"})).unwrap();
        s.execute("solid.cylinder", &json!({"base": [25, 15, -1], "radius": 4, "height": 12, "body_name": "Drill"})).unwrap();
        s.execute("solid.combine", &json!({"target": "Plate", "tools": ["Drill"], "operation": "cut"})).unwrap();

        let hole = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "hole")
        };
        let first = hole(&mut s).unwrap();
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let reply = s.execute("inspect.delete_feature", &json!({"body": "Plate", "faces": faces})).unwrap();
        assert_eq!(reply["body"], "Plate");
        assert_eq!(reply["deleted"].as_u64().unwrap() as usize, first["faces"].as_array().unwrap().len());

        assert!(hole(&mut s).is_none(), "the hole is gone after delete_feature");
    }

    /// Deleting an extracted *fillet* heals the round back to its sharp edge, the same path the
    /// tree's right-click Delete takes for the most common imported feature.
    #[test]
    fn a_fillet_deletes_and_heals_back_to_sharp_edges() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        s.execute("solid.fillet", &json!({"edges": [[40, 15, 20]], "radius": 5})).unwrap();

        let fillet = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "fillet")
        };
        let first = fillet(&mut s).unwrap();
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let reply = s.execute("inspect.delete_feature", &json!({"body": "B", "faces": faces})).unwrap();
        assert_eq!(reply["deleted"].as_u64().unwrap() as usize, faces.len());

        assert!(fillet(&mut s).is_none(), "the fillet is gone after delete_feature");
    }

    /// `inspect.edit_feature`: the tree's Edit on a fillet re-rounds its edge at a new radius.
    #[test]
    fn a_fillet_edits_to_a_new_radius() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        s.execute("solid.fillet", &json!({"edges": [[40, 15, 20]], "radius": 5})).unwrap();

        let fillet = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "fillet")
        };
        let first = fillet(&mut s).unwrap();
        assert!((first["size"].as_f64().unwrap() - 5.0).abs() < 0.1, "{first}");
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let reply = s.execute("inspect.edit_feature", &json!({"body": "B", "faces": faces, "radius": 3})).unwrap();
        assert_eq!(reply["radius"].as_f64().unwrap(), 3.0);

        let edited = fillet(&mut s).unwrap();
        assert!((edited["size"].as_f64().unwrap() - 3.0).abs() < 0.1, "{edited}");
    }

    /// The geometric re-round path (used for imported rounds with no usable timeline fillet)
    /// locates the sharp edge from the round's axis and re-fillets it at the new radius.
    #[test]
    fn a_round_rebuilds_geometrically_at_a_new_radius() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        s.execute("solid.fillet", &json!({"edges": [[40, 15, 20]], "radius": 5})).unwrap();

        let fillet = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "fillet")
        };
        let first = fillet(&mut s).unwrap();
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let reply = refillet(&mut s, "inspect.edit_feature", "B", &faces, 3.0).unwrap();
        assert_eq!(reply["rebuilt"].as_u64().unwrap() as usize, 1, "{reply}");

        let edited = fillet(&mut s).unwrap();
        assert!((edited["size"].as_f64().unwrap() - 3.0).abs() < 0.2, "{edited}");
    }

    /// A round on an imported STEP body (no timeline fillet with live references) can still be
    /// edited: the faces are deleted so the body heals back to sharp edges, then re-filleted.
    #[test]
    fn an_imported_round_edits_to_a_new_radius() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length": 40, "width": 30, "height": 20, "body_name": "B"})).unwrap();
        s.execute("solid.fillet", &json!({"edges": [[40, 15, 20]], "radius": 5})).unwrap();
        let body = s.world_state().unwrap().body("B").unwrap().body.clone();
        let text = inspector_kernel::step_export(&[body].iter().collect::<Vec<_>>(), "round").unwrap();
        let path = std::env::temp_dir().join(format!("inspector-edit-round-{}.step", std::process::id()));
        std::fs::write(&path, text).unwrap();

        let mut s = Session::default();
        s.execute("file.insert_step", &json!({"path": path.to_string_lossy()})).unwrap();

        let fillet = |s: &mut Session| {
            let r = s.execute("inspect.features", &json!({})).unwrap();
            let groups = r["bodies"][0]["groups"].as_array().unwrap().clone();
            groups.into_iter().find(|g| g["kind"] == "fillet")
        };
        let first = fillet(&mut s).unwrap();
        assert!((first["size"].as_f64().unwrap() - 5.0).abs() < 0.2, "{first}");
        let body_name = s.execute("inspect.features", &json!({})).unwrap()["bodies"][0]["body"].as_str().unwrap().to_string();
        let faces: Vec<usize> = first["faces"].as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as usize).collect();

        let reply = s
            .execute("inspect.edit_feature", &json!({"body": body_name, "faces": faces, "radius": 3}))
            .unwrap();
        assert_eq!(reply["radius"].as_f64().unwrap(), 3.0);

        let edited = fillet(&mut s).unwrap();
        assert!((edited["size"].as_f64().unwrap() - 3.0).abs() < 0.2, "{edited}");
    }
}
