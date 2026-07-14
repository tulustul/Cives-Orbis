//! Unit selection and movement, mirroring the TS `controls.ts` gestures:
//! a drag-free left click selects the unit on the clicked cell (empty cell
//! deselects; left-drag pans the camera instead), holding the right button
//! previews a path to the hovered cell — retargeting live — and releasing it
//! executes the move as far as action points allow.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use rendering::{HoveredCell, PlannedPath, PlannedPathData, SelectedUnit, SimState, WorldMap,
    WorldPointerBlocked};

use crate::editor::EditorState;

/// Accumulated motion beyond this many pixels turns a left press into a
/// camera pan instead of a click (TS cancels on any movement; a small
/// threshold is friendlier to real mice).
const CLICK_DRAG_THRESHOLD_PX: f32 = 4.0;

/// Selects the first unit on a drag-free left-clicked cell; a cell without
/// units — or the selected unit's own cell — deselects.
#[allow(clippy::too_many_arguments)]
pub fn select_unit(
    buttons: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<MouseMotion>,
    editor: Res<EditorState>,
    blocked: Res<WorldPointerBlocked>,
    hovered: Res<HoveredCell>,
    sim: Res<SimState>,
    mut selected: ResMut<SelectedUnit>,
    mut planned: ResMut<PlannedPath>,
    mut dragged: Local<f32>,
) {
    if buttons.just_pressed(MouseButton::Left) {
        *dragged = 0.0;
    }
    if buttons.pressed(MouseButton::Left) {
        *dragged += motion.read().map(|event| event.delta.length()).sum::<f32>();
    }
    if editor.enabled
        || blocked.0
        || !buttons.just_released(MouseButton::Left)
        || *dragged >= CLICK_DRAG_THRESHOLD_PX
    {
        return;
    }
    let clicked_unit = hovered.0.and_then(|cell| {
        sim.0.units.iter().find(|unit| unit.cell == cell)
    });
    let previous = selected.0;
    selected.0 = match clicked_unit {
        Some(unit) if Some(unit.id) != previous => Some(unit.id),
        _ => None,
    };
    if selected.0 != previous {
        planned.0 = None;
    }
}

/// While the right button is held with a unit selected, keeps a path preview
/// to the hovered cell, recomputing only when the target changes.
#[allow(clippy::too_many_arguments)]
pub fn plan_path(
    buttons: Res<ButtonInput<MouseButton>>,
    editor: Res<EditorState>,
    blocked: Res<WorldPointerBlocked>,
    hovered: Res<HoveredCell>,
    map: Res<WorldMap>,
    sim: Res<SimState>,
    selected: Res<SelectedUnit>,
    mut planned: ResMut<PlannedPath>,
) {
    if editor.enabled || !buttons.pressed(MouseButton::Right) {
        return;
    }
    if blocked.0 && buttons.just_pressed(MouseButton::Right) {
        // A drag that starts on UI never previews; one that wanders onto UI
        // keeps its last preview.
        return;
    }
    let (Some(unit), Some(dest)) = (selected.0.and_then(|id| sim.0.unit(id)), hovered.0) else {
        return;
    };
    if planned.0.as_ref().is_some_and(|planned| planned.dest == dest) {
        return;
    }
    planned.0 = sim::find_path(&map.0, unit, dest)
        .map(|path| PlannedPathData { unit: unit.id, dest, path });
}

/// Releasing the right button executes the previewed move.
pub fn execute_move(
    buttons: Res<ButtonInput<MouseButton>>,
    editor: Res<EditorState>,
    map: Res<WorldMap>,
    mut sim: ResMut<SimState>,
    mut planned: ResMut<PlannedPath>,
) {
    if editor.enabled || !buttons.just_released(MouseButton::Right) {
        return;
    }
    let Some(data) = planned.0.take() else {
        return;
    };
    if let Some(unit) = sim.0.unit_mut(data.unit) {
        unit.path = Some(data.path);
    }
    sim.0.move_along_path(data.unit, &map.0);
}
