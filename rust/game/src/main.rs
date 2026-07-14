//! The playable game: glues sim, rendering, ui and ai into a Bevy app.

use bevy::camera::visibility::ViewVisibility;
use bevy::dev_tools::diagnostics_overlay::{
    DiagnosticsOverlay, DiagnosticsOverlayItem, DiagnosticsOverlayPlane, DiagnosticsOverlayPlugin,
    DiagnosticsOverlayStatistic,
};
use bevy::diagnostic::{
    Diagnostic, DiagnosticPath, Diagnostics, DiagnosticsStore, EntityCountDiagnosticsPlugin,
    FrameTimeDiagnosticsPlugin, RegisterDiagnostic, SystemInformationDiagnosticsPlugin,
};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::settings::{WgpuFeatures, WgpuSettings};
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
use rendering::MapRenderingPlugin;
use ui::NewGameRequest;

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

    let mut window = Window::default();
    if std::env::var("CIVES_SCREENSHOT").is_ok() {
        window.resolution = (1600, 900).into();
    }
    // Uncapped frame rate, for measuring real frame cost.
    if std::env::var("CIVES_NO_VSYNC").is_ok() {
        window.present_mode = bevy::window::PresentMode::AutoNoVsync;
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                // POLYGON_MODE_LINE + IMMEDIATES are required by Bevy's
                // WireframePlugin (the editor's Wireframe toggle); without
                // them the plugin silently no-ops. Native desktop backends
                // support both.
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        features: WgpuFeatures::POLYGON_MODE_LINE | WgpuFeatures::IMMEDIATES,
                        ..default()
                    }
                    .into(),
                    ..default()
                }),
        )
        .add_plugins(MapRenderingPlugin)
        .add_plugins(ui::GameUiPlugin)
        .add_plugins((
            FrameTimeDiagnosticsPlugin::default(),
            EntityCountDiagnosticsPlugin::default(),
            SystemInformationDiagnosticsPlugin,
            RenderDiagnosticsPlugin,
            DiagnosticsOverlayPlugin,
        ))
        .register_diagnostic(Diagnostic::new(VISIBLE_ENTITIES))
        .add_systems(Startup, (autostart, spawn_diagnostics_overlays))
        .add_systems(Last, measure_visible_entities)
        .add_systems(
            Update,
            (
                spawn_render_passes_overlay,
                cascade_overlay_windows,
                hide_diagnostics_overlays_by_default,
                toggle_diagnostics_overlays,
                dev_screenshot,
            ),
        )
        .run();
}

/// The game normally starts at the main menu with no map. CIVES_SCREENSHOT
/// (the CLI rendering-inspection flow) and CIVES_AUTOSTART skip it by queueing
/// a default game through the same path the menu uses; CIVES_AUTOSTART=0
/// forces the menu even under CIVES_SCREENSHOT (to inspect the menu itself).
fn autostart(mut commands: Commands) {
    let autostart = match std::env::var("CIVES_AUTOSTART") {
        Ok(value) => value != "0",
        Err(_) => std::env::var("CIVES_SCREENSHOT").is_ok(),
    };
    if !autostart {
        return;
    }
    // CIVES_CELLS overrides the autostarted world size (perf testing).
    let cells = std::env::var("CIVES_CELLS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5000);
    commands.insert_resource(NewGameRequest {
        cells,
        sea_level: 0.0,
    });
}

/// Entities whose `ViewVisibility` passed culling this frame — "drawn" vs the
/// `entity_count` total. (True draw-call counts aren't exposed by Bevy; the
/// per-pass GPU times in the Render window are the closest signal.)
const VISIBLE_ENTITIES: DiagnosticPath = DiagnosticPath::const_new("visible_entities");

const OVERLAY_CASCADE_OFFSET: f32 = 32.0;
const OVERLAY_CASCADE_STEP: f32 = 28.0;

fn spawn_diagnostics_overlays(mut commands: Commands) {
    commands.spawn(DiagnosticsOverlay::fps());
    commands.spawn(DiagnosticsOverlay::new(
        "Entities",
        vec![
            DiagnosticsOverlayItem {
                path: EntityCountDiagnosticsPlugin::ENTITY_COUNT,
                statistic: DiagnosticsOverlayStatistic::Value,
                precision: 0,
            },
            DiagnosticsOverlayItem {
                path: VISIBLE_ENTITIES,
                statistic: DiagnosticsOverlayStatistic::Value,
                precision: 0,
            },
        ],
    ));
    commands.spawn(DiagnosticsOverlay::new(
        "System",
        vec![
            DiagnosticsOverlayItem {
                path: SystemInformationDiagnosticsPlugin::PROCESS_CPU_USAGE,
                statistic: DiagnosticsOverlayStatistic::Smoothed,
                precision: 1,
            },
            DiagnosticsOverlayItem {
                path: SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE,
                statistic: DiagnosticsOverlayStatistic::Value,
                precision: 0,
            },
        ],
    ));
}

fn measure_visible_entities(mut diagnostics: Diagnostics, visibles: Query<&ViewVisibility>) {
    let count = visibles
        .iter()
        .filter(|visibility| visibility.get())
        .count();
    diagnostics.add_measurement(&VISIBLE_ENTITIES, || count as f64);
}

/// The render-pass diagnostics ("render/<pass>/elapsed_{cpu,gpu}") only exist
/// once `RenderDiagnosticsPlugin` has recorded a frame, so this window is
/// built from whatever paths have appeared instead of a hardcoded list.
fn spawn_render_passes_overlay(
    mut commands: Commands,
    store: Res<DiagnosticsStore>,
    mut spawned: Local<bool>,
) {
    if *spawned {
        return;
    }
    let mut items: Vec<DiagnosticsOverlayItem> = store
        .iter()
        .filter(|diagnostic| diagnostic.path().as_str().starts_with("render/"))
        .map(|diagnostic| DiagnosticsOverlayItem {
            path: diagnostic.path().clone(),
            statistic: DiagnosticsOverlayStatistic::Smoothed,
            precision: 2,
        })
        .collect();
    if items.is_empty() {
        return;
    }
    items.sort_by(|a, b| a.path.as_str().cmp(b.path.as_str()));
    commands.spawn(DiagnosticsOverlay::new("Render passes", items));
    *spawned = true;
}

/// Every overlay window spawns hardcoded at the same top-left offset; cascade
/// them so they land distinguishable and draggable instead of stacked.
fn cascade_overlay_windows(
    mut windows: Query<&mut Node, (With<DiagnosticsOverlay>, Added<Node>)>,
    mut index: Local<f32>,
) {
    for mut node in &mut windows {
        node.left = Val::Px(OVERLAY_CASCADE_OFFSET + *index * OVERLAY_CASCADE_STEP);
        node.top = Val::Px(OVERLAY_CASCADE_OFFSET + *index * OVERLAY_CASCADE_STEP);
        *index += 1.0;
    }
}

/// The diagnostics windows start hidden — F3 shows them. CIVES_DIAG keeps
/// them visible from the start (perf numbers in CIVES_SCREENSHOT captures,
/// where F3 isn't available).
fn hide_diagnostics_overlays_by_default(
    mut planes: Query<&mut Visibility, Added<DiagnosticsOverlayPlane>>,
) {
    if std::env::var("CIVES_DIAG").is_ok() {
        return;
    }
    for mut visibility in &mut planes {
        *visibility = Visibility::Hidden;
    }
}

/// F3 shows/hides all diagnostics windows at once.
fn toggle_diagnostics_overlays(
    keys: Res<ButtonInput<KeyCode>>,
    plane: Single<&mut Visibility, With<DiagnosticsOverlayPlane>>,
) {
    if !keys.just_pressed(KeyCode::F3) {
        return;
    }
    let mut visibility = plane.into_inner();
    *visibility = match *visibility {
        Visibility::Hidden => Visibility::Inherited,
        _ => Visibility::Hidden,
    };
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
