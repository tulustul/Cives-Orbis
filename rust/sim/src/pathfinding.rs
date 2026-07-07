//! A* pathfinding over the hex map with turn-aware costs.
//!
//! Ported from the TS `findPath` with a reworked cost model. Action points
//! are integer half-points (see [`crate::HALF_AP_PER_AP`]) and the charge for
//! a step is `min(edge_cost, ap_left)` — a move is allowed whenever any AP
//! remains, matching the TS *execution* semantics (its pathfinder charged a
//! flat full turn instead, inconsistently with execution).
//!
//! Search cost is `g = turn * M + spent` where `M` is the full-turn budget in
//! half-points and `spent = M - ap_left`; a state with `ap_left == 0` is the
//! same as next turn at full AP, preserving `g`. This makes the search exact
//! with plain per-tile keying:
//! - `g` alone encodes the state: `ap_left = M - g % M` (normalized to 1..=M).
//! - `g' = g + min(cost, M - g % M)` is monotone non-decreasing in `g`
//!   (within a turn it is `min(g + cost, turn boundary)`, and later turns
//!   start past earlier boundaries), so the cheapest arrival at a tile
//!   dominates every continuation — the TS version's tile-keyed `costsFoFar`
//!   with path-dependent costs was not sound.
//! - Every step charges at least one half-point, so `hex_distance` is an
//!   admissible, consistent heuristic (the TS heuristic assumed a minimum
//!   edge cost of a full AP and could overestimate across river networks).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use data::{MapData, hex_distance};

use crate::{Unit, move_cost_half};

/// A planned route as per-turn buckets of the tiles entered (the start tile
/// is not included). Bucket `i` is walked on turn `start_turn + i`; buckets
/// are never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitPath {
    /// 0 while the unit still has AP this turn, 1 otherwise (TS `startTurn`).
    pub start_turn: u32,
    pub turns: Vec<Vec<(u32, u32)>>,
}

/// Cheapest-in-turns path from the unit's tile to `dest`, or `None` when
/// unreachable (or `dest` is the start tile / out of bounds).
pub fn find_path(map: &MapData, unit: &Unit, dest: (u32, u32)) -> Option<UnitPath> {
    if dest == unit.tile || dest.0 >= map.width || dest.1 >= map.height {
        return None;
    }
    let m = unit.max_ap_half();
    let start_g = m - unit.ap_half_left.min(m);

    let size = (map.width * map.height) as usize;
    let mut best_g = vec![u32::MAX; size];
    let mut parent: Vec<Option<(u32, u32)>> = vec![None; size];
    let mut closed = vec![false; size];
    // Reverse-ordered by f = g + heuristic; the (x, y) tie-break keeps pop
    // order — and thus the chosen path among equals — deterministic.
    let mut open = BinaryHeap::new();

    best_g[map.index(unit.tile.0, unit.tile.1)] = start_g;
    open.push(Reverse((start_g + hex_distance(unit.tile, dest), unit.tile.0, unit.tile.1)));

    while let Some(Reverse((_, x, y))) = open.pop() {
        let index = map.index(x, y);
        if closed[index] {
            continue;
        }
        closed[index] = true;
        if (x, y) == dest {
            return Some(reconstruct(map, unit, &parent, &best_g, dest, m));
        }
        let g = best_g[index];
        let ap_left = m - g % m;
        for neighbour in map.neighbours(x, y) {
            let neighbour_index = map.index(neighbour.0, neighbour.1);
            if closed[neighbour_index] {
                continue;
            }
            let Some(cost) = move_cost_half(map, (x, y), neighbour) else {
                continue;
            };
            let next_g = g + cost.min(ap_left);
            if next_g < best_g[neighbour_index] {
                best_g[neighbour_index] = next_g;
                parent[neighbour_index] = Some((x, y));
                open.push(Reverse((
                    next_g + hex_distance(neighbour, dest),
                    neighbour.0,
                    neighbour.1,
                )));
            }
        }
    }
    None
}

fn reconstruct(
    map: &MapData,
    unit: &Unit,
    parent: &[Option<(u32, u32)>],
    best_g: &[u32],
    dest: (u32, u32),
    m: u32,
) -> UnitPath {
    let mut tiles = Vec::new();
    let mut tile = dest;
    while tile != unit.tile {
        tiles.push(tile);
        tile = parent[map.index(tile.0, tile.1)].expect("broken parent chain");
    }
    tiles.reverse();

    let start_turn = if unit.ap_half_left > 0 { 0 } else { 1 };
    let mut turns: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut last_turn = u32::MAX;
    for tile in tiles {
        // An arrival at cost g happens on turn (g - 1) / M: turn T covers
        // g in (T*M, (T+1)*M], and g > 0 since every step charges something.
        let turn = (best_g[map.index(tile.0, tile.1)] - 1) / m;
        if turn != last_turn {
            turns.push(Vec::new());
            last_turn = turn;
        }
        turns.last_mut().unwrap().push(tile);
    }
    UnitPath { start_turn, turns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameState, PlayerId};
    use data::{LandForm, SeaLevel, TileDirection};

    fn land_map(width: u32, height: u32) -> MapData {
        let mut map = MapData::new(width, height);
        for (x, y) in map.coords() {
            map.get_mut(x, y).sea_level = SeaLevel::None;
        }
        map
    }

    /// A settler (2 AP -> M = 4) on the given tile.
    fn settler_at(tile: (u32, u32)) -> Unit {
        Unit {
            id: crate::UnitId(0),
            definition_id: "unit_settler".to_string(),
            player: PlayerId(0),
            tile,
            ap_half_left: 4,
            path: None,
        }
    }

    #[test]
    fn straight_plains_path_buckets_two_tiles_per_turn() {
        let map = land_map(12, 5);
        let unit = settler_at((2, 2));
        let path = find_path(&map, &unit, (7, 2)).unwrap();
        assert_eq!(path.start_turn, 0);
        assert_eq!(
            path.turns,
            vec![
                vec![(3, 2), (4, 2)],
                vec![(5, 2), (6, 2)],
                vec![(7, 2)],
            ]
        );
    }

    #[test]
    fn terrain_changes_bucketing() {
        // A single-row corridor: no way around the expensive tile.
        let mut map = land_map(12, 1);
        map.get_mut(3, 0).forest = true;
        map.get_mut(3, 0).land_form = LandForm::Hills;
        let unit = settler_at((2, 0));
        let path = find_path(&map, &unit, (4, 0)).unwrap();
        // Hills forest costs 8, capped to the 4 available -> consumes turn 0.
        assert_eq!(path.turns, vec![vec![(3, 0)], vec![(4, 0)]]);
    }

    #[test]
    fn unreachable_and_degenerate_destinations() {
        let mut map = land_map(9, 9);
        // A mountain ring around the start.
        for tile in map.tiles_in_range(4, 4, 2) {
            if data::hex_distance((4, 4), tile) == 2 {
                map.get_mut(tile.0, tile.1).land_form = LandForm::Mountains;
            }
        }
        let unit = settler_at((4, 4));
        assert!(find_path(&map, &unit, (8, 8)).is_none());
        assert!(find_path(&map, &unit, (4, 4)).is_none());
        assert!(find_path(&map, &unit, (100, 4)).is_none());
    }

    /// The TS heuristic assumed a minimum edge cost of 1 AP and could skip
    /// cheap river corridors; the half-point heuristic must find them.
    #[test]
    fn along_river_detour_beats_straight_forest() {
        // Two rows: row 0 is a forest slog (4 half-AP per tile), row 1 a
        // river corridor (0.5 AP per tile along it). The optimal route drops
        // into the river and pops back out.
        let mut map = land_map(12, 2);
        for x in 2..=9 {
            map.get_mut(x, 0).forest = true;
        }
        // The river runs along the row's south edges, so east-west movement
        // inside the corridor never crosses it.
        for x in 0..12 {
            map.get_mut(x, 1).river_parts = vec![TileDirection::SW, TileDirection::SE];
        }
        let unit = settler_at((1, 0));
        let path = find_path(&map, &unit, (10, 0)).unwrap();
        let all: Vec<(u32, u32)> = path.turns.concat();
        let river_tiles = all.iter().filter(|tile| tile.1 == 1).count();
        assert!(river_tiles >= 6, "expected the river corridor, got {all:?}");
        // Straight through the forest: 9 tiles x 4 half-AP = 9 turns. Via the
        // river the trip fits in a fraction of that.
        assert!(path.turns.len() <= 4, "took {} turns: {all:?}", path.turns.len());
    }

    /// A unit with a sliver of AP can still enter an expensive tile — search
    /// and execution agree.
    #[test]
    fn last_step_rule_allows_expensive_tile_on_low_ap() {
        let mut map = land_map(8, 5);
        map.get_mut(3, 2).land_form = LandForm::Hills;
        map.get_mut(3, 2).forest = true; // cost 8 > 1 available
        let mut unit = settler_at((2, 2));
        unit.ap_half_left = 1;
        let path = find_path(&map, &unit, (3, 2)).unwrap();
        assert_eq!(path.start_turn, 0);
        assert_eq!(path.turns, vec![vec![(3, 2)]]);

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped, vec![(3, 2)]);
        assert_eq!(state.units[0].ap_half_left, 0);
        assert!(state.units[0].path.is_none());
    }

    #[test]
    fn zero_ap_starts_next_turn_and_moves_nothing() {
        let map = land_map(8, 5);
        let mut unit = settler_at((2, 2));
        unit.ap_half_left = 0;
        let path = find_path(&map, &unit, (4, 2)).unwrap();
        assert_eq!(path.start_turn, 1);
        assert_eq!(path.turns, vec![vec![(3, 2), (4, 2)]]);

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path.clone());
        assert!(state.move_along_path(crate::UnitId(0), &map).is_empty());
        assert_eq!(state.units[0].path, Some(path));
    }

    #[test]
    fn partial_execution_stores_the_remainder() {
        let map = land_map(12, 5);
        let unit = settler_at((2, 2));
        let path = find_path(&map, &unit, (7, 2)).unwrap();

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped, vec![(3, 2), (4, 2)]);
        assert_eq!(state.units[0].tile, (4, 2));
        assert_eq!(state.units[0].ap_half_left, 0);
        let remaining = state.units[0].path.as_ref().unwrap();
        assert_eq!(remaining.start_turn, 1);
        assert_eq!(remaining.turns, vec![vec![(5, 2), (6, 2)], vec![(7, 2)]]);
    }

    #[test]
    fn blocked_step_aborts_and_clears_the_path() {
        let mut map = land_map(12, 5);
        let unit = settler_at((2, 2));
        let path = find_path(&map, &unit, (7, 2)).unwrap();

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        // The map changes under the stored path.
        map.get_mut(4, 2).land_form = LandForm::Mountains;
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped, vec![(3, 2)]);
        assert!(state.units[0].path.is_none());
        assert!(state.units[0].ap_half_left > 0);
    }

    #[test]
    fn find_path_is_deterministic() {
        let mut map = land_map(16, 16);
        for x in 4..10 {
            map.get_mut(x, 7).forest = true;
            map.get_mut(x, 8).land_form = LandForm::Hills;
        }
        let unit = settler_at((2, 12));
        assert_eq!(find_path(&map, &unit, (13, 3)), find_path(&map, &unit, (13, 3)));
    }
}
