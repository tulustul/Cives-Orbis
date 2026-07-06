//! Bevy-side minimap wiring: the offscreen render target + camera behind the
//! React `<portal>`, and the handlers that recenter the main camera from
//! minimap clicks.

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_react::{PortalCamera, RenderTargets, Request};
use rendering::{MINIMAP_LAYER, MainCamera, MapScoped, WorldMap, map_bounds};

use crate::minimap::messages::{MinimapGetInfo, MinimapInfo, MinimapPan};

/// Render-target name shared with the React `<portal target=…>`.
const TARGET: &str = "minimap";

/// Matches the React UI panel background behind the letterboxed map.
const CLEAR_COLOR: Color = Color::srgb_u8(0x1e, 0x1e, 0x2e);

/// Registers the "minimap" render target and spawns the camera drawing the
/// simplified minimap scene into it. Runs per created map; re-creating an
/// existing render-target name replaces it.
pub fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    mut targets: ResMut<RenderTargets>,
    mut images: ResMut<Assets<Image>>,
) {
    // Live mode: the viewport rectangle moves every frame the user pans/zooms.
    let target = targets.create(&mut images, TARGET, default());
    let bounds = map_bounds(&map.0);
    commands.spawn((
        MapScoped,
        Camera2d,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(CLEAR_COLOR),
            ..default()
        },
        target.camera_target(),
        PortalCamera(TARGET.into()),
        Transform::from_translation(bounds.center().extend(0.0)),
        Projection::Orthographic(OrthographicProjection {
            // The whole map stays visible whatever the portal's aspect.
            scaling_mode: ScalingMode::AutoMin {
                min_width: bounds.width(),
                min_height: bounds.height(),
            },
            ..OrthographicProjection::default_2d()
        }),
        RenderLayers::layer(MINIMAP_LAYER),
    ));
}

pub fn on_pan(
    message: On<MinimapPan>,
    map: Option<Res<WorldMap>>,
    camera: Single<&mut Transform, With<MainCamera>>,
) {
    // A click can race game teardown; without a map there is nothing to pan.
    let Some(map) = map else {
        return;
    };
    let pan = message.event();
    let bounds = map_bounds(&map.0);
    let x = bounds.min.x + pan.x.clamp(0.0, 1.0) * bounds.width();
    let y = bounds.max.y - pan.y.clamp(0.0, 1.0) * bounds.height();
    let mut transform = camera.into_inner();
    transform.translation.x = x;
    transform.translation.y = y;
}

pub fn on_get_info(request: On<Request<MinimapGetInfo>>, map: Option<Res<WorldMap>>) {
    // A mount can race game teardown; answer something so the promise settles.
    let aspect = map
        .map(|map| {
            let bounds = map_bounds(&map.0);
            bounds.width() / bounds.height()
        })
        .unwrap_or(1.0);
    request.respond(MinimapInfo { aspect });
}
