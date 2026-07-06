//! Mouse picking: tracks which map tile is under the cursor.

use bevy::prelude::*;

use crate::camera::MainCamera;
use crate::layout::world_to_tile;
use crate::{HoveredTile, WorldMap};

pub fn pick_hovered_tile(
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    map: Res<WorldMap>,
    mut hovered: ResMut<HoveredTile>,
) {
    let (camera, camera_transform) = *camera;
    let tile = window
        .cursor_position()
        .and_then(|position| camera.viewport_to_world_2d(camera_transform, position).ok())
        .and_then(|world| world_to_tile(&map.0, world));
    if hovered.0 != tile {
        hovered.0 = tile;
    }
}
