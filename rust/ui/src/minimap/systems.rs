//! Bevy-side minimap wiring: the offscreen render target + camera behind the
//! React `<portal>`, and the pan handler re-aiming the globe camera from
//! minimap clicks. The minimap scene itself (the equirectangular image and
//! the view footprint) lives in `rendering::minimap`.

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_react::{PortalCamera, RenderTargets, Request};
use rendering::{GlobeCamera, MINIMAP_LAYER, MINIMAP_WORLD_SIZE, MapScoped, uv_to_direction};

use crate::minimap::messages::{MinimapGetInfo, MinimapInfo, MinimapPan};

/// Render-target name shared with the React `<portal target=…>`.
const TARGET: &str = "minimap";

/// Matches the React UI panel background behind the letterboxed map.
const CLEAR_COLOR: Color = Color::srgb_u8(0x1e, 0x1e, 0x2e);

/// Registers the "minimap" render target and spawns the camera drawing the
/// minimap scene into it. Runs per created map; re-creating an existing
/// render-target name replaces it.
pub fn setup(
    mut commands: Commands,
    mut targets: ResMut<RenderTargets>,
    mut images: ResMut<Assets<Image>>,
) {
    let target = targets.create(&mut images, TARGET, default());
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
        Projection::Orthographic(OrthographicProjection {
            // The whole equirect map stays visible whatever the portal's
            // aspect.
            scaling_mode: ScalingMode::AutoMin {
                min_width: MINIMAP_WORLD_SIZE.x,
                min_height: MINIMAP_WORLD_SIZE.y,
            },
            ..OrthographicProjection::default_2d()
        }),
        RenderLayers::layer(MINIMAP_LAYER),
    ));
}

/// Re-aims the globe camera at the clicked point of the equirect map.
pub fn on_pan(message: On<MinimapPan>, globe: Option<ResMut<GlobeCamera>>) {
    // A click can race game teardown; without a camera there is nothing to
    // pan.
    let Some(mut globe) = globe else {
        return;
    };
    let pan = message.event();
    let uv = Vec2::new(pan.x.clamp(0.0, 1.0), pan.y.clamp(0.0, 1.0));
    let target = uv_to_direction(uv);
    globe.aim_north_up(target);
}

pub fn on_get_info(request: On<Request<MinimapGetInfo>>) {
    request.respond(MinimapInfo {
        aspect: MINIMAP_WORLD_SIZE.x / MINIMAP_WORLD_SIZE.y,
    });
}
