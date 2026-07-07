//! Starting locations for players' first settlers. A simplified port of the
//! TS `src/map-generators/startingLocations.ts`: the Rust generator has no
//! passable-area or sweet-spot analysis yet, so candidates are just habitable
//! land away from the map edges, with the TS spacing rule between picks.

use data::{Climate, LandForm, MapData, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

const MIN_WORLD_EDGE_DISTANCE: u32 = 4;

/// Salt separating this stream from other consumers of the game seed
/// (`generate_map` consumes its own rng internally; sim salts the nation pick).
const STARTING_LOCATIONS_SALT: u64 = 0x5EED_10C5;

/// Picks up to `count` starting tiles: land, not mountains, at least
/// [`MIN_WORLD_EDGE_DISTANCE`] tiles from every map edge, preferring
/// non-Arctic/non-Desert climates, seeded-randomly with a minimum distance
/// between picks. May return fewer than `count` (even zero) when the map has
/// too few habitable tiles.
pub fn generate_starting_locations(map: &MapData, count: usize, seed: u64) -> Vec<(u32, u32)> {
    let mut rng = Pcg64Mcg::seed_from_u64(seed ^ STARTING_LOCATIONS_SALT);
    // map.coords() order keeps the candidate list — and thus the picks —
    // deterministic for a given seed.
    let all: Vec<(u32, u32)> = map.coords().filter(|&tile| is_candidate(map, tile)).collect();
    let preferred: Vec<(u32, u32)> =
        all.iter().copied().filter(|&tile| is_hospitable(map, tile)).collect();
    let mut candidates = if preferred.is_empty() { all } else { preferred };

    let min_distance = min_location_distance(map);
    let mut locations = Vec::new();
    while locations.len() < count && !candidates.is_empty() {
        let pick = candidates[rng.random_range(0..candidates.len())];
        locations.push(pick);
        let excluded = map.tiles_in_range(pick.0, pick.1, min_distance);
        candidates.retain(|tile| !excluded.contains(tile));
    }
    locations
}

fn is_candidate(map: &MapData, (x, y): (u32, u32)) -> bool {
    let edge_distant = x >= MIN_WORLD_EDGE_DISTANCE
        && y >= MIN_WORLD_EDGE_DISTANCE
        && x < map.width - MIN_WORLD_EDGE_DISTANCE
        && y < map.height - MIN_WORLD_EDGE_DISTANCE;
    let tile = map.get(x, y);
    edge_distant && tile.sea_level == SeaLevel::None && tile.land_form != LandForm::Mountains
}

/// Crude stand-in for the TS sweet-spot score until it is ported.
fn is_hospitable(map: &MapData, (x, y): (u32, u32)) -> bool {
    !matches!(map.get(x, y).climate, Climate::Arctic | Climate::Desert)
}

/// The TS spacing rule: `max(4, ceil(area^0.3) - 3)` hex steps between picks.
fn min_location_distance(map: &MapData) -> u32 {
    let area = (map.width * map.height) as f64;
    (area.powf(0.3).ceil() as u32).saturating_sub(3).max(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land_map() -> MapData {
        let mut map = MapData::new(40, 30);
        for (x, y) in map.coords() {
            let tile = map.get_mut(x, y);
            tile.sea_level = SeaLevel::None;
            if x < 8 {
                tile.climate = Climate::Desert;
            }
            if y < 6 {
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
    fn locations_avoid_water_mountains_edges_and_keep_spacing() {
        let map = land_map();
        let locations = generate_starting_locations(&map, 4, 7);
        assert_eq!(locations.len(), 4);
        let min_distance = min_location_distance(&map);
        for (i, &(x, y)) in locations.iter().enumerate() {
            let tile = map.get(x, y);
            assert_eq!(tile.sea_level, SeaLevel::None);
            assert_ne!(tile.land_form, LandForm::Mountains);
            assert!(!matches!(tile.climate, Climate::Arctic | Climate::Desert));
            assert!(x >= MIN_WORLD_EDGE_DISTANCE && y >= MIN_WORLD_EDGE_DISTANCE);
            assert!(x < map.width - MIN_WORLD_EDGE_DISTANCE);
            assert!(y < map.height - MIN_WORLD_EDGE_DISTANCE);
            for &other in &locations[i + 1..] {
                assert!(!map.tiles_in_range(x, y, min_distance).contains(&other));
            }
        }
    }

    #[test]
    fn all_water_map_yields_no_locations() {
        let map = MapData::new(20, 20);
        assert!(generate_starting_locations(&map, 2, 1).is_empty());
    }
}
