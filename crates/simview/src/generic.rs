//! The machine of the 3D pane where the user states less than all of it
//! (#9248): a machine with no work position stands with the stock on the
//! middle of its table, or against the platter of its A axis where the program
//! turns the part, and where no machine is stated, or the stated one has
//! no 3D model of its own, the shipped generic mill takes its place. It is a picture
//! only, and the window says so. No check reads the place or the generic mill:
//! a pass on them says nothing of the machine of the user.
//!
//! Provenance: our own rule over our own shipped machine files
//! (`assets/machines`); the folder rule is `camcraft_post::data_dir`.

use std::path::{Path, PathBuf};

use camcraft_post::data_dir::DataFiles;
use camcraft_sim::machine_model::BodySource;

use crate::check::inputs::{read_machine, MachineFile};
use crate::playback::{Place, Rig};

/// The generic 3-axis mill (#9069).
pub const THREE_AXIS: &str = "generic-vmc.mch";
/// The same mill with an A axis on its table (#9134).
pub const FOUR_AXIS: &str = "generic-vmc-4axis.mch";

/// The folder of the shipped machine files, beside the program or in the
/// source tree.
///
/// # Errors
/// Why there is no such folder.
pub fn folder() -> Result<PathBuf, String> {
    DataFiles::from_process("machines").dir().map(Path::to_path_buf)
}

/// The machine to draw: `stated` at the machine position `origin` of the
/// stock's work offset, as the check judges it. With no position: its URDF
/// model with the stock on the middle of the table, else the generic mill from
/// the folder `machines`, else the boxes that its travel gives. On a machine with an A axis
/// (`turns`) the stock is on the line of that axis, against its platter: the program states its
/// Y0 Z0 on that line.
///
/// # Errors
/// Why no machine is drawn: the refusal of the stated one, then that of the
/// generic one.
pub fn rig(
    stated: Option<&MachineFile>,
    origin: Option<[f64; 3]>,
    turns: bool,
    stock: [f64; 6],
    machines: Result<&Path, String>,
) -> Result<Rig, String> {
    let place = |m: &MachineFile| if turns { Rig::on_rotary(m, stock) } else { Rig::on_table(m, stock) };
    let own = match (stated, origin) {
        (Some(m), None) => place(m),
        _ => Rig::new(stated, origin),
    };
    let (own, why) = match own {
        Ok(rig) if *rig.place() == Place::Assumed && rig.source() == BodySource::Generated => {
            let why = format!("{} states no 3D model (urdf)", rig.name());
            (Some(rig), why)
        }
        Err(why) => (None, why),
        own => return own,
    };
    let generic = machines.and_then(|dir| {
        let path = dir.join(if turns { FOUR_AXIS } else { THREE_AXIS });
        let m = read_machine(path.to_str().ok_or_else(|| format!("the path {} is not UTF-8", path.display()))?)?;
        place(&m)
    });
    match (generic, own) {
        (Ok(rig), _) => Ok(rig.instead_of(why)),
        (Err(_), Some(own)) => Ok(own),
        (Err(none), None) => Err(format!("{why}; the generic machine is not shown: {none}")),
    }
}
