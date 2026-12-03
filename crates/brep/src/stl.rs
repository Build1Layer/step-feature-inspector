use std::path::Path;

use brep_kernel::Body;
use solidcore_record::Vec3;

use crate::error::{Error, Result};

const MAX_STL_TRIANGLES: usize = 20_000_000;

fn finite(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < 1e9)
}

/// Parse a binary or ASCII STL into triangles. Binary detection follows the header count;
/// ASCII files are recognised by a `solid` header plus `facet` records.
pub fn read_stl(bytes: &[u8]) -> Result<Vec<[[f32; 3]; 3]>> {
    let count = bytes.get(80..84).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let binary_size = count.is_some_and(|n| bytes.len() == 84 + n.saturating_mul(50));
    let head = String::from_utf8_lossy(bytes.get(..bytes.len().min(512)).unwrap_or_default()).to_string();
    let text = String::from_utf8_lossy(bytes);
    let ascii = !binary_size && head.trim_start().starts_with("solid") && text.contains("facet");
    let mut tris = Vec::new();
    if ascii {
        let mut current: Vec<[f32; 3]> = Vec::new();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("vertex") => {
                    let v: Vec<f32> = words.filter_map(|x| x.parse().ok()).collect();
                    if let [x, y, z] = v[..] {
                        current.push([x, y, z]);
                    }
                }
                Some("endfacet") => {
                    if let [a, b, c] = current[..]
                        && finite(a)
                        && finite(b)
                        && finite(c)
                    {
                        tris.push([a, b, c]);
                    }
                    current.clear();
                }
                _ => {}
            }
            if tris.len() > MAX_STL_TRIANGLES {
                return Err(Error::Invalid {
                    path: Path::new("<stl>").to_path_buf(),
                    message: format!("STL with more than {MAX_STL_TRIANGLES} triangles"),
                });
            }
        }
        return Ok(tris);
    }
    let declared =
        count.ok_or_else(|| Error::Invalid { path: Path::new("<stl>").to_path_buf(), message: "short STL: missing 84-byte header".into() })?;
    let room = bytes.len().saturating_sub(84) / 50;
    let n = if declared == 0 || declared > room { room } else { declared };
    if n == 0 {
        return Err(Error::Invalid { path: Path::new("<stl>").to_path_buf(), message: "STL has no triangles".into() });
    }
    if n > MAX_STL_TRIANGLES {
        return Err(Error::Invalid {
            path: Path::new("<stl>").to_path_buf(),
            message: format!("STL with {n} triangles (limit {MAX_STL_TRIANGLES})"),
        });
    }
    let f = |o: usize| bytes.get(o..o + 4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(f32::NAN);
    tris.reserve(n);
    for i in 0..n {
        let o = 84 + i * 50 + 12;
        let v = |k: usize| [f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8)];
        let t = [v(0), v(1), v(2)];
        if t.iter().all(|v| finite(*v)) {
            tris.push(t);
        }
    }
    Ok(tris)
}

/// Build a display-only body from the triangles of an STL file.
pub fn body_from_triangles(tris: &[[[f32; 3]; 3]]) -> Result<Body> {
    let mut positions: Vec<Vec3> = Vec::with_capacity(tris.len() * 3);
    let mut indices: Vec<[u32; 3]> = Vec::with_capacity(tris.len());
    for (i, t) in tris.iter().enumerate() {
        let base = u32::try_from(i * 3).map_err(|_| Error::Kernel("too many STL vertices".into()))?;
        for p in t {
            positions.push(Vec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])));
        }
        indices.push([base, base + 1, base + 2]);
    }
    brep_kernel::mesh_body(&positions, &indices).map_err(|e| Error::Kernel(e.to_string()))
}
