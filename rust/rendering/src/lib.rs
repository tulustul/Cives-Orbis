//! Map and world rendering: draws `sim` state with Bevy (hex terrain, units,
//! cities, fog of war, overlays).

mod borders;
mod camera;
mod colors;
mod decors;
mod hex_drawer;
mod layout;
mod minimap;
mod picking;
mod quads;
mod rivers;
mod terrain;
mod units;

use std::collections::HashSet;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::shader::load_shader_library;
use bevy::sprite_render::Material2dPlugin;
use data::MapData;

pub use camera::MainCamera;
pub use layout::*;
pub use minimap::MINIMAP_LAYER;
pub use quads::{DecorLayer, QuadId, QuadProducersSet, QuadStore, StaticQuad};
use terrain::TerrainTileData;
pub use units::UnitSprite;

#[derive(Resource)]
pub struct WorldMap(pub MapData);

/// The running simulation, read by rendering. Created by the game lifecycle
/// in `ui` alongside [`WorldMap`]; removed by [`clear_map_scene`]. Absent for
/// editor-only maps.
#[derive(Resource)]
pub struct SimState(pub sim::GameState);

/// The unit the player is interacting with (game mode). Written by `ui`'s
/// game input, read by the overlay drawer and the camera.
#[derive(Resource, Default)]
pub struct SelectedUnit(pub Option<sim::UnitId>);

/// Path preview while the right button is held; executed on release.
#[derive(Resource, Default)]
pub struct PlannedPath(pub Option<PlannedPathData>);

pub struct PlannedPathData {
    pub unit: sim::UnitId,
    pub dest: (u32, u32),
    pub path: sim::UnitPath,
}

/// True while the map editor is active. Written by `ui` (like
/// [`WorldPointerBlocked`]); switches the camera's pan buttons — in game
/// mode the left button pans and the right belongs to the path gesture, in
/// editor mode the left button paints so middle/right pan.
#[derive(Resource, Default)]
pub struct EditorActive(pub bool);

/// Game-mode pointer interaction (unit select, path preview/execute). The
/// systems live in `ui`; rendering reacts to their writes after the set.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameInputSet;

/// Fired once right after a fresh `WorldMap` resource is inserted. Systems in
/// [`MapSetupSet`] build the map-sized scene from it the same frame.
#[derive(Message)]
pub struct WorldMapCreated;

/// Marks every entity derived from the current map (terrain quad, river
/// meshes, quad chunks, minimap scene/camera). [`clear_map_scene`] despawns
/// them all; anything map-scoped spawned elsewhere must carry this marker.
#[derive(Component)]
pub struct MapScoped;

/// Systems building the map-sized scene on [`WorldMapCreated`]. Whatever
/// creates the map must run before this set in the same frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapSetupSet;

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

/// Render-only fog-of-war switch (the TS `mapUi.fogOfWarEnabled`): turning it
/// off draws the whole map as visible without touching the sim's knowledge.
#[derive(Resource)]
pub struct FogOfWarEnabled(pub bool);

impl Default for FogOfWarEnabled {
    fn default() -> Self {
        Self(true)
    }
}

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
        embedded_asset!(app, "shaders/borders.wgsl");
        embedded_asset!(app, "shaders/minimap.wgsl");
        embedded_asset!(app, "shaders/minimap_river.wgsl");
        load_shader_library!(app, "shaders/fog.wgsl");
        load_shader_library!(app, "shaders/hex_drawer.wgsl");
        app.add_plugins((
            Material2dPlugin::<terrain::TerrainMaterial>::default(),
            Material2dPlugin::<rivers::RiverMaterial>::default(),
            Material2dPlugin::<quads::QuadsMaterial>::default(),
            Material2dPlugin::<borders::BordersMaterial>::default(),
            Material2dPlugin::<minimap::MinimapMaterial>::default(),
            Material2dPlugin::<minimap::MinimapRiverMaterial>::default(),
        ));
        app.init_gizmo_group::<minimap::MinimapGizmos>();
        app.add_message::<MapEdited>();
        app.add_message::<WorldMapCreated>();
        app.init_resource::<HoveredTile>();
        app.init_resource::<HighlightedTiles>();
        app.init_resource::<WorldPointerBlocked>();
        app.init_resource::<decors::DecorQuads>();
        app.init_resource::<SelectedUnit>();
        app.init_resource::<PlannedPath>();
        app.init_resource::<EditorActive>();
        app.init_resource::<FogOfWarEnabled>();
        app.init_resource::<borders::BordersLayer>();
        app.init_gizmo_group::<units::UnitOverlayGizmos>();
        app.add_systems(
            Startup,
            (
                camera::setup,
                terrain::load_terrain_textures,
                minimap::configure_gizmos,
                units::configure_overlay_gizmos,
            ),
        );
        app.configure_sets(Update, MapSetupSet.before(QuadProducersSet));
        app.add_systems(
            Update,
            (
                terrain::create_tile_data,
                borders::create_owner_data,
                (
                    minimap::setup,
                    minimap::spawn_rivers,
                    rivers::spawn_rivers,
                    (quads::setup, decors::spawn_decors).chain(),
                    units::spawn_units,
                    camera::frame_map,
                ),
            )
                .chain()
                .in_set(MapSetupSet)
                .run_if(on_message::<WorldMapCreated>),
        );
        app.add_systems(
            Update,
            (
                terrain::spawn_terrain_when_loaded
                    .after(MapSetupSet)
                    .run_if(resource_exists::<TerrainTileData>),
                camera::pan_keyboard.run_if(resource_exists::<WorldMap>),
                minimap::draw_view_rect.run_if(resource_exists::<WorldMap>),
            ),
        );
        app.add_systems(
            Update,
            (camera::pan_mouse, camera::zoom, picking::pick_hovered_tile)
                .in_set(WorldInputSet)
                .run_if(resource_exists::<WorldMap>),
        );
        app.configure_sets(Update, QuadProducersSet.after(WorldInputSet));
        app.configure_sets(Update, GameInputSet.after(WorldInputSet));
        app.add_systems(
            Update,
            (
                units::sync_unit_transforms.run_if(resource_exists_and_changed::<SimState>),
                units::sync_unit_visibility.run_if(resource_exists::<SimState>),
                units::draw_unit_overlay.run_if(resource_exists::<SimState>),
            )
                .after(GameInputSet),
        );
        app.add_systems(
            Update,
            (terrain::refresh_on_map_edited, terrain::apply_highlight, terrain::apply_fog)
                .after(WorldInputSet)
                .after(MapSetupSet)
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            (
                decors::refresh_decors_on_edit.in_set(QuadProducersSet),
                quads::rebake_dirty_chunks.after(QuadProducersSet),
            )
                .run_if(resource_exists::<QuadStore>),
        );
        app.add_systems(
            Update,
            (
                // After QuadProducersSet so the editor's borders painting
                // (before that set, in `ui`) lands the same frame.
                borders::refresh_borders
                    .after(QuadProducersSet)
                    .run_if(resource_exists::<SimState>)
                    .run_if(resource_exists::<WorldMap>)
                    .run_if(resource_exists::<TerrainTileData>),
                borders::apply_owners
                    .after(QuadProducersSet)
                    .run_if(resource_exists::<SimState>)
                    .run_if(resource_exists::<WorldMap>)
                    .run_if(resource_exists::<borders::OwnerTileData>),
                borders::update_borders_zoom.after(WorldInputSet),
            ),
        );
    }
}

/// THE single place that destroys a running game's world: despawns every
/// [`MapScoped`] entity and removes/resets all map-sized rendering state. A
/// missed `resource_exists::<WorldMap>` gate elsewhere then fails loudly
/// instead of silently rendering the old map.
pub fn clear_map_scene(world: &mut World) {
    let scoped: Vec<Entity> = world
        .query_filtered::<Entity, With<MapScoped>>()
        .iter(world)
        .collect();
    for entity in scoped {
        world.despawn(entity);
    }
    world.remove_resource::<WorldMap>();
    world.remove_resource::<SimState>();
    world.remove_resource::<TerrainTileData>();
    world.remove_resource::<borders::OwnerTileData>();
    world.remove_resource::<QuadStore>();
    world.remove_resource::<quads::QuadChunkRenderState>();
    if let Some(mut assets) = world.get_resource_mut::<terrain::TerrainAssets>() {
        assets.built = false;
    }
    world.insert_resource(decors::DecorQuads::default());
    world.insert_resource(borders::BordersLayer::default());
    world.insert_resource(HoveredTile::default());
    world.insert_resource(HighlightedTiles::default());
    world.insert_resource(SelectedUnit::default());
    world.insert_resource(PlannedPath::default());
    world.insert_resource(FogOfWarEnabled::default());
    // Stale coords queued last frame would index out of bounds on a smaller
    // new map.
    world.resource_mut::<Messages<MapEdited>>().clear();
}
