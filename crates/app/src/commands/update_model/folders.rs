//! #8636: a new version of a part can hold its shape turned. The direction of
//! a pattern folder stays, as after a turn of the part (#8412), and a turn
//! cannot be read safely from a new mesh. So each new shape of a model that is
//! not a fixture marks each folder as turned, as a turn of a part does, in the
//! same undo step, and the post waits for the review of the direction.
//! Provenance: our own pattern folder and review note laws.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::turn_places::{Folders, each_folder};
use crate::geometry::{Mesh, revision};
use crate::model;

/// The folders that the new `mesh` of `entity` asks to review. The same shape
/// again, in the model and in each of its `FromModel` stock `copies`, asks
/// nothing. A copy can hold another shape than the model of its name (#7475),
/// and the update writes the new mesh into it, so its own shape counts too.
pub(super) fn asked(world: &World, entity: &Entity, copies: &[Entity], mesh: &Mesh) -> Folders {
    if model::is_fixture(world, entity) {
        return Vec::new();
    }
    let folders = each_folder(world);
    if folders.is_empty() {
        return folders;
    }
    let new = revision::signature(&model::features_of_local(&mesh.facets));
    let same = |e: &Entity| model::geometry_signature(world, e) == Some(new);
    // A copy with no facets has no shape to turn.
    let copy_same = |e: &Entity| model::geometry_signature(world, e).is_none() || same(e);
    if same(entity) && copies.iter().all(copy_same) { Vec::new() } else { folders }
}
