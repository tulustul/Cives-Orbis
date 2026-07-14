//! Cursor picking: viewport ray → flatten-aware globe intersection → cell.

use bevy::prelude::*;

use crate::camera::MainCamera;
use crate::globe::GlobeTransform;
use crate::{HoveredCell, WorldMap};

pub fn pick_hovered_cell(
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    transform: Option<Res<GlobeTransform>>,
    map: Res<WorldMap>,
    mut hovered: ResMut<HoveredCell>,
) {
    let (camera, camera_transform) = camera.into_inner();
    let next = window
        .cursor_position()
        .zip(transform.as_deref())
        .and_then(|(cursor, transform)| {
            let ray = camera.viewport_to_world(camera_transform, cursor).ok()?;
            let hint = hovered.0.unwrap_or(data::CellId(0));
            transform.pick_cell(&map.0.grid, ray, hint)
        });
    if hovered.0 != next {
        hovered.0 = next;
    }
}
