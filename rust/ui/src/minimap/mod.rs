//! Minimap: React portal bindings plus the Bevy systems behind them.

mod messages;
mod systems;

pub use systems::*;

use bevy::prelude::*;
use bevy_react::ReactAppExt;
use rendering::{MapSetupSet, WorldMapCreated};

/// Channel registration, shared between the live app and bindings export.
pub fn register_bindings(app: &mut App) {
    app.add_react_handler(on_pan);
    app.add_react_request_handler(on_get_info);
}

pub fn add_minimap_systems(app: &mut App) {
    app.add_systems(
        Update,
        setup
            .in_set(MapSetupSet)
            .run_if(on_message::<WorldMapCreated>),
    );
}
