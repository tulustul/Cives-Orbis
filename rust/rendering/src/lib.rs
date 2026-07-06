//! Map and world rendering: draws `sim` state with Bevy (hex terrain, units,
//! cities, fog of war, overlays).

mod camera;
mod decors;
mod layout;
mod picking;
mod rivers;
mod terrain;

use std::collections::HashSet;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::sprite_render::Material2dPlugin;
use data::MapData;

pub use layout::*;

#[derive(Resource)]
pub struct WorldMap(pub MapData);

/// Fired after mutating `WorldMap` tiles. Rendering refreshes the terrain
/// texture on the next frame and decor sprites shortly after (debounced).
#[derive(Message)]
pub struct MapEdited;

/// The map tile currently under the cursor, if any. Updated by picking in
/// [`WorldInputSet`].
#[derive(Resource, Default)]
pub struct HoveredTile(pub Option<(u32, u32)>);

/// Tiles tinted by the terrain shader (e.g. an editor brush footprint).
#[derive(Resource, Default)]
pub struct HighlightedTiles(pub HashSet<(u32, u32)>);

/// When true (e.g. the pointer is over UI), world mouse input — camera
/// pan/zoom — is ignored. Picking still runs so UI can clear highlights.
#[derive(Resource, Default)]
pub struct WorldPointerBlocked(pub bool);

/// Mouse-driven world input: camera pan/zoom and tile picking. Systems that
/// gate or consume world input should order themselves against this set.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorldInputSet;

pub struct MapRenderingPlugin;

impl Plugin for MapRenderingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wgsl");
        embedded_asset!(app, "shaders/river.wgsl");
        app.add_plugins((
            Material2dPlugin::<terrain::TerrainMaterial>::default(),
            Material2dPlugin::<rivers::RiverMaterial>::default(),
        ));
        app.add_message::<MapEdited>();
        app.init_resource::<HoveredTile>();
        app.init_resource::<HighlightedTiles>();
        app.init_resource::<WorldPointerBlocked>();
        app.init_resource::<decors::DecorsDirty>();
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
            ),
        );
        app.add_systems(
            Update,
            (camera::pan_mouse, camera::zoom, picking::pick_hovered_tile).in_set(WorldInputSet),
        );
        app.add_systems(
            Update,
            (
                terrain::refresh_on_map_edited,
                terrain::apply_highlight,
                decors::respawn_decors_on_edit,
            )
                .after(WorldInputSet),
        );
    }
}
