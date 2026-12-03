use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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
