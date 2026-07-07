use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use data::MapData;

use crate::layout::{HEX_SIZE, SQRT3, map_bounds, tile_center};
use crate::{EditorActive, SimState, WorldMap, WorldPointerBlocked};

/// The camera looking at the world in the primary window, as opposed to
/// auxiliary cameras rendering into textures (e.g. the minimap).
#[derive(Component)]
pub struct MainCamera;

const PAN_SPEED: f32 = 1200.0;
const ZOOM_STEP: f32 = 1.15;
const MIN_SCALE: f32 = 0.3;
/// The startup zoom shows a view roughly this many hexes wide.
const DEFAULT_VIEW_HEXES: f32 = 20.0;

/// Extra zoom-out room past the whole-map fit, for a margin around the edges.
const MAX_ZOOM_OUT_MARGIN: f32 = 1.1;

/// The zoom-out limit: the whole map fits the window (letterboxed in the
/// non-constraining dimension), plus [`MAX_ZOOM_OUT_MARGIN`]. Recomputed from
/// the live window, so resizes are picked up on the next zoom.
fn max_scale(map: &MapData, window: &Window) -> f32 {
    let bounds = map_bounds(map);
    (bounds.width() / window.width()).max(bounds.height() / window.height()) * MAX_ZOOM_OUT_MARGIN
}

/// Spawns the main camera. It exists even with no game running (the UI needs
/// a camera); [`frame_map`] points it at the map once one is created.
pub fn setup(mut commands: Commands) {
    commands.spawn((Camera2d, MainCamera));
}

/// Centers the camera on the freshly created map at the default zoom — on
/// the player's starting unit when a simulation is running, on the map center
/// otherwise (editor-only maps).
pub fn frame_map(
    map: Res<WorldMap>,
    sim: Option<Res<SimState>>,
    window: Single<&Window>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let bounds = map_bounds(&map.0);
    let focus = sim
        .as_ref()
        .and_then(|sim| sim.0.units.first())
        .map(|unit| tile_center(unit.tile.0, unit.tile.1))
        .unwrap_or_else(|| bounds.center());
    let scale = DEFAULT_VIEW_HEXES * SQRT3 * HEX_SIZE / window.width();
    let (center, scale) = dev_view_override().unwrap_or((focus, scale));
    let (mut transform, mut projection) = camera.into_inner();
    if let Projection::Orthographic(orthographic) = &mut *projection {
        orthographic.scale = scale.clamp(MIN_SCALE, max_scale(&map.0, &window));
    }
    transform.translation = center.extend(0.0);
}

/// CIVES_VIEW="x,y,scale" positions the camera at startup — used together
/// with CIVES_SCREENSHOT to inspect map details from the command line.
fn dev_view_override() -> Option<(Vec2, f32)> {
    let value = std::env::var("CIVES_VIEW").ok()?;
    let parts: Vec<f32> = value.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let [x, y, scale] = parts.as_slice() else {
        return None;
    };
    Some((Vec2::new(*x, *y), *scale))
}

pub fn pan_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    camera: Single<(&mut Transform, &Projection), With<MainCamera>>,
) {
    let mut direction = Vec2::ZERO;
    if keys.any_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) {
        direction.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) {
        direction.x += 1.0;
    }
    if keys.any_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) {
        direction.y += 1.0;
    }
    if keys.any_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) {
        direction.y -= 1.0;
    }
    if direction == Vec2::ZERO {
        return;
    }
    let (mut transform, projection) = camera.into_inner();
    let scale = orthographic_scale(projection);
    transform.translation += (direction * PAN_SPEED * scale * time.delta_secs()).extend(0.0);
}

/// Drag-pans the camera. Game mode pans on left drag (TS controls; a
/// drag-free left click is a unit selection, the right button belongs to the
/// path gesture); editor mode pans on right drag instead, since the left
/// button paints. Middle drag always pans.
pub fn pan_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    blocked: Res<WorldPointerBlocked>,
    editor: Res<EditorActive>,
    mut motion: MessageReader<MouseMotion>,
    camera: Single<(&mut Transform, &Projection), With<MainCamera>>,
) {
    let mode_button = if editor.0 { MouseButton::Right } else { MouseButton::Left };
    if blocked.0 || (!buttons.pressed(MouseButton::Middle) && !buttons.pressed(mode_button)) {
        motion.clear();
        return;
    }
    let delta: Vec2 = motion.read().map(|event| event.delta).sum();
    if delta == Vec2::ZERO {
        return;
    }
    let (mut transform, projection) = camera.into_inner();
    let scale = orthographic_scale(projection);
    transform.translation += Vec3::new(-delta.x, delta.y, 0.0) * scale;
}

/// Mouse-wheel zoom pivoting on the cursor: the world point under the cursor
/// stays put (screen center when the cursor is outside the window).
pub fn zoom(
    blocked: Res<WorldPointerBlocked>,
    mut wheel: MessageReader<MouseWheel>,
    map: Res<WorldMap>,
    window: Single<&Window>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    if blocked.0 {
        wheel.clear();
        return;
    }
    let steps: f32 = wheel.read().map(|event| event.y.signum()).sum();
    if steps == 0.0 {
        return;
    }
    let (mut transform, mut projection) = camera.into_inner();
    let Projection::Orthographic(orthographic) = &mut *projection else {
        return;
    };
    let old_scale = orthographic.scale;
    let new_scale = (old_scale * ZOOM_STEP.powf(-steps))
        .clamp(MIN_SCALE, max_scale(&map.0, &window));
    orthographic.scale = new_scale;

    let Some(cursor) = window.cursor_position() else {
        return;
    };
    // Cursor offset from screen center, viewport y-down flipped to world axes.
    // The cursor's world point is `translation.xy + offset * scale`; keep it
    // fixed across the scale change.
    let offset = (cursor - window.size() / 2.0) * Vec2::new(1.0, -1.0);
    transform.translation += (offset * (old_scale - new_scale)).extend(0.0);
}

pub(crate) fn orthographic_scale(projection: &Projection) -> f32 {
    match projection {
        Projection::Orthographic(orthographic) => orthographic.scale,
        _ => 1.0,
    }
}
