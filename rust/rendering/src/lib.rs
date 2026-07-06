//! Map and world rendering: draws `sim` state with Bevy (hex terrain, units,
//! cities, fog of war, overlays).

mod camera;
mod decors;
mod layout;
mod rivers;
mod terrain;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::sprite_render::Material2dPlugin;
use data::MapData;

pub use layout::*;

#[derive(Resource)]
pub struct WorldMap(pub MapData);

pub struct MapRenderingPlugin;

impl Plugin for MapRenderingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wgsl");
        embedded_asset!(app, "shaders/river.wgsl");
        app.add_plugins((
            Material2dPlugin::<terrain::TerrainMaterial>::default(),
            Material2dPlugin::<rivers::RiverMaterial>::default(),
        ));
        app.add_systems(
            Startup,
            (
                camera::setup,
                terrain::load_terrain_textures,
                rivers::spawn_rivers,
                decors::spawn_decors,
            ),
        );
        app.add_systems(
            Update,
            (
                terrain::spawn_terrain_when_loaded,
                rivers::configure_water_sampler,
                camera::pan_keyboard,
                camera::pan_mouse,
                camera::zoom,
            ),
        );
    }
}
