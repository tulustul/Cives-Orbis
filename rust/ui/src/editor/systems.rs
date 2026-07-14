//! Bevy-side editor logic: pointer arbitration, brush highlight, painting and
//! cell selection. Brush/mode state lives here; React only sends changes.

use std::collections::HashSet;

use bevy::prelude::*;
use bevy_react::{PointerCapture, ReactEvents, Request};
use data::{CellId, MapData, TileData};
use rendering::{
    FogOfWarEnabled, GridVisible, HighlightedCells, HoveredCell, MapEdited, SimState, WireframeEnabled,
    WorldMap, WorldPointerBlocked,
};

use crate::editor::messages::{
    EditorCellSelected, EditorGetPlayers, EditorMode, EditorPlayerInfo, EditorPlayers,
    EditorRevealAll, EditorSetBordersBrush, EditorSetBrush, EditorSetEnabled, EditorSetFogOfWar,
    EditorSetGridVisible, EditorSetMode, EditorSetWireframe, EditorUpdateCell,
};

#[derive(Resource)]
pub struct EditorState {
    /// The editor is opt-in; while disabled (game mode) the map click
    /// systems below are inert and `ui::game` owns the pointer.
    pub enabled: bool,
    pub mode: EditorMode,
    pub brush: EditorSetBrush,
    pub borders_brush: EditorSetBordersBrush,
    pub selected: Option<CellId>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: EditorMode::Tile,
            brush: EditorSetBrush::default(),
            borders_brush: EditorSetBordersBrush::default(),
            selected: None,
        }
    }
}

/// Mirrors bevy-react's pointer capture into the rendering-side gate, so
/// camera pan/zoom ignore the mouse while it interacts with the UI. Also
/// blocks over pointer-blocking bevy_ui nodes picked by `HoverMap` (e.g. the
/// diagnostics overlay), which bevy-react's capture knows nothing about.
/// bevy-react mirrors `FocusPolicy` into `Pickable.should_block_lower`
/// (`false` for plain pass-through containers like the full-screen React
/// root), and a `Node` with no `Pickable` at all blocks by bevy_ui default —
/// so "blocks lower" is exactly the "UI owns this pixel" signal.
pub fn sync_pointer_block(
    capture: Res<PointerCapture>,
    hover_map: Res<bevy::picking::hover::HoverMap>,
    ui_nodes: Query<Option<&bevy::picking::Pickable>, With<Node>>,
    mut blocked: ResMut<WorldPointerBlocked>,
) {
    let over_blocking_ui = hover_map
        .values()
        .flat_map(|hits| hits.keys())
        .any(|entity| match ui_nodes.get(*entity) {
            Ok(Some(pickable)) => pickable.should_block_lower,
            Ok(None) => true,
            Err(_) => false,
        });
    let captured = capture.is_captured() || over_blocking_ui;
    if blocked.0 != captured {
        blocked.0 = captured;
    }
}

/// Paint mode: highlight the brush footprint under the cursor. Tile mode:
/// highlight the hovered cell plus the current selection.
pub fn update_highlight(
    state: Res<EditorState>,
    hovered: Res<HoveredCell>,
    blocked: Res<WorldPointerBlocked>,
    map: Res<WorldMap>,
    mut highlighted: ResMut<HighlightedCells>,
) {
    let mut next = HashSet::new();
    if state.enabled
        && !blocked.0
        && let Some(cell) = hovered.0
    {
        match state.mode {
            EditorMode::Paint => {
                next.extend(
                    map.0
                        .grid
                        .cells_within(cell, state.brush.size.saturating_sub(1)),
                );
            }
            EditorMode::Borders => {
                next.extend(
                    map.0
                        .grid
                        .cells_within(cell, state.borders_brush.size.saturating_sub(1)),
                );
            }
            EditorMode::Tile => {
                next.insert(cell);
            }
        }
    }
    if state.enabled
        && state.mode == EditorMode::Tile
        && let Some(selected) = state.selected
    {
        next.insert(selected);
    }
    if highlighted.0 != next {
        highlighted.0 = next;
    }
}

/// Left-button painting. Stamps once per hovered cell per press, so holding
/// the button drag-paints without rewriting the same cells every frame.
pub fn paint(
    buttons: Res<ButtonInput<MouseButton>>,
    state: Res<EditorState>,
    hovered: Res<HoveredCell>,
    blocked: Res<WorldPointerBlocked>,
    mut map: ResMut<WorldMap>,
    mut edited: MessageWriter<MapEdited>,
    mut last_stamp: Local<Option<CellId>>,
) {
    // just_pressed also covers a press+release arriving within a single frame.
    let painting = buttons.pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Left);
    if !state.enabled || state.mode != EditorMode::Paint || blocked.0 || !painting {
        *last_stamp = None;
        return;
    }
    let Some(cell) = hovered.0 else {
        *last_stamp = None;
        return;
    };
    if *last_stamp == Some(cell) {
        return;
    }
    *last_stamp = Some(cell);

    let brush = &state.brush;
    let touches_tiles = brush.sea_level.is_some()
        || brush.land_form.is_some()
        || brush.climate.is_some()
        || brush.forest.is_some()
        || brush.wetlands.is_some();
    if !touches_tiles {
        return;
    }
    let cells = map.0.grid.cells_within(cell, brush.size.saturating_sub(1));
    for &target in &cells {
        apply_fields(
            map.0.get_mut(target),
            brush.sea_level,
            brush.land_form,
            brush.climate,
            brush.forest,
            brush.wetlands,
        );
    }
    edited.write(MapEdited { cells });
}

/// Left-button territory painting in Borders mode, with the same stamp dedup
/// as [`paint`]. Writes sim ownership; the `ResMut` write is what triggers the
/// borders-layer refresh via change detection.
pub fn paint_borders(
    buttons: Res<ButtonInput<MouseButton>>,
    state: Res<EditorState>,
    hovered: Res<HoveredCell>,
    blocked: Res<WorldPointerBlocked>,
    map: Res<WorldMap>,
    sim: Option<ResMut<SimState>>,
    mut last_stamp: Local<Option<CellId>>,
) {
    let painting = buttons.pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Left);
    if !state.enabled || state.mode != EditorMode::Borders || blocked.0 || !painting {
        *last_stamp = None;
        return;
    }
    let Some(cell) = hovered.0 else {
        *last_stamp = None;
        return;
    };
    if *last_stamp == Some(cell) {
        return;
    }
    *last_stamp = Some(cell);

    let Some(mut sim) = sim else {
        return;
    };
    let owner = state
        .borders_brush
        .player
        .filter(|&player| (player as usize) < sim.0.players.len())
        .map(sim::PlayerId);
    // A selection that doesn't resolve to a player must not silently erase.
    if state.borders_brush.player.is_some() && owner.is_none() {
        return;
    }
    for target in map
        .0
        .grid
        .cells_within(cell, state.borders_brush.size.saturating_sub(1))
    {
        sim.0.set_cell_owner(target, owner);
    }
}

/// Left-click cell selection in Tile mode; pushes the cell's values to React.
pub fn select(
    buttons: Res<ButtonInput<MouseButton>>,
    mut state: ResMut<EditorState>,
    hovered: Res<HoveredCell>,
    blocked: Res<WorldPointerBlocked>,
    map: Res<WorldMap>,
    events: ReactEvents,
) {
    if !state.enabled
        || state.mode != EditorMode::Tile
        || blocked.0
        || !buttons.just_pressed(MouseButton::Left)
    {
        return;
    }
    let Some(cell) = hovered.0 else {
        return;
    };
    state.selected = Some(cell);
    send_cell_selected(&events, &map.0, cell);
}

pub fn on_set_mode(message: On<EditorSetMode>, mut state: ResMut<EditorState>) {
    state.mode = message.event().mode;
}

/// Switches between editor and game mode. Mirrors the flag into
/// [`rendering::EditorActive`] (pan button mapping) and clears whichever
/// mode's selection state is going dormant.
pub fn on_set_enabled(
    message: On<EditorSetEnabled>,
    mut state: ResMut<EditorState>,
    mut active: ResMut<rendering::EditorActive>,
    mut highlighted: ResMut<HighlightedCells>,
    mut selected_unit: ResMut<rendering::SelectedUnit>,
    mut planned: ResMut<rendering::PlannedPath>,
) {
    let enabled = message.event().enabled;
    state.enabled = enabled;
    active.0 = enabled;
    if enabled {
        selected_unit.0 = None;
        planned.0 = None;
    } else {
        state.selected = None;
        highlighted.0.clear();
    }
}

pub fn on_set_brush(message: On<EditorSetBrush>, mut state: ResMut<EditorState>) {
    state.brush = message.event().clone();
}

pub fn on_set_borders_brush(
    message: On<EditorSetBordersBrush>,
    mut state: ResMut<EditorState>,
) {
    state.borders_brush = message.event().clone();
}

/// The player roster for the Borders tab. A mount can race game teardown;
/// answer an empty roster so the promise settles.
pub fn on_get_players(request: On<Request<EditorGetPlayers>>, sim: Option<Res<SimState>>) {
    let players = sim
        .map(|sim| {
            sim.0
                .players
                .iter()
                .map(|player| EditorPlayerInfo {
                    id: player.id.0,
                    name: nation_name(&player.nation_id),
                    primary: player.primary_color.clone(),
                    secondary: player.secondary_color.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    request.respond(EditorPlayers { players });
}

fn nation_name(nation_id: &str) -> String {
    data::nations()
        .iter()
        .find(|nation| nation.id == nation_id)
        .map(|nation| nation.name.clone())
        .unwrap_or_else(|| nation_id.to_string())
}

/// Reveals the whole map (explored, not visible). The `ResMut` write is what
/// triggers the fog texture refresh via change detection.
pub fn on_reveal_all(
    _: On<EditorRevealAll>,
    map: Option<Res<WorldMap>>,
    sim: Option<ResMut<SimState>>,
) {
    let (Some(map), Some(mut sim)) = (map, sim) else {
        return;
    };
    sim.0.explore_all(&map.0);
}

pub fn on_set_fog_of_war(
    message: On<EditorSetFogOfWar>,
    mut enabled: ResMut<FogOfWarEnabled>,
) {
    enabled.0 = message.event().enabled;
}

pub fn on_set_grid_visible(
    message: On<EditorSetGridVisible>,
    mut visible: ResMut<GridVisible>,
) {
    visible.0 = message.event().visible;
}

pub fn on_set_wireframe(
    message: On<EditorSetWireframe>,
    mut enabled: ResMut<WireframeEnabled>,
) {
    enabled.0 = message.event().enabled;
}

pub fn on_update_cell(
    message: On<EditorUpdateCell>,
    mut map: ResMut<WorldMap>,
    mut state: ResMut<EditorState>,
    mut edited: MessageWriter<MapEdited>,
    events: ReactEvents,
) {
    let update = message.event();
    if update.cell >= map.0.grid.cell_count {
        return;
    }
    let cell = CellId(update.cell);
    apply_fields(
        map.0.get_mut(cell),
        update.sea_level,
        update.land_form,
        update.climate,
        update.forest,
        update.wetlands,
    );
    edited.write(MapEdited { cells: vec![cell] });
    state.selected = Some(cell);
    send_cell_selected(&events, &map.0, cell);
}

fn apply_fields(
    tile: &mut TileData,
    sea_level: Option<data::SeaLevel>,
    land_form: Option<data::LandForm>,
    climate: Option<data::Climate>,
    forest: Option<bool>,
    wetlands: Option<bool>,
) {
    if let Some(sea_level) = sea_level {
        tile.sea_level = sea_level;
    }
    if let Some(land_form) = land_form {
        tile.land_form = land_form;
    }
    if let Some(climate) = climate {
        tile.climate = climate;
    }
    if let Some(forest) = forest {
        tile.forest = forest;
    }
    if let Some(wetlands) = wetlands {
        tile.wetlands = wetlands;
    }
}

fn send_cell_selected(events: &ReactEvents, map: &MapData, cell: CellId) {
    let tile = map.get(cell);
    events.send(&EditorCellSelected {
        cell: cell.0,
        sea_level: tile.sea_level,
        land_form: tile.land_form,
        climate: tile.climate,
        forest: tile.forest,
        wetlands: tile.wetlands,
    });
}
