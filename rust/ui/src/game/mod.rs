//! Game-mode pointer interaction: unit selection and the move gesture.
//! Active whenever the editor is disabled (the default); the editor systems
//! and these are mutually inert via `EditorState::enabled`.

mod systems;

pub use systems::*;

use bevy::prelude::*;
use rendering::{GameInputSet, SimState};

pub fn add_game_systems(app: &mut App) {
    app.add_systems(
        Update,
        (select_unit, plan_path, execute_move)
            .chain()
            .in_set(GameInputSet)
            .run_if(resource_exists::<SimState>),
    );
}
