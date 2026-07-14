//! River tracing on the spherical cell grid: rivers are walks over the corner
//! graph (Voronoi vertices, valence 3), flagging the crossed cell-boundary
//! edges in `MapData::river_edges` and recording the corner paths with flow.

use std::collections::{HashMap, HashSet};

use data::{CellId, CornerId, EdgeId, MapData, RiverData, RiverJoin, SeaLevel};

const MAX_RIVER_EDGES_PER_CELL: usize = 4;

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
    map.grid.corner_cells[corner.0 as usize]
        .iter()
        .any(|&cell| map.get(cell).sea_level != SeaLevel::None)
}

fn river_edges_of_cell(map: &MapData, cell: CellId) -> usize {
    map.grid
        .edges_of(cell)
        .iter()
        .filter(|&&edge| map.has_river(edge))
        .count()
}

/// Flags an edge as carrying a river; false if it already had one.
pub fn place_river_edge(map: &mut MapData, edge: EdgeId) -> bool {
    if map.river_edges[edge.0 as usize] {
        return false;
    }
    map.river_edges[edge.0 as usize] = true;
    true
}

/// Extends a river from the source cell's `start_slot` boundary edge, always
/// descending towards the lower of the possible continuation edges, until it
/// reaches water or an existing river. Records the walked corner path in
/// `tracer`. The seed edge itself only anchors the starting corner (its
/// lower end); the first rivered edge is the first continuation.
pub fn build_river_path(
    map: &mut MapData,
    tracer: &mut RiverTracer,
    heights: &[f64],
    start: CellId,
    start_slot: usize,
) {
    let seed_edge = map.grid.edges_of(start)[start_slot % map.grid.degree(start)];
    let corner_height = |corner: CornerId| -> f64 {
        map.grid.corner_cells[corner.0 as usize]
            .iter()
            .map(|&cell| heights[cell.0 as usize])
            .sum::<f64>()
            / 3.0
    };
    let ends = map.grid.edge_corners[seed_edge.0 as usize];
    let mut corner = if corner_height(ends[0]) <= corner_height(ends[1]) {
        ends[0]
    } else {
        ends[1]
    };
    let mut incoming = seed_edge;

    let mut path: Vec<CornerId> = Vec::new();
    let mut visited: HashSet<CornerId> = HashSet::new();

    loop {
        // The two other edges of this valence-3 corner are the candidates.
        let slots = map.grid.corner_edges[corner.0 as usize];
        let mut best: Option<(EdgeId, f64)> = None;
        for &edge in slots.iter().filter(|&&edge| edge != incoming) {
            let [a, b] = map.grid.edge_cells[edge.0 as usize];
            let valid = map.get(a).sea_level == SeaLevel::None
                && map.get(b).sea_level == SeaLevel::None
                // small loops prevention, big loops are still an issue
                && river_edges_of_cell(map, a) < MAX_RIVER_EDGES_PER_CELL
                && river_edges_of_cell(map, b) < MAX_RIVER_EDGES_PER_CELL;
            if !valid {
                continue;
            }
            let height = (heights[a.0 as usize] + heights[b.0 as usize]) / 2.0;
            // `<` keeps the earlier candidate on ties, like the hex version.
            if best.is_none_or(|(_, best_height)| height < best_height) {
                best = Some((edge, height));
            }
        }
        let Some((edge, _)) = best else {
            break;
        };

        let [c0, c1] = map.grid.edge_corners[edge.0 as usize];
        let next_corner = if c0 == corner { c1 } else { c0 };
        if visited.contains(&next_corner) {
            break;
        }
        if !place_river_edge(map, edge) {
            break;
        }
        if path.is_empty() {
            path.push(corner);
            visited.insert(corner);
        }
        path.push(next_corner);
        visited.insert(next_corner);
        corner = next_corner;
        incoming = edge;
    }

    tracer.finalize(map, path);
}

/// Per-iteration pull of an interior river corner toward the midpoint of its
/// neighbours (0 = off, 1 = snap to the midpoint). Higher = straighter rivers,
/// but more squeezed tiles alongside them.
const RIVER_STRAIGHTNESS: f32 = 0.25;
/// Laplacian smoothing passes over every river path.
const RIVER_STRAIGHTEN_ITERATIONS: usize = 2;

/// Straightens rivers by Laplacian-smoothing the Voronoi corner positions along
/// each river path. The first and last corner of every path (sources, sea
/// mouths, and confluence points — a tributary's tail is another river's
/// interior corner) are anchored so rivers stay attached; interior corners drift
/// toward the line of their path neighbours. Corners are shared between cells,
/// so this reshapes (squeezes) the tiles bordering a river — an accepted trade.
/// Deterministic: no RNG, rivers and corners visited in index order.
pub fn straighten_rivers(map: &mut MapData) {
    let mut anchored: HashSet<CornerId> = HashSet::new();
    for river in &map.rivers.rivers {
        if let (Some(&first), Some(&last)) = (river.path.first(), river.path.last()) {
            anchored.insert(first);
            anchored.insert(last);
        }
    }

    // Disjoint field borrows: corner positions (grid) vs river paths (rivers).
    let corners = &mut map.grid.corners;
    let rivers = &map.rivers.rivers;
    for _ in 0..RIVER_STRAIGHTEN_ITERATIONS {
        for river in rivers {
            for window in river.path.windows(3) {
                let corner = window[1];
                if anchored.contains(&corner) {
                    continue;
                }
                let prev = corners[window[0].0 as usize];
                let next = corners[window[2].0 as usize];
                let cur = corners[corner.0 as usize];
                let mut moved = [0.0f32; 3];
                for k in 0..3 {
                    let mid = (prev[k] + next[k]) * 0.5;
                    moved[k] = cur[k] + (mid - cur[k]) * RIVER_STRAIGHTNESS;
                }
                let len = (moved[0] * moved[0] + moved[1] * moved[1] + moved[2] * moved[2]).sqrt();
                if len > f32::EPSILON {
                    corners[corner.0 as usize] = [moved[0] / len, moved[1] / len, moved[2] / len];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::SphereGrid;

    /// All land except a polar cap of sea around +X; heights via callback on
    /// the cell center.
    fn land_map_with_east_sea(height_at: impl Fn([f32; 3]) -> f64) -> (MapData, Vec<f64>) {
        let grid = SphereGrid::build(500, 1);
        let mut map = MapData::new(grid);
        let mut heights = vec![0.0; map.grid.cell_count as usize];
        for cell in map.grid.cells() {
            let center = map.grid.centers[cell.0 as usize];
            map.get_mut(cell).sea_level = if center[0] > 0.55 {
                SeaLevel::Shallow
            } else {
                SeaLevel::None
            };
            heights[cell.0 as usize] = height_at(center);
        }
        (map, heights)
    }

    fn cell_at(map: &MapData, direction: [f32; 3]) -> CellId {
        map.grid.nearest_cell(direction)
    }

    #[test]
    fn river_flows_downhill_to_a_mouth() {
        let (mut map, heights) = land_map_with_east_sea(|center| -center[0] as f64);
        let mut tracer = RiverTracer::new();
        let source = cell_at(&map, [-0.4, 0.3, 0.2]);
        build_river_path(&mut map, &mut tracer, &heights, source, 0);
        let rivers = tracer.finish().rivers;

        assert_eq!(rivers.len(), 1);
        let river = &rivers[0];
        assert!(river.path.len() >= 2);
        assert_eq!(river.flow, vec![1; river.path.len()]);
        assert_eq!(river.joins, None);
        let mouth = river.mouth.expect("river should reach the sea");
        assert_eq!(mouth, *river.path.last().unwrap());
        assert!(
            map.grid.corner_cells[mouth.0 as usize]
                .iter()
                .any(|&cell| map.get(cell).sea_level != SeaLevel::None)
        );
    }

    #[test]
    fn tributary_joins_and_bumps_downstream_flow() {
        // A valley along the z = 0 great circle sloping towards the +X sea:
        // the trunk follows the valley floor, the tributary descends from the
        // north and must land on it.
        let valley = |center: [f32; 3]| -0.5 * center[0] as f64 + 10.0 * (center[2] as f64).abs();
        let (mut map, heights) = land_map_with_east_sea(valley);
        let mut tracer = RiverTracer::new();
        let trunk_source = cell_at(&map, [-0.6, 0.8, 0.0]);
        let tributary_source = cell_at(&map, [-0.3, 0.9, 0.35]);
        build_river_path(&mut map, &mut tracer, &heights, trunk_source, 0);
        build_river_path(&mut map, &mut tracer, &heights, tributary_source, 0);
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
