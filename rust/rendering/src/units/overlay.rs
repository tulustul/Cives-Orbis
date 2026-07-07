//! Selection ring and planned-path overlay, drawn as immediate-mode gizmos
//! on the main camera. The ring mirrors the TS `selectedUnitDrawer` colors
//! (green while the unit has action points, red when exhausted); the path
//! mirrors `pathDrawer` (grey polyline, a dot at each turn boundary).
//! Turn-number labels are deferred — gizmos have no text (needs `Text2d`).

use bevy::prelude::*;

use crate::layout::{HEX_SIZE, SQRT3, tile_center};
use crate::{PlannedPath, SelectedUnit, SimState};

const LINE_WIDTH_PX: f32 = 3.0;
const SELECTION_RADIUS: f32 = 0.45 * SQRT3 * HEX_SIZE;
const TURN_DOT_RADIUS: f32 = 0.15 * SQRT3 * HEX_SIZE;

const READY_COLOR: Color = Color::srgb_u8(0x33, 0xcc, 0x33);
const EXHAUSTED_COLOR: Color = Color::srgb_u8(0xcc, 0x33, 0x33);
const PATH_COLOR: Color = Color::srgb_u8(0xdd, 0xdd, 0xdd);
const TURN_DOT_COLOR: Color = Color::srgb_u8(0x55, 0x55, 0x99);

/// Gizmos for the unit overlay (default render layer = main camera only).
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct UnitOverlayGizmos;

pub fn configure_overlay_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<UnitOverlayGizmos>();
    config.line.width = LINE_WIDTH_PX;
}

pub fn draw_unit_overlay(
    mut gizmos: Gizmos<UnitOverlayGizmos>,
    selected: Res<SelectedUnit>,
    planned: Res<PlannedPath>,
    sim: Res<SimState>,
) {
    let Some(unit) = selected.0.and_then(|id| sim.0.unit(id)) else {
        return;
    };
    let ring_color = if unit.ap_half_left > 0 { READY_COLOR } else { EXHAUSTED_COLOR };
    gizmos.circle_2d(tile_center(unit.tile.0, unit.tile.1), SELECTION_RADIUS, ring_color);

    let Some(planned) = planned.0.as_ref().filter(|planned| planned.unit == unit.id) else {
        return;
    };
    let mut points = vec![tile_center(unit.tile.0, unit.tile.1)];
    points.extend(
        planned.path.turns.iter().flatten().map(|&(x, y)| tile_center(x, y)),
    );
    gizmos.linestrip_2d(points, PATH_COLOR);
    for turn in &planned.path.turns {
        let &(x, y) = turn.last().expect("path buckets are never empty");
        gizmos.circle_2d(tile_center(x, y), TURN_DOT_RADIUS, TURN_DOT_COLOR);
    }
}
