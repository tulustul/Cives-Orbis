//! The playable game: glues sim, rendering, ui and ai into a Bevy app.

use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
use map_generation::{GeneratorOptions, generate_map};
use rendering::{MapRenderingPlugin, WorldMap};

const SCREENSHOT_AT_SECS: f32 = 3.0;
const SCREENSHOT_EXIT_MARGIN_SECS: f32 = 2.0;

fn main() {
    // `cargo run -p game -- --export-bindings <path>` writes the typed React
    // client and exits (used by `npm run bevy:generate` in ui/react).
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--export-bindings") {
        let path = args
            .next()
            .expect("--export-bindings requires an output path");
        ui::export_typescript_bindings(&path).expect("failed to write TypeScript bindings");
        println!("wrote React bindings to {path}");
        return;
    }

    let seed = std::env::var("CIVES_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(rand::random::<u64>);
    println!("map seed: {seed}");
    let map = generate_map(&GeneratorOptions {
        seed,
        width: 200,
        height:120,
        ..Default::default()
    });
    let mut window = Window::default();
    if std::env::var("CIVES_SCREENSHOT").is_ok() {
        window.resolution = (1600, 900).into();
    }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins(MapRenderingPlugin)
        .add_plugins(ui::GameUiPlugin)
        .insert_resource(WorldMap(map))
        .add_systems(Update, dev_screenshot)
        .run();
}

const SECOND_SHOT_OFFSET_SECS: f32 = 0.75;

/// With CIVES_SCREENSHOT=<path> set, saves a screenshot shortly after startup
/// (CIVES_SCREENSHOT_AT overrides the capture second) and exits. An optional
/// CIVES_SCREENSHOT_B=<path> captures a second, later frame in the same run —
/// for diffing animations. Used to inspect rendering from the command line.
fn dev_screenshot(
    mut commands: Commands,
    time: Res<Time>,
    mut shots_taken: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(path) = std::env::var("CIVES_SCREENSHOT") else {
        return;
    };
    let capture_at = std::env::var("CIVES_SCREENSHOT_AT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(SCREENSHOT_AT_SECS);
    let second_path = std::env::var("CIVES_SCREENSHOT_B").ok();
    let elapsed = time.elapsed_secs();

    if *shots_taken == 0 && elapsed > capture_at {
        *shots_taken = 1;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
        return;
    }
    let mut finished_at = capture_at;
    if let Some(second_path) = second_path {
        finished_at = capture_at + SECOND_SHOT_OFFSET_SECS;
        if *shots_taken == 1 && elapsed > finished_at {
            *shots_taken = 2;
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(second_path));
            return;
        }
    }
    if elapsed > finished_at + SCREENSHOT_EXIT_MARGIN_SECS {
        exit.write(AppExit::Success);
    }
}
