//! Generation invariants on the spherical cell grid.

use data::{LandForm, MapData, SeaLevel};
use map_generation::{GeneratorOptions, are_wetlands_possible, generate_map, is_forestable};

fn generate() -> MapData {
    generate_map(&GeneratorOptions {
        cells: 2500,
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
    for cell in map.grid.cells() {
        if map.get(cell).sea_level != SeaLevel::None {
            continue;
        }
        for &neighbour in map.grid.neighbours(cell) {
            assert_ne!(
                map.get(neighbour).sea_level,
                SeaLevel::Deep,
                "deep water at {neighbour:?} touches land at {cell:?}",
            );
        }
    }
}

#[test]
fn river_edges_are_on_land() {
    let map = generate();
    let mut river_edges = 0;
    for (index, &has_river) in map.river_edges.iter().enumerate() {
        if !has_river {
            continue;
        }
        river_edges += 1;
        for cell in map.grid.edge_cells[index] {
            assert_eq!(
                map.get(cell).sea_level,
                SeaLevel::None,
                "river edge {index} touches water cell {cell:?}",
            );
        }
    }
    assert!(river_edges > 0, "map has no rivers");
}

#[test]
fn river_graph_is_consistent() {
    for seed in [1u64, 7, 42, 1234, 9000] {
        let map = generate_map(&GeneratorOptions {
            cells: 2500,
            seed,
            ..Default::default()
        });

        let flag_count = map.river_edges.iter().filter(|&&r| r).count();
        let edge_count: usize = map
            .rivers
            .rivers
            .iter()
            .map(|river| river.path.len() - 1)
            .sum();
        assert_eq!(
            edge_count, flag_count,
            "seed {seed}: every placed river edge is recorded"
        );

        let mut mouths = 0;
        for (i, river) in map.rivers.rivers.iter().enumerate() {
            assert!(river.path.len() >= 2, "seed {seed} river {i}");
            assert_eq!(river.path.len(), river.flow.len(), "seed {seed} river {i}");

            let unique: std::collections::HashSet<_> = river.path.iter().collect();
            assert_eq!(
                unique.len(),
                river.path.len(),
                "seed {seed} river {i}: duplicate corner"
            );

            for pair in river.path.windows(2) {
                assert!(
                    map.grid.corner_adjacent[pair[0].0 as usize].contains(&pair[1]),
                    "seed {seed} river {i}: corners not edge-adjacent"
                );
            }

            for flows in river.flow.windows(2) {
                assert!(flows[0] <= flows[1], "seed {seed} river {i}: flow decreases");
            }

            if let Some(join) = river.joins {
                assert!(
                    join.river < i,
                    "seed {seed} river {i}: join must target an earlier river"
                );
                let trunk = &map.rivers.rivers[join.river];
                assert!(
                    join.corner < trunk.path.len(),
                    "seed {seed} river {i}: join corner in range"
                );
                assert_eq!(
                    *river.path.last().unwrap(),
                    trunk.path[join.corner],
                    "seed {seed} river {i}: join corner mismatch"
                );
            }

            if let Some(mouth) = river.mouth {
                mouths += 1;
                let touches_water = map.grid.corner_cells[mouth.0 as usize]
                    .iter()
                    .any(|&cell| map.get(cell).sea_level != SeaLevel::None);
                assert!(touches_water, "seed {seed} river {i}: mouth not at water");
            }
        }
        assert!(mouths > 0, "seed {seed}: no river reaches the sea");
    }
}

#[test]
fn forests_only_on_forestable_cells() {
    let map = generate();
    for cell in map.grid.cells() {
        let tile = map.get(cell);
        if tile.forest {
            assert!(is_forestable(tile), "unexpected forest at {cell:?}");
        }
    }
}

#[test]
fn wetlands_only_where_possible() {
    let map = generate();
    for cell in map.grid.cells() {
        let tile = map.get(cell);
        if tile.wetlands {
            assert!(
                are_wetlands_possible(tile, map.cell_touches_river(cell)),
                "unexpected wetlands at {cell:?}"
            );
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

#[test]
fn climate_correlates_with_latitude() {
    let map = generate();
    let mut polar_cold = 0usize;
    let mut polar_land = 0usize;
    let mut equatorial_cold = 0usize;
    let mut equatorial_land = 0usize;
    for cell in map.grid.cells() {
        let tile = map.get(cell);
        if tile.sea_level != SeaLevel::None {
            continue;
        }
        let z = map.grid.centers[cell.0 as usize][2].abs();
        let cold = matches!(tile.climate, data::Climate::Arctic | data::Climate::Tundra);
        if z > 0.9 {
            polar_land += 1;
            polar_cold += cold as usize;
        } else if z < 0.3 {
            equatorial_land += 1;
            equatorial_cold += cold as usize;
        }
    }
    assert!(polar_land > 0 && equatorial_land > 0, "degenerate landmass");
    let polar_ratio = polar_cold as f64 / polar_land as f64;
    let equatorial_ratio = equatorial_cold as f64 / equatorial_land as f64;
    assert!(
        polar_ratio > equatorial_ratio + 0.3,
        "cold climates not concentrated at poles: {polar_ratio:.2} vs {equatorial_ratio:.2}"
    );
}
