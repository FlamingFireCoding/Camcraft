//! The machine file that a launch of the simulator names (#2589): the file that
//! the setup's machine was read from, in its own folder, because a URDF model
//! stands beside it. The project holds the machine and not the file, so the
//! file goes along only while it still states that machine: the checks would
//! judge the limits of another one.
//! Provenance: our own rule over our own machine files (`machine::library`).

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use crate::machine::parse_mch;
use crate::{posting, setup_mount};

/// The machine file of `setup`; `None` when the setup mounts no machine.
///
/// # Errors
/// Why the file of the mounted machine does not go along, by its name.
pub fn file_of(world: &World, setup: Option<&str>) -> Result<Option<PathBuf>, String> {
    let mounted = setup_mount::machine_of(world, setup);
    let (path, Some(machine)) = &mounted else { return Ok(None) };
    let label = setup_mount::machine_label(&mounted);
    let builtin = posting::MACHINES.iter().find(|(name, _)| posting::builtin_path(name) == *path);
    let file = match builtin {
        Some((name, _)) => posting::builtin_machine_path(name).ok_or_else(|| format!("machine {label} has no file in this installation"))?,
        None if path.is_empty() => return Err(format!("machine {label} is in the project only, with no file")),
        None => Path::new(path).to_path_buf(),
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("the file of machine {label} cannot be read: {}: {e}", file.display()))?;
    let stated = parse_mch(&text).map_err(|e| format!("the file of machine {label} cannot be read: {}: {e}", file.display()))?;
    if stated != *machine {
        return Err(format!("{} does not state the same machine {label} as the project: mount it again", file.display()));
    }
    // The simulator can start in another folder.
    std::path::absolute(&file).map(Some).map_err(|e| format!("{}: {e}", file.display()))
}
