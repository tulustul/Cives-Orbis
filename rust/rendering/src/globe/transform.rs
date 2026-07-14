//! The sphere→world flatten transform and its exact inverse for picking.
//!
//! Zoomed out the world is the sphere; zoomed in it un-rolls onto the plane
//! tangent at the camera focus via the azimuthal *equidistant* projection
//! (radially isometric: arcs from the focus keep their length, so the map
//! never stretches under the cursor and the projection never diverges).
//! `flatten` lerps between the two — the CPU math here must mirror
//! `globe_position` in `shaders/globe.wgsl` formula-for-formula.

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use data::{CellId, SphereGrid};

use crate::camera::GlobeCamera;

/// Uniform block shared by every world-space material (`GlobeParams` in
/// `globe.wgsl`). Packed into vec4s so CPU and WGSL layouts trivially agree.
#[derive(ShaderType, Debug, Clone, Copy)]
pub struct GlobeShaderParams {
    /// xyz = unit focus direction, w = sphere radius.
    pub focus_radius: Vec4,
    /// xyz = unit east tangent at the focus, w = flatten factor 0..1.
    pub east_flatten: Vec4,
    /// xyz = unit north tangent at the focus.
    pub north: Vec4,
}

/// CPU-side flatten state, rebuilt from the camera every frame.
#[derive(Resource, Debug, Clone, Copy)]
pub struct GlobeTransform {
    pub focus: Vec3,
    pub east: Vec3,
    pub north: Vec3,
    pub radius: f32,
    pub flatten: f32,
}

/// Picking tolerance: accept an inverse solution whose surface point sits
/// within this fraction of a cell spacing from the ray.
const PICK_TOLERANCE_CELLS: f32 = 0.25;
const PICK_ITERATIONS: u32 = 24;

impl GlobeShaderParams {
    /// Unflattened defaults for freshly created materials; `sync_camera`
    /// overwrites them every frame.
    pub fn identity(radius: f32) -> Self {
        Self {
            focus_radius: Vec3::Z.extend(radius),
            east_flatten: Vec3::X.extend(0.0),
            north: Vec3::Y.extend(0.0),
        }
    }
}

impl GlobeTransform {
    pub fn from_camera(camera: &GlobeCamera) -> Self {
        Self {
            focus: camera.orientation * Vec3::Z,
            east: camera.orientation * Vec3::X,
            north: camera.orientation * Vec3::Y,
            radius: camera.radius,
            flatten: camera.flatten(),
        }
    }

    pub fn shader_params(&self) -> GlobeShaderParams {
        GlobeShaderParams {
            focus_radius: self.focus.extend(self.radius),
            east_flatten: self.east.extend(self.flatten),
            north: self.north.extend(0.0),
        }
    }

    /// A point at or above the sphere surface to its rendered world position;
    /// radial height above the sphere becomes height above the plane.
    pub fn globe_to_world(&self, sphere: Vec3) -> Vec3 {
        if self.flatten <= 0.0 {
            return sphere;
        }
        let height = sphere.length();
        let direction = sphere / height;
        let cos_theta = direction.dot(self.focus).clamp(-1.0, 1.0);
        let theta = cos_theta.acos();
        let tangent = (direction - self.focus * cos_theta)
            .try_normalize()
            .unwrap_or(self.east);
        let flat = (self.focus + tangent * theta) * self.radius
            + self.focus * (height - self.radius);
        sphere.lerp(flat, self.flatten)
    }

    /// Inverse of the pure (flatten = 1) projection: a point on the tangent
    /// plane back to a unit sphere direction. `None` past the antipode rim.
    fn unflatten_direction(&self, plane_point: Vec3) -> Option<Vec3> {
        let offset = plane_point - self.focus * self.radius;
        let theta = offset.length() / self.radius;
        if theta >= std::f32::consts::PI {
            return None;
        }
        let tangent = offset.try_normalize().unwrap_or(self.east);
        Some(self.focus * theta.cos() + tangent * theta.sin())
    }

    fn ray_sphere_direction(&self, ray: Ray3d) -> Option<Vec3> {
        let origin = ray.origin;
        let direction = Vec3::from(ray.direction);
        let b = origin.dot(direction);
        let discriminant = b * b - (origin.length_squared() - self.radius * self.radius);
        if discriminant < 0.0 {
            return None;
        }
        let t = -b - discriminant.sqrt();
        if t < 0.0 {
            return None;
        }
        Some((origin + direction * t) / self.radius)
    }

    fn ray_plane_direction(&self, ray: Ray3d) -> Option<Vec3> {
        let direction = Vec3::from(ray.direction);
        let denominator = direction.dot(self.focus);
        if denominator.abs() < 1e-6 {
            return None;
        }
        let t = (self.radius - ray.origin.dot(self.focus)) / denominator;
        if t < 0.0 {
            return None;
        }
        self.unflatten_direction(ray.origin + direction * t)
    }

    /// The sphere direction whose blended surface point the ray hits, if any.
    /// Fixed-point refinement: the equidistant projection is radially
    /// isometric, so pulling the world-space miss back onto the sphere
    /// converges in a few steps at every flatten value.
    pub fn pick_direction(&self, ray: Ray3d) -> Option<Vec3> {
        let ray_direction = Vec3::from(ray.direction);
        let initial = if self.flatten < 0.5 {
            self.ray_sphere_direction(ray)
                .or_else(|| self.ray_plane_direction(ray))
        } else {
            self.ray_plane_direction(ray)
                .or_else(|| self.ray_sphere_direction(ray))
        };
        let mut direction = initial?;
        let mut surface = Vec3::ZERO;
        let mut on_ray = Vec3::ZERO;
        for _ in 0..PICK_ITERATIONS {
            surface = self.globe_to_world(direction * self.radius);
            let along = (surface - ray.origin).dot(ray_direction).max(0.0);
            on_ray = ray.origin + ray_direction * along;
            direction = (direction * self.radius + (on_ray - surface)).normalize();
        }
        let tolerance = PICK_TOLERANCE_CELLS * crate::globe::CELL_SPACING;
        (surface.distance(on_ray) < tolerance).then_some(direction)
    }

    /// The cell under the cursor ray; `hint` seeds the nearest-cell walk
    /// (pass the previous hover for near-O(1) coherence).
    pub fn pick_cell(&self, grid: &SphereGrid, ray: Ray3d, hint: CellId) -> Option<CellId> {
        let direction = self.pick_direction(ray)?;
        Some(grid.nearest_cell_from(hint, direction.to_array()))
    }

    /// Orientation of a ground decal at a surface direction: local Z = the
    /// (flatten-aware) surface normal, local Y = screen-up projected onto the
    /// tangent plane. The CPU mirror of the quads shader's decal frame.
    pub fn surface_frame(&self, direction: Vec3, screen_up: Vec3) -> Quat {
        let normal = direction.lerp(self.focus, self.flatten).normalize();
        let up = (screen_up - normal * screen_up.dot(normal))
            .try_normalize()
            .unwrap_or(self.north);
        let right = up.cross(normal);
        Quat::from_mat3(&Mat3::from_cols(right, up, normal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::globe_radius;

    fn transform(flatten: f32) -> GlobeTransform {
        let focus = Vec3::new(1.0, 2.0, 3.0).normalize();
        let east = focus.cross(Vec3::Y).normalize();
        let north = focus.cross(east);
        GlobeTransform {
            focus,
            east,
            north,
            radius: globe_radius(500),
            flatten,
        }
    }

    #[test]
    fn unflatten_inverts_the_flat_projection() {
        let transform = transform(1.0);
        for i in 0..64 {
            let direction = Vec3::new(
                (i as f32 * 0.37).sin(),
                (i as f32 * 0.73).cos(),
                (i as f32 * 0.19).sin() + 0.3,
            )
            .normalize();
            if direction.dot(transform.focus) < -0.8 {
                continue; // too close to the antipode rim
            }
            let flat = transform.globe_to_world(direction * transform.radius);
            let recovered = transform.unflatten_direction(flat).unwrap();
            assert!(
                recovered.distance(direction) < 1e-4,
                "direction {direction} -> {recovered}"
            );
        }
    }

    #[test]
    fn pick_recovers_front_cap_cells_at_every_flatten() {
        let grid = data::SphereGrid::build(500, 42);
        for flatten in [0.0, 0.25, 0.5, 1.0] {
            let transform = transform(flatten);
            let origin = transform.focus * transform.radius * 2.5
                + transform.east * transform.radius * 0.3;
            let mut tested = 0;
            for cell in grid.cells().step_by(7) {
                let center = Vec3::from(grid.centers[cell.0 as usize]);
                // Only the front cap is unoccluded from the test camera.
                if center.dot(transform.focus) < 0.55 {
                    continue;
                }
                tested += 1;
                let target = transform.globe_to_world(center * transform.radius);
                let ray = Ray3d::new(origin, Dir3::new(target - origin).unwrap());
                assert_eq!(
                    transform.pick_cell(&grid, ray, data::CellId(0)),
                    Some(cell),
                    "flatten {flatten}, cell {cell:?}"
                );
            }
            assert!(tested > 10, "test cap too small at flatten {flatten}");
        }
    }
}
