//! Quick timing check for SphereGrid::build at gameplay-relevant sizes.

use std::time::Instant;

fn main() {
    for cells in [1_000u32, 5_000, 25_000, 50_000] {
        let start = Instant::now();
        let grid = data::SphereGrid::build(cells, 42);
        println!(
            "{cells:>6} cells: {:>7.1?} ({} edges, {} corners)",
            start.elapsed(),
            grid.edge_count(),
            grid.corner_count()
        );
    }
}
