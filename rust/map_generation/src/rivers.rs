use std::collections::{HashMap, HashSet};

use data::{CornerId, MapData, RiverData, RiverJoin, SeaLevel, TileDirection, edge_corners};

const MAX_RIVER_PARTS_PER_TILE: usize = 4;

/// Records rivers as directed corner paths while `build_river_path` walks,
/// tracking confluences and flow accumulation across all rivers of a map.
pub struct RiverTracer {
    rivers: Vec<data::River>,
    corner_owner: HashMap<CornerId, RiverJoin>,
}

impl RiverTracer {
    pub fn new() -> Self {
        Self {
            rivers: Vec::new(),
            corner_owner: HashMap::new(),
        }
    }

    pub fn finish(self) -> RiverData {
        RiverData {
            rivers: self.rivers,
        }
    }

    fn finalize(&mut self, map: &MapData, path: Vec<CornerId>) {
        if path.len() < 2 {
            return;
        }
        let tail = *path.last().unwrap();
        let mouth = corner_touches_water(map, tail).then_some(tail);
        let joins = if mouth.is_none() {
            self.corner_owner.get(&tail).copied()
        } else {
            None
        };

        let index = self.rivers.len();
        for (i, &corner) in path.iter().enumerate() {
            self.corner_owner.entry(corner).or_insert(RiverJoin {
                river: index,
                corner: i,
            });
        }
        let flow = vec![1; path.len()];
        self.rivers.push(data::River {
            path,
            flow,
            joins,
            mouth,
        });

        if let Some(join) = joins {
            self.propagate_flow(join, 1);
        }
    }

    fn propagate_flow(&mut self, join: RiverJoin, amount: u32) {
        let mut join = join;
        loop {
            let river = &mut self.rivers[join.river];
            for flow in &mut river.flow[join.corner..] {
                *flow += amount;
            }
            let Some(next) = river.joins else {
                return;
            };
            debug_assert!(next.river < join.river);
            join = next;
        }
    }
}

fn corner_touches_water(map: &MapData, corner: CornerId) -> bool {
    corner.touching_tiles().into_iter().any(|(x, y)| {
        if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
            return false;
        }
        map.get(x as u32, y as u32).sea_level != SeaLevel::None
    })
}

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
/// reaches water or an existing river. Records the walked corner path in
/// `tracer`.
pub fn build_river_path(
    map: &mut MapData,
    tracer: &mut RiverTracer,
    heights: &[f64],
    start: (u32, u32),
    start_direction: TileDirection,
) {
    let mut tile = start;
    let mut direction = start_direction;
    let mut path: Vec<CornerId> = Vec::new();
    let mut visited: HashSet<CornerId> = HashSet::new();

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
            [] => break,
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

        let Some(next_direction) = map.direction_to(pair[0], pair[1]) else {
            break;
        };
        let [c0, c1] = edge_corners(pair[0].0, pair[0].1, next_direction);
        if visited.contains(&c1) {
            break;
        }
        if !place_river_between_tiles(map, pair[0], pair[1]) {
            break;
        }
        if let Some(&tail) = path.last() {
            debug_assert_eq!(tail, c0, "consecutive river edges must share a corner");
        } else {
            path.push(c0);
            visited.insert(c0);
        }
        path.push(c1);
        visited.insert(c1);
        tile = pair[0];
        direction = next_direction;
    }

    tracer.finalize(map, path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land_map_with_east_sea(
        width: u32,
        height: u32,
        height_at: impl Fn(u32, u32) -> f64,
    ) -> (MapData, Vec<f64>) {
        let mut map = MapData::new(width, height);
        let mut heights = vec![0.0; (width * height) as usize];
        for x in 0..width {
            for y in 0..height {
                map.get_mut(x, y).sea_level = if x == width - 1 {
                    SeaLevel::Shallow
                } else {
                    SeaLevel::None
                };
                heights[(x * height + y) as usize] = height_at(x, y);
            }
        }
        (map, heights)
    }

    #[test]
    fn river_flows_downhill_to_a_mouth() {
        let (mut map, heights) = land_map_with_east_sea(8, 6, |x, _| -(x as f64));
        let mut tracer = RiverTracer::new();
        build_river_path(&mut map, &mut tracer, &heights, (1, 2), TileDirection::E);
        let rivers = tracer.finish().rivers;

        assert_eq!(rivers.len(), 1);
        let river = &rivers[0];
        assert!(river.path.len() >= 2);
        assert_eq!(river.flow, vec![1; river.path.len()]);
        assert_eq!(river.joins, None);
        let mouth = river.mouth.expect("river should reach the sea");
        assert_eq!(mouth, *river.path.last().unwrap());
        assert!(mouth.touching_tiles().iter().any(|&(x, _)| x == 7));
    }

    #[test]
    fn tributary_joins_and_bumps_downstream_flow() {
        // A valley along row 3 sloping east: the trunk follows the valley
        // floor, the tributary descends from the north and must land on it.
        let valley = |x: u32, y: u32| -0.1 * x as f64 + 10.0 * (y as f64 - 3.0).abs();
        let (mut map, heights) = land_map_with_east_sea(10, 7, valley);
        let mut tracer = RiverTracer::new();
        build_river_path(&mut map, &mut tracer, &heights, (1, 3), TileDirection::E);
        build_river_path(&mut map, &mut tracer, &heights, (1, 1), TileDirection::E);
        let rivers = tracer.finish().rivers;

        assert_eq!(rivers.len(), 2);
        let join = rivers[1].joins.expect("second river should join the first");
        assert_eq!(join.river, 0);
        assert_eq!(rivers[1].mouth, None);
        assert_eq!(*rivers[1].path.last().unwrap(), rivers[0].path[join.corner]);
        for (i, &flow) in rivers[0].flow.iter().enumerate() {
            let expected = if i < join.corner { 1 } else { 2 };
            assert_eq!(flow, expected, "trunk flow at corner {i}");
        }
    }
}
