//! Land movement: per-edge action-point costs (ported from the TS
//! `computeMovementCosts`) and walking a unit along its stored path. Costs
//! are in half-AP integers — see [`crate::HALF_AP_PER_AP`]. Embark, attack
//! and roads don't exist yet; ZOC is inert in the TS original and is not
//! ported.

use data::{CellId, LandForm, MapData, SeaLevel};

use crate::{GameState, UnitId};

const BASE_COST: u32 = 2;
const HILLS_COST: u32 = 4;
const RIVER_CROSSING_COST: u32 = 6;
const ALONG_RIVER_COST: u32 = 1;

/// Cost in half-AP for a land unit to move from `from` onto the adjacent
/// cell `to`; `None` = impassable (water, mountains) or not adjacent.
pub fn move_cost_half(map: &MapData, from: CellId, to: CellId) -> Option<u32> {
    let edge = map.grid.edge_between(from, to)?;
    let target = map.get(to);
    if target.sea_level != SeaLevel::None || target.land_form == LandForm::Mountains {
        return None;
    }
    // Branch order mirrors the TS original: hills skip the river cases.
    let mut cost = if target.land_form == LandForm::Hills {
        HILLS_COST
    } else if map.has_river(edge) {
        RIVER_CROSSING_COST
    } else if map.cell_touches_river(from) && map.cell_touches_river(to) {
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
    /// cells stepped onto.
    pub fn move_along_path(&mut self, id: UnitId, map: &MapData) -> Vec<CellId> {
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
            let Some(cost) = move_cost_half(map, unit.cell, next) else {
                unit.path = None;
                break;
            };
            unit.ap_half_left -= cost.min(unit.ap_half_left);
            unit.cell = next;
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
    use data::SphereGrid;

    /// An all-land plains map on a seeded 500-cell (or given size) globe.
    pub(crate) fn land_map(cells: u32) -> MapData {
        let mut map = MapData::new(SphereGrid::build(cells, 1));
        for cell in map.grid.cells() {
            map.get_mut(cell).sea_level = SeaLevel::None;
        }
        map
    }

    /// Some cell exactly `hops` BFS steps from `from`.
    pub(crate) fn cell_at_distance(map: &MapData, from: CellId, hops: u32) -> CellId {
        let inner = map.grid.cells_within(from, hops - 1);
        *map.grid
            .cells_within(from, hops)
            .iter()
            .find(|cell| inner.binary_search(cell).is_err())
            .expect("no cell at that distance")
    }

    /// Flags a river on some boundary edge of `cell` that is not shared with
    /// any of the `avoid` cells — the cell "touches" a river without putting
    /// one across the walked edges.
    pub(crate) fn touch_river(map: &mut MapData, cell: CellId, avoid: &[CellId]) {
        let slot = (0..map.grid.degree(cell))
            .find(|&i| !avoid.contains(&map.grid.neighbours(cell)[i]))
            .expect("no free edge for a river");
        let edge = map.grid.edges_of(cell)[slot];
        map.river_edges[edge.0 as usize] = true;
    }

    #[test]
    fn cost_table() {
        let mut map = land_map(500);
        let from = CellId(100);
        let to = map.grid.neighbours(from)[0];
        // Plains.
        assert_eq!(move_cost_half(&map, from, to), Some(BASE_COST));
        // Hills.
        map.get_mut(to).land_form = LandForm::Hills;
        assert_eq!(move_cost_half(&map, from, to), Some(HILLS_COST));
        // Forest doubles.
        map.get_mut(to).forest = true;
        assert_eq!(move_cost_half(&map, from, to), Some(HILLS_COST * 2));
        map.get_mut(to).land_form = LandForm::Plains;
        assert_eq!(move_cost_half(&map, from, to), Some(BASE_COST * 2));
        map.get_mut(to).forest = false;
        // Crossing a river on the shared edge.
        let edge = map.grid.edge_between(from, to).unwrap();
        map.river_edges[edge.0 as usize] = true;
        assert_eq!(move_cost_half(&map, from, to), Some(RIVER_CROSSING_COST));
        // Moving along a river (both cells touch one, not across it).
        map.river_edges[edge.0 as usize] = false;
        touch_river(&mut map, from, &[to]);
        touch_river(&mut map, to, &[from]);
        assert_eq!(move_cost_half(&map, from, to), Some(ALONG_RIVER_COST));
        // Hills ignore rivers (TS branch order).
        map.get_mut(to).land_form = LandForm::Hills;
        assert_eq!(move_cost_half(&map, from, to), Some(HILLS_COST));
    }

    #[test]
    fn impassable_and_non_adjacent() {
        let mut map = land_map(500);
        let from = CellId(100);
        let neighbours: Vec<CellId> = map.grid.neighbours(from).to_vec();
        map.get_mut(neighbours[0]).land_form = LandForm::Mountains;
        assert_eq!(move_cost_half(&map, from, neighbours[0]), None);
        map.get_mut(neighbours[1]).sea_level = SeaLevel::Shallow;
        assert_eq!(move_cost_half(&map, from, neighbours[1]), None);
        let far = cell_at_distance(&map, from, 3);
        assert_eq!(move_cost_half(&map, from, far), None);
        assert_eq!(move_cost_half(&map, from, from), None);
    }
}
