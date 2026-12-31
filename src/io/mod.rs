//! File format codecs: Blockbench `.bbmodel`, CPM `.cpmproject` and helpers.

pub mod atlas;
pub mod bbmodel;
pub mod cpm;
pub mod export;

use std::path::Path;

use crate::model::{Format, Project};

/// Errors surfaced to the UI.
#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid project file: {0}")]
    Format(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Result of loading a project, including any warnings the original plugin would show.
#[derive(Debug, Default, Clone)]
pub struct LoadedProject {
    pub project: Project,
    pub warnings: Vec<String>,
}

/// Loads a project based on file extension (`.cpmproject` or `.bbmodel`).
pub fn load_project_file(path: &Path) -> Result<LoadedProject, IoError> {
    let bytes = std::fs::read(path)?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("untitled").to_string();
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "cpmproject" => cpm::import_cpmproject(&bytes, &name).map_err(Into::into),
        "bbmodel" => bbmodel::import_bbmodel(&bytes, &name).map_err(Into::into),
        other => Err(IoError::Format(format!("unsupported project extension: .{other}"))),
    }
}

/// Saves a project based on the target extension. Returns warnings.
pub fn save_project_file(project: &Project, path: &Path) -> Result<Vec<String>, IoError> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "cpmproject" => {
            let (bytes, warnings) = cpm::export_cpmproject(project);
            std::fs::write(path, bytes)?;
            Ok(warnings)
        }
        "bbmodel" => {
            let text = bbmodel::export_bbmodel(project)?;
            std::fs::write(path, text)?;
            Ok(Vec::new())
        }
        other => Err(IoError::Format(format!("unsupported save extension: .{other}"))),
    }
}

/// Whether the extension maps to a CPM project (as opposed to a bbmodel).
pub fn is_cpm_extension(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("cpmproject")).unwrap_or(false)
}

/// Format implied by a path.
pub fn format_for_path(path: &Path) -> Format {
    if is_cpm_extension(path) { Format::Cpm } else { Format::Free }
}
