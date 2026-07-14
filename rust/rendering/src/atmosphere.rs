//! Atmosphere: a shell of air around the globe, bent through the globe
//! flatten transform like every other world material. The haze a fragment
//! shows is the air its view ray actually crosses — `atmosphere.wgsl`
//! raymarches an exponential density profile between the surface and the top
//! of the shell — which is thick at the limb (long grazing chords through
//! dense air), thin at the disc center (one short vertical crossing), and
//! falls to nothing at the top of the atmosphere, so the planet dissolves
//! into space rather than being cut out of it.
//!
//! Strength is `1 - flatten`: the effect emerges exactly as the world curves
//! into a ball and is gone entirely on the flat map.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Mesh, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::camera::{GlobeCamera, smoothstep};
use crate::globe::{GlobeShaderParams, GlobeTransform, globe_radius};
use crate::{MapScoped, WorldMap};

/// Top of the atmosphere, as a multiple of the globe radius. The air is
/// `exp(-7)` of sea level up here, i.e. nothing — which is what lets the
/// planet dissolve into space instead of ending at the shell's silhouette.
/// It only needs to clear the density profile below it, so a thin profile
/// wants a low shell: any more is transparent pixels shaded for nothing.
const SHELL_RADIUS_FACTOR: f32 = 1.045;

/// The mesh is an *inscribed* polyhedron, so its facets sit inside the sphere
/// they approximate. Building it a touch larger keeps the geometry clear of
/// the analytic top of the atmosphere — otherwise the facets would clip the
/// last of the air and put a faint hard edge back at the mesh rim.
const MESH_MARGIN: f32 = 1.005;

/// Icosphere subdivisions: ~10k vertices with ~2° edges, so the per-triangle
/// linearization of the nonlinear unroll stays far below a world unit.
const SHELL_SUBDIVISIONS: u32 = 31;

/// rgb = haze tint, a = overall opacity scale.
const ATMOSPHERE_TINT: Vec4 = Vec4::new(0.38, 0.58, 1.0, 0.8);

/// Both profile knobs are fractions of the globe radius, which makes the
/// optical depth — and so the whole look — independent of world size.
///
/// With scale height `H = f·R` and density `k = D/R`, the vertical depth
/// through the disc center is `k·H = D·f` and the grazing limb chord's is
/// `≈ 2D·√(2f)`: both are pure numbers, with no `R` left in them. So `f`
/// alone sets the limb-to-center contrast (lower = haze pushed harder onto
/// the limb) and `D` alone sets the overall strength.
const SCALE_HEIGHT_FRACTION: f32 = 0.006;
const OPTICAL_DENSITY: f32 = 7.0;

/// Transparent-phase sort bias. The haze must composite over the other
/// origin-anchored transparents (rivers, borders), whose sort keys otherwise
/// tie with the shell's; Bevy adds the bias to the view distance and sorts
/// ascending, so a large positive bias draws last — on top.
const SORT_ON_TOP_BIAS: f32 = 10_000.0;

/// Flatten value at which the haze is fully gone.
///
/// The shader takes the ray's impact parameter from the *deformed* frame, so
/// the limb stays welded to the rendered silhouette however far the world has
/// unrolled — there is no drifting ring to hide, and the haze can therefore
/// live almost the whole way down the transition. What it cannot do is
/// survive the flat map, where a sphere of air means nothing at all: it fades
/// out over the last stretch of the unroll instead of popping.
const FLATTEN_LIMIT: f32 = 0.9;

/// CPU mirror of the shader's strength term (atmosphere.wgsl): fully in on
/// the formed globe, gone once the world has bent past [`FLATTEN_LIMIT`].
pub fn strength(flatten: f32) -> f32 {
    1.0 - smoothstep(0.0, FLATTEN_LIMIT, flatten)
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct AtmosphereParams {
    /// rgb = haze tint, a = overall opacity scale.
    pub tint: Vec4,
    pub outer_radius: f32,
    /// Optical depth per world unit of sea-level air.
    pub density: f32,
    /// Altitude over which the air thins by 1/e.
    pub scale_height: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct AtmosphereMaterial {
    #[uniform(0)]
    pub params: AtmosphereParams,
    /// Flatten state, rewritten every frame by `camera::sync_camera`.
    #[uniform(1)]
    pub globe: GlobeShaderParams,
}

impl Material for AtmosphereMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/atmosphere.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/atmosphere.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        SORT_ON_TOP_BIAS
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        // Default back-face culling stands: the front of the shell is the
        // haze layer, and its silhouette reads as the bright limb line.
        Ok(())
    }
}

/// The shell entity, for the visibility gate.
#[derive(Component)]
pub struct AtmosphereShell;

/// Spawns the shell for this map's globe. Chained after `camera::frame_map`,
/// so `GlobeCamera` exists and the first frame already carries the correct
/// flatten — a map framed at play zoom must not flash an atmosphere.
pub fn spawn_atmosphere(
    mut commands: Commands,
    map: Res<WorldMap>,
    globe: Res<GlobeCamera>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AtmosphereMaterial>>,
) {
    let radius = globe_radius(map.0.grid.cell_count);
    let outer_radius = radius * SHELL_RADIUS_FACTOR;
    let mesh = Sphere::new(outer_radius * MESH_MARGIN)
        .mesh()
        .ico(SHELL_SUBDIVISIONS)
        .expect("SHELL_SUBDIVISIONS is far below Bevy's limit");
    commands.spawn((
        MapScoped,
        AtmosphereShell,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(AtmosphereMaterial {
            params: AtmosphereParams {
                tint: ATMOSPHERE_TINT,
                outer_radius,
                density: OPTICAL_DENSITY / radius,
                scale_height: SCALE_HEIGHT_FRACTION * radius,
            },
            // The planet radius is not passed: the shader reads it from the
            // globe params, which `sync_camera` already keeps current.
            globe: GlobeTransform::from_camera(&globe).shader_params(),
        })),
        shell_visibility(&globe),
        // The flattened shell leaves the mesh's spherical AABB.
        NoFrustumCulling,
    ));
}

fn shell_visibility(globe: &GlobeCamera) -> Visibility {
    if strength(globe.flatten()) > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Hides the shell while the map is flat: at play zoom it would otherwise
/// alpha-blend a zero-alpha full-screen layer every frame for nothing.
pub fn sync_visibility(
    globe: Res<GlobeCamera>,
    shell: Single<&mut Visibility, With<AtmosphereShell>>,
) {
    *shell.into_inner() = shell_visibility(&globe);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{FLATTEN_FLAT_HEIGHT, FLATTEN_GLOBE_HEIGHT, MAX_HEIGHT};
    use crate::globe::CELL_SPACING;

    fn camera_at(height: f32, radius: f32) -> GlobeCamera {
        GlobeCamera {
            orientation: Quat::IDENTITY,
            distance: radius * (1.0 + height),
            target_distance: radius * (1.0 + height),
            radius,
        }
    }

    /// Nothing while the map is perceptually flat.
    #[test]
    fn absent_while_flat() {
        for step in 0..=16 {
            let height = step as f32 * 0.05;
            let camera = camera_at(height, 5000.0);
            assert_eq!(
                strength(camera.flatten()),
                0.0,
                "atmosphere leaked onto the flat map at height {height} radii"
            );
        }
    }

    /// Grows with curvature, and is already there before the globe has
    /// finished forming (which happens at [`FLATTEN_GLOBE_HEIGHT`]) — the
    /// point of tying it to `flatten` rather than to the finished sphere.
    #[test]
    fn grows_with_curvature() {
        let partway = strength(camera_at(1.8, 5000.0).flatten());
        assert!(partway > 0.0 && partway < 1.0, "no fade-in band: {partway}");
        let mut previous = 0.0;
        for step in 16..=40 {
            let height = step as f32 * 0.05;
            let value = strength(camera_at(height, 5000.0).flatten());
            assert!(
                value >= previous,
                "strength dipped at height {height} radii ({previous} -> {value})"
            );
            previous = value;
        }
    }

    /// A ball of air around a map that is no longer a ball means nothing, so
    /// the haze is gone before the unroll finishes rather than popping out at
    /// the end of it.
    #[test]
    fn gone_before_the_map_is_flat() {
        const { assert!(FLATTEN_LIMIT < 1.0) };
        for step in 0..=10 {
            let flatten = FLATTEN_LIMIT + step as f32 * (1.0 - FLATTEN_LIMIT) / 10.0;
            assert_eq!(strength(flatten), 0.0, "haze survived at flatten {flatten}");
        }
    }

    /// Full once the globe has formed, and it stays full to max zoom-out.
    #[test]
    fn full_from_globe_formation_to_max_zoom() {
        assert_eq!(
            strength(camera_at(FLATTEN_GLOBE_HEIGHT, 5000.0).flatten()),
            1.0
        );
        assert_eq!(strength(camera_at(MAX_HEIGHT, 5000.0).flatten()), 1.0);
    }

    /// The shell must clear every decal protruding above the terrain on the
    /// smallest supported world — the worst case is a ridge quad, a tangent
    /// square whose corners rise off the sphere, plus its normal lift.
    #[test]
    fn shell_clears_surface_decor() {
        let radius = globe_radius(1_000);
        let lift = radius * (SHELL_RADIUS_FACTOR - 1.0);
        let half_diagonal = 1.5 * CELL_SPACING * 1.2 * std::f32::consts::SQRT_2 / 2.0;
        let ridge_excess = half_diagonal * half_diagonal / (2.0 * radius) + 1.5;
        assert!(
            lift > ridge_excess,
            "shell {lift} under ridge decals {ridge_excess}"
        );
    }

    /// The march assumes the camera is above the air. It always is by the
    /// time the shell is visible at all: the haze is gone below
    /// [`FLATTEN_FLAT_HEIGHT`] radii and the shell tops out far under that.
    #[test]
    fn shell_is_hidden_before_the_camera_can_enter_it() {
        let shell_top = SHELL_RADIUS_FACTOR - 1.0;
        assert!(shell_top < FLATTEN_FLAT_HEIGHT);
        assert_eq!(strength(camera_at(shell_top, 5000.0).flatten()), 0.0);
    }

    /// The shader's optical depth integral: the air a ray crosses on its way
    /// to the surface, or straight through when it misses the planet.
    /// `impact` is the ray's closest approach to the globe center.
    fn optical_depth(impact: f32, radius: f32) -> f32 {
        const STEPS: i32 = 256;
        let outer = radius * SHELL_RADIUS_FACTOR;
        let density = OPTICAL_DENSITY / radius;
        let scale_height = SCALE_HEIGHT_FRACTION * radius;
        // Along the ray, distance from the closest-approach point.
        let far = (outer * outer - impact * impact).max(0.0).sqrt();
        let near = if impact < radius {
            // Stopped by the ground.
            (radius * radius - impact * impact).max(0.0).sqrt()
        } else {
            // Misses: the far side of the air counts too.
            -far
        };
        let step = (far - near) / STEPS as f32;
        let mut depth = 0.0;
        for i in 0..STEPS {
            let along = near + (i as f32 + 0.5) * step;
            let altitude = (impact * impact + along * along).sqrt() - radius;
            depth += (-altitude.max(0.0) / scale_height).exp() * step;
        }
        depth * density
    }

    /// The whole point of the raymarch: the haze thins out to nothing at the
    /// top of the atmosphere, so there is no edge for space to butt against.
    /// (A fresnel rim did the opposite — it peaked at the silhouette.)
    #[test]
    fn haze_fades_to_nothing_at_the_top_of_the_atmosphere() {
        let radius = 5000.0;
        let outer = radius * SHELL_RADIUS_FACTOR;
        let samples: Vec<f32> = (0..=64)
            .map(|step| {
                let impact = radius + (outer - radius) * step as f32 / 64.0;
                optical_depth(impact, radius)
            })
            .collect();
        for pair in samples.windows(2) {
            assert!(pair[1] < pair[0], "haze thickened going up: {pair:?}");
        }
        let top = samples.last().unwrap();
        assert!(
            *top < 0.01,
            "haze still visible at the top of the air: {top}"
        );
    }

    /// Density and scale height are fractions of the radius precisely so the
    /// planet's size cannot change how hazy it looks.
    #[test]
    fn haze_is_the_same_on_every_world_size() {
        let reference = globe_radius(5_000);
        for cells in [1_000, 25_000, 100_000] {
            let radius = globe_radius(cells);
            for fraction in [0.0, 0.5, 0.9, 1.0] {
                let at = |radius: f32| {
                    optical_depth(
                        radius * (1.0 + fraction * (SHELL_RADIUS_FACTOR - 1.0)),
                        radius,
                    )
                };
                let (expected, actual) = (at(reference), at(radius));
                assert!(
                    (expected - actual).abs() < 0.01,
                    "{cells} cells hazes differently at {fraction} of the shell: \
                     {actual} vs {expected}"
                );
            }
        }
    }
}
