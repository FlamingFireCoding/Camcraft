//! The files that a setup names (#2587), as they stood when its check was
//! started: a result is old when one of them was written again.
//! Provenance: our own code over `std::fs::metadata`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::Setup;

/// The size and the time of the last write of one file.
type Stamp = (PathBuf, Option<(u64, Option<SystemTime>)>);

/// The stamps of the program, the machine file, the post and the project.
/// Of a sim job directory (it has a `setup.json`), each file in it. The files that a machine file
/// names in turn (a URDF model and its meshes) are not among them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files(Vec<Stamp>);

fn stamp(path: &Path, depth: u8, out: &mut Vec<Stamp>) {
    let meta = std::fs::metadata(path).ok();
    // Another folder, such as a wrong path, is not read: the check refuses it.
    let job = depth == 1 || path.join("setup.json").is_file();
    if depth > 0 && job && meta.as_ref().is_some_and(std::fs::Metadata::is_dir) {
        let mut inside: Vec<PathBuf> = std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).collect();
        inside.sort();
        inside.iter().for_each(|p| stamp(p, depth - 1, out));
        return;
    }
    out.push((path.to_owned(), meta.map(|m| (m.len(), m.modified().ok()))));
}

impl Files {
    /// The files of `setup` as they stand now.
    #[must_use]
    pub fn of(setup: &Setup) -> Self {
        let project = if setup.from_project { setup.project.as_str() } else { "" };
        let mut out = Vec::new();
        for path in [setup.program.as_str(), &setup.machine, &setup.post, project] {
            if !path.trim().is_empty() {
                // A job directory has its meshes in one folder below it.
                stamp(Path::new(path.trim()), 2, &mut out);
            }
        }
        Self(out)
    }
}
