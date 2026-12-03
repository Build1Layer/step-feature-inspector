use std::path::{Path, PathBuf};

use inspector_brep::{LoadedBody, load_step, load_stl};
use inspector_features::{Analysis, analyse};

use crate::discover;
use crate::error::Result;

/// A single file loaded for viewing, with its most recent analysis if it is a B-rep.
#[derive(Clone, Debug)]
pub struct Document {
    pub path: PathBuf,
    pub bodies: Vec<LoadedBody>,
    pub analysis: Option<Analysis>,
}

impl Document {
    pub fn open(path: &Path) -> Result<Self> {
        let bodies = if discover::is_stl(path) { vec![load_stl(path)?] } else { load_step(path)? };
        Ok(Self { path: path.to_path_buf(), bodies, analysis: None })
    }

    /// Analyse exact B-rep bodies. STL has no analytic surfaces and is skipped.
    pub fn analyse(&mut self) -> Result<()> {
        if discover::is_stl(&self.path) {
            self.analysis = Some(inspector_features::failure(&self.path, "STL 没有解析曲面，无法识别特征"));
            return Ok(());
        }
        self.analysis = Some(analyse(&self.path, &self.bodies)?);
        Ok(())
    }

    pub fn title(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.display().to_string())
    }
}

/// Load a whole batch, isolating failures so one bad file does not stop the run.
pub fn load_batch(paths: &[PathBuf]) -> Vec<std::result::Result<Document, String>> {
    paths.iter().map(|p| Document::open(p).map_err(|e| e.to_string())).collect()
}

fn analyse_one(doc: &mut Document) -> Analysis {
    let analysis = match doc.analyse() {
        Ok(()) => doc.analysis.clone().unwrap_or_else(|| inspector_features::failure(&doc.path, "no analysis produced")),
        Err(e) => inspector_features::failure(&doc.path, e.to_string()),
    };
    doc.analysis = Some(analysis.clone());
    analysis
}

/// Analyse a batch sequentially. Used by the UI for small selections and by tests.
pub fn analyse_all(documents: &mut [Document]) -> Vec<Analysis> {
    documents.iter_mut().map(analyse_one).collect()
}

/// Analyse a batch with bounded parallelism. Each file's B-rep is released after its analysis.
pub fn analyse_batch(documents: &mut [Document], workers: usize) -> Vec<Analysis> {
    let workers = workers.clamp(1, 8);
    let chunk = documents.len().div_ceil(workers).max(1);
    let mut results: Vec<Option<Analysis>> = vec![None; documents.len()];
    std::thread::scope(|scope| {
        for (doc_chunk, result_chunk) in documents.chunks_mut(chunk).zip(results.chunks_mut(chunk)) {
            scope.spawn(move || {
                for (doc, slot) in doc_chunk.iter_mut().zip(result_chunk.iter_mut()) {
                    *slot = Some(analyse_one(doc));
                }
            });
        }
    });
    results.into_iter().flatten().collect()
}
