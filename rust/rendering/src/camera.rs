//! The globe orbit camera: a quaternion orientation re-leveled so screen-up
//! always points at the global north pole (the +Z generation axis), plus a
//! distance from the globe center. Panning keeps the grabbed surface point
//! under the cursor and then snaps up back to north. Zoom will also drive the
//! flatten factor once M4 lands.

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;

use crate::globe::{CELL_SPACING, GlobeShaderParams, globe_radius};
use crate::{EditorActive, SimState, WireframeEnabled, WorldMap, WorldPointerBlocked};

/// The camera looking at the world in the primary window, as opposed to
/// auxiliary cameras rendering into textures (e.g. the minimap).
#[derive(Component)]
pub struct MainCamera;

/// Orbit state, created per map by [`frame_map`], removed by
/// `clear_map_scene`. The camera sits at `orientation * Z * distance`
/// looking at the globe center; `orientation`'s XY are the screen axes and
/// are kept re-leveled so screen-up points at the global north pole.
#[derive(Resource)]
pub struct GlobeCamera {
    pub orientation: Quat,
    /// Distance from the globe center, world units. Eases toward
    /// [`Self::target_distance`] in [`smooth_zoom`].
    pub distance: f32,
    /// Where the wheel put the zoom; `distance` chases it.
    pub target_distance: f32,
    pub radius: f32,
}

impl GlobeCamera {
    /// The unit direction on the sphere the camera looks at.
    pub fn focus(&self) -> Vec3 {
        self.orientation * Vec3::Z
    }

    /// Aims the camera at `focus` with screen-up locked to north. A no-op at
    /// the poles, where north is undefined (keeps the current orientation).
    pub fn aim_north_up(&mut self, focus: Vec3) {
        if let Some(orientation) = north_up_orientation(focus) {
            self.orientation = orientation;
        }
    }

    /// Jumps both the current and target distance — for anything that is not
    /// a user zoom (framing a fresh map, view overrides).
    pub fn snap_distance(&mut self, distance: f32) {
        self.distance = distance;
        self.target_distance = distance;
    }

    /// Zoom-driven flatten factor: 0 (true globe) when zoomed out far enough
    /// to see the ball, 1 (perceptually flat map) at play zooms. Thresholds
    /// are relative to the radius so small planets stay honest spheres.
    pub fn flatten(&self) -> f32 {
        smoothstep(FLATTEN_GLOBE_HEIGHT, FLATTEN_FLAT_HEIGHT, self.height())
    }

    /// Height above the surface, in radii.
    pub fn height(&self) -> f32 {
        (self.distance - self.radius) / self.radius
    }
}

/// Rebuilds the orbit orientation so screen-up points at the global north
/// pole (+Z): local Z = focus, local Y = north tangent, local X = east.
/// `None` exactly at the poles, where the north tangent is undefined.
fn north_up_orientation(focus: Vec3) -> Option<Quat> {
    let z = focus.normalize();
    let north = Vec3::Z - z * z.dot(Vec3::Z);
    if north.length_squared() < 1e-6 {
        return None;
    }
    let y = north.normalize();
    let x = y.cross(z); // right-handed X = Y×Z, unit since y ⟂ z
    Some(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
}

/// Height above the surface (in radii) where the world is fully a globe...
pub const FLATTEN_GLOBE_HEIGHT: f32 = 2.0;
/// ...and where it is fully flat.
pub const FLATTEN_FLAT_HEIGHT: f32 = 0.8;

pub fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const ZOOM_STEP: f32 = 1.15;
/// Time for the eased zoom to cover half the remaining distance to the target.
const ZOOM_HALF_LIFE: f32 = 0.06;
/// Below this fraction of a cell spacing the ease is done — snap and stop.
const ZOOM_EPSILON: f32 = 0.01;
/// Closest approach of the camera to the surface, in cell spacings.
const MIN_SURFACE_DISTANCE_CELLS: f32 = 6.0;
/// Zoom-out limit as a multiple of the radius (globe fits with margin).
const MAX_DISTANCE_FACTOR: f32 = 3.2;

/// Height above the surface (in radii) at full zoom-out — the far end of the
/// band in which the world is a true sphere.
#[cfg(test)]
pub const MAX_HEIGHT: f32 = MAX_DISTANCE_FACTOR - 1.0;
/// The startup zoom shows a view roughly this many cells tall.
const DEFAULT_VIEW_CELLS: f32 = 18.0;
/// Vertical field of view.
const FOV: f32 = std::f32::consts::FRAC_PI_4;

fn min_distance(radius: f32) -> f32 {
    radius + MIN_SURFACE_DISTANCE_CELLS * CELL_SPACING
}

fn max_distance(radius: f32) -> f32 {
    radius * MAX_DISTANCE_FACTOR
}

/// Spawns the main camera. It exists even with no game running (the UI needs
/// a camera); [`frame_map`] points it at the globe once a map is created.
pub fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        MainCamera,
        Projection::Perspective(PerspectiveProjection {
            fov: FOV,
            near: 10.0,
            // Huge globes are ~15k units across; keep everything in range.
            far: 500_000.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, 100_000.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Creates the orbit state for a fresh map: aimed at the player's starting
/// unit (map center otherwise) at a close-up zoom showing a few cells.
pub fn frame_map(mut commands: Commands, map: Res<WorldMap>, sim: Option<Res<SimState>>) {
    let radius = globe_radius(map.0.grid.cell_count);
    let target = sim
        .as_ref()
        .and_then(|sim| sim.0.units.first())
        .map(|unit| Vec3::from(map.0.grid.centers[unit.cell.0 as usize]))
        .unwrap_or(Vec3::Z);
    // Close-up: the view spans about DEFAULT_VIEW_CELLS vertically.
    let surface = DEFAULT_VIEW_CELLS * CELL_SPACING / (2.0 * (FOV / 2.0).tan());
    let distance = (radius + surface).clamp(min_distance(radius), max_distance(radius));
    let target = target.normalize();
    let mut camera = GlobeCamera {
        orientation: north_up_orientation(target)
            .unwrap_or_else(|| Quat::from_rotation_arc(Vec3::Z, target)),
        distance,
        target_distance: distance,
        radius,
    };
    apply_view_override(&mut camera);
    commands.insert_resource(camera);
}

/// CIVES_VIEW="lat,long,height" (degrees, degrees, world units above the
/// surface) positions the camera at startup — used together with
/// CIVES_SCREENSHOT to inspect the globe from the command line.
fn apply_view_override(camera: &mut GlobeCamera) {
    let Ok(value) = std::env::var("CIVES_VIEW") else {
        return;
    };
    let parts: Vec<f32> = value
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    let [latitude, longitude, height] = parts.as_slice() else {
        return;
    };
    let (latitude, longitude) = (latitude.to_radians(), longitude.to_radians());
    let direction = Vec3::new(
        latitude.cos() * longitude.cos(),
        latitude.cos() * longitude.sin(),
        latitude.sin(),
    );
    camera.orientation = north_up_orientation(direction)
        .unwrap_or_else(|| Quat::from_rotation_arc(Vec3::Z, direction));
    camera.snap_distance((camera.radius + height).clamp(
        min_distance(camera.radius),
        max_distance(camera.radius) * 2.0,
    ));
}

/// Every material whose vertex shader routes through `globe_position` and so
/// needs this frame's flatten state. Miss one here and it stays welded to the
/// sphere while the rest of the world unrolls flat.
#[derive(SystemParam)]
pub struct GlobeMaterials<'w> {
    terrain: ResMut<'w, Assets<crate::terrain::TerrainMaterial>>,
    quads: ResMut<'w, Assets<crate::quads::QuadsMaterial>>,
    rivers: ResMut<'w, Assets<crate::rivers::RiverMaterial>>,
    borders: ResMut<'w, Assets<crate::borders::BordersMaterial>>,
    grid: ResMut<'w, Assets<crate::grid::GridMaterial>>,
    atmosphere: ResMut<'w, Assets<crate::atmosphere::AtmosphereMaterial>>,
}

impl GlobeMaterials<'_> {
    fn write(&mut self, params: GlobeShaderParams) {
        for (_, material) in self.terrain.iter_mut() {
            material.globe = params;
        }
        for (_, material) in self.quads.iter_mut() {
            material.globe = params;
        }
        for (_, material) in self.rivers.iter_mut() {
            material.globe = params;
        }
        for (_, material) in self.borders.iter_mut() {
            material.globe = params;
        }
        for (_, material) in self.grid.iter_mut() {
            material.globe = params;
        }
        for (_, material) in self.atmosphere.iter_mut() {
            material.globe = params;
        }
    }
}

/// Writes the orbit state into the camera transform and fans the flatten
/// parameters out to the CPU transform resource and every globe material.
pub fn sync_camera(
    mut commands: Commands,
    globe: Res<GlobeCamera>,
    wireframe: Res<WireframeEnabled>,
    camera: Single<&mut Transform, With<MainCamera>>,
    mut materials: GlobeMaterials,
) {
    let mut transform = camera.into_inner();
    transform.translation = globe.orientation * Vec3::Z * globe.distance;
    transform.rotation = globe.orientation;

    let mut globe_transform = crate::globe::GlobeTransform::from_camera(&globe);
    // Wireframe draws on the true sphere (its pass bypasses the globe vertex
    // shader), so snap the world back to the sphere to keep them aligned.
    if wireframe.0 {
        globe_transform.flatten = 0.0;
    }
    materials.write(globe_transform.shader_params());
    commands.insert_resource(globe_transform);
}

/// Drag-pans by rotating the orbit around the camera-local axes — the
/// grabbed surface point follows the cursor — then re-levels so screen-up
/// snaps back to north. Game mode pans on left drag, editor mode on right
/// drag (left paints), middle always pans.
pub fn pan_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    blocked: Res<WorldPointerBlocked>,
    editor: Res<EditorActive>,
    window: Single<&Window>,
    mut motion: MessageReader<MouseMotion>,
    globe: Option<ResMut<GlobeCamera>>,
) {
    let Some(mut globe) = globe else {
        motion.clear();
        return;
    };
    let mode_button = if editor.0 { MouseButton::Right } else { MouseButton::Left };
    if blocked.0 || (!buttons.pressed(MouseButton::Middle) && !buttons.pressed(mode_button)) {
        motion.clear();
        return;
    }
    let delta: Vec2 = motion.read().map(|event| event.delta).sum();
    if delta == Vec2::ZERO {
        return;
    }
    // World units per pixel at the surface below the camera, converted to
    // radians of orbit.
    let world_per_pixel =
        2.0 * (globe.distance - globe.radius).max(1.0) * (FOV / 2.0).tan() / window.height();
    let angle = delta * world_per_pixel / globe.radius;
    let composed = (globe.orientation
        * Quat::from_rotation_y(-angle.x)
        * Quat::from_rotation_x(-angle.y))
    .normalize();
    // Keep the grabbed point under the cursor, then re-level up to north;
    // at a pole (north undefined) leave the composed orientation, which
    // self-corrects on the next frame.
    globe.orientation = north_up_orientation(composed * Vec3::Z).unwrap_or(composed);
}

/// Mouse-wheel zoom toward/away from the surface. Moves the target only; the
/// camera itself catches up in [`smooth_zoom`].
pub fn zoom(
    blocked: Res<WorldPointerBlocked>,
    mut wheel: MessageReader<MouseWheel>,
    globe: Option<ResMut<GlobeCamera>>,
) {
    let Some(mut globe) = globe else {
        wheel.clear();
        return;
    };
    if blocked.0 {
        wheel.clear();
        return;
    }
    let steps: f32 = wheel.read().map(|event| event.y.signum()).sum();
    if steps == 0.0 {
        return;
    }
    // Steps compound off the target, so a fast scroll burst zooms as far as
    // the same burst would with no smoothing at all.
    let above = globe.target_distance - globe.radius;
    let new_above = above * ZOOM_STEP.powf(-steps);
    globe.target_distance = (globe.radius + new_above)
        .clamp(min_distance(globe.radius), max_distance(globe.radius));
}

/// Eases the camera distance toward the zoom target with a frame-rate
/// independent exponential decay.
pub fn smooth_zoom(time: Res<Time>, globe: Option<ResMut<GlobeCamera>>) {
    let Some(mut globe) = globe else {
        return;
    };
    let remaining = globe.target_distance - globe.distance;
    if remaining == 0.0 {
        return;
    }
    if remaining.abs() < ZOOM_EPSILON * CELL_SPACING {
        globe.distance = globe.target_distance;
        return;
    }
    let decay = (-time.delta_secs() * std::f32::consts::LN_2 / ZOOM_HALF_LIFE).exp();
    globe.distance = globe.target_distance - remaining * decay;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_up_points_screen_up_at_north() {
        let focus = Vec3::new(1.0, 1.0, 1.0).normalize();
        let orientation = north_up_orientation(focus).expect("non-polar focus");
        // Camera looks at the focus direction.
        assert!((orientation * Vec3::Z).dot(focus) > 0.9999);
        // Screen-up matches the north tangent at that focus.
        let north = (Vec3::Z - focus * focus.dot(Vec3::Z)).normalize();
        assert!((orientation * Vec3::Y).dot(north) > 0.9999);
    }

    #[test]
    fn north_up_is_none_at_pole() {
        assert!(north_up_orientation(Vec3::Z).is_none());
        assert!(north_up_orientation(-Vec3::Z).is_none());
    }
}
