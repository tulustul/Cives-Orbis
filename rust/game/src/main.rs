//! The playable game: glues sim, rendering, ui and ai into a Bevy app.

use bevy::prelude::*;

fn main() {
    App::new().add_plugins(DefaultPlugins).run();
}
