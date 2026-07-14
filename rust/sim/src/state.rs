//! The simulation state: plain data, mutated only through its methods.

use std::collections::HashSet;

use data::CellId;
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::{Player, PlayerId, Unit, UnitId};

/// Salt separating the nation pick from other consumers of the game seed
/// (map generation, starting locations).
const NATION_PICK_SALT: u64 = 0x0A71_0000_D1CE;

const SETTLER_ID: &str = "unit_settler";

#[derive(Debug)]
pub struct GameState {
    pub players: Vec<Player>,
    pub units: Vec<Unit>,
    /// Current turn number, starting at 1 (TS `game.turn`).
    pub turn: u32,
    /// Cell ownership per `CellId`; sized by `new_game`, empty for stateless
    /// editor maps.
    pub cell_owners: Vec<Option<PlayerId>>,
    next_unit_id: u32,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            players: Vec::new(),
            units: Vec::new(),
            turn: 1,
            cell_owners: Vec::new(),
            next_unit_id: 0,
        }
    }
}

impl GameState {
    /// Mirrors the TS `newGameHandler`: one player per starting cell, each
    /// with a distinct seeded-random nation and a settler on its cell. Fewer
    /// cells than requested players (degenerate maps) just means fewer
    /// players; zero is valid.
    pub fn new_game(seed: u64, map: &data::MapData, starting_cells: &[CellId]) -> GameState {
        let mut rng = Pcg64Mcg::seed_from_u64(seed ^ NATION_PICK_SALT);
        let mut state = GameState {
            cell_owners: vec![None; map.grid.cell_count as usize],
            ..GameState::default()
        };
        let mut available: Vec<&data::Nation> = data::nations().iter().collect();
        for &cell in starting_cells {
            if available.is_empty() {
                break;
            }
            let nation = available.swap_remove(rng.random_range(0..available.len()));
            let player = state.add_player(nation);
            state.spawn_unit(SETTLER_ID, cell, player);
        }
        state.update_visibility(map);
        state
    }

    pub fn add_player(&mut self, nation: &data::Nation) -> PlayerId {
        let id = PlayerId(self.players.len() as u32);
        self.players.push(Player {
            id,
            nation_id: nation.id.clone(),
            primary_color: nation.colors.primary.clone(),
            secondary_color: nation.colors.secondary.clone(),
            explored_cells: HashSet::new(),
            visible_cells: HashSet::new(),
        });
        id
    }

    pub fn spawn_unit(&mut self, definition_id: &str, cell: CellId, player: PlayerId) -> UnitId {
        let definition = data::unit_definitions()
            .get(definition_id)
            .unwrap_or_else(|| panic!("unknown unit definition {definition_id}"));
        let id = UnitId(self.next_unit_id);
        self.next_unit_id += 1;
        self.units.push(Unit {
            id,
            definition_id: definition_id.to_string(),
            player,
            cell,
            ap_half_left: definition.action_points * crate::HALF_AP_PER_AP,
            path: None,
        });
        id
    }

    pub fn player(&self, id: PlayerId) -> &Player {
        &self.players[id.0 as usize]
    }

    pub fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    pub fn unit_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        self.units.iter_mut().find(|unit| unit.id == id)
    }

    /// Ends the current turn: continues every unit's stored path with its
    /// remaining AP (the TS `moveAllUnits` — continuation runs BEFORE the
    /// refill), then refills action points and advances the turn counter.
    pub fn next_turn(&mut self, map: &data::MapData) {
        let ids: Vec<UnitId> = self.units.iter().map(|unit| unit.id).collect();
        for id in ids {
            self.move_along_path(id, map);
        }
        for unit in &mut self.units {
            unit.ap_half_left = unit.max_ap_half();
        }
        self.turn += 1;
        self.update_visibility(map);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_spawns_a_settler_per_player() {
        let map = crate::movement::tests::land_map(500);
        let state = GameState::new_game(7, &map, &[CellId(10), CellId(300)]);
        assert_eq!(state.players.len(), 2);
        assert_eq!(state.units.len(), 2);
        assert_ne!(state.players[0].nation_id, state.players[1].nation_id);
        for (player, unit) in state.players.iter().zip(&state.units) {
            assert_eq!(unit.player, player.id);
            assert_eq!(unit.definition_id, SETTLER_ID);
        }
        assert_eq!(state.units[0].cell, CellId(10));
        assert_eq!(state.units[1].cell, CellId(300));
    }

    #[test]
    fn new_game_is_deterministic_per_seed() {
        let map = crate::movement::tests::land_map(500);
        let nations = |seed| {
            GameState::new_game(seed, &map, &[CellId(1), CellId(100), CellId(400)])
                .players
                .iter()
                .map(|player| player.nation_id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nations(42), nations(42));
        assert_ne!(nations(42), nations(43));
    }

    #[test]
    fn new_game_tolerates_no_starting_cells() {
        let map = crate::movement::tests::land_map(500);
        let state = GameState::new_game(1, &map, &[]);
        assert!(state.players.is_empty());
        assert!(state.units.is_empty());
        assert_eq!(state.turn, 1);
    }

    #[test]
    fn next_turn_continues_stored_paths_and_refills() {
        let map = crate::movement::tests::land_map(500);
        let start = CellId(17);
        let dest = crate::movement::tests::cell_at_distance(&map, start, 6);
        let mut state = GameState::new_game(7, &map, &[start]);
        let unit_id = state.units[0].id;
        let path = crate::find_path(&map, &state.units[0], dest).unwrap();
        // A settler on plains walks 2 cells per turn.
        let expected_per_turn: Vec<CellId> = path
            .turns
            .iter()
            .map(|turn| *turn.last().unwrap())
            .collect();
        assert_eq!(expected_per_turn.len(), 3);
        state.units[0].path = Some(path);

        // Turn 1: the stored path is walked with the current (full) AP.
        state.next_turn(&map);
        assert_eq!(state.turn, 2);
        assert_eq!(state.units[0].cell, expected_per_turn[0]);
        assert_eq!(state.units[0].ap_half_left, state.units[0].max_ap_half());
        assert!(state.units[0].path.is_some());

        // Following turns keep walking until the destination.
        state.next_turn(&map);
        assert_eq!(state.units[0].cell, expected_per_turn[1]);
        state.next_turn(&map);
        assert_eq!(state.units[0].cell, dest);
        assert!(state.units[0].path.is_none());

        // Further turns leave the unit in place.
        state.next_turn(&map);
        assert_eq!(state.units[0].cell, dest);
        assert_eq!(state.turn, 5);
        assert_eq!(state.unit(unit_id).unwrap().cell, dest);
    }

    #[test]
    fn next_turn_refills_units_without_paths() {
        let map = crate::movement::tests::land_map(500);
        let mut state = GameState::new_game(7, &map, &[CellId(2)]);
        state.units[0].ap_half_left = 0;
        state.next_turn(&map);
        assert_eq!(state.units[0].cell, CellId(2));
        assert_eq!(state.units[0].ap_half_left, state.units[0].max_ap_half());
        assert_eq!(state.turn, 2);
    }
}
