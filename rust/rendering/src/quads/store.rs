//! Retained store of textured world-space quads, bucketed into map chunks for
//! baked-mesh rendering. ECS-free core: plain data plus a dirty-chunk set the
//! rebake system drains each frame.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::layout::{HEX_SIZE, ROW_STEP, world_to_tile_clamped};

/// Tiles per chunk edge (chunks are `CHUNK_TILES` × `CHUNK_TILES` tiles).
pub const CHUNK_TILES: u32 = 4;

/// Stable handle to a quad in the [`QuadStore`]. Ids are monotonic and never
/// reused, so a stale id held after `remove` simply misses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuadId(pub(crate) u64);

/// One textured rectangle, positioned by its bottom-center point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticQuad {
    /// World-space bottom-center; also the y-sort key within a chunk.
    pub base: Vec2,
    /// World-space width and height. Producers own aspect-ratio math.
    pub size: Vec2,
    /// Texture-array layer index (see `DecorLayer`).
    pub layer: u16,
    /// Mirrors the texture horizontally (baked as a U swap).
    pub flip_x: bool,
    /// Linear RGB multiplier; the vertex color's alpha slot carries `layer`.
    pub tint: Vec3,
}

struct Slot {
    chunk: u32,
    index: u32,
}

/// CRUD store of static map quads. Quads are not entities; each non-empty
/// chunk is rendered as one baked mesh, rebuilt when its content changes.
#[derive(Resource)]
pub struct QuadStore {
    map_width: u32,
    map_height: u32,
    cols: u32,
    chunks: Vec<Vec<(QuadId, StaticQuad)>>,
    slots: HashMap<QuadId, Slot>,
    dirty: HashSet<u32>,
    next_id: u64,
}

impl QuadStore {
    pub fn new(map_width: u32, map_height: u32) -> Self {
        let cols = map_width.div_ceil(CHUNK_TILES);
        let rows = map_height.div_ceil(CHUNK_TILES);
        Self {
            map_width,
            map_height,
            cols,
            chunks: (0..cols * rows).map(|_| Vec::new()).collect(),
            slots: HashMap::new(),
            dirty: HashSet::new(),
            next_id: 0,
        }
    }

    pub fn insert(&mut self, quad: StaticQuad) -> QuadId {
        let id = QuadId(self.next_id);
        self.next_id += 1;
        let chunk = self.chunk_index(quad.base);
        self.chunks[chunk as usize].push((id, quad));
        self.slots.insert(
            id,
            Slot {
                chunk,
                index: self.chunks[chunk as usize].len() as u32 - 1,
            },
        );
        self.dirty.insert(chunk);
        id
    }

    pub fn update(&mut self, id: QuadId, quad: StaticQuad) {
        let Some(slot) = self.slots.get(&id) else {
            debug_assert!(false, "update of unknown quad id {id:?}");
            return;
        };
        let (chunk, index) = (slot.chunk, slot.index as usize);
        if self.chunks[chunk as usize][index].1 == quad {
            return;
        }
        let new_chunk = self.chunk_index(quad.base);
        if new_chunk == chunk {
            self.chunks[chunk as usize][index].1 = quad;
            self.dirty.insert(chunk);
            return;
        }
        self.detach(chunk, index);
        self.chunks[new_chunk as usize].push((id, quad));
        self.slots.insert(
            id,
            Slot {
                chunk: new_chunk,
                index: self.chunks[new_chunk as usize].len() as u32 - 1,
            },
        );
        self.dirty.insert(chunk);
        self.dirty.insert(new_chunk);
    }

    pub fn remove(&mut self, id: QuadId) {
        let Some(slot) = self.slots.remove(&id) else {
            debug_assert!(false, "remove of unknown quad id {id:?}");
            return;
        };
        self.detach(slot.chunk, slot.index as usize);
        self.dirty.insert(slot.chunk);
    }

    /// Swap-removes an entry from a chunk, fixing up the swapped-in entry's
    /// slot index.
    fn detach(&mut self, chunk: u32, index: usize) {
        let quads = &mut self.chunks[chunk as usize];
        quads.swap_remove(index);
        if let Some(&(moved_id, _)) = quads.get(index) {
            self.slots.get_mut(&moved_id).unwrap().index = index as u32;
        }
    }

    /// Chunk containing the world point; off-map points clamp to edge chunks.
    pub fn chunk_index(&self, base: Vec2) -> u32 {
        let (x, y) = world_to_tile_clamped(self.map_width, self.map_height, base);
        (y / CHUNK_TILES) * self.cols + x / CHUNK_TILES
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn cols(&self) -> u32 {
        self.cols
    }

    pub fn chunk_quads(&self, chunk: u32) -> &[(QuadId, StaticQuad)] {
        &self.chunks[chunk as usize]
    }

    /// World y of the bottom edge of the chunk's lowest tile row.
    pub fn chunk_bottom_y(&self, chunk: u32) -> f32 {
        let row = chunk / self.cols;
        let last_tile_row = (row * CHUNK_TILES + CHUNK_TILES - 1).min(self.map_height - 1);
        -ROW_STEP * last_tile_row as f32 - HEX_SIZE
    }

    /// Chunks touched since the last drain, sorted for deterministic rebakes.
    pub(crate) fn drain_dirty(&mut self) -> Vec<u32> {
        let mut dirty: Vec<u32> = self.dirty.drain().collect();
        dirty.sort_unstable();
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::tile_center;

    fn quad_at(base: Vec2) -> StaticQuad {
        StaticQuad {
            base,
            size: Vec2::new(50.0, 50.0),
            layer: 1,
            flip_x: false,
            tint: Vec3::ONE,
        }
    }

    #[test]
    fn insert_returns_unique_ids_and_dirties_the_chunk() {
        let mut store = QuadStore::new(16, 16);
        let a = store.insert(quad_at(tile_center(0, 0)));
        let b = store.insert(quad_at(tile_center(1, 0)));
        assert_ne!(a, b);
        assert_eq!(store.drain_dirty(), vec![0]);
        assert_eq!(store.chunk_quads(0).len(), 2);
    }

    #[test]
    fn remove_empties_chunk_and_dirties_it() {
        let mut store = QuadStore::new(16, 16);
        let id = store.insert(quad_at(tile_center(0, 0)));
        store.drain_dirty();
        store.remove(id);
        assert_eq!(store.drain_dirty(), vec![0]);
        assert!(store.chunk_quads(0).is_empty());
    }

    #[test]
    fn swap_remove_fixes_up_moved_slot() {
        let mut store = QuadStore::new(16, 16);
        let first = store.insert(quad_at(tile_center(0, 0)));
        let _second = store.insert(quad_at(tile_center(1, 0)));
        let third = store.insert(quad_at(tile_center(2, 0)));
        store.remove(first);
        // `third` was swapped into `first`'s slot; updating it must hit the
        // right entry.
        let moved = quad_at(tile_center(3, 0));
        store.update(third, moved);
        let quads = store.chunk_quads(0);
        assert_eq!(quads.len(), 2);
        assert!(quads.iter().any(|&(id, quad)| id == third && quad == moved));
    }

    #[test]
    fn update_same_chunk_dirties_one_chunk_only() {
        let mut store = QuadStore::new(64, 64);
        let id = store.insert(quad_at(tile_center(1, 1)));
        store.drain_dirty();
        store.update(id, quad_at(tile_center(2, 2)));
        assert_eq!(store.drain_dirty(), vec![0]);
    }

    #[test]
    fn update_with_identical_quad_dirties_nothing() {
        let mut store = QuadStore::new(16, 16);
        let quad = quad_at(tile_center(0, 0));
        let id = store.insert(quad);
        store.drain_dirty();
        store.update(id, quad);
        assert!(store.drain_dirty().is_empty());
    }

    #[test]
    fn update_across_chunks_dirties_both_and_preserves_id() {
        let mut store = QuadStore::new(64, 64);
        let id = store.insert(quad_at(tile_center(1, 1)));
        store.drain_dirty();
        let far = quad_at(tile_center(20, 20));
        let far_chunk = store.chunk_index(far.base);
        store.update(id, far);
        assert_eq!(store.drain_dirty(), vec![0, far_chunk]);
        assert!(store.chunk_quads(0).is_empty());
        assert!(
            store
                .chunk_quads(far_chunk)
                .iter()
                .any(|&(quad_id, _)| quad_id == id)
        );
    }

    #[test]
    fn off_map_bases_clamp_into_edge_chunks() {
        let mut store = QuadStore::new(16, 16);
        let far_out = tile_center(15, 15) + Vec2::new(10_000.0, -10_000.0);
        store.insert(quad_at(far_out));
        let last_chunk = store.chunk_count() as u32 - 1;
        assert_eq!(store.chunk_quads(last_chunk).len(), 1);
    }

    #[test]
    fn ids_are_never_reused_after_remove() {
        let mut store = QuadStore::new(16, 16);
        let first = store.insert(quad_at(tile_center(0, 0)));
        store.remove(first);
        let second = store.insert(quad_at(tile_center(0, 0)));
        assert_ne!(first, second);
    }
}
