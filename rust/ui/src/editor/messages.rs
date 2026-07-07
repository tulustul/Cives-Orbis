//! Typed React channel payloads for the map editor.
//!
//! `river_parts` is deliberately absent: rivers are generator-only for now.

use bevy_react::{react_event, react_message};
use data::{Climate, LandForm, SeaLevel};

/// Which editor tab drives map clicks: selecting a single tile or painting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, ts_rs::TS)]
pub enum EditorMode {
    Tile,
    Paint,
}

#[react_message(name = "editor.setMode")]
#[serde(rename_all = "camelCase")]
pub struct EditorSetMode {
    pub mode: EditorMode,
}

/// The editor is opt-in: React's top-right toggle drives this. Off (the
/// default) is game mode — map clicks select units instead of tiles.
#[react_message(name = "editor.setEnabled")]
#[serde(rename_all = "camelCase")]
pub struct EditorSetEnabled {
    pub enabled: bool,
}

/// Brush settings for the tiles painter. `None` fields are left unchanged
/// when painting ("ignore" in the UI).
#[react_message(name = "editor.setBrush")]
#[derive(Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EditorSetBrush {
    /// Brush footprint: all tiles within `size - 1` hex steps of the cursor.
    pub size: u32,
    #[serde(default)]
    pub sea_level: Option<SeaLevel>,
    #[serde(default)]
    pub land_form: Option<LandForm>,
    #[serde(default)]
    pub climate: Option<Climate>,
    #[serde(default)]
    pub forest: Option<bool>,
    #[serde(default)]
    pub wetlands: Option<bool>,
}

impl Default for EditorSetBrush {
    fn default() -> Self {
        Self {
            size: 1,
            sea_level: None,
            land_form: None,
            climate: None,
            forest: None,
            wetlands: None,
        }
    }
}

/// Marks the whole map explored for every player (the TS editor "Reveal
/// map"); tiles show up in the fogged, out-of-view style until units see
/// them. No-op for editor-only maps without a simulation.
#[react_message(name = "editor.revealAll")]
pub struct EditorRevealAll {}

/// Render-only fog-of-war switch; the sim's knowledge is untouched.
#[react_message(name = "editor.setFogOfWar")]
#[serde(rename_all = "camelCase")]
pub struct EditorSetFogOfWar {
    pub enabled: bool,
}

/// Single-tile edit from the Tile tab. `None` fields are left unchanged.
#[react_message(name = "editor.updateTile")]
#[serde(rename_all = "camelCase")]
pub struct EditorUpdateTile {
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub sea_level: Option<SeaLevel>,
    #[serde(default)]
    pub land_form: Option<LandForm>,
    #[serde(default)]
    pub climate: Option<Climate>,
    #[serde(default)]
    pub forest: Option<bool>,
    #[serde(default)]
    pub wetlands: Option<bool>,
}

/// Pushed to React when a tile is clicked in Tile mode, and re-sent after
/// every `editor.updateTile` so the panel never drifts from the map.
#[react_event(name = "editor.tileSelected")]
#[serde(rename_all = "camelCase")]
pub struct EditorTileSelected {
    pub x: u32,
    pub y: u32,
    pub sea_level: SeaLevel,
    pub land_form: LandForm,
    pub climate: Climate,
    pub forest: bool,
    pub wetlands: bool,
}
