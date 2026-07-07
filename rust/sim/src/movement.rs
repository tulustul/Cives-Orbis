//! Land movement: per-edge action-point costs (ported from the TS
//! `computeMovementCosts`) and walking a unit along its stored path. Costs
//! are in half-AP integers — see [`crate::HALF_AP_PER_AP`]. Embark, attack
//! and roads don't exist yet; ZOC is inert in the TS original and is not
//! ported.

use data::{LandForm, MapData, SeaLevel};

use crate::{GameState, UnitId};

const BASE_COST: u32 = 2;
const HILLS_COST: u32 = 4;
const RIVER_CROSSING_COST: u32 = 6;
const ALONG_RIVER_COST: u32 = 1;

/// Cost in half-AP for a land unit to move from `from` onto the adjacent
/// tile `to`; `None` = impassable (water, mountains) or not adjacent.
pub fn move_cost_half(map: &MapData, from: (u32, u32), to: (u32, u32)) -> Option<u32> {
    let direction = map.direction_to(from, to)?;
    let target = map.get(to.0, to.1);
    if target.sea_level != SeaLevel::None || target.land_form == LandForm::Mountains {
        return None;
    }
    let source = map.get(from.0, from.1);
    // Branch order mirrors the TS original: hills skip the river cases.
    let mut cost = if target.land_form == LandForm::Hills {
        HILLS_COST
    } else if source.river_parts.contains(&direction) {
        RIVER_CROSSING_COST
    } else if !source.river_parts.is_empty() && !target.river_parts.is_empty() {
        ALONG_RIVER_COST
    } else {
        BASE_COST
    };
    if target.forest {
        cost *= 2;
    }
    Some(cost)
}

impl GameState {
    /// Walks the unit's stored path as far as its action points allow,
    /// re-validating every step (the map may have been edited since the path
    /// was found — a blocked step clears the rest of the path). Returns the
    /// tiles stepped onto.
    pub fn move_along_path(&mut self, id: UnitId, map: &MapData) -> Vec<(u32, u32)> {
        let Some(unit) = self.unit_mut(id) else {
            return Vec::new();
        };
        let mut stepped = Vec::new();
        while unit.ap_half_left > 0 {
            let Some(path) = unit.path.as_mut() else {
                break;
            };
            let Some(&next) = path.turns.first().and_then(|turn| turn.first()) else {
                unit.path = None;
                break;
            };
            let Some(cost) = move_cost_half(map, unit.tile, next) else {
                unit.path = None;
                break;
            };
            unit.ap_half_left -= cost.min(unit.ap_half_left);
            unit.tile = next;
            stepped.push(next);
            let turn = &mut path.turns[0];
            turn.remove(0);
            if turn.is_empty() {
                path.turns.remove(0);
            }
            if path.turns.is_empty() {
                unit.path = None;
            }
        }
        // Whatever remains continues on a future turn.
        if let Some(path) = unit.path.as_mut() {
            path.start_turn = 1;
        }
        if !stepped.is_empty() {
            self.update_visibility(map);
        }
        stepped
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use data::TileDirection;

    /// An all-land plains map.
    pub(crate) fn land_map(width: u32, height: u32) -> MapData {
        let mut map = MapData::new(width, height);
        for (x, y) in map.coords() {
            map.get_mut(x, y).sea_level = SeaLevel::None;
        }
        map
    }

    #[test]
    fn cost_table() {
        let mut map = land_map(10, 10);
        // Plains.
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(BASE_COST));
        // Hills.
        map.get_mut(3, 4).land_form = LandForm::Hills;
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(HILLS_COST));
        // Forest doubles.
        map.get_mut(3, 4).forest = true;
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(HILLS_COST * 2));
        map.get_mut(3, 4).land_form = LandForm::Plains;
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(BASE_COST * 2));
        map.get_mut(3, 4).forest = false;
        // Crossing a river edge.
        map.get_mut(2, 4).river_parts = vec![TileDirection::E];
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(RIVER_CROSSING_COST));
        // Moving along a river (both tiles have river parts, not across).
        map.get_mut(2, 4).river_parts = vec![TileDirection::W];
        map.get_mut(3, 4).river_parts = vec![TileDirection::W];
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(ALONG_RIVER_COST));
        // Hills ignore rivers (TS branch order).
        map.get_mut(3, 4).land_form = LandForm::Hills;
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), Some(HILLS_COST));
    }

    #[test]
    fn impassable_and_non_adjacent() {
        let mut map = land_map(10, 10);
        map.get_mut(3, 4).land_form = LandForm::Mountains;
        assert_eq!(move_cost_half(&map, (2, 4), (3, 4)), None);
        map.get_mut(1, 4).sea_level = SeaLevel::Shallow;
        assert_eq!(move_cost_half(&map, (2, 4), (1, 4)), None);
        assert_eq!(move_cost_half(&map, (2, 4), (5, 4)), None);
        assert_eq!(move_cost_half(&map, (2, 4), (2, 4)), None);
    }
}
