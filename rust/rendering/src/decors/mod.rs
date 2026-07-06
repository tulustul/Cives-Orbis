//! Decor producer: feeds mountain/forest placement into the QuadStore. Map
//! edits apply in the same frame — trees are recomputed only for the chunks
//! the edit touches, mountains globally (ridge lines reshape non-locally but
//! cost ~1.5 ms) — and diffed per chunk so unchanged chunks stay untouched.

mod placement;

use bevy::prelude::*;

use crate::layout::{HEX_SIZE, SQRT3, tile_center};
use crate::quads::{CHUNK_TILES, DecorLayer, QuadId, QuadStore, StaticQuad};
use crate::{MapEdited, WorldMap};
use placement::{
    DecorInstance, MOUNTAIN_ASPECT, SegmentGrid, TREE_ASPECT, build_river_corridors,
    collect_forests, collect_mountains, collect_trees_in_rect,
};

/// Padding around a chunk's tile centers when scanning tree cells: covers the
/// full hex extents plus the odd-row shift. Candidates are filtered by exact
/// chunk afterwards, so over-scanning is harmless.
const CHUNK_RECT_MARGIN: f32 = SQRT3 * HEX_SIZE;

type ChunkCache = (Vec<StaticQuad>, Vec<QuadId>);

/// Decor quads currently in the store, bucketed like the store's chunks so
/// refreshes can diff placement per chunk. Mountains and trees are cached
/// separately because they refresh at different granularity.
#[derive(Resource, Default)]
pub struct DecorQuads {
    mountains: Vec<ChunkCache>,
    trees: Vec<ChunkCache>,
    /// Built once — rivers are not editable. Invalidate here if that changes.
    rivers: Option<SegmentGrid>,
}

fn to_quad(instance: &DecorInstance) -> StaticQuad {
    let aspect = match instance.layer {
        DecorLayer::Mountain => MOUNTAIN_ASPECT,
        DecorLayer::TreeTemperate | DecorLayer::TreeTropical => TREE_ASPECT,
    };
    StaticQuad {
        base: instance.base,
        size: Vec2::new(instance.width, instance.width * aspect),
        layer: instance.layer.index(),
        flip_x: instance.flip_x,
        tint: Vec3::ONE,
    }
}

fn bucket_quads(store: &QuadStore, instances: &[DecorInstance]) -> Vec<Vec<StaticQuad>> {
    let mut buckets = vec![Vec::new(); store.chunk_count()];
    for instance in instances {
        let quad = to_quad(instance);
        buckets[store.chunk_index(quad.base) as usize].push(quad);
    }
    buckets
}

/// Replaces one chunk's cached quads in the store, skipping identical content.
fn apply_chunk(store: &mut QuadStore, cache: &mut ChunkCache, quads: Vec<StaticQuad>) {
    if cache.0 == quads {
        return;
    }
    for id in cache.1.drain(..) {
        store.remove(id);
    }
    cache.1 = quads.iter().map(|&quad| store.insert(quad)).collect();
    cache.0 = quads;
}

fn insert_bucketed(store: &mut QuadStore, buckets: Vec<Vec<StaticQuad>>) -> Vec<ChunkCache> {
    buckets
        .into_iter()
        .map(|quads| {
            let ids = quads.iter().map(|&quad| store.insert(quad)).collect();
            (quads, ids)
        })
        .collect()
}

pub fn spawn_decors(
    map: Res<WorldMap>,
    mut store: ResMut<QuadStore>,
    mut cache: ResMut<DecorQuads>,
) {
    let rivers = build_river_corridors(&map.0);
    let mut mountains = Vec::new();
    collect_mountains(&map.0, &mut mountains);
    let buckets = bucket_quads(&store, &mountains);
    cache.mountains = insert_bucketed(&mut store, buckets);
    let mut trees = Vec::new();
    collect_forests(&map.0, &rivers, &mut trees);
    let buckets = bucket_quads(&store, &trees);
    cache.trees = insert_bucketed(&mut store, buckets);
    cache.rivers = Some(rivers);
}

/// World rect covering every point the store assigns to `chunk` (in-map
/// points only — tree candidates never land off-map).
fn chunk_rect(store: &QuadStore, map_width: u32, map_height: u32, chunk: u32) -> Rect {
    let (col, row) = (chunk % store.cols(), chunk / store.cols());
    let (x0, y0) = (col * CHUNK_TILES, row * CHUNK_TILES);
    let x1 = (x0 + CHUNK_TILES - 1).min(map_width - 1);
    let y1 = (y0 + CHUNK_TILES - 1).min(map_height - 1);
    Rect::from_corners(tile_center(x0, y0), tile_center(x1, y1)).inflate(CHUNK_RECT_MARGIN)
}

/// Applies map edits to the decors, in the frame they happen.
pub fn refresh_decors_on_edit(
    mut edits: MessageReader<MapEdited>,
    map: Res<WorldMap>,
    mut store: ResMut<QuadStore>,
    mut cache: ResMut<DecorQuads>,
) {
    let edited: Vec<(u32, u32)> = edits
        .read()
        .flat_map(|edit| edit.tiles.iter().copied())
        .collect();
    if edited.is_empty() {
        return;
    }
    let cache = &mut *cache;
    let rivers = cache.rivers.as_ref().expect("decors not spawned");

    // Mountains: a landform edit can reshape a whole component's ridge line,
    // so recompute them globally; the per-chunk diff keeps applies local.
    let mut mountains = Vec::new();
    collect_mountains(&map.0, &mut mountains);
    for (chunk, quads) in bucket_quads(&store, &mountains).into_iter().enumerate() {
        apply_chunk(&mut store, &mut cache.mountains[chunk], quads);
    }

    // Trees: a candidate depends only on tiles within one ring of it, so an
    // edited tile can only affect chunks containing it or a neighbour.
    let mut chunks: Vec<u32> = edited
        .iter()
        .flat_map(|&(x, y)| std::iter::once((x, y)).chain(map.0.neighbours(x, y)))
        .map(|(x, y)| store.chunk_index(tile_center(x, y)))
        .collect();
    chunks.sort_unstable();
    chunks.dedup();
    for chunk in chunks {
        let rect = chunk_rect(&store, map.0.width, map.0.height, chunk);
        let mut trees = Vec::new();
        collect_trees_in_rect(&map.0, rivers, rect, &mut trees);
        let quads: Vec<StaticQuad> = trees
            .iter()
            .map(to_quad)
            .filter(|quad| store.chunk_index(quad.base) == chunk)
            .collect();
        apply_chunk(&mut store, &mut cache.trees[chunk as usize], quads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::MapData;

    fn forest_map() -> MapData {
        // Land except the eastern edge; a forest patch in the west.
        let mut map = MapData::new(24, 16);
        for (x, y) in map.coords() {
            let tile = map.get_mut(x, y);
            if x <= 18 {
                tile.sea_level = data::SeaLevel::None;
            }
            if (4..12).contains(&x) && (3..10).contains(&y) {
                tile.forest = true;
            }
        }
        map
    }

    /// Chunk-local tree recompute must reproduce the global collection
    /// exactly — this is what makes edit-time refreshes equivalent to the
    /// startup bake.
    #[test]
    fn chunk_local_trees_match_global_collection() {
        let map = forest_map();
        let store = QuadStore::new(map.width, map.height);
        let rivers = build_river_corridors(&map);

        let mut global = Vec::new();
        collect_forests(&map, &rivers, &mut global);
        let global_buckets = bucket_quads(&store, &global);
        assert!(global_buckets.iter().any(|bucket| !bucket.is_empty()));

        for chunk in 0..store.chunk_count() as u32 {
            let rect = chunk_rect(&store, map.width, map.height, chunk);
            let mut local = Vec::new();
            collect_trees_in_rect(&map, &rivers, rect, &mut local);
            let local_quads: Vec<StaticQuad> = local
                .iter()
                .map(to_quad)
                .filter(|quad| store.chunk_index(quad.base) == chunk)
                .collect();
            assert_eq!(
                local_quads, global_buckets[chunk as usize],
                "chunk {chunk} differs"
            );
        }
    }
}
