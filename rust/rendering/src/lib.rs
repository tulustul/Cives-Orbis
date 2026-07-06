//! Map and world rendering: draws `sim` state with Bevy (hex terrain, units,
//! cities, fog of war, overlays).

mod camera;
mod decors;
mod layout;
mod minimap;
mod picking;
mod quads;
mod rivers;
mod terrain;

use std::collections::HashSet;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::sprite_render::Material2dPlugin;
use data::MapData;

pub use camera::MainCamera;
pub use layout::*;
pub use minimap::MINIMAP_LAYER;
pub use quads::{DecorLayer, QuadId, QuadProducersSet, QuadStore, StaticQuad};

#[derive(Resource)]
pub struct WorldMap(pub MapData);

/// Fired after mutating `WorldMap` tiles, carrying the edited tile coords.
/// Rendering refreshes the terrain texture and rebuilds the decor chunks the
/// edit touches, all in the same frame.
#[derive(Message)]
pub struct MapEdited {
    pub tiles: Vec<(u32, u32)>,
}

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
        embedded_asset!(app, "shaders/quads.wgsl");
        embedded_asset!(app, "shaders/minimap.wgsl");
        app.add_plugins((
            Material2dPlugin::<terrain::TerrainMaterial>::default(),
            Material2dPlugin::<rivers::RiverMaterial>::default(),
            Material2dPlugin::<quads::QuadsMaterial>::default(),
            Material2dPlugin::<minimap::MinimapMaterial>::default(),
        ));
        app.init_gizmo_group::<minimap::MinimapGizmos>();
        app.add_message::<MapEdited>();
        app.init_resource::<HoveredTile>();
        app.init_resource::<HighlightedTiles>();
        app.init_resource::<WorldPointerBlocked>();
        app.init_resource::<decors::DecorQuads>();
        app.add_systems(
            Startup,
            (
                camera::setup,
                terrain::load_terrain_textures,
                (terrain::create_tile_data, minimap::setup).chain(),
                minimap::configure_gizmos,
                rivers::spawn_rivers,
                (quads::setup, decors::spawn_decors).chain(),
            ),
        );
        app.add_systems(
            Update,
            (
                terrain::spawn_terrain_when_loaded,
                camera::pan_keyboard,
                minimap::draw_view_rect,
            ),
        );
        app.add_systems(
            Update,
            (camera::pan_mouse, camera::zoom, picking::pick_hovered_tile).in_set(WorldInputSet),
        );
        app.configure_sets(Update, QuadProducersSet.after(WorldInputSet));
        app.add_systems(
            Update,
            (terrain::refresh_on_map_edited, terrain::apply_highlight).after(WorldInputSet),
        );
        app.add_systems(
            Update,
            (
                decors::refresh_decors_on_edit.in_set(QuadProducersSet),
                quads::rebake_dirty_chunks.after(QuadProducersSet),
            ),
        );
    }
}
