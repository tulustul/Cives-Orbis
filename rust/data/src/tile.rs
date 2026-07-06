use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum Climate {
    Tropical,
    Savanna,
    Desert,
    Temperate,
    Tundra,
    Arctic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum LandForm {
    Plains,
    Hills,
    Mountains,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum SeaLevel {
    None,
    Shallow,
    Deep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TileDirection {
    NW,
    NE,
    E,
    SE,
    SW,
    W,
}

impl TileDirection {
    pub const ALL: [TileDirection; 6] = [
        TileDirection::NW,
        TileDirection::NE,
        TileDirection::E,
        TileDirection::SE,
        TileDirection::SW,
        TileDirection::W,
    ];

    pub fn opposite(self) -> Self {
        match self {
            TileDirection::NW => TileDirection::SE,
            TileDirection::NE => TileDirection::SW,
            TileDirection::E => TileDirection::W,
            TileDirection::SE => TileDirection::NW,
            TileDirection::SW => TileDirection::NE,
            TileDirection::W => TileDirection::E,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileData {
    pub climate: Climate,
    pub land_form: LandForm,
    pub sea_level: SeaLevel,
    pub forest: bool,
    pub wetlands: bool,
    pub river_parts: Vec<TileDirection>,
}

impl Default for TileData {
    fn default() -> Self {
        Self {
            climate: Climate::Temperate,
            land_form: LandForm::Plains,
            sea_level: SeaLevel::Deep,
            forest: false,
            wetlands: false,
            river_parts: Vec::new(),
        }
    }
}
