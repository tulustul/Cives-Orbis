//! Per-cell territory ownership: which player's borders a cell lies within.

use data::CellId;

use crate::{GameState, PlayerId};

impl GameState {
    /// The player owning the cell, if any. Unknown cells are unowned.
    pub fn cell_owner(&self, cell: CellId) -> Option<PlayerId> {
        self.cell_owners.get(cell.0 as usize).copied().flatten()
    }

    /// Assigns (or, with `None`, erases) a cell's owner. Cells outside the
    /// map (or on stateless editor maps) are ignored.
    pub fn set_cell_owner(&mut self, cell: CellId, owner: Option<PlayerId>) {
        if let Some(slot) = self.cell_owners.get_mut(cell.0 as usize) {
            *slot = owner;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_starts_with_no_territory() {
        let map = crate::movement::tests::land_map(500);
        let state = GameState::new_game(1, &map, &[CellId(10)]);
        assert_eq!(state.cell_owners.len(), 500);
        assert!(state.cell_owners.iter().all(|owner| owner.is_none()));
    }

    #[test]
    fn set_and_erase_cell_owner() {
        let map = crate::movement::tests::land_map(500);
        let mut state = GameState::new_game(1, &map, &[CellId(10)]);
        state.set_cell_owner(CellId(42), Some(PlayerId(0)));
        assert_eq!(state.cell_owner(CellId(42)), Some(PlayerId(0)));
        assert_eq!(state.cell_owner(CellId(43)), None);
        state.set_cell_owner(CellId(42), None);
        assert_eq!(state.cell_owner(CellId(42)), None);
    }

    #[test]
    fn out_of_range_is_a_no_op() {
        let map = crate::movement::tests::land_map(500);
        let mut state = GameState::new_game(1, &map, &[CellId(10)]);
        state.set_cell_owner(CellId(500), Some(PlayerId(0)));
        assert_eq!(state.cell_owner(CellId(500)), None);
        assert!(state.cell_owners.iter().all(|owner| owner.is_none()));
    }

    #[test]
    fn default_state_has_no_map() {
        let mut state = GameState::default();
        state.set_cell_owner(CellId(0), Some(PlayerId(0)));
        assert_eq!(state.cell_owner(CellId(0)), None);
    }
}
