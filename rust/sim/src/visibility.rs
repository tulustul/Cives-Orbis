//! Per-player map knowledge: which cells are in view and which were ever
//! seen (the TS `PlayerCore.visibleTiles`/`exploredTiles` and
//! `updateVisibleTiles`). Recomputed by the sim mutators themselves so the
//! state is always consistent after a spawn, move or turn.

use crate::{GameState, Player};

impl GameState {
    /// The player whose knowledge the client renders (the TS
    /// `game.trackedPlayer`) — the single human player for now.
    pub fn tracked_player(&self) -> Option<&Player> {
        self.players.first()
    }

    /// Recomputes every player's visible set from their units' sight ranges
    /// and folds it into the permanent explored set.
    pub fn update_visibility(&mut self, map: &data::MapData) {
        for player in &mut self.players {
            player.visible_cells.clear();
        }
        for unit in &self.units {
            // Tests build unit-only states without players; skip those.
            let Some(player) = self.players.get_mut(unit.player.0 as usize) else {
                continue;
            };
            player
                .visible_cells
                .extend(map.grid.cells_within(unit.cell, unit.sight_range()));
        }
        for player in &mut self.players {
            player.explored_cells.extend(player.visible_cells.iter().copied());
        }
    }

    /// Marks the whole map explored for every player, leaving the visible
    /// sets untouched (the TS editor `revealMap`).
    pub fn explore_all(&mut self, map: &data::MapData) {
        for player in &mut self.players {
            player.explored_cells.extend(map.grid.cells());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::GameState;
    use crate::movement::tests::{cell_at_distance, land_map};
    use data::CellId;
    use std::collections::HashSet;

    #[test]
    fn new_game_reveals_the_starting_area() {
        let map = land_map(500);
        let start = CellId(123);
        let state = GameState::new_game(7, &map, &[start]);
        let player = state.tracked_player().unwrap();
        // Settlers see 2 cells far: exactly the radius-2 BFS disk.
        let expected: HashSet<CellId> = map.grid.cells_within(start, 2).into_iter().collect();
        assert_eq!(player.visible_cells, expected);
        assert_eq!(player.explored_cells, player.visible_cells);
        assert!(player.visible_cells.contains(&start));
        let outside = cell_at_distance(&map, start, 3);
        assert!(!player.visible_cells.contains(&outside));
    }

    #[test]
    fn movement_shifts_visible_but_explored_is_permanent() {
        let map = land_map(500);
        let start = CellId(123);
        let dest = cell_at_distance(&map, start, 6);
        let mut state = GameState::new_game(7, &map, &[start]);
        let unit = state.units[0].id;
        state.units[0].path = crate::find_path(&map, &state.units[0], dest);
        state.move_along_path(unit, &map); // 2 AP -> 2 cells in
        state.next_turn(&map); // continuation runs before the refill: stays put
        state.next_turn(&map);
        state.next_turn(&map);

        assert_eq!(state.unit(unit).unwrap().cell, dest);
        let player = state.tracked_player().unwrap();
        assert!(player.visible_cells.contains(&dest));
        // The start is 6 cells behind — out of sight, but still explored.
        assert!(!player.visible_cells.contains(&start));
        assert!(player.explored_cells.contains(&start));
    }

    #[test]
    fn explore_all_reveals_everything_but_not_into_view() {
        let map = land_map(500);
        let start = CellId(42);
        let mut state = GameState::new_game(7, &map, &[start]);
        state.explore_all(&map);
        let player = state.tracked_player().unwrap();
        assert_eq!(player.explored_cells.len(), 500);
        assert_eq!(
            player.visible_cells.len(),
            map.grid.cells_within(start, 2).len()
        );
    }

    #[test]
    fn playerless_states_do_not_panic() {
        let map = land_map(500);
        let mut state = GameState::default();
        state.spawn_unit("unit_settler", CellId(2), crate::PlayerId(0));
        state.update_visibility(&map);
        assert!(state.tracked_player().is_none());
    }
}
