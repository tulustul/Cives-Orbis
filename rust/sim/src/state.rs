//! The simulation state: plain data, mutated only through its methods.

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::{Player, PlayerId, Unit, UnitId};

/// Salt separating the nation pick from other consumers of the game seed
/// (map generation, starting locations).
const NATION_PICK_SALT: u64 = 0x0A71_0000_D1CE;

const SETTLER_ID: &str = "unit_settler";

#[derive(Debug, Default)]
pub struct GameState {
    pub players: Vec<Player>,
    pub units: Vec<Unit>,
    next_unit_id: u32,
}

impl GameState {
    /// Mirrors the TS `newGameHandler`: one player per starting tile, each
    /// with a distinct seeded-random nation and a settler on its tile. Fewer
    /// tiles than requested players (degenerate maps) just means fewer
    /// players; zero is valid.
    pub fn new_game(seed: u64, starting_tiles: &[(u32, u32)]) -> GameState {
        let mut rng = Pcg64Mcg::seed_from_u64(seed ^ NATION_PICK_SALT);
        let mut state = GameState::default();
        let mut available: Vec<&data::Nation> = data::nations().iter().collect();
        for &tile in starting_tiles {
            if available.is_empty() {
                break;
            }
            let nation = available.swap_remove(rng.random_range(0..available.len()));
            let player = state.add_player(nation);
            state.spawn_unit(SETTLER_ID, tile, player);
        }
        state
    }

    pub fn add_player(&mut self, nation: &data::Nation) -> PlayerId {
        let id = PlayerId(self.players.len() as u32);
        self.players.push(Player {
            id,
            nation_id: nation.id.clone(),
            primary_color: nation.colors.primary.clone(),
            secondary_color: nation.colors.secondary.clone(),
        });
        id
    }

    pub fn spawn_unit(&mut self, definition_id: &str, tile: (u32, u32), player: PlayerId) -> UnitId {
        let definition = data::unit_definitions()
            .get(definition_id)
            .unwrap_or_else(|| panic!("unknown unit definition {definition_id}"));
        let id = UnitId(self.next_unit_id);
        self.next_unit_id += 1;
        self.units.push(Unit {
            id,
            definition_id: definition_id.to_string(),
            player,
            tile,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_spawns_a_settler_per_player() {
        let state = GameState::new_game(7, &[(10, 10), (30, 20)]);
        assert_eq!(state.players.len(), 2);
        assert_eq!(state.units.len(), 2);
        assert_ne!(state.players[0].nation_id, state.players[1].nation_id);
        for (player, unit) in state.players.iter().zip(&state.units) {
            assert_eq!(unit.player, player.id);
            assert_eq!(unit.definition_id, SETTLER_ID);
        }
        assert_eq!(state.units[0].tile, (10, 10));
        assert_eq!(state.units[1].tile, (30, 20));
    }

    #[test]
    fn new_game_is_deterministic_per_seed() {
        let nations = |seed| {
            GameState::new_game(seed, &[(1, 1), (5, 5), (9, 9)])
                .players
                .iter()
                .map(|player| player.nation_id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nations(42), nations(42));
        assert_ne!(nations(42), nations(43));
    }

    #[test]
    fn new_game_tolerates_no_starting_tiles() {
        let state = GameState::new_game(1, &[]);
        assert!(state.players.is_empty());
        assert!(state.units.is_empty());
    }
}
