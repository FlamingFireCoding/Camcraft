//! #8636: a new version of a part can hold its shape turned. The direction of
//! a pattern folder stays, as after a turn of the part (#8412), and a turn
//! cannot be read safely from a new mesh. So each new shape of an entity that
//! a member of a folder cuts marks that folder as turned, in the same undo
//! step, and the post waits for the review of the direction.
//! Provenance: our own pattern folder and review note laws.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::turn_places::{Folders, cut_folders};
use crate::geometry::{Mesh, revision};
use crate::model;

/// The folders that the new `mesh` of `name` (and of its `FromModel` stock
/// `copies`) asks to review. The same shape again asks nothing.
pub(super) fn asked(world: &World, name: &str, entity: &Entity, copies: &[Entity], mesh: &Mesh) -> Folders {
    let mut names = vec![name.to_owned()];
    names.extend(copies.iter().filter_map(|copy| model::name_of(world, copy)));
    let folders = cut_folders(world, &names);
    if folders.is_empty() {
        return folders;
    }
    let new = revision::signature(&model::features_of_local(&mesh.facets));
    if model::geometry_signature(world, entity) == Some(new) { Vec::new() } else { folders }
}
