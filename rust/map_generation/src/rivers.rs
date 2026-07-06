use data::{MapData, SeaLevel, TileDirection};

const MAX_RIVER_PARTS_PER_TILE: usize = 4;

/// For a river flowing along the given tile edge, the two possible
/// continuations. Each continuation is a pair of tiles whose shared edge
/// carries the river next; `None` means the source tile itself.
/// Flow is clockwise for the first tile of a pair.
fn possible_border_paths(direction: TileDirection) -> [[Option<TileDirection>; 2]; 2] {
    use TileDirection::*;
    match direction {
        NW => [[Some(NE), Some(NW)], [None, Some(NE)]],
        NE => [[Some(E), Some(NE)], [None, Some(E)]],
        E => [[Some(SE), Some(E)], [None, Some(SE)]],
        SE => [[Some(SW), Some(SE)], [None, Some(SW)]],
        SW => [[Some(W), Some(SW)], [None, Some(W)]],
        W => [[Some(NW), Some(W)], [None, Some(NW)]],
    }
}

pub fn place_river_between_tiles(map: &mut MapData, a: (u32, u32), b: (u32, u32)) -> bool {
    let Some(direction) = map.direction_to(a, b) else {
        return false;
    };
    if map.get(a.0, a.1).river_parts.contains(&direction) {
        return false;
    }
    map.get_mut(a.0, a.1).river_parts.push(direction);
    map.get_mut(b.0, b.1).river_parts.push(direction.opposite());
    true
}

/// Extends a river from `tile` flowing along its `direction` edge, always
/// descending towards the lower of the two possible continuations, until it
/// reaches water or an existing river.
pub fn build_river_path(
    map: &mut MapData,
    heights: &[f64],
    start: (u32, u32),
    start_direction: TileDirection,
) {
    let mut tile = start;
    let mut direction = start_direction;

    loop {
        let pairs: Vec<[(u32, u32); 2]> = possible_border_paths(direction)
            .iter()
            .filter_map(|pair| {
                let a = match pair[0] {
                    Some(dir) => map.tile_in_direction(tile.0, tile.1, dir)?,
                    None => tile,
                };
                let b = match pair[1] {
                    Some(dir) => map.tile_in_direction(tile.0, tile.1, dir)?,
                    None => tile,
                };
                let tile_a = map.get(a.0, a.1);
                let tile_b = map.get(b.0, b.1);
                let valid = tile_a.sea_level == SeaLevel::None
                    && tile_b.sea_level == SeaLevel::None
                    // small loops prevention, big loops are still an issue
                    && tile_a.river_parts.len() < MAX_RIVER_PARTS_PER_TILE
                    && tile_b.river_parts.len() < MAX_RIVER_PARTS_PER_TILE;
                valid.then_some([a, b])
            })
            .collect();

        let pair = match pairs.as_slice() {
            [] => return,
            [only] => *only,
            [pair_a, pair_b, ..] => {
                let height_of = |pair: &[(u32, u32); 2]| {
                    (heights[map.index(pair[0].0, pair[0].1)]
                        + heights[map.index(pair[1].0, pair[1].1)])
                        / 2.0
                };
                if height_of(pair_a) < height_of(pair_b) {
                    *pair_a
                } else {
                    *pair_b
                }
            }
        };

        if !place_river_between_tiles(map, pair[0], pair[1]) {
            return;
        }
        let Some(next_direction) = map.direction_to(pair[0], pair[1]) else {
            return;
        };
        tile = pair[0];
        direction = next_direction;
    }
}
