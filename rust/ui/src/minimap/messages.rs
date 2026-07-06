//! Typed React channel payloads for the minimap.

use bevy_react::{react_message, react_request};
use serde::Serialize;
use ts_rs::TS;

/// Recenter the main camera on a point of the minimap. Coordinates are
/// normalized 0..1 within the portal (y down); drags may leave the element,
/// so the handler clamps.
#[react_message(name = "minimap.pan")]
#[serde(rename_all = "camelCase")]
pub struct MinimapPan {
    pub x: f32,
    pub y: f32,
}

/// React asks for the minimap's static shape on mount, to size the portal to
/// the map's aspect. A request (not an event) so startup ordering can't drop it.
#[react_request(name = "minimap.getInfo", response = MinimapInfo)]
pub struct MinimapGetInfo;

/// Reply to [`MinimapGetInfo`]: the map's world-bounds width / height.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MinimapInfo {
    pub aspect: f32,
}
