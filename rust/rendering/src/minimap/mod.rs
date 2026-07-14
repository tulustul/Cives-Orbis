//! The stylized equirectangular minimap: a CPU-rasterized flat-color image
//! of the globe (terrain palette + territory tint + hard fog), plus the main
//! camera's footprint drawn as gizmos. The scene lives on
//! [`crate::MINIMAP_LAYER`]; the camera rendering it into the React portal
//! target lives in `ui`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use data::{CellId, Climate, LandForm, MapData, SeaLevel, TileData};

use crate::colors::player_color;
use crate::globe::GlobeTransform;
use crate::{
    FogOfWarEnabled, MINIMAP_LAYER, MainCamera, MapEdited, MapScoped, SimState, WorldMap,
};

const WIDTH: u32 = 512;
const HEIGHT: u32 = 256;
/// World size of the minimap quad; the `ui` camera fits it via AutoMin.
pub const MINIMAP_WORLD_SIZE: Vec2 = Vec2::new(2.0, 1.0);
/// Interpolation steps per river edge when rasterizing paths.
const RIVER_STEPS: u32 = 6;
const RIVER_COLOR: [u8; 3] = [40, 90, 180];
const OWNER_TINT: f32 = 0.45;
const EXPLORED_DIM: f32 = 0.45;
const UNEXPLORED: [u8; 3] = [10, 10, 14];
/// Footprint sample points per screen edge.
const FOOTPRINT_EDGE_SAMPLES: u32 = 8;
const FOOTPRINT_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.9);

/// Gizmos drawn into the minimap scene (view footprint).
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct MinimapGizmos;

pub fn configure_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<MinimapGizmos>();
    config.render_layers = RenderLayers::layer(MINIMAP_LAYER);
    config.line.width = 1.5;
}

/// The minimap image and the static pixel→cell map behind it.
#[derive(Resource)]
pub struct MinimapImage {
    handle: Handle<Image>,
    pixel_cells: Vec<CellId>,
}

/// Equirectangular pixel -> unit-sphere direction (+Z = north pole).
fn pixel_direction(x: u32, y: u32) -> [f32; 3] {
    let longitude = (x as f64 + 0.5) / WIDTH as f64 * std::f64::consts::TAU;
    let latitude = (0.5 - (y as f64 + 0.5) / HEIGHT as f64) * std::f64::consts::PI;
    [
        (latitude.cos() * longitude.cos()) as f32,
        (latitude.cos() * longitude.sin()) as f32,
        latitude.sin() as f32,
    ]
}

/// Unit direction -> normalized equirect coordinates (u right, v down).
fn direction_uv(direction: Vec3) -> Vec2 {
    let longitude = (direction.y as f64)
        .atan2(direction.x as f64)
        .rem_euclid(std::f64::consts::TAU);
    let latitude = (direction.z as f64).clamp(-1.0, 1.0).asin();
    Vec2::new(
        (longitude / std::f64::consts::TAU) as f32,
        (0.5 - latitude / std::f64::consts::PI) as f32,
    )
}

/// Normalized equirect coordinates -> minimap scene position.
pub fn uv_to_scene(uv: Vec2) -> Vec2 {
    (Vec2::new(uv.x - 0.5, 0.5 - uv.y)) * MINIMAP_WORLD_SIZE
}

/// Normalized equirect coordinates -> unit sphere direction.
pub fn uv_to_direction(uv: Vec2) -> Vec3 {
    let longitude = uv.x as f64 * std::f64::consts::TAU;
    let latitude = (0.5 - uv.y as f64) * std::f64::consts::PI;
    Vec3::new(
        (latitude.cos() * longitude.cos()) as f32,
        (latitude.cos() * longitude.sin()) as f32,
        latitude.sin() as f32,
    )
}

/// Builds the pixel→cell map and the image, and spawns the minimap quad.
pub fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    sim: Option<Res<SimState>>,
    fog_enabled: Res<FogOfWarEnabled>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut pixel_cells = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    let mut hint = CellId(0);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // Scanline coherence makes the hinted greedy walk near-O(1).
            hint = map.0.grid.nearest_cell_from(hint, pixel_direction(x, y));
            pixel_cells.push(hint);
        }
    }

    let mut data = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    rasterize(&map.0, sim.as_deref(), fog_enabled.0, &pixel_cells, &mut data);
    let image = Image::new(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(image);

    commands.spawn((
        MapScoped,
        Sprite {
            image: handle.clone(),
            custom_size: Some(MINIMAP_WORLD_SIZE),
            ..default()
        },
        RenderLayers::layer(MINIMAP_LAYER),
    ));
    commands.insert_resource(MinimapImage {
        handle,
        pixel_cells,
    });
}

/// Repaints the minimap when knowledge, ownership, fog or terrain change.
pub fn refresh(
    map: Res<WorldMap>,
    sim: Option<Res<SimState>>,
    fog_enabled: Res<FogOfWarEnabled>,
    minimap: Option<Res<MinimapImage>>,
    mut edited: MessageReader<MapEdited>,
    mut images: ResMut<Assets<Image>>,
) {
    let map_edited = edited.read().next().is_some();
    let sim_changed = sim.as_ref().is_some_and(|sim| sim.is_changed());
    if !map_edited && !sim_changed && !fog_enabled.is_changed() {
        return;
    }
    let Some(minimap) = minimap else {
        return;
    };
    let Some(mut image) = images.get_mut(&minimap.handle) else {
        return;
    };
    let data = image
        .data
        .as_mut()
        .expect("minimap image keeps MAIN_WORLD bytes");
    rasterize(
        &map.0,
        sim.as_deref(),
        fog_enabled.0,
        &minimap.pixel_cells,
        data,
    );
}

fn rasterize(
    map: &MapData,
    sim: Option<&SimState>,
    fog_enabled: bool,
    pixel_cells: &[CellId],
    data: &mut [u8],
) {
    let player = sim.and_then(|sim| sim.0.tracked_player());
    let owner_colors: Vec<[f32; 3]> = sim
        .map(|sim| {
            sim.0
                .players
                .iter()
                .map(|player| {
                    let linear = player_color(&player.primary_color).to_srgba();
                    [linear.red, linear.green, linear.blue]
                })
                .collect()
        })
        .unwrap_or_default();

    for (pixel, &cell) in pixel_cells.iter().enumerate() {
        let mut color = tile_color(map.get(cell));
        if let Some(sim) = sim
            && let Some(owner) = sim.0.cell_owner(cell)
            && let Some(owner_color) = owner_colors.get(owner.0 as usize)
        {
            for i in 0..3 {
                let tint = owner_color[i] * 255.0;
                color[i] = (color[i] as f32 * (1.0 - OWNER_TINT) + tint * OWNER_TINT) as u8;
            }
        }
        if fog_enabled && let Some(player) = player {
            if !player.explored_cells.contains(&cell) {
                color = UNEXPLORED;
            } else if !player.visible_cells.contains(&cell) {
                color = color.map(|c| (c as f32 * EXPLORED_DIM) as u8);
            }
        }
        let offset = pixel * 4;
        data[offset..offset + 3].copy_from_slice(&color);
        data[offset + 3] = 255;
    }

    rasterize_rivers(map, pixel_cells, data, player, fog_enabled);
}

fn rasterize_rivers(
    map: &MapData,
    pixel_cells: &[CellId],
    data: &mut [u8],
    player: Option<&sim::Player>,
    fog_enabled: bool,
) {
    for river in &map.rivers.rivers {
        for pair in river.path.windows(2) {
            let a = Vec3::from(map.grid.corners[pair[0].0 as usize]);
            let b = Vec3::from(map.grid.corners[pair[1].0 as usize]);
            for step in 0..=RIVER_STEPS {
                let t = step as f32 / RIVER_STEPS as f32;
                let uv = direction_uv(a.lerp(b, t).normalize());
                let x = ((uv.x * WIDTH as f32) as u32).min(WIDTH - 1);
                let y = ((uv.y * HEIGHT as f32) as u32).min(HEIGHT - 1);
                let pixel = (y * WIDTH + x) as usize;
                if fog_enabled
                    && let Some(player) = player
                    && !player.explored_cells.contains(&pixel_cells[pixel])
                {
                    continue;
                }
                data[pixel * 4..pixel * 4 + 3].copy_from_slice(&RIVER_COLOR);
            }
        }
    }
}

/// Flat palette colors, shared with the generation preview's look.
fn tile_color(tile: &TileData) -> [u8; 3] {
    match tile.sea_level {
        SeaLevel::Deep => return [24, 62, 120],
        SeaLevel::Shallow => return [45, 107, 176],
        SeaLevel::None => {}
    }
    if tile.land_form == LandForm::Mountains {
        return [138, 132, 128];
    }
    let base = match tile.climate {
        Climate::Tropical => [26, 130, 62],
        Climate::Savanna => [176, 166, 76],
        Climate::Desert => [222, 198, 130],
        Climate::Temperate => [92, 152, 70],
        Climate::Tundra => [150, 158, 138],
        Climate::Arctic => [235, 240, 244],
    };
    let mut color = base;
    if tile.land_form == LandForm::Hills {
        color = color.map(|c| (c as f32 * 0.85) as u8);
    }
    if tile.forest {
        color = color.map(|c| (c as f32 * 0.72) as u8);
    }
    color
}

/// Draws the main camera's ground footprint on the minimap: screen-edge rays
/// picked onto the (flatten-aware) surface, mapped to equirect space, split
/// at the date line.
pub fn draw_view_footprint(
    mut gizmos: Gizmos<MinimapGizmos>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    transform: Option<Res<GlobeTransform>>,
) {
    let Some(transform) = transform else {
        return;
    };
    let (camera, camera_transform) = camera.into_inner();
    let size = window.size();
    let mut uvs: Vec<Vec2> = Vec::new();
    let edges = [
        (Vec2::ZERO, Vec2::new(1.0, 0.0)),
        (Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0)),
        (Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)),
        (Vec2::new(0.0, 1.0), Vec2::ZERO),
    ];
    for (from, to) in edges {
        for step in 0..FOOTPRINT_EDGE_SAMPLES {
            let t = step as f32 / FOOTPRINT_EDGE_SAMPLES as f32;
            let screen = from.lerp(to, t) * size;
            let Ok(ray) = camera.viewport_to_world(camera_transform, screen) else {
                continue;
            };
            if let Some(direction) = transform.pick_direction(ray) {
                uvs.push(direction_uv(direction));
            }
        }
    }
    if uvs.len() < 3 {
        return;
    }
    uvs.push(uvs[0]);
    // Split strips where the polyline wraps around the date line.
    let mut strip: Vec<Vec2> = Vec::new();
    for pair in uvs.windows(2) {
        if strip.is_empty() {
            strip.push(uv_to_scene(pair[0]));
        }
        if (pair[1].x - pair[0].x).abs() > 0.5 {
            gizmos.linestrip_2d(strip.drain(..), FOOTPRINT_COLOR);
        } else {
            strip.push(uv_to_scene(pair[1]));
        }
    }
    if strip.len() > 1 {
        gizmos.linestrip_2d(strip, FOOTPRINT_COLOR);
    }
}
