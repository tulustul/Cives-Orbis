//! Selection ring and planned-path overlay, drawn as immediate-mode gizmos
//! at flatten-aware world positions. The ring mirrors the TS
//! `selectedUnitDrawer` colors (green while the unit has action points, red
//! when exhausted); the path mirrors `pathDrawer` (grey polyline, a dot at
//! each turn boundary).

use bevy::prelude::*;
use data::CellId;

use crate::globe::{CELL_SPACING, GlobeTransform, globe_radius};
use crate::{GlobeCamera, PlannedPath, SelectedUnit, SimState, WorldMap};

const LINE_WIDTH_PX: f32 = 3.0;
const SELECTION_RADIUS: f32 = 0.45 * CELL_SPACING;
const TURN_DOT_RADIUS: f32 = 0.15 * CELL_SPACING;
/// Overlay floats above units.
const OVERLAY_LIFT: f32 = 8.0;
/// Path polyline subdivisions between neighbouring cells.
const PATH_STEPS: usize = 4;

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
    map: Res<WorldMap>,
    sim: Res<SimState>,
    camera: Res<GlobeCamera>,
    transform: Res<GlobeTransform>,
) {
    let Some(unit) = selected.0.and_then(|id| sim.0.unit(id)) else {
        return;
    };
    let radius = globe_radius(map.0.grid.cell_count) + OVERLAY_LIFT;
    let anchor = |cell: CellId| -> Vec3 {
        transform.globe_to_world(Vec3::from(map.0.grid.centers[cell.0 as usize]) * radius)
    };

    let screen_up = camera.orientation * Vec3::Y;
    let frame = |cell: CellId| {
        transform.surface_frame(Vec3::from(map.0.grid.centers[cell.0 as usize]), screen_up)
    };
    let ring_color = if unit.ap_half_left > 0 { READY_COLOR } else { EXHAUSTED_COLOR };
    gizmos.circle(
        Isometry3d::new(anchor(unit.cell), frame(unit.cell)),
        SELECTION_RADIUS,
        ring_color,
    );

    let Some(planned) = planned.0.as_ref().filter(|planned| planned.unit == unit.id) else {
        return;
    };
    // Slerp between consecutive cells so the line hugs the (possibly bent)
    // surface.
    let cells: Vec<CellId> = std::iter::once(unit.cell)
        .chain(planned.path.turns.iter().flatten().copied())
        .collect();
    let mut points = Vec::with_capacity((cells.len() - 1) * PATH_STEPS + 1);
    points.push(anchor(cells[0]));
    for pair in cells.windows(2) {
        let from = Vec3::from(map.0.grid.centers[pair[0].0 as usize]);
        let to = Vec3::from(map.0.grid.centers[pair[1].0 as usize]);
        for step in 1..=PATH_STEPS {
            let t = step as f32 / PATH_STEPS as f32;
            let direction = from.lerp(to, t).normalize();
            points.push(transform.globe_to_world(direction * radius));
        }
    }
    gizmos.linestrip(points, PATH_COLOR);
    for turn in &planned.path.turns {
        let &cell = turn.last().expect("path buckets are never empty");
        gizmos.circle(
            Isometry3d::new(anchor(cell), frame(cell)),
            TURN_DOT_RADIUS,
            TURN_DOT_COLOR,
        );
    }
}
