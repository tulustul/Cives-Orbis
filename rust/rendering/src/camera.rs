use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;

use crate::layout::map_bounds;
use crate::{WorldMap, WorldPointerBlocked};

/// The camera looking at the world in the primary window, as opposed to
/// auxiliary cameras rendering into textures (e.g. the minimap).
#[derive(Component)]
pub struct MainCamera;

const PAN_SPEED: f32 = 1200.0;
const ZOOM_STEP: f32 = 1.15;
const MIN_SCALE: f32 = 0.3;
const MAX_SCALE: f32 = 25.0;
const INITIAL_VIEW_FRACTION: f32 = 0.9;

pub fn setup(mut commands: Commands, map: Res<WorldMap>, window: Single<&Window>) {
    let bounds = map_bounds(&map.0);
    let scale = (bounds.width() / window.width())
        .max(bounds.height() / window.height())
        * INITIAL_VIEW_FRACTION;
    let (center, scale) = dev_view_override().unwrap_or((bounds.center(), scale));
    commands.spawn((
        Camera2d,
        MainCamera,
        Projection::Orthographic(OrthographicProjection {
            scale: scale.clamp(MIN_SCALE, MAX_SCALE),
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_translation(center.extend(0.0)),
    ));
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

pub fn pan_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    blocked: Res<WorldPointerBlocked>,
    mut motion: MessageReader<MouseMotion>,
    camera: Single<(&mut Transform, &Projection), With<MainCamera>>,
) {
    if blocked.0 || (!buttons.pressed(MouseButton::Middle) && !buttons.pressed(MouseButton::Right))
    {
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

pub fn zoom(
    blocked: Res<WorldPointerBlocked>,
    mut wheel: MessageReader<MouseWheel>,
    camera: Single<&mut Projection, With<MainCamera>>,
) {
    if blocked.0 {
        wheel.clear();
        return;
    }
    let steps: f32 = wheel.read().map(|event| event.y.signum()).sum();
    if steps == 0.0 {
        return;
    }
    let mut projection = camera.into_inner();
    let Projection::Orthographic(orthographic) = &mut *projection else {
        return;
    };
    orthographic.scale =
        (orthographic.scale * ZOOM_STEP.powf(-steps)).clamp(MIN_SCALE, MAX_SCALE);
}

fn orthographic_scale(projection: &Projection) -> f32 {
    match projection {
        Projection::Orthographic(orthographic) => orthographic.scale,
        _ => 1.0,
    }
}
