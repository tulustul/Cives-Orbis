//! Per-tile territory ownership: which player's borders a tile lies within.

use crate::{GameState, PlayerId};

impl GameState {
    /// The player owning the tile, if any. Out-of-bounds coords are unowned.
    pub fn tile_owner(&self, x: u32, y: u32) -> Option<PlayerId> {
        if self.map_height == 0 || y >= self.map_height {
            return None;
        }
        let index = (x * self.map_height + y) as usize;
        self.tile_owners.get(index).copied().flatten()
    }

    /// Assigns (or, with `None`, erases) a tile's owner. Out-of-bounds coords
    /// are ignored.
    pub fn set_tile_owner(&mut self, x: u32, y: u32, owner: Option<PlayerId>) {
        if self.map_height == 0 || y >= self.map_height {
            return;
        }
        let index = (x * self.map_height + y) as usize;
        if let Some(slot) = self.tile_owners.get_mut(index) {
            *slot = owner;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_starts_with_no_territory() {
        let map = crate::movement::tests::land_map(8, 5);
        let state = GameState::new_game(1, &map, &[(2, 2)]);
        assert_eq!(state.tile_owners.len(), 8 * 5);
        assert!(state.tile_owners.iter().all(|owner| owner.is_none()));
    }

    #[test]
    fn set_and_erase_tile_owner() {
        let map = crate::movement::tests::land_map(8, 5);
        let mut state = GameState::new_game(1, &map, &[(2, 2)]);
        state.set_tile_owner(3, 4, Some(PlayerId(0)));
        assert_eq!(state.tile_owner(3, 4), Some(PlayerId(0)));
        assert_eq!(state.tile_owner(3, 3), None);
        state.set_tile_owner(3, 4, None);
        assert_eq!(state.tile_owner(3, 4), None);
    }

    #[test]
    fn out_of_bounds_is_a_no_op() {
        let map = crate::movement::tests::land_map(8, 5);
        let mut state = GameState::new_game(1, &map, &[(2, 2)]);
        state.set_tile_owner(8, 0, Some(PlayerId(0)));
        state.set_tile_owner(0, 5, Some(PlayerId(0)));
        assert_eq!(state.tile_owner(8, 0), None);
        assert_eq!(state.tile_owner(0, 5), None);
        assert!(state.tile_owners.iter().all(|owner| owner.is_none()));
    }

    #[test]
    fn default_state_has_no_map() {
        let mut state = GameState::default();
        state.set_tile_owner(0, 0, Some(PlayerId(0)));
        assert_eq!(state.tile_owner(0, 0), None);
    }
}
