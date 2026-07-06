//! Typed React channel payloads for the game lifecycle (main menu).

use bevy_react::{react_event, react_message, react_request};
use serde::Serialize;
use ts_rs::TS;

/// Start a new game, destroying the running one first if any. `sea_level` is
/// the generator's coastline knob (higher = more ocean), not a tile value.
#[react_message(name = "game.new")]
#[serde(rename_all = "camelCase")]
pub struct GameNew {
    pub width: u32,
    pub height: u32,
    pub sea_level: f64,
}

/// Destroy the running game, leaving no world behind the menu.
#[react_message(name = "game.destroy")]
pub struct GameDestroy {}

/// Exit the application.
#[react_message(name = "game.quit")]
pub struct GameQuit {}

/// Pushed whenever a game is created or destroyed.
#[react_event(name = "game.stateChanged")]
#[serde(rename_all = "camelCase")]
pub struct GameStateChanged {
    pub running: bool,
}

/// React asks on mount whether a game is already running (the autostarted
/// dev/screenshot flow creates one before React subscribes). A request so
/// startup ordering can't drop it.
#[react_request(name = "game.getState", response = GameState)]
pub struct GameGetState;

/// Reply to [`GameGetState`].
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub running: bool,
}
