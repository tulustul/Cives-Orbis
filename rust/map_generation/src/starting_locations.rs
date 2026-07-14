//! Starting locations for players' first settlers. A simplified port of the
//! TS `src/map-generators/startingLocations.ts`: no passable-area or
//! sweet-spot analysis yet, so candidates are just habitable land with the TS
//! spacing rule between picks. A sphere has no map edges, so the old
//! edge-distance rule is gone.

use data::{CellId, Climate, LandForm, MapData, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

/// Salt separating this stream from other consumers of the game seed
/// (`generate_map` consumes its own rng internally; sim salts the nation pick).
const STARTING_LOCATIONS_SALT: u64 = 0x5EED_10C5;

/// Picks up to `count` starting cells: land, not mountains, preferring
/// non-Arctic/non-Desert climates, seeded-randomly with a minimum hop
/// distance between picks. May return fewer than `count` (even zero) when
/// the map has too few habitable cells.
pub fn generate_starting_locations(map: &MapData, count: usize, seed: u64) -> Vec<CellId> {
    let mut rng = Pcg64Mcg::seed_from_u64(seed ^ STARTING_LOCATIONS_SALT);
    // grid.cells() order keeps the candidate list — and thus the picks —
    // deterministic for a given seed.
    let all: Vec<CellId> = map
        .grid
        .cells()
        .filter(|&cell| is_candidate(map, cell))
        .collect();
    let preferred: Vec<CellId> = all
        .iter()
        .copied()
        .filter(|&cell| is_hospitable(map, cell))
        .collect();
    let mut candidates = if preferred.is_empty() { all } else { preferred };

    let min_distance = min_location_distance(map);
    let mut locations = Vec::new();
    while locations.len() < count && !candidates.is_empty() {
        let pick = candidates[rng.random_range(0..candidates.len())];
        locations.push(pick);
        let excluded = map.grid.cells_within(pick, min_distance);
        candidates.retain(|cell| excluded.binary_search(cell).is_err());
    }
    locations
}

fn is_candidate(map: &MapData, cell: CellId) -> bool {
    let tile = map.get(cell);
    tile.sea_level == SeaLevel::None && tile.land_form != LandForm::Mountains
}

/// Crude stand-in for the TS sweet-spot score until it is ported.
fn is_hospitable(map: &MapData, cell: CellId) -> bool {
    !matches!(map.get(cell).climate, Climate::Arctic | Climate::Desert)
}

/// The TS spacing rule: `max(4, ceil(cells^0.3) - 3)` hops between picks.
fn min_location_distance(map: &MapData) -> u32 {
    let cells = map.grid.cell_count as f64;
    (cells.powf(0.3).ceil() as u32).saturating_sub(3).max(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::SphereGrid;

    /// All land; desert around the +X pole, mountains around -X.
    fn land_map() -> MapData {
        let mut map = MapData::new(SphereGrid::build(1200, 3));
        for cell in map.grid.cells() {
            let x = map.grid.centers[cell.0 as usize][0];
            let tile = map.get_mut(cell);
            tile.sea_level = SeaLevel::None;
            if x > 0.5 {
                tile.climate = Climate::Desert;
            }
            if x < -0.5 {
                tile.land_form = LandForm::Mountains;
            }
        }
        map
    }

    #[test]
    fn locations_are_deterministic_per_seed() {
        let map = land_map();
        assert_eq!(
            generate_starting_locations(&map, 4, 42),
            generate_starting_locations(&map, 4, 42)
        );
        assert_ne!(
            generate_starting_locations(&map, 4, 42),
            generate_starting_locations(&map, 4, 43)
        );
    }

    #[test]
    fn locations_avoid_water_mountains_and_keep_spacing() {
        let map = land_map();
        let locations = generate_starting_locations(&map, 4, 7);
        assert_eq!(locations.len(), 4);
        let min_distance = min_location_distance(&map);
        for (i, &cell) in locations.iter().enumerate() {
            let tile = map.get(cell);
            assert_eq!(tile.sea_level, SeaLevel::None);
            assert_ne!(tile.land_form, LandForm::Mountains);
            assert!(!matches!(tile.climate, Climate::Arctic | Climate::Desert));
            for &other in &locations[i + 1..] {
                assert!(
                    map.grid
                        .cells_within(cell, min_distance)
                        .binary_search(&other)
                        .is_err(),
                    "{cell:?} and {other:?} too close"
                );
            }
        }
    }

    #[test]
    fn all_water_map_yields_no_locations() {
        let map = MapData::new(SphereGrid::build(500, 1));
        assert!(generate_starting_locations(&map, 2, 1).is_empty());
    }
}
