#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

//! Loading STEP and STL files into exact B-rep bodies plus display meshes.

pub mod error;
pub mod stl;

use std::path::Path;

pub use brep_geom::Mesh;
pub use brep_kernel::{Body, FaceSurface, MeshTolerance, cylinder_face, face_surface};
pub use error::{Error, Result};

/// One solid from a STEP file, with its display mesh prepared once.
#[derive(Clone, Debug)]
pub struct LoadedBody {
    pub name: String,
    pub body: Body,
    pub color: Option<[f32; 3]>,
    pub mesh: Mesh,
}

fn invalid(path: &Path, message: String) -> Error {
    Error::Invalid { path: path.to_path_buf(), message }
}

/// Read every solid in a STEP file, including the exact surfaces used by the classifier.
pub fn load_step(path: &Path) -> Result<Vec<LoadedBody>> {
    let bytes = std::fs::read(path).map_err(Error::Io)?;
    let text = String::from_utf8_lossy(&bytes);
    let import = brep_kernel::step_import(&text).map_err(|e| invalid(path, e.to_string()))?;
    let mut out = Vec::with_capacity(import.bodies.len());
    for item in &import.bodies {
        let mesh = item.body.mesh(&MeshTolerance::display_of(item.body.size())).map_err(|e| invalid(path, e.to_string()))?;
        out.push(LoadedBody { name: item.name.clone(), body: item.body.clone(), color: item.color, mesh });
    }
    if out.is_empty() {
        return Err(invalid(path, "STEP file contains no readable solids".into()));
    }
    Ok(out)
}

/// Read an STL file as a display-only body. STL has no analytic surfaces, so it cannot be
/// analysed for features; it is shown in the viewport like any other model.
pub fn load_stl(path: &Path) -> Result<LoadedBody> {
    let bytes = std::fs::read(path).map_err(Error::Io)?;
    let triangles = stl::read_stl(&bytes)?;
    let body = stl::body_from_triangles(&triangles).map_err(|e| invalid(path, e.to_string()))?;
    let mesh = body.mesh(&MeshTolerance::display_of(body.size())).map_err(|e| invalid(path, e.to_string()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "<stl>".into());
    Ok(LoadedBody { name, body, color: None, mesh })
}

/// Build a display mesh for a body at the tolerance used by the viewport.
pub fn display_mesh(body: &Body) -> Result<Mesh> {
    body.mesh(&MeshTolerance::display_of(body.size())).map_err(|e| Error::Kernel(e.to_string()))
}
