//! Per-cell terrain state and its enums (shared with the React UI via ts-rs).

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

/// Terrain of one cell. Rivers live on grid edges (`MapData::river_edges`),
/// not on cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileData {
    pub climate: Climate,
    pub land_form: LandForm,
    pub sea_level: SeaLevel,
    pub forest: bool,
    pub wetlands: bool,
}

impl Default for TileData {
    fn default() -> Self {
        Self {
            climate: Climate::Temperate,
            land_form: LandForm::Plains,
            sea_level: SeaLevel::Deep,
            forest: false,
            wetlands: false,
        }
    }
}
