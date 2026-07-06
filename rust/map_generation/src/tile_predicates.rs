use data::{Climate, LandForm, SeaLevel, TileData};

const FORESTABLE_CLIMATES: [Climate; 3] = [Climate::Temperate, Climate::Tropical, Climate::Tundra];
const WETLANDS_CLIMATES: [Climate; 2] = [Climate::Temperate, Climate::Tropical];

pub fn is_forestable(tile: &TileData) -> bool {
    tile.sea_level == SeaLevel::None
        && tile.land_form != LandForm::Mountains
        && FORESTABLE_CLIMATES.contains(&tile.climate)
}

pub fn are_wetlands_possible(tile: &TileData) -> bool {
    tile.sea_level == SeaLevel::None
        && tile.land_form == LandForm::Plains
        && !tile.river_parts.is_empty()
        && WETLANDS_CLIMATES.contains(&tile.climate)
}
