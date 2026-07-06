use serde::{Deserialize, Serialize};

use crate::corner::CornerId;

/// Position on another river where a tributary joins: `rivers[river].path[corner]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiverJoin {
    pub river: usize,
    pub corner: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct River {
    /// Corner vertices in flow order, source → end. Always at least 2.
    pub path: Vec<CornerId>,
    /// Accumulated flow at each corner, same length as `path`, non-decreasing.
    pub flow: Vec<u32>,
    /// Set when this river terminates on an earlier river.
    pub joins: Option<RiverJoin>,
    /// Set when this river terminates in a water tile: the terminal corner.
    pub mouth: Option<CornerId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiverData {
    pub rivers: Vec<River>,
}
