//! World rendering: draws the spherical cell world with Bevy 3D — chunked
//! Delaunay terrain, decor billboards, river ribbons, territory borders,
//! unit markers, fog of war and the equirect minimap — all bent through the
//! shared globe flatten transform (`globe.wgsl` / `GlobeTransform`).

mod atmosphere;
mod borders;
mod camera;
mod colors;
mod decors;
mod globe;
mod grid;
mod minimap;
mod picking;
mod quads;
mod rivers;
mod terrain;
mod units;

use std::collections::HashSet;

use bevy::asset::embedded_asset;
use bevy::pbr::MaterialPlugin;
use bevy::pbr::wireframe::{WireframeConfig, WireframePlugin};
use bevy::prelude::*;
use bevy::shader::load_shader_library;
use data::{CellId, MapData};

pub use camera::{GlobeCamera, MainCamera};
pub use globe::{CELL_SPACING, GlobeTransform, globe_radius};
pub use minimap::{MINIMAP_WORLD_SIZE, uv_to_direction};
pub use quads::{DecorLayer, QuadId, QuadStore, StaticQuad};
use terrain::TerrainCellData;
pub use units::UnitSprite;

/// Render layer for the simplified minimap scene (drawn into the React
/// portal's render target).
pub const MINIMAP_LAYER: usize = 1;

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
    pub dest: CellId,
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

/// Marks every entity derived from the current map. [`clear_map_scene`]
/// despawns them all; anything map-scoped spawned elsewhere must carry this
/// marker.
#[derive(Component)]
pub struct MapScoped;

/// Systems building the map-sized scene on [`WorldMapCreated`]. Whatever
/// creates the map must run before this set in the same frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapSetupSet;

/// Systems inserting/updating/removing static world quads (decors; later
/// cities and improvements). Dirty chunks bake after this set, same frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuadProducersSet;

/// Fired after mutating `WorldMap` tiles, carrying the edited cells.
/// Rendering refreshes the cell data texture and rebuilds the decor chunks
/// the edit touches, all in the same frame.
#[derive(Message)]
pub struct MapEdited {
    pub cells: Vec<CellId>,
}

/// The map cell currently under the cursor, if any. Updated by picking in
/// [`WorldInputSet`].
#[derive(Resource, Default)]
pub struct HoveredCell(pub Option<CellId>);

/// Cells tinted by the terrain shader (e.g. an editor brush footprint).
#[derive(Resource, Default)]
pub struct HighlightedCells(pub HashSet<CellId>);

/// Render-only fog-of-war switch (the TS `mapUi.fogOfWarEnabled`): turning it
/// off draws the whole map as visible without touching the sim's knowledge.
#[derive(Resource)]
pub struct FogOfWarEnabled(pub bool);

impl Default for FogOfWarEnabled {
    fn default() -> Self {
        Self(true)
    }
}

/// Toggles the cell-grid overlay (tile-edge lines). Rendered whenever a map
/// exists; the editor's Grid checkbox flips this.
#[derive(Resource)]
pub struct GridVisible(pub bool);

impl Default for GridVisible {
    fn default() -> Self {
        Self(true)
    }
}

/// Toggles global wireframe rendering. While on, the world also stops
/// flattening (`camera::sync_camera` forces the flatten factor to 0) so the
/// terrain and overlays render on the true sphere, where the wireframe pass —
/// which ignores the globe vertex shader — lines up with them.
#[derive(Resource, Default)]
pub struct WireframeEnabled(pub bool);

/// When true (e.g. the pointer is over UI), world mouse input — camera
/// pan/zoom — is ignored. Picking still runs so UI can clear highlights.
#[derive(Resource, Default)]
pub struct WorldPointerBlocked(pub bool);

/// Mouse-driven world input: camera pan/zoom and cell picking. Systems that
/// gate or consume world input should order themselves against this set.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorldInputSet;

pub struct MapRenderingPlugin;

impl Plugin for MapRenderingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wgsl");
        embedded_asset!(app, "shaders/quads.wgsl");
        embedded_asset!(app, "shaders/river.wgsl");
        embedded_asset!(app, "shaders/borders.wgsl");
        embedded_asset!(app, "shaders/grid.wgsl");
        embedded_asset!(app, "shaders/atmosphere.wgsl");
        load_shader_library!(app, "shaders/globe.wgsl");
        load_shader_library!(app, "shaders/fog.wgsl");
        app.add_plugins((
            MaterialPlugin::<terrain::TerrainMaterial>::default(),
            MaterialPlugin::<quads::QuadsMaterial>::default(),
            MaterialPlugin::<rivers::RiverMaterial>::default(),
            MaterialPlugin::<borders::BordersMaterial>::default(),
            MaterialPlugin::<grid::GridMaterial>::default(),
            MaterialPlugin::<atmosphere::AtmosphereMaterial>::default(),
        ));
        app.add_plugins(WireframePlugin::default());
        app.init_resource::<decors::DecorQuads>();
        app.init_resource::<borders::BordersLayer>();
        app.init_gizmo_group::<units::UnitOverlayGizmos>();
        app.init_gizmo_group::<minimap::MinimapGizmos>();
        app.add_message::<MapEdited>();
        app.add_message::<WorldMapCreated>();
        app.init_resource::<HoveredCell>();
        app.init_resource::<HighlightedCells>();
        app.init_resource::<WorldPointerBlocked>();
        app.init_resource::<SelectedUnit>();
        app.init_resource::<PlannedPath>();
        app.init_resource::<EditorActive>();
        app.init_resource::<FogOfWarEnabled>();
        app.init_resource::<GridVisible>();
        app.init_resource::<WireframeEnabled>();
        // The globe hangs in space, and the atmosphere's rim fades into
        // whatever is behind it — the default grey would read as a grey void
        // around the planet.
        app.insert_resource(ClearColor(Color::BLACK));
        app.add_systems(
            Startup,
            (
                camera::setup,
                terrain::load_terrain_textures,
                units::configure_overlay_gizmos,
                minimap::configure_gizmos,
            ),
        );
        app.add_systems(
            Update,
            sync_wireframe.run_if(resource_changed::<WireframeEnabled>),
        );
        app.configure_sets(Update, MapSetupSet.before(QuadProducersSet));
        app.configure_sets(Update, QuadProducersSet.after(WorldInputSet));
        app.configure_sets(Update, GameInputSet.after(WorldInputSet));
        app.add_systems(
            Update,
            (
                terrain::create_cell_data,
                camera::frame_map,
                atmosphere::spawn_atmosphere,
                rivers::spawn_rivers,
                grid::spawn_grid,
                (quads::setup, decors::spawn_decors).chain(),
                units::spawn_units,
                minimap::setup,
            )
                .chain()
                .in_set(MapSetupSet)
                .run_if(on_message::<WorldMapCreated>),
        );
        app.add_systems(
            Update,
            (
                minimap::refresh.after(QuadProducersSet),
                minimap::draw_view_footprint.after(WorldInputSet),
            )
                .run_if(resource_exists::<minimap::MinimapImage>)
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            (
                borders::refresh_borders
                    .after(QuadProducersSet)
                    .run_if(resource_exists_and_changed::<SimState>),
                grid::sync_grid_visibility.run_if(resource_changed::<GridVisible>),
                (
                    units::position_units.run_if(resource_exists::<GlobeTransform>),
                    units::sync_unit_visibility,
                    units::draw_unit_overlay
                        .run_if(resource_exists::<GlobeCamera>)
                        .run_if(resource_exists::<GlobeTransform>),
                )
                    .after(GameInputSet)
                    .after(WorldInputSet)
                    .run_if(resource_exists::<SimState>),
            )
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            (
                decors::refresh_decors_on_edit.in_set(QuadProducersSet),
                quads::rebake_dirty_chunks.after(QuadProducersSet),
            )
                .run_if(resource_exists::<QuadStore>)
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            (
                camera::pan_mouse,
                camera::zoom,
                camera::smooth_zoom,
                camera::sync_camera.run_if(resource_exists::<GlobeCamera>),
                picking::pick_hovered_cell,
            )
                .chain()
                .in_set(WorldInputSet)
                .run_if(resource_exists::<WorldMap>),
        );
        // Reads the orbit the camera sync just wrote; skips itself until the
        // map's shell exists (`Single`).
        app.add_systems(
            Update,
            atmosphere::sync_visibility
                .after(WorldInputSet)
                .after(MapSetupSet)
                .run_if(resource_exists::<GlobeCamera>)
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            terrain::spawn_terrain_when_loaded
                .after(MapSetupSet)
                .run_if(resource_exists::<TerrainCellData>)
                .run_if(resource_exists::<WorldMap>),
        );
        app.add_systems(
            Update,
            (
                terrain::refresh_on_map_edited,
                terrain::apply_highlight,
                terrain::apply_fog,
            )
                .after(WorldInputSet)
                .after(MapSetupSet)
                .run_if(resource_exists::<WorldMap>),
        );
    }
}

/// Mirrors the [`WireframeEnabled`] toggle onto Bevy's global wireframe
/// switch. The matching sphere-snap (flatten → 0) happens in
/// `camera::sync_camera`.
fn sync_wireframe(enabled: Res<WireframeEnabled>, mut config: ResMut<WireframeConfig>) {
    config.global = enabled.0;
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
    world.remove_resource::<TerrainCellData>();
    world.remove_resource::<GlobeCamera>();
    world.remove_resource::<GlobeTransform>();
    world.remove_resource::<QuadStore>();
    world.remove_resource::<quads::QuadChunkRenderState>();
    world.insert_resource(decors::DecorQuads::default());
    world.insert_resource(borders::BordersLayer::default());
    world.remove_resource::<minimap::MinimapImage>();
    if let Some(mut assets) = world.get_resource_mut::<terrain::TerrainAssets>() {
        assets.built = false;
    }
    world.insert_resource(HoveredCell::default());
    world.insert_resource(HighlightedCells::default());
    world.insert_resource(SelectedUnit::default());
    world.insert_resource(PlannedPath::default());
    world.insert_resource(FogOfWarEnabled::default());
    world.insert_resource(GridVisible::default());
    world.insert_resource(WireframeEnabled::default());
    // Stale cells queued last frame would index out of bounds on a smaller
    // new map.
    world.resource_mut::<Messages<MapEdited>>().clear();
}
