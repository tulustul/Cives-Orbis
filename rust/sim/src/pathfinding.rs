//! A* pathfinding over the cell graph with turn-aware costs.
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
//! with plain per-cell keying:
//! - `g` alone encodes the state: `ap_left = M - g % M` (normalized to 1..=M).
//! - `g' = g + min(cost, M - g % M)` is monotone non-decreasing in `g`
//!   (within a turn it is `min(g + cost, turn boundary)`, and later turns
//!   start past earlier boundaries), so the cheapest arrival at a cell
//!   dominates every continuation — the TS version's tile-keyed `costsFoFar`
//!   with path-dependent costs was not sound.
//! - Every step charges at least one half-point, so the BFS hop lower bound
//!   (`SphereGrid::hop_lower_bound`, proven admissible by the grid tests) is
//!   an admissible, consistent heuristic.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use data::{CellId, MapData};

use crate::{Unit, move_cost_half};

/// A planned route as per-turn buckets of the cells entered (the start cell
/// is not included). Bucket `i` is walked on turn `start_turn + i`; buckets
/// are never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitPath {
    /// 0 while the unit still has AP this turn, 1 otherwise (TS `startTurn`).
    pub start_turn: u32,
    pub turns: Vec<Vec<CellId>>,
}

/// Cheapest-in-turns path from the unit's cell to `dest`, or `None` when
/// unreachable (or `dest` is the start cell / not a cell of this map).
pub fn find_path(map: &MapData, unit: &Unit, dest: CellId) -> Option<UnitPath> {
    if dest == unit.cell || dest.0 >= map.grid.cell_count {
        return None;
    }
    let m = unit.max_ap_half();
    let start_g = m - unit.ap_half_left.min(m);

    let size = map.grid.cell_count as usize;
    let mut best_g = vec![u32::MAX; size];
    let mut parent: Vec<Option<CellId>> = vec![None; size];
    let mut closed = vec![false; size];
    // Reverse-ordered by f = g + heuristic; the cell-id tie-break keeps pop
    // order — and thus the chosen path among equals — deterministic.
    let mut open = BinaryHeap::new();

    best_g[unit.cell.0 as usize] = start_g;
    open.push(Reverse((
        start_g + map.grid.hop_lower_bound(unit.cell, dest),
        unit.cell.0,
    )));

    while let Some(Reverse((_, cell_index))) = open.pop() {
        let cell = CellId(cell_index);
        if closed[cell_index as usize] {
            continue;
        }
        closed[cell_index as usize] = true;
        if cell == dest {
            return Some(reconstruct(unit, &parent, &best_g, dest, m));
        }
        let g = best_g[cell_index as usize];
        let ap_left = m - g % m;
        for &neighbour in map.grid.neighbours(cell) {
            if closed[neighbour.0 as usize] {
                continue;
            }
            let Some(cost) = move_cost_half(map, cell, neighbour) else {
                continue;
            };
            let next_g = g + cost.min(ap_left);
            if next_g < best_g[neighbour.0 as usize] {
                best_g[neighbour.0 as usize] = next_g;
                parent[neighbour.0 as usize] = Some(cell);
                open.push(Reverse((
                    next_g + map.grid.hop_lower_bound(neighbour, dest),
                    neighbour.0,
                )));
            }
        }
    }
    None
}

fn reconstruct(
    unit: &Unit,
    parent: &[Option<CellId>],
    best_g: &[u32],
    dest: CellId,
    m: u32,
) -> UnitPath {
    let mut cells = Vec::new();
    let mut cell = dest;
    while cell != unit.cell {
        cells.push(cell);
        cell = parent[cell.0 as usize].expect("broken parent chain");
    }
    cells.reverse();

    let start_turn = if unit.ap_half_left > 0 { 0 } else { 1 };
    let mut turns: Vec<Vec<CellId>> = Vec::new();
    let mut last_turn = u32::MAX;
    for cell in cells {
        // An arrival at cost g happens on turn (g - 1) / M: turn T covers
        // g in (T*M, (T+1)*M], and g > 0 since every step charges something.
        let turn = (best_g[cell.0 as usize] - 1) / m;
        if turn != last_turn {
            turns.push(Vec::new());
            last_turn = turn;
        }
        turns.last_mut().unwrap().push(cell);
    }
    UnitPath { start_turn, turns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::tests::{cell_at_distance, land_map, touch_river};
    use crate::{GameState, PlayerId};
    use data::LandForm;

    /// A settler (2 AP -> M = 4) on the given cell.
    fn settler_at(cell: CellId) -> Unit {
        Unit {
            id: crate::UnitId(0),
            definition_id: "unit_settler".to_string(),
            player: PlayerId(0),
            cell,
            ap_half_left: 4,
            path: None,
        }
    }

    /// BFS hop distance, the plains step count of an optimal path.
    fn hop_distance(map: &MapData, from: CellId, to: CellId) -> u32 {
        (1..).find(|&hops| {
            map.grid
                .cells_within(from, hops)
                .binary_search(&to)
                .is_ok()
        })
        .unwrap()
    }

    #[test]
    fn plains_path_buckets_two_cells_per_turn() {
        let map = land_map(500);
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 5);
        let unit = settler_at(start);
        let path = find_path(&map, &unit, dest).unwrap();
        assert_eq!(path.start_turn, 0);
        // On uniform plains the optimal path has hop-distance many steps,
        // two per turn (2 AP, cost 2 half-AP each).
        let all: Vec<CellId> = path.turns.concat();
        assert_eq!(all.len(), 5);
        assert_eq!(*all.last().unwrap(), dest);
        assert_eq!(
            path.turns.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![2, 2, 1]
        );
    }

    #[test]
    fn expensive_terrain_changes_bucketing() {
        // Uniform hills+forest: every step costs 8, capped to the 4
        // available -> one cell per turn.
        let mut map = land_map(500);
        for cell in map.grid.cells() {
            map.get_mut(cell).land_form = LandForm::Hills;
            map.get_mut(cell).forest = true;
        }
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 3);
        let unit = settler_at(start);
        let path = find_path(&map, &unit, dest).unwrap();
        assert_eq!(
            path.turns.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![1, 1, 1]
        );
    }

    #[test]
    fn unreachable_and_degenerate_destinations() {
        let mut map = land_map(500);
        let start = CellId(100);
        // A mountain ring around the start.
        let inner = map.grid.cells_within(start, 1);
        for cell in map.grid.cells_within(start, 2) {
            if inner.binary_search(&cell).is_err() {
                map.get_mut(cell).land_form = LandForm::Mountains;
            }
        }
        let unit = settler_at(start);
        let outside = cell_at_distance(&map, start, 5);
        assert!(find_path(&map, &unit, outside).is_none());
        assert!(find_path(&map, &unit, start).is_none());
        assert!(find_path(&map, &unit, CellId(9999)).is_none());
    }

    /// The TS heuristic assumed a minimum edge cost of 1 AP and could skip
    /// cheap river corridors; the half-point heuristic must find them.
    #[test]
    fn along_river_corridor_beats_forest_slog() {
        let mut map = land_map(2000);
        // Everything is forest (cost 4)...
        for cell in map.grid.cells() {
            map.get_mut(cell).forest = true;
        }
        // ...except a river corridor along a shortest cell chain: every
        // corridor cell touches a river on an edge facing away from the
        // chain, so walking it costs 1 half-AP per step (along-river,
        // no forest since we clear it there).
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 8);
        let unit = settler_at(start);
        let chain: Vec<CellId> = {
            let probe = find_path(&map, &unit, dest).unwrap();
            let mut cells = vec![start];
            cells.extend(probe.turns.concat());
            cells
        };
        for &cell in &chain {
            map.get_mut(cell).forest = false;
            touch_river(&mut map, cell, &chain);
        }

        let path = find_path(&map, &unit, dest).unwrap();
        let all: Vec<CellId> = path.turns.concat();
        let corridor_steps = all.iter().filter(|cell| chain.contains(cell)).count();
        assert!(
            corridor_steps >= all.len() - 1,
            "expected the river corridor, got {all:?}"
        );
        // 8 steps at 1 half-AP fit in two turns; the forest slog would
        // take 8 x 4 half-AP = 8 turns.
        assert!(path.turns.len() <= 3, "took {} turns", path.turns.len());
    }

    /// A unit with a sliver of AP can still enter an expensive cell — search
    /// and execution agree.
    #[test]
    fn last_step_rule_allows_expensive_cell_on_low_ap() {
        let mut map = land_map(500);
        let start = CellId(100);
        let target = map.grid.neighbours(start)[0];
        map.get_mut(target).land_form = LandForm::Hills;
        map.get_mut(target).forest = true; // cost 8 > 1 available
        let mut unit = settler_at(start);
        unit.ap_half_left = 1;
        let path = find_path(&map, &unit, target).unwrap();
        assert_eq!(path.start_turn, 0);
        assert_eq!(path.turns, vec![vec![target]]);

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped, vec![target]);
        assert_eq!(state.units[0].ap_half_left, 0);
        assert!(state.units[0].path.is_none());
    }

    #[test]
    fn zero_ap_starts_next_turn_and_moves_nothing() {
        let map = land_map(500);
        let start = CellId(100);
        let dest = cell_at_distance(&map, start, 2);
        let mut unit = settler_at(start);
        unit.ap_half_left = 0;
        let path = find_path(&map, &unit, dest).unwrap();
        assert_eq!(path.start_turn, 1);
        assert_eq!(path.turns.len(), 1);
        assert_eq!(path.turns[0].len(), 2);

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path.clone());
        assert!(state.move_along_path(crate::UnitId(0), &map).is_empty());
        assert_eq!(state.units[0].path, Some(path));
    }

    #[test]
    fn partial_execution_stores_the_remainder() {
        let map = land_map(500);
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 5);
        let unit = settler_at(start);
        let path = find_path(&map, &unit, dest).unwrap();
        let first_turn = path.turns[0].clone();
        let rest = path.turns[1..].to_vec();

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped, first_turn);
        assert_eq!(state.units[0].cell, *first_turn.last().unwrap());
        assert_eq!(state.units[0].ap_half_left, 0);
        let remaining = state.units[0].path.as_ref().unwrap();
        assert_eq!(remaining.start_turn, 1);
        assert_eq!(remaining.turns, rest);
    }

    #[test]
    fn blocked_step_aborts_and_clears_the_path() {
        let mut map = land_map(500);
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 5);
        let unit = settler_at(start);
        let path = find_path(&map, &unit, dest).unwrap();
        let second_step = path.turns[0][1];

        let mut state = GameState::default();
        state.units.push(unit);
        state.units[0].path = Some(path);
        // The map changes under the stored path.
        map.get_mut(second_step).land_form = LandForm::Mountains;
        let stepped = state.move_along_path(crate::UnitId(0), &map);
        assert_eq!(stepped.len(), 1);
        assert!(state.units[0].path.is_none());
        assert!(state.units[0].ap_half_left > 0);
    }

    #[test]
    fn find_path_is_deterministic() {
        let mut map = land_map(2000);
        // Deterministic terrain variety off the cell index.
        for cell in map.grid.cells() {
            if cell.0 % 7 == 0 {
                map.get_mut(cell).forest = true;
            }
            if cell.0 % 11 == 0 {
                map.get_mut(cell).land_form = LandForm::Hills;
            }
        }
        let start = CellId(17);
        let dest = cell_at_distance(&map, start, 15);
        let unit = settler_at(start);
        assert_eq!(find_path(&map, &unit, dest), find_path(&map, &unit, dest));
    }

    /// Cross-check the whole stack: on plains the A* turn count matches the
    /// BFS hop distance packed two-per-turn.
    #[test]
    fn plains_turn_count_matches_hop_distance() {
        let map = land_map(2000);
        let start = CellId(1234);
        for hops in [3u32, 7, 12] {
            let dest = cell_at_distance(&map, start, hops);
            assert_eq!(hop_distance(&map, start, dest), hops);
            let path = find_path(&map, &settler_at(start), dest).unwrap();
            assert_eq!(path.turns.concat().len(), hops as usize);
            assert_eq!(path.turns.len() as u32, hops.div_ceil(2));
        }
    }
}
