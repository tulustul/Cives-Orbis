use data::{LandForm, MapData, SeaLevel};
use map_generation::{GeneratorOptions, are_wetlands_possible, generate_map, is_forestable};

fn generate() -> MapData {
    generate_map(&GeneratorOptions {
        width: 60,
        height: 40,
        seed: 42,
        ..Default::default()
    })
}

#[test]
fn is_deterministic() {
    assert_eq!(generate(), generate());
}

#[test]
fn no_deep_water_next_to_land() {
    let map = generate();
    for (x, y) in map.coords() {
        if map.get(x, y).sea_level != SeaLevel::None {
            continue;
        }
        for (nx, ny) in map.neighbours(x, y) {
            assert_ne!(
                map.get(nx, ny).sea_level,
                SeaLevel::Deep,
                "deep water at ({nx}, {ny}) touches land at ({x}, {y})",
            );
        }
    }
}

#[test]
fn rivers_are_symmetric_and_on_land() {
    let map = generate();
    let mut river_edges = 0;
    for (x, y) in map.coords() {
        let tile = map.get(x, y);
        for &direction in &tile.river_parts {
            river_edges += 1;
            assert_eq!(
                tile.sea_level,
                SeaLevel::None,
                "river on water tile ({x}, {y})",
            );
            let (nx, ny) = map
                .tile_in_direction(x, y, direction)
                .expect("river edge points outside the map");
            assert!(
                map.get(nx, ny).river_parts.contains(&direction.opposite()),
                "river edge ({x}, {y}) {direction:?} has no counterpart",
            );
        }
    }
    assert!(river_edges > 0, "map has no rivers");
}

#[test]
fn river_graph_is_consistent() {
    for seed in [1u64, 7, 42, 1234, 9000] {
        let map = generate_map(&GeneratorOptions {
            width: 60,
            height: 40,
            seed,
            ..Default::default()
        });

        let flag_count: usize = map.tiles.iter().map(|t| t.river_parts.len()).sum();
        let edge_count: usize = map
            .rivers
            .rivers
            .iter()
            .map(|river| river.path.len() - 1)
            .sum();
        assert_eq!(edge_count, flag_count / 2, "seed {seed}: every placed river edge is recorded");

        for (i, river) in map.rivers.rivers.iter().enumerate() {
            assert!(river.path.len() >= 2, "seed {seed} river {i}");
            assert_eq!(river.path.len(), river.flow.len(), "seed {seed} river {i}");

            let unique: std::collections::HashSet<_> = river.path.iter().collect();
            assert_eq!(unique.len(), river.path.len(), "seed {seed} river {i}: duplicate corner");

            for pair in river.path.windows(2) {
                let a: std::collections::HashSet<_> = pair[0].touching_tiles().into_iter().collect();
                let shared = pair[1]
                    .touching_tiles()
                    .into_iter()
                    .filter(|t| a.contains(t))
                    .count();
                assert_eq!(shared, 2, "seed {seed} river {i}: corners not edge-adjacent");
            }

            for flows in river.flow.windows(2) {
                assert!(flows[0] <= flows[1], "seed {seed} river {i}: flow decreases");
            }

            if let Some(join) = river.joins {
                assert!(join.river < i, "seed {seed} river {i}: join must target an earlier river");
                let trunk = &map.rivers.rivers[join.river];
                assert!(join.corner < trunk.path.len(), "seed {seed} river {i}: join corner in range");
                assert_eq!(
                    *river.path.last().unwrap(),
                    trunk.path[join.corner],
                    "seed {seed} river {i}: join corner mismatch"
                );
            }

            if let Some(mouth) = river.mouth {
                let touches_water = mouth.touching_tiles().into_iter().any(|(x, y)| {
                    if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
                        return false;
                    }
                    map.get(x as u32, y as u32).sea_level != SeaLevel::None
                });
                assert!(touches_water, "seed {seed} river {i}: mouth not at water");
            }
        }
    }
}

#[test]
fn forests_only_on_forestable_tiles() {
    let map = generate();
    for (x, y) in map.coords() {
        let tile = map.get(x, y);
        if tile.forest {
            assert!(is_forestable(tile), "unexpected forest at ({x}, {y})");
        }
    }
}

#[test]
fn wetlands_only_where_possible() {
    let map = generate();
    for (x, y) in map.coords() {
        let tile = map.get(x, y);
        if tile.wetlands {
            assert!(are_wetlands_possible(tile), "unexpected wetlands at ({x}, {y})");
        }
    }
}

#[test]
fn generates_varied_terrain() {
    let map = generate();
    let count = |predicate: &dyn Fn(&data::TileData) -> bool| {
        map.tiles.iter().filter(|tile| predicate(tile)).count()
    };
    assert!(count(&|t| t.sea_level == SeaLevel::Deep) > 0);
    assert!(count(&|t| t.sea_level == SeaLevel::Shallow) > 0);
    assert!(count(&|t| t.sea_level == SeaLevel::None) > 0);
    assert!(count(&|t| t.land_form == LandForm::Mountains) > 0);
    assert!(count(&|t| t.land_form == LandForm::Hills) > 0);
    assert!(count(&|t| t.forest) > 0);
}
