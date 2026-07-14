//! Unit billboards: a badge quad tinted the player's primary color behind
//! the unit icon tinted the secondary color, anchored to the unit's cell.
//! Units are dynamic — they move and the globe flattens under them — so the
//! root transforms are recomputed CPU-side every frame from the globe
//! transform, and the quads billboard by copying the camera orientation.

mod overlay;

use std::collections::HashMap;

use bevy::prelude::*;
use data::CellId;

use crate::colors::player_color;
use crate::globe::{GlobeTransform, globe_radius};
use crate::{FogOfWarEnabled, GlobeCamera, MapScoped, SimState, WorldMap};
pub use overlay::{UnitOverlayGizmos, configure_overlay_gizmos, draw_unit_overlay};

/// Units float above terrain, borders and rivers.
const UNIT_LIFT: f32 = 5.0;
/// The icon child sits in front of its badge (local z = toward the camera
/// after billboarding).
const ICON_Z_OFFSET: f32 = 1.0;
/// The art is authored against 256px tiles and a cell is ≈256 world units
/// wide, so source pixels map 1:1 to world units.
const UNIT_SCALE: f32 = 1.0;
const BADGE_SIZE: Vec2 = Vec2::new(90.0, 99.0);
const SETTLER_ICON_SIZE: Vec2 = Vec2::new(52.0, 65.0);

const CIVILIAN_BADGE_TEXTURE: &str = "textures/units/unit-background-civilian.ktx2";
const SETTLER_ICON_TEXTURE: &str = "textures/units/unit-settler.ktx2";

/// The sim unit this billboard hierarchy renders. On the root entity; the
/// badge and icon quads are its children.
#[derive(Component)]
pub struct UnitSprite(pub sim::UnitId);

fn unit_material(
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    texture: &str,
    tint: Color,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: tint,
        base_color_texture: Some(asset_server.load(texture.to_string())),
        unlit: true,
        alpha_mode: AlphaMode::Mask(0.5),
        cull_mode: None,
        ..default()
    })
}

pub fn spawn_units(
    sim: Option<Res<SimState>>,
    fog_enabled: Res<FogOfWarEnabled>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    // Editor-only maps may have no simulation behind them.
    let Some(sim) = sim else {
        return;
    };
    for unit in &sim.0.units {
        let player = sim.0.player(unit.player);
        let (icon_texture, icon_size) = icon_appearance(&unit.definition_id);
        let badge = unit_material(
            &mut materials,
            &asset_server,
            badge_texture(&unit.definition_id),
            player_color(&player.primary_color),
        );
        let icon = unit_material(
            &mut materials,
            &asset_server,
            icon_texture,
            player_color(&player.secondary_color),
        );
        commands
            .spawn((
                UnitSprite(unit.id),
                MapScoped,
                Transform::IDENTITY,
                unit_visibility(&sim.0, unit.cell, fog_enabled.0),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(meshes.add(Rectangle::from_size(BADGE_SIZE * UNIT_SCALE))),
                    MeshMaterial3d(badge),
                ));
                parent.spawn((
                    Mesh3d(meshes.add(Rectangle::from_size(icon_size * UNIT_SCALE))),
                    MeshMaterial3d(icon),
                    Transform::from_xyz(0.0, 0.0, ICON_Z_OFFSET),
                ));
            });
    }
}

/// Anchors every unit to its cell through the flatten transform and turns it
/// toward the camera. Runs every frame — both the sim position and the
/// globe's shape under it can change.
pub fn position_units(
    map: Res<WorldMap>,
    sim: Res<SimState>,
    globe: Res<GlobeCamera>,
    transform: Res<GlobeTransform>,
    mut sprites: Query<(&UnitSprite, &mut Transform)>,
) {
    let radius = globe_radius(map.0.grid.cell_count) + UNIT_LIFT;
    let screen_up = globe.orientation * Vec3::Y;
    let cells: HashMap<sim::UnitId, CellId> =
        sim.0.units.iter().map(|unit| (unit.id, unit.cell)).collect();
    for (sprite, mut unit_transform) in &mut sprites {
        let Some(&cell) = cells.get(&sprite.0) else {
            continue;
        };
        let direction = Vec3::from(map.0.grid.centers[cell.0 as usize]);
        unit_transform.translation = transform.globe_to_world(direction * radius);
        // Lie flat on the (bent) surface like the old top-down sprites.
        unit_transform.rotation = transform.surface_frame(direction, screen_up);
    }
}

/// A unit is only shown while its cell is in the tracked player's view (the
/// TS units-layer fog mask); with fog off everything shows.
fn unit_visibility(sim: &sim::GameState, cell: CellId, fog_enabled: bool) -> Visibility {
    let hidden = fog_enabled
        && sim
            .tracked_player()
            .is_some_and(|player| !player.visible_cells.contains(&cell));
    if hidden { Visibility::Hidden } else { Visibility::default() }
}

/// Re-evaluates visibility whenever the sim or the fog switch change.
pub fn sync_unit_visibility(
    sim: Res<SimState>,
    fog_enabled: Res<FogOfWarEnabled>,
    mut sprites: Query<(&UnitSprite, &mut Visibility)>,
) {
    if !sim.is_changed() && !fog_enabled.is_changed() {
        return;
    }
    let cells: HashMap<sim::UnitId, CellId> =
        sim.0.units.iter().map(|unit| (unit.id, unit.cell)).collect();
    for (sprite, mut visibility) in &mut sprites {
        let Some(&cell) = cells.get(&sprite.0) else {
            continue;
        };
        *visibility = unit_visibility(&sim.0, cell, fog_enabled.0);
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
