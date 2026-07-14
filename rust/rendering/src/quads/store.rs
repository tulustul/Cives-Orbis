//! Retained store of textured world quads anchored to the sphere surface,
//! bucketed into cube-face chunks for baked-mesh rendering. ECS-free core:
//! plain data plus a dirty-chunk set the rebake system drains each frame.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use data::CellId;

use crate::globe::ChunkGrid;

/// Stable handle to a quad in the [`QuadStore`]. Ids are monotonic and never
/// reused, so a stale id held after `remove` simply misses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuadId(pub(crate) u64);

/// One textured billboard, positioned by its bottom-center point on the
/// sphere surface (world units). The vertex shader bends the base through
/// the globe transform, then extrudes toward the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticQuad {
    /// World-space bottom-center on the sphere (|base| ≈ radius).
    pub base: Vec3,
    /// World-space width and height. Producers own aspect-ratio math.
    pub size: Vec2,
    /// Texture-array layer index (see `DecorLayer`).
    pub layer: u16,
    /// Mirrors the texture horizontally (baked as a U swap).
    pub flip_x: bool,
    /// Linear RGB multiplier; the vertex color's alpha slot carries `layer`.
    pub tint: Vec3,
    /// The cell the quad belongs to — the fog anchor.
    pub cell: CellId,
}

struct Slot {
    chunk: u32,
    index: u32,
}

/// CRUD store of static map quads. Quads are not entities; each non-empty
/// chunk is rendered as one baked mesh, rebuilt when its content changes.
#[derive(Resource)]
pub struct QuadStore {
    grid: ChunkGrid,
    chunks: Vec<Vec<(QuadId, StaticQuad)>>,
    slots: HashMap<QuadId, Slot>,
    dirty: HashSet<u32>,
    next_id: u64,
}

impl QuadStore {
    pub fn new(grid: ChunkGrid) -> Self {
        Self {
            grid,
            chunks: (0..grid.chunk_count()).map(|_| Vec::new()).collect(),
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

    /// Chunk containing the world point (by its direction from the center).
    pub fn chunk_index(&self, base: Vec3) -> u32 {
        self.grid.chunk_of(base.normalize_or(Vec3::Z))
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk_quads(&self, chunk: u32) -> &[(QuadId, StaticQuad)] {
        &self.chunks[chunk as usize]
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

    fn store() -> QuadStore {
        QuadStore::new(ChunkGrid { m: 2 })
    }

    fn quad_at(base: Vec3) -> StaticQuad {
        StaticQuad {
            base,
            size: Vec2::new(50.0, 50.0),
            layer: 1,
            flip_x: false,
            tint: Vec3::ONE,
            cell: CellId(0),
        }
    }

    #[test]
    fn insert_returns_unique_ids_and_dirties_the_chunk() {
        let mut store = store();
        let base = Vec3::new(1000.0, 10.0, 10.0);
        let a = store.insert(quad_at(base));
        let b = store.insert(quad_at(base + Vec3::Y * 5.0));
        assert_ne!(a, b);
        let chunk = store.chunk_index(base);
        assert_eq!(store.drain_dirty(), vec![chunk]);
        assert_eq!(store.chunk_quads(chunk).len(), 2);
    }

    #[test]
    fn remove_empties_chunk_and_dirties_it() {
        let mut store = store();
        let base = Vec3::new(1000.0, 10.0, 10.0);
        let id = store.insert(quad_at(base));
        store.drain_dirty();
        store.remove(id);
        let chunk = store.chunk_index(base);
        assert_eq!(store.drain_dirty(), vec![chunk]);
        assert!(store.chunk_quads(chunk).is_empty());
    }

    #[test]
    fn swap_remove_fixes_up_moved_slot() {
        let mut store = store();
        let base = Vec3::new(1000.0, 10.0, 10.0);
        let first = store.insert(quad_at(base));
        let _second = store.insert(quad_at(base + Vec3::Y * 2.0));
        let third = store.insert(quad_at(base + Vec3::Y * 4.0));
        store.remove(first);
        let moved = quad_at(base + Vec3::Y * 8.0);
        store.update(third, moved);
        let quads = store.chunk_quads(store.chunk_index(base));
        assert_eq!(quads.len(), 2);
        assert!(quads.iter().any(|&(id, quad)| id == third && quad == moved));
    }

    #[test]
    fn update_with_identical_quad_dirties_nothing() {
        let mut store = store();
        let quad = quad_at(Vec3::new(1000.0, 10.0, 10.0));
        let id = store.insert(quad);
        store.drain_dirty();
        store.update(id, quad);
        assert!(store.drain_dirty().is_empty());
    }

    #[test]
    fn update_across_chunks_dirties_both_and_preserves_id() {
        let mut store = store();
        let near = Vec3::new(1000.0, 10.0, 10.0);
        let far = Vec3::new(-10.0, 1000.0, -10.0);
        let id = store.insert(quad_at(near));
        store.drain_dirty();
        store.update(id, quad_at(far));
        let (from, to) = (store.chunk_index(near), store.chunk_index(far));
        let mut expected = vec![from, to];
        expected.sort_unstable();
        assert_eq!(store.drain_dirty(), expected);
        assert!(store.chunk_quads(from).is_empty());
        assert!(store.chunk_quads(to).iter().any(|&(quad_id, _)| quad_id == id));
    }

    #[test]
    fn ids_are_never_reused_after_remove() {
        let mut store = store();
        let base = Vec3::new(1000.0, 10.0, 10.0);
        let first = store.insert(quad_at(base));
        store.remove(first);
        let second = store.insert(quad_at(base));
        assert_ne!(first, second);
    }
}
