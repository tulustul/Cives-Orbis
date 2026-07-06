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
