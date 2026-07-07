//! Per-player map knowledge: which tiles are in view and which were ever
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
            player.visible_tiles.clear();
        }
        for unit in &self.units {
            // Tests build unit-only states without players; skip those.
            let Some(player) = self.players.get_mut(unit.player.0 as usize) else {
                continue;
            };
            player
                .visible_tiles
                .extend(map.tiles_in_range(unit.tile.0, unit.tile.1, unit.sight_range()));
        }
        for player in &mut self.players {
            player.explored_tiles.extend(player.visible_tiles.iter().copied());
        }
    }

    /// Marks the whole map explored for every player, leaving the visible
    /// sets untouched (the TS editor `revealMap`).
    pub fn explore_all(&mut self, map: &data::MapData) {
        for player in &mut self.players {
            player.explored_tiles.extend(map.coords());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::GameState;
    use crate::movement::tests::land_map;

    #[test]
    fn new_game_reveals_the_starting_area() {
        let map = land_map(12, 12);
        let state = GameState::new_game(7, &map, &[(5, 5)]);
        let player = state.tracked_player().unwrap();
        // A radius-2 hex disk holds 19 tiles.
        assert_eq!(player.visible_tiles.len(), 19);
        assert_eq!(player.explored_tiles, player.visible_tiles);
        assert!(player.visible_tiles.contains(&(5, 5)));
        assert!(player.visible_tiles.contains(&(7, 5)));
        assert!(!player.visible_tiles.contains(&(8, 5)));
    }

    #[test]
    fn movement_shifts_visible_but_explored_is_permanent() {
        let map = land_map(20, 5);
        let mut state = GameState::new_game(7, &map, &[(2, 2)]);
        let unit = state.units[0].id;
        state.units[0].path = crate::find_path(&map, &state.units[0], (6, 2));
        state.move_along_path(unit, &map); // 2 AP -> (4, 2)
        state.next_turn(&map); // continuation runs before the refill: stays put
        state.next_turn(&map); // continues to (6, 2)

        assert_eq!(state.unit(unit).unwrap().tile, (6, 2));
        let player = state.tracked_player().unwrap();
        assert!(player.visible_tiles.contains(&(6, 2)));
        // The start is 4 tiles behind — out of sight, but still explored.
        assert!(!player.visible_tiles.contains(&(2, 2)));
        assert!(player.explored_tiles.contains(&(2, 2)));
    }

    #[test]
    fn explore_all_reveals_everything_but_not_into_view() {
        let map = land_map(9, 7);
        let mut state = GameState::new_game(7, &map, &[(4, 3)]);
        state.explore_all(&map);
        let player = state.tracked_player().unwrap();
        assert_eq!(player.explored_tiles.len(), 9 * 7);
        assert_eq!(player.visible_tiles.len(), 19);
    }

    #[test]
    fn playerless_states_do_not_panic() {
        let map = land_map(8, 5);
        let mut state = GameState::default();
        state.spawn_unit("unit_settler", (2, 2), crate::PlayerId(0));
        state.update_visibility(&map);
        assert!(state.tracked_player().is_none());
    }
}
