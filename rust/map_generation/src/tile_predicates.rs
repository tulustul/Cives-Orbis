//! Shared predicates deciding where vegetation can exist; used by generation
//! and by the map editor.

use data::{Climate, LandForm, SeaLevel, TileData};

const FORESTABLE_CLIMATES: [Climate; 3] = [Climate::Temperate, Climate::Tropical, Climate::Tundra];
const WETLANDS_CLIMATES: [Climate; 2] = [Climate::Temperate, Climate::Tropical];

pub fn is_forestable(tile: &TileData) -> bool {
    tile.sea_level == SeaLevel::None
        && tile.land_form != LandForm::Mountains
        && FORESTABLE_CLIMATES.contains(&tile.climate)
}

/// Wetlands need flat, warm land with a river on one of the cell's edges
/// (`touches_river` — see `MapData::cell_touches_river`).
pub fn are_wetlands_possible(tile: &TileData, touches_river: bool) -> bool {
    tile.sea_level == SeaLevel::None
        && tile.land_form == LandForm::Plains
        && touches_river
        && WETLANDS_CLIMATES.contains(&tile.climate)
}
