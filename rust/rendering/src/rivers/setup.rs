use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::cubic_splines::CubicCardinalSpline;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::MeshMaterial2d;
use data::{CornerId, MapData, River, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::WorldMap;
use crate::layout::{HEX_SIZE, corner_position, tile_center};
use crate::rivers::{RiverMaterial, RiverParams};

const RIVER_Z: f32 = 5.0;
const BASE_WIDTH: f32 = 16.0;
const WIDTH_PER_FLOW: f32 = 12.0;
const SAMPLES_PER_SEGMENT: usize = 8;
const CORNER_JITTER: f32 = 0.15 * HEX_SIZE;
/// World length one repeat of the water texture covers along the flow.
const RIVER_TEX_LEN: f32 = 220.0;
const SCROLL_SPEED: f32 = 0.1;
const RIVER_TINT: Vec4 = Vec4::new(0.55, 0.75, 0.95, 1.0);
/// How far past the mouth corner the delta reaches into the water tile.
const DELTA_REACH: f32 = 0.7 * HEX_SIZE;
const DELTA_SEGMENTS: usize = 2;
const DELTA_WIDEN: f32 = 6.4;

#[derive(Resource)]
pub struct RiverWaterTexture {
    handle: Handle<Image>,
    configured: bool,
}

pub fn spawn_rivers(
    mut commands: Commands,
    map: Res<WorldMap>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RiverMaterial>>,
) {
    let water = asset_server.load("textures/terrain/water.png");
    let material = materials.add(RiverMaterial {
        params: RiverParams {
            tint: RIVER_TINT,
            scroll_speed: SCROLL_SPEED,
        },
        water_texture: water.clone(),
    });
    for river in &map.0.rivers.rivers {
        commands.spawn((
            Mesh2d(meshes.add(build_river_mesh(river, &map.0))),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, RIVER_Z),
        ));
    }
    commands.insert_resource(RiverWaterTexture {
        handle: water,
        configured: false,
    });
}

/// The water texture tiles along the flow, so it needs a repeating sampler
/// once the asset arrives.
pub fn configure_water_sampler(
    mut texture: ResMut<RiverWaterTexture>,
    mut images: ResMut<Assets<Image>>,
) {
    if texture.configured {
        return;
    }
    let Some(mut image) = images.get_mut(&texture.handle) else {
        return;
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    texture.configured = true;
}

pub(crate) fn corner_jitter(corner: CornerId) -> Vec2 {
    let mut hasher = DefaultHasher::new();
    corner.hash(&mut hasher);
    let mut rng = Pcg64Mcg::seed_from_u64(hasher.finish());
    let angle = rng.random::<f32>() * std::f32::consts::TAU;
    let radius = rng.random::<f32>() * CORNER_JITTER;
    Vec2::from_angle(angle) * radius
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

/// Average center of the water tiles the mouth corner touches — where the
/// delta aims.
fn delta_target(map: &MapData, mouth: CornerId) -> Option<Vec2> {
    let mut sum = Vec2::ZERO;
    let mut count = 0;
    for (x, y) in mouth.touching_tiles() {
        if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
            continue;
        }
        if map.get(x as u32, y as u32).sea_level == SeaLevel::None {
            continue;
        }
        sum += tile_center(x as u32, y as u32);
        count += 1;
    }
    (count > 0).then(|| sum / count as f32)
}

fn build_river_mesh(river: &River, map: &MapData) -> Mesh {
    let mut points: Vec<Vec2> = river
        .path
        .iter()
        .map(|&corner| corner_position(corner) + corner_jitter(corner))
        .collect();

    let mut delta_segments = 0;
    if let Some(target) = river.mouth.and_then(|mouth| delta_target(map, mouth)) {
        let last = *points.last().unwrap();
        let direction = (target - last).normalize_or(Vec2::X);
        for i in 1..=DELTA_SEGMENTS {
            points.push(last + direction * DELTA_REACH * i as f32 / DELTA_SEGMENTS as f32);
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
    let mut indices = Vec::with_capacity((samples - 1) * 6);

    let mut arc = 0.0;
    let mut previous = None;
    for i in 0..samples {
        let t = i as f32 / SAMPLES_PER_SEGMENT as f32;
        let position = curve.position(t);
        let normal = curve.velocity(t).normalize_or(Vec2::X).perp();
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
        for (side, v) in [(-0.5, 0.0), (0.5, 1.0)] {
            let vertex = position + normal * width * side;
            positions.push([vertex.x, vertex.y, 0.0]);
            uvs.push([u, v]);
            colors.push([1.0, 1.0, 1.0, alpha]);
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
    .with_inserted_indices(Indices::U32(indices))
}
