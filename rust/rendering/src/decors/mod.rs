//! Decor producer: feeds mountain/forest placement into the QuadStore. Map
//! edits apply in the same frame — trees are recomputed only for the edited
//! cells and their neighbours (the forestness field reaches one ring),
//! mountains globally (ridge lines reshape non-locally) — and diffed so
//! unchanged content stays untouched.

mod placement;

use bevy::prelude::*;
use data::CellId;

use crate::globe::globe_radius;
use crate::quads::{DecorLayer, QuadId, QuadStore, StaticQuad};
use crate::{MapEdited, WorldMap};
use placement::{
    DecorInstance, MOUNTAIN_ASPECT, SegmentGrid, TREE_ASPECT, build_river_corridors,
    collect_cell_trees, collect_mountains,
};

type Cache = (Vec<StaticQuad>, Vec<QuadId>);

/// Decor quads currently in the store: mountains bucketed per chunk (they
/// refresh globally), trees cached per cell (they refresh per edited cell).
#[derive(Resource, Default)]
pub struct DecorQuads {
    mountains: Vec<Cache>,
    trees: Vec<Cache>,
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
        cell: instance.cell,
    }
}

/// Replaces one cache bucket's quads in the store, skipping identical content.
fn apply_bucket(store: &mut QuadStore, cache: &mut Cache, quads: Vec<StaticQuad>) {
    if cache.0 == quads {
        return;
    }
    for id in cache.1.drain(..) {
        store.remove(id);
    }
    cache.1 = quads.iter().map(|&quad| store.insert(quad)).collect();
    cache.0 = quads;
}

fn bucket_mountains_by_chunk(store: &QuadStore, instances: &[DecorInstance]) -> Vec<Vec<StaticQuad>> {
    let mut buckets = vec![Vec::new(); store.chunk_count()];
    for instance in instances {
        let quad = to_quad(instance);
        buckets[store.chunk_index(quad.base) as usize].push(quad);
    }
    buckets
}

pub fn spawn_decors(
    map: Res<WorldMap>,
    mut store: ResMut<QuadStore>,
    mut cache: ResMut<DecorQuads>,
) {
    let radius = globe_radius(map.0.grid.cell_count);
    let rivers = build_river_corridors(&map.0, radius);

    let mut mountains = Vec::new();
    collect_mountains(&map.0, radius, &mut mountains);
    cache.mountains = bucket_mountains_by_chunk(&store, &mountains)
        .into_iter()
        .map(|quads| {
            let ids = quads.iter().map(|&quad| store.insert(quad)).collect();
            (quads, ids)
        })
        .collect();

    cache.trees = map
        .0
        .grid
        .cells()
        .map(|cell| {
            let mut instances = Vec::new();
            collect_cell_trees(&map.0, &rivers, cell, radius, &mut instances);
            let quads: Vec<StaticQuad> = instances.iter().map(to_quad).collect();
            let ids = quads.iter().map(|&quad| store.insert(quad)).collect();
            (quads, ids)
        })
        .collect();
    cache.rivers = Some(rivers);
}

/// Applies map edits to the decors, in the frame they happen.
pub fn refresh_decors_on_edit(
    mut edits: MessageReader<MapEdited>,
    map: Res<WorldMap>,
    mut store: ResMut<QuadStore>,
    mut cache: ResMut<DecorQuads>,
) {
    let edited: Vec<CellId> = edits
        .read()
        .flat_map(|edit| edit.cells.iter().copied())
        .collect();
    if edited.is_empty() {
        return;
    }
    let radius = globe_radius(map.0.grid.cell_count);
    let cache = &mut *cache;
    let rivers = cache.rivers.as_ref().expect("decors not spawned");

    // Mountains: a landform edit can reshape a whole component's ridge line,
    // so recompute them globally; the per-chunk diff keeps applies local.
    let mut mountains = Vec::new();
    collect_mountains(&map.0, radius, &mut mountains);
    for (chunk, quads) in bucket_mountains_by_chunk(&store, &mountains)
        .into_iter()
        .enumerate()
    {
        apply_bucket(&mut store, &mut cache.mountains[chunk], quads);
    }

    // Trees: a cell's scatter depends on its neighbours' fields, so an edit
    // reaches exactly one ring.
    let mut cells: Vec<CellId> = edited
        .iter()
        .flat_map(|&cell| map.0.grid.cells_within(cell, 1))
        .collect();
    cells.sort_unstable();
    cells.dedup();
    for cell in cells {
        let mut instances = Vec::new();
        collect_cell_trees(&map.0, rivers, cell, radius, &mut instances);
        let quads: Vec<StaticQuad> = instances.iter().map(to_quad).collect();
        apply_bucket(&mut store, &mut cache.trees[cell.0 as usize], quads);
    }
}
