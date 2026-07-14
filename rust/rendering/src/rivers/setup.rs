//! River ribbon meshes: each river's corner path (plus a widening delta at
//! sea mouths) becomes a Catmull-Rom-smoothed triangle strip hugging the
//! sphere, lifted slightly above the terrain.

use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::math::cubic_splines::CubicCardinalSpline;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use data::{CornerId, MapData, River, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::globe::{ATTRIBUTE_ANCHOR_CELL, CELL_SPACING, GlobeShaderParams, globe_radius};
use crate::rivers::{RiverMaterial, RiverParams};
use crate::terrain::TerrainCellData;
use crate::{MapScoped, WorldMap};

const BASE_WIDTH: f32 = 16.0;
const WIDTH_PER_FLOW: f32 = 12.0;
const SAMPLES_PER_SEGMENT: usize = 8;
const CORNER_JITTER: f32 = 0.00 * CELL_SPACING;
/// World length one repeat of the water texture covers along the flow.
const RIVER_TEX_LEN: f32 = 220.0;
const SCROLL_SPEED: f32 = 0.1;
const RIVER_TINT: Vec4 = Vec4::new(0.55, 0.75, 0.95, 1.0);
/// How far past the mouth corner the delta reaches into the water cell.
const DELTA_REACH: f32 = 0.7 * CELL_SPACING;
const DELTA_SEGMENTS: usize = 2;
const DELTA_WIDEN: f32 = 6.4;
/// Ribbons float this far above the terrain surface.
const SURFACE_LIFT: f32 = 3.0;

pub fn spawn_rivers(
    mut commands: Commands,
    map: Res<WorldMap>,
    asset_server: Res<AssetServer>,
    cell_data: Res<TerrainCellData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RiverMaterial>>,
) {
    // The water texture tiles along the flow, so it needs a repeating sampler.
    let water = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..default()
            });
        })
        .load("textures/terrain/water.ktx2");
    let radius = globe_radius(map.0.grid.cell_count);
    let material = materials.add(RiverMaterial {
        params: RiverParams {
            tint: RIVER_TINT,
            scroll_speed: SCROLL_SPEED,
        },
        water_texture: water,
        globe: GlobeShaderParams::identity(radius),
        cell_data: cell_data.0.clone(),
    });
    for river in &map.0.rivers.rivers {
        commands.spawn((
            MapScoped,
            Mesh3d(meshes.add(build_river_mesh(river, &map.0, radius))),
            MeshMaterial3d(material.clone()),
            NoFrustumCulling,
        ));
    }
}

/// World position of a river corner: the grid corner pushed by a stable
/// per-corner tangent jitter.
pub(crate) fn corner_position(map: &MapData, corner: CornerId, radius: f32) -> Vec3 {
    let direction = Vec3::from(map.grid.corners[corner.0 as usize]);
    let mut hasher = DefaultHasher::new();
    corner.hash(&mut hasher);
    let mut rng = Pcg64Mcg::seed_from_u64(hasher.finish());
    let angle = rng.random::<f32>() * std::f32::consts::TAU;
    let jitter_radius = rng.random::<f32>() * CORNER_JITTER;
    let east = direction.cross(Vec3::Z).normalize_or(Vec3::X);
    let north = direction.cross(east);
    let offset = (east * angle.cos() + north * angle.sin()) * jitter_radius / radius;
    (direction + offset).normalize() * radius
}

fn flow_at(river: &River, t: f32) -> f32 {
    let last = river.flow.len() - 1;
    let index = (t.floor() as usize).min(last.saturating_sub(1));
    let frac = t - index as f32;
    let from = river.flow[index] as f32;
    let to = river.flow[(index + 1).min(last)] as f32;
    from + (to - from) * frac.clamp(0.0, 1.0)
}

fn river_width(flow: f32) -> f32 {
    BASE_WIDTH + WIDTH_PER_FLOW * flow.sqrt()
}

const SOURCE_TAPER: f32 = 0.3;
const DRY_END_TAPER: f32 = 0.1;

/// Springs grow from a trickle over the first segment; rivers that end on dry
/// land (no confluence, no sea) thin out over the last one.
fn width_envelope(river: &River, t: f32) -> f32 {
    let mut factor = SOURCE_TAPER + (1.0 - SOURCE_TAPER) * t.clamp(0.0, 1.0);
    if river.joins.is_none() && river.mouth.is_none() {
        let remaining = (river.path.len() - 1) as f32 - t;
        factor *= DRY_END_TAPER + (1.0 - DRY_END_TAPER) * remaining.clamp(0.0, 1.0);
    }
    factor
}

/// Average center of the water cells the mouth corner touches — where the
/// delta aims.
fn delta_target(map: &MapData, mouth: CornerId, radius: f32) -> Option<Vec3> {
    let mut sum = Vec3::ZERO;
    let mut count = 0;
    for &cell in &map.grid.corner_cells[mouth.0 as usize] {
        if map.get(cell).sea_level == SeaLevel::None {
            continue;
        }
        sum += Vec3::from(map.grid.centers[cell.0 as usize]);
        count += 1;
    }
    (count > 0).then(|| sum.normalize() * radius)
}

fn build_river_mesh(river: &River, map: &MapData, radius: f32) -> Mesh {
    let mut points: Vec<Vec3> = river
        .path
        .iter()
        .map(|&corner| corner_position(map, corner, radius))
        .collect();

    let mut delta_segments = 0;
    if let Some(target) = river
        .mouth
        .and_then(|mouth| delta_target(map, mouth, radius))
    {
        let last = *points.last().unwrap();
        let direction = (target - last).normalize_or(Vec3::X);
        for i in 1..=DELTA_SEGMENTS {
            let point = last + direction * DELTA_REACH * i as f32 / DELTA_SEGMENTS as f32;
            points.push(point.normalize() * radius);
        }
        delta_segments = DELTA_SEGMENTS;
    }

    let curve = CubicCardinalSpline::new_catmull_rom(points)
        .to_curve()
        .expect("river has at least two corners");

    let river_segments = (river.path.len() - 1) as f32;
    let segments = river.path.len() - 1 + delta_segments;
    let samples = segments * SAMPLES_PER_SEGMENT + 1;
    let mut positions = Vec::with_capacity(samples * 2);
    let mut uvs = Vec::with_capacity(samples * 2);
    let mut colors = Vec::with_capacity(samples * 2);
    let mut cells = Vec::with_capacity(samples * 2);
    let mut indices = Vec::with_capacity((samples - 1) * 6);

    let mut arc = 0.0;
    let mut previous: Option<Vec3> = None;
    // Fog anchor per sample; the hinted walk rides along the path.
    let mut anchor = map.grid.corner_cells[river.path[0].0 as usize][0];
    for i in 0..samples {
        let t = i as f32 / SAMPLES_PER_SEGMENT as f32;
        let position = curve.position(t).normalize() * (radius + SURFACE_LIFT);
        let up = position.normalize();
        // Ribbon normal: perpendicular to the flow, in the tangent plane.
        let normal = up
            .cross(curve.velocity(t))
            .normalize_or(up.cross(Vec3::X).normalize_or(Vec3::Y));
        let delta_progress = if delta_segments > 0 {
            ((t - river_segments) / delta_segments as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let widen = 1.0 + delta_progress * (DELTA_WIDEN - 1.0);
        let width = river_width(flow_at(river, t)) * width_envelope(river, t) * widen;
        if let Some(previous) = previous {
            arc += position.distance(previous);
        }
        previous = Some(position);

        let u = arc / RIVER_TEX_LEN;
        let alpha = 1.0 - delta_progress;
        anchor = map.grid.nearest_cell_from(anchor, up.to_array());
        for (side, v) in [(-0.5, 0.0), (0.5, 1.0)] {
            let vertex = position + normal * width * side;
            positions.push(vertex.to_array());
            uvs.push([u, v]);
            colors.push([1.0, 1.0, 1.0, alpha]);
            cells.push(anchor.0);
        }
        if i > 0 {
            let base = (i as u32 - 1) * 2;
            indices.extend([base, base + 1, base + 2, base + 1, base + 3, base + 2]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(ATTRIBUTE_ANCHOR_CELL, cells)
    .with_inserted_indices(Indices::U32(indices))
}
