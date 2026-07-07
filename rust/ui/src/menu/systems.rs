//! Game lifecycle driven by the main menu: create/destroy/quit commands.
//! All state changes funnel through [`apply_game_commands`] — the single
//! place in the app that builds or clears a game.

use bevy::prelude::*;
use bevy_react::{ReactEvents, Request};
use map_generation::{GeneratorOptions, generate_map};
use rendering::{SimState, WorldMap, WorldMapCreated, clear_map_scene};

use crate::editor::EditorState;
use crate::menu::messages::{
    GameDestroy, GameGetState, GameNew, GameNextTurn, GameQuit, GameState, GameStateChanged,
    GameTurnChanged,
};

const MIN_MAP_EDGE: u32 = 8;
const MAX_MAP_EDGE: u32 = 512;
/// One human (player 0, the tracked player) plus AI-to-be opponents; all of
/// them paintable in the editor's Borders tab.
const PLAYER_COUNT: usize = 8;

/// A queued "start a new game" command, consumed by [`apply_game_commands`].
/// Inserted by the React `game.new` handler and by the dev autostart.
#[derive(Resource)]
pub struct NewGameRequest {
    pub width: u32,
    pub height: u32,
    pub sea_level: f64,
}

/// A queued "destroy the running game" command.
#[derive(Resource, Default)]
pub struct DestroyGameRequest;

pub fn on_new_game(message: On<GameNew>, mut commands: Commands) {
    let request = message.event();
    commands.insert_resource(NewGameRequest {
        width: request.width.clamp(MIN_MAP_EDGE, MAX_MAP_EDGE),
        height: request.height.clamp(MIN_MAP_EDGE, MAX_MAP_EDGE),
        sea_level: request.sea_level,
    });
}

pub fn on_destroy(_message: On<GameDestroy>, mut commands: Commands) {
    commands.insert_resource(DestroyGameRequest);
}

pub fn on_quit(_message: On<GameQuit>, mut exit: MessageWriter<AppExit>) {
    exit.write(AppExit::Success);
}

pub fn on_get_state(
    request: On<Request<GameGetState>>,
    map: Option<Res<WorldMap>>,
    sim: Option<Res<SimState>>,
) {
    request.respond(GameState {
        running: map.is_some(),
        turn: sim.map(|sim| sim.0.turn),
    });
}

/// Ends the turn and pushes the new turn number to React.
pub fn on_next_turn(
    _message: On<GameNextTurn>,
    map: Option<Res<WorldMap>>,
    sim: Option<ResMut<SimState>>,
    events: ReactEvents,
) {
    let (Some(map), Some(mut sim)) = (map, sim) else {
        return;
    };
    sim.0.next_turn(&map.0);
    events.send(&GameTurnChanged { turn: sim.0.turn });
}

/// The single lifecycle driver. Destroy and create never happen in the same
/// frame: a `game.new` over a running game tears it down first and builds the
/// new world next frame, so React always sees a clean stopped→running
/// transition (which remounts the map-dependent UI).
pub fn apply_game_commands(world: &mut World) {
    let destroy = world.remove_resource::<DestroyGameRequest>().is_some();
    if world.contains_resource::<WorldMap>()
        && (destroy || world.contains_resource::<NewGameRequest>())
    {
        destroy_game(world);
        return;
    }
    let Some(request) = world.remove_resource::<NewGameRequest>() else {
        return;
    };
    let seed = resolve_seed();
    println!("map seed: {seed}");
    let map = generate_map(&GeneratorOptions {
        seed,
        width: request.width,
        height: request.height,
        sea_level: request.sea_level,
        ..Default::default()
    });
    let starting = map_generation::generate_starting_locations(&map, PLAYER_COUNT, seed);
    let state = sim::GameState::new_game(seed, &map, &starting);
    for (player, unit) in state.players.iter().zip(&state.units) {
        println!("player nation: {}, start: {:?}", player.nation_id, unit.tile);
    }
    world.insert_resource(SimState(state));
    world.insert_resource(WorldMap(map));
    world.write_message(WorldMapCreated);
}

/// THE single teardown: everything owning game state clears here.
fn destroy_game(world: &mut World) {
    clear_map_scene(world);
    world.insert_resource(EditorState::default());
    world.insert_resource(rendering::EditorActive::default());
}

/// CIVES_SEED fixes the seed for every game of the run (dev/screenshots).
fn resolve_seed() -> u64 {
    std::env::var("CIVES_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(rand::random::<u64>)
}

/// Tells React whenever the game starts existing or stops. Runs right after
/// [`apply_game_commands`], so the event and the world change land in the
/// same frame.
pub fn emit_state_changed(
    map: Option<Res<WorldMap>>,
    events: ReactEvents,
    mut last: Local<Option<bool>>,
) {
    let running = map.is_some();
    if *last == Some(running) {
        return;
    }
    *last = Some(running);
    events.send(&GameStateChanged { running });
}
