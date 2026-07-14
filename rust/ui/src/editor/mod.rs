//! Map editor: React panel bindings plus the Bevy systems they drive.

mod messages;
mod systems;

pub use messages::*;
pub use systems::*;

use bevy::prelude::*;
use bevy_react::{PointerCaptureSet, ReactAppExt};
use rendering::{QuadProducersSet, WorldInputSet, WorldMap};

/// Channel registration, shared between the live app and bindings export.
pub fn register_bindings(app: &mut App) {
    app.add_react_handler(on_set_mode);
    app.add_react_handler(on_set_enabled);
    app.add_react_handler(on_set_brush);
    app.add_react_handler(on_set_borders_brush);
    app.add_react_request_handler(on_get_players);
    app.add_react_handler(on_update_cell);
    app.add_react_handler(on_reveal_all);
    app.add_react_handler(on_set_fog_of_war);
    app.add_react_handler(on_set_grid_visible);
    app.add_react_handler(on_set_wireframe);
    app.add_react_event::<EditorCellSelected>();
}

pub fn add_editor_systems(app: &mut App) {
    app.init_resource::<EditorState>();
    app.add_systems(
        Update,
        (
            sync_pointer_block
                .after(PointerCaptureSet)
                .before(WorldInputSet),
            // Before QuadProducersSet so a paint stroke's decor refresh and
            // rebake land in the same frame.
            (update_highlight, paint, paint_borders, select)
                .chain()
                .after(WorldInputSet)
                .before(QuadProducersSet)
                .run_if(resource_exists::<WorldMap>),
        ),
    );
}
