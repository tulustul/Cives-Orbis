//! UI bridge: exposes game state and commands to the React UI over
//! bevy-react typed channels. Currently: the main menu (game lifecycle),
//! game-mode unit interaction, and the opt-in map editor (toggled from the
//! top-right React button).
//!
//! Dev workflow: `npm run watch` in `ui/react/` rebuilds the JS bundle (hot
//! reloaded); after changing any `#[react_*]` type run `npm run bevy:generate`
//! there to refresh `src/bevy.ts`.

mod editor;
mod game;
mod menu;
mod minimap;

use bevy::prelude::*;
use bevy_react::{ReactAppExt, ReactUiPlugin};

pub use editor::*;
pub use menu::NewGameRequest;

/// Built by `npm run build` in `ui/react/`; resolved relative to this crate so
/// the game can be run from any working directory.
const BUNDLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/react/dist/app.js");

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            ReactUiPlugin::new(BUNDLE_PATH)
                // Match the TS UI fonts: Montserrat for body text, Cinzel
                // Decorative for ornate titles (selected via `fontFamily`).
                .default_font("fonts/Montserrat-Regular.ttf")
                .font("Cinzel Decorative", "fonts/CinzelDecorative-Bold.ttf"),
        );

        register_react_bindings(app);
        menu::add_menu_systems(app);
        editor::add_editor_systems(app);
        game::add_game_systems(app);
        minimap::add_minimap_systems(app);
    }
}

/// All React channel registrations, shared with the bindings export so the
/// generated TypeScript can never drift from what the app actually handles.
pub fn register_react_bindings(app: &mut App) {
    menu::register_bindings(app);
    editor::register_bindings(app);
    minimap::register_bindings(app);
}

/// Writes the typed TypeScript client (`bevy.ts`) for the React app.
pub fn export_typescript_bindings(path: &str) -> std::io::Result<()> {
    let mut app = App::new();
    register_react_bindings(&mut app);
    app.export_react_typescript(path)
}
