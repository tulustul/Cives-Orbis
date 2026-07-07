//! Main menu bridge: game lifecycle commands from React and the Bevy systems
//! executing them.

mod messages;
mod systems;

pub use messages::*;
pub use systems::*;

use bevy::prelude::*;
use bevy_react::ReactAppExt;

/// Channel registration, shared between the live app and bindings export.
pub fn register_bindings(app: &mut App) {
    app.add_react_handler(on_new_game);
    app.add_react_handler(on_destroy);
    app.add_react_handler(on_quit);
    app.add_react_handler(on_next_turn);
    app.add_react_request_handler(on_get_state);
    app.add_react_event::<GameStateChanged>();
    app.add_react_event::<GameTurnChanged>();
}

pub fn add_menu_systems(app: &mut App) {
    // PreUpdate, so a game is created/destroyed while no Update system is
    // mid-frame: every `resource_exists::<WorldMap>` gate in Update then sees
    // a stable world for the whole frame. `rendering::MapSetupSet` (Update)
    // picks up the `WorldMapCreated` message the same frame.
    app.add_systems(
        PreUpdate,
        (apply_game_commands, emit_state_changed).chain(),
    );
}
