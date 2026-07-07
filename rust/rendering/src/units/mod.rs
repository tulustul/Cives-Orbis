//! Unit sprites: a badge tinted the player's primary color behind the unit
//! icon tinted the secondary color, both centered on the unit's tile (the TS
//! `unitsDrawer` composition). Units are dynamic — they move — so unlike the
//! static decors they are regular sprite entities, not QuadStore quads;
//! moving one later is a `Transform` update on its [`UnitSprite`] root.

mod overlay;

use std::collections::HashMap;

use bevy::prelude::*;

use crate::layout::tile_center;
use crate::{FogOfWarEnabled, MapScoped, SimState};
pub use overlay::{UnitOverlayGizmos, configure_overlay_gizmos, draw_unit_overlay};

/// Units draw above every baked quad chunk (`QUADS_Z_BASE` = 10 plus the
/// y-sort term stays under ~12 on the largest maps), like the TS units layer
/// floating over the map.
const UNIT_Z: f32 = 20.0;
/// The icon child sits in front of its badge.
const ICON_Z_OFFSET: f32 = 0.1;
/// The art is authored against 256px tiles and a hex is ≈256 world units
/// wide, so source pixels map 1:1 to world units.
const UNIT_SCALE: f32 = 1.0;
const BADGE_SIZE: Vec2 = Vec2::new(90.0, 99.0);
const SETTLER_ICON_SIZE: Vec2 = Vec2::new(52.0, 65.0);

const CIVILIAN_BADGE_TEXTURE: &str = "textures/units/unit-background-civilian.ktx2";
const SETTLER_ICON_TEXTURE: &str = "textures/units/unit-settler.ktx2";

/// The sim unit this sprite hierarchy renders. On the root entity; the badge
/// and icon sprites are its children.
#[derive(Component)]
pub struct UnitSprite(pub sim::UnitId);

pub fn spawn_units(
    sim: Option<Res<SimState>>,
    fog_enabled: Res<FogOfWarEnabled>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
) {
    // Editor-only maps may have no simulation behind them.
    let Some(sim) = sim else {
        return;
    };
    for unit in &sim.0.units {
        let player = sim.0.player(unit.player);
        let (icon_texture, icon_size) = icon_appearance(&unit.definition_id);
        commands
            .spawn((
                UnitSprite(unit.id),
                MapScoped,
                Transform::from_translation(
                    tile_center(unit.tile.0, unit.tile.1).extend(UNIT_Z),
                ),
                unit_visibility(&sim.0, unit.tile, fog_enabled.0),
            ))
            .with_children(|parent| {
                parent.spawn(Sprite {
                    image: asset_server.load(badge_texture(&unit.definition_id)),
                    color: player_color(&player.primary_color),
                    custom_size: Some(BADGE_SIZE * UNIT_SCALE),
                    ..default()
                });
                parent.spawn((
                    Sprite {
                        image: asset_server.load(icon_texture),
                        color: player_color(&player.secondary_color),
                        custom_size: Some(icon_size * UNIT_SCALE),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, ICON_Z_OFFSET),
                ));
            });
    }
}

/// Snaps unit sprites to their sim tiles. Runs on `SimState` change — the
/// sim mutates through `ResMut<SimState>` (e.g. move execution in `ui`), so
/// change detection is the sync signal; no per-move message needed.
pub fn sync_unit_transforms(
    sim: Res<SimState>,
    mut sprites: Query<(&UnitSprite, &mut Transform)>,
) {
    let tiles: HashMap<sim::UnitId, (u32, u32)> =
        sim.0.units.iter().map(|unit| (unit.id, unit.tile)).collect();
    for (sprite, mut transform) in &mut sprites {
        let Some(&(x, y)) = tiles.get(&sprite.0) else {
            continue;
        };
        transform.translation = tile_center(x, y).extend(UNIT_Z);
    }
}

/// A unit sprite is only shown while its tile is in the tracked player's
/// view (the TS units-layer fog mask); with fog off everything shows.
fn unit_visibility(sim: &sim::GameState, tile: (u32, u32), fog_enabled: bool) -> Visibility {
    let hidden = fog_enabled
        && sim
            .tracked_player()
            .is_some_and(|player| !player.visible_tiles.contains(&tile));
    if hidden { Visibility::Hidden } else { Visibility::default() }
}

/// Re-evaluates sprite visibility whenever the sim or the fog switch change.
pub fn sync_unit_visibility(
    sim: Res<SimState>,
    fog_enabled: Res<FogOfWarEnabled>,
    mut sprites: Query<(&UnitSprite, &mut Visibility)>,
) {
    if !sim.is_changed() && !fog_enabled.is_changed() {
        return;
    }
    let tiles: HashMap<sim::UnitId, (u32, u32)> =
        sim.0.units.iter().map(|unit| (unit.id, unit.tile)).collect();
    for (sprite, mut visibility) in &mut sprites {
        let Some(&tile) = tiles.get(&sprite.0) else {
            continue;
        };
        *visibility = unit_visibility(&sim.0, tile, fog_enabled.0);
    }
}

fn badge_texture(definition_id: &str) -> &'static str {
    let military = data::unit_definitions()
        .get(definition_id)
        .is_some_and(data::UnitDefinition::is_military);
    if military {
        warn!("no military badge art yet, using the civilian badge for {definition_id}");
    }
    CIVILIAN_BADGE_TEXTURE
}

fn icon_appearance(definition_id: &str) -> (&'static str, Vec2) {
    if definition_id != "unit_settler" {
        warn!("no icon art for {definition_id}, using the settler icon");
    }
    (SETTLER_ICON_TEXTURE, SETTLER_ICON_SIZE)
}

fn player_color(hex: &str) -> Color {
    Srgba::hex(hex).map(Color::Srgba).unwrap_or(Color::WHITE)
}
