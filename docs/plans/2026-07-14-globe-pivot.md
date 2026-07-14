# Spherical Voronoi Globe Pivot — Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan milestone-by-milestone. On approval, copy this file to `docs/plans/2026-07-14-globe-pivot.md`. Never commit — the user reviews and commits.

**Goal:** Replace the Rust rewrite's flat odd-r hex map with a spherical world on an irregular relaxed-Voronoi cell grid, rendered as a 3D globe with a vertex-shader flatten transition (zoomed in = perceptually flat, zoomed out = globe, one continuous zoom; no perceivable poles).

**Architecture:** Grid = Fibonacci points + Lloyd relaxation + spherical Delaunay (stereographic projection + `delaunator`); Voronoi vertices are valence-3, so the corner-based river model ports structurally intact. Terrain renders the Delaunay triangulation (3 cells per triangle, barycentric blend — the direct generalization of today's 3-nearest-center Gaussian blend). All world-space materials share a `globe.wgsl` library whose `globe_position()` lerps sphere → gnomonic tangent plane around the camera focus. Camera is a quaternion orbit (parallel-transported "up", no pole singularity); zoom drives distance **and** flatten factor.

**Strategy (user decisions):** All-at-once replacement — hex code deleted, workspace compiles + tests green at every milestone, app runnable again from M3. Editor is ported (brush = BFS radius). Minimap = stylized equirectangular flat colors. TS parity is broken; TS is no longer source of truth for grid-dependent rules.

**Tech:** Bevy 0.19 (`Material` + custom vertex shaders replace `Material2d`), `delaunator` + `robust` (new deps in `data`), `noise` 3D simplex (already available), seeded `rand_pcg` everywhere. `hexx` (unused) removed. `data`/`map_generation`/`sim` stay Bevy-free.

---

## Settled design decisions

1. **Voronoi construction:** pick point 0 as projection pole, stereographically project the rest, run planar `delaunator`, close the sphere by fanning the pole against the planar hull edges (stereographic is circle-preserving ⇒ planar Delaunay = spherical Delaunay). Voronoi vertices = normalized triangle circumcenters, sign-fixed toward triangle centroid. ~150 lines of wrapper; deterministic (index-sorted, no HashMaps).
2. **Ids:** dense `CellId(u32)` / `CornerId(u32)` / `EdgeId(u32)` into grid-owned arrays. Per-cell CSR lists CCW (from outside), index-aligned: `neighbors(c)[i]`, `edges_of(c)[i]`, and corner pair `(corners_of(c)[i], corners_of(c)[(i+1)%deg])` describe the same boundary edge. `edge_cells` canonical `(min,max)`.
3. **Rivers:** `MapData.river_edges: Vec<bool>` per `EdgeId` is the single source of truth (symmetry by construction). `TileData.river_parts` and `TileDirection` deleted. `River { path: Vec<CornerId>, flow, joins, mouth }` keeps its shape; `corner_cells: [CellId;3]` replaces `touching_tiles()`.
4. **Chunking:** cube-sphere face grid — each Delaunay triangle bucketed by cube face + m×m face-cell of its centroid (~300–500 cells/chunk); gives frustum + back-hemisphere culling and doubles as the QuadStore/decor chunk key. Chunk-local gnomonic coords provide terrain UVs (face-boundary seams accepted; triplanar is the documented fallback).
5. **Cell data texture:** `Rgba8Uint`, 2048-wide 2D-wrapped-1D, texel for cell i at `(i % 2048, i / 2048)`; channels unchanged (r=terrain id, g=flags, b=highlight, a=fog). Owner texture same layout `R8Uint`. WGSL helper `cell_texel(id)`. Edits/fog/highlight stay texture patches; meshes never rebake. **ktx2 terrain array + `tools/ktx2.py` untouched.**
6. **Units:** billboard quads with a custom `UnitMaterial` — vertex shader runs entity translation (cell center × R) through `globe_position`, then extrudes in view space. Badge+icon stay two tinted child quads. Gizmo overlays use CPU-side `globe_to_world`.
7. **Borders:** `HexLayer`/`MeshTag` bitmask dies (5–9 edges don't fit 6 bits). One baked **territory mesh** rebuilt on `SimState` change: per owned cell a corner fan with per-vertex `palette_index`, `edge_field` (0 at boundary → 1 at center), border flag on triangles facing a different owner. Convention stands: overlays never go into the terrain shader.
8. **Picking:** cursor ray → `pick_cell(grid, GlobeTransform, ray)`: closed-form ray–sphere at flatten 0, ray–plane + inverse gnomonic at flatten 1, 2–3 fixed-point refinements between; CPU math mirrors the shader formula. Nearest-cell via cube-face bucket spatial index (exact: Voronoi = nearest site).
9. **Minimap:** fullscreen quad in the existing portal render-target; `minimap.wgsl`: uv → lat/long → direction → **cell-id texture** (6-layer `R32Uint` cube-map array, CPU-filled at map creation) → data/owner textures → flat palette color + fog + static CPU-rasterized equirect river overlay. View rect becomes a `minimap.viewChanged` event (projected camera footprint polygon, wrap-split) drawn as React SVG. Pan: (u,v) → lat/long → camera focus. Aspect fixed 2.0.
10. **Decors:** placed on the sphere directly, seeded per cell (`Pcg64Mcg` per `CellId`) — preserves "edits only touch edited cells" exactly. Trees: area-uniform samples in the cell's corner-fan triangles, forestness from `cell_blend` (the `tile_blend` successor: containing Delaunay triangle's 3 cells + barycentrics). Mountain ridges: BFS components → longest path → Chaikin on chords + renormalize.
11. **Scale:** `CELL_SPACING = 256.0` world units (≈ today's hex width, so texture scales/decor sizes/river widths keep their numbers); `globe_radius(cells) = CELL_SPACING · sqrt(cells / 4π)`. Presets (`game.new { cells, sea_level }`, clamp 500..50_000): Tiny 1k, Small 2k, Medium 5k (default), Large 10k, Huge 25k. Autostart: 5k.
12. **No bounds:** `map_bounds`/`world_to_tile_clamped`/edge-distance rules disappear. Camera clamps = zoom distance only (far: globe fits FOV; near: ~20 cells across). `CIVES_VIEW` re-specified as `lat,long,distance`.
13. **Math types in `data`:** `[f32;3]` in serialized structs + a private f64 vec3 helper module. No glam/Bevy south of `rendering`.

## Target data model (`data/src/grid.rs`, new)

```rust
pub struct SphereGrid {
    pub cell_count: u32,
    pub centers: Vec<[f32; 3]>,          // unit sphere
    neighbor_offsets: Vec<u32>,          // CSR, len = cell_count + 1
    neighbors: Vec<CellId>,              // CCW per cell
    cell_edges: Vec<EdgeId>,             // CSR-aligned with neighbors
    cell_corners: Vec<CornerId>,         // CSR-aligned CCW loop
    pub corners: Vec<[f32; 3]>,          // Voronoi vertices
    pub corner_cells: Vec<[CellId; 3]>,  // sorted
    pub corner_adjacent: Vec<[CornerId; 3]>,
    pub corner_edges: Vec<[EdgeId; 3]>,
    pub edge_cells: Vec<[CellId; 2]>,    // canonical (min,max)
    pub edge_corners: Vec<[CornerId; 2]>,
    pub max_edge_arc: f32,               // for A* heuristic
    #[serde(skip)] spatial: SpatialIndex,
}
// build(cell_count, seed), neighbours(c), edges_of(c), corners_of(c),
// edge_between(a,b), cells_within(c, hops) -> sorted Vec, cells(),
// hop_lower_bound(a,b) = ceil(arc / max_edge_arc), nearest_cell(dir)

pub struct MapData {
    pub grid: SphereGrid,
    pub tiles: Vec<TileData>,       // per CellId; river_parts removed
    pub river_edges: Vec<bool>,     // per EdgeId
    pub rivers: RiverData,
}
```

---

## Milestones

Each milestone ends with `cargo test` green. User commits at milestone boundaries (never Claude).

### M1 — Spherical cell grid in `data` (additive, ~15%)

- **New:** `data/src/grid.rs`, `grid/builder.rs` (Fibonacci + seeded jitter + 2 Lloyd iterations + stereographic delaunator + circumcenters + CCW CSR assembly), `grid/spatial.rs` (cube-face buckets, `nearest_cell`, `cells_within`, `hop_lower_bound`), `grid/vec3.rs`.
- **Deps:** add `delaunator`, `rand`, `rand_pcg` to `data`; delete `hexx` from the workspace.
- **Tests** (`data/tests/grid_invariants.rs`): Euler `V−E+F=2` i.e. `cells − edges + corners == 2`; valence-3 (`2·edges == 3·corners`); Σdegree = 2·edges; neighbor symmetry, no dups/self-loops; corner's 3 cells pairwise adjacent; CSR alignment; CCW orientation (triple product > 0); Σ cell areas ≈ 4π with bounded max/min ratio; determinism + golden topology hash; `nearest_cell` == brute-force argmax-dot on 1000 seeded dirs; `hop_lower_bound ≤` BFS distance on random pairs (proves A* heuristic admissible).
- **Verify:** `cargo test -p data`. Fiddly bits: circumcenter sign, pole-fan degeneracies — the invariants are designed to catch them.

### M2 — The cut: MapData + generation + sim ported; rendering/ui gutted to a compiling shell (~25%)

All hex code dies here. Workspace compiles; Bevy-free tests pass; app boots to menu and generates a globe (nothing rendered yet).

- **data:** rewrite `map.rs` per model above; delete `corner.rs`; strip `TileDirection`/`river_parts` from `tile.rs` (keep ts-rs enums); `river.rs` keeps shapes with new `CornerId`.
- **map_generation:** same pipeline order. `ComplexNoise::at3([f64;3])` sampling at `center · sqrt(cells/4π)` (keeps per-cell feature size). `latitude(c) = asin(|center.z|)/(π/2)` (fixed +Z generation axis; renderer has no privileged axis). BFS/relaxation stages are mechanical `coords()→cells()` ports. Mountain ridge walks → cell-graph walks with parallel-transported tangent direction. Rivers: replace the hard-coded `possible_border_paths` 6-direction table with corner-graph walking — state (corner, incoming edge), continuations = other 2 incident edges, validity = both `edge_cells` on land + per-cell river-edge cap, descend by avg corner height (mean of 3 `corner_cells` heights), set `river_edges[e]`. Starting locations: drop edge-distance rule (no edges); spacing via `cells_within`; same salt. `GeneratorOptions { cells, seed, uniformity, sea_level }`.
- **`examples/preview.rs`:** rework to dump an **equirectangular PNG** (climates/landforms/rivers) — the eyeball tool before Bevy rendering exists.
- **invariants.rs:** keep determinism/no-deep-next-to-land/varied-terrain/predicates; river invariants become: river edges on land, path-edge count == river_edges popcount, consecutive path corners adjacent, flow non-decreasing, joins target earlier river, mouths touch water, ≥1 river reaches a mouth; climate–latitude correlation sanity.
- **sim (mechanical):** `(u32,u32)` → `CellId` throughout (`Unit.tile`, `UnitPath`, `explored/visible_tiles`, `tile_owners` — the duplicated x-major linearization in `territory.rs` disappears). A*: vectors sized `cell_count`; heuristic `grid.hop_lower_bound`; tie-break by `CellId`. `move_cost_half`: adjacency via `edge_between`, crossing = `river_edges[edge]`, along-river via `cell_touches_river` on both ends; same cost constants/branch order. Visibility: `cells_within(tile, sight_range)`. Test fixtures rebuilt on small `SphereGrid::build(500, 1)` grids.
- **rendering/ui shell:** delete `layout.rs`, `hex_drawer.rs`, `picking.rs`, `terrain/`, `quads/`, `decors/`, `borders/`, `rivers/`, `minimap/`, `units/`, all shaders. Keep + retype `lib.rs` (`HoveredCell(Option<CellId>)`, `HighlightedCells: HashSet<CellId>`, `MapEdited { cells }`, `clear_map_scene`, system sets), `colors.rs`, minimal `Camera3d` in `camera.rs`. **ui:** `editor.updateCell { cell: u32, … }`, `editor.cellSelected`, `game.new { cells, sea_level }`; brushes compile via `cells_within`; picking returns `None` until M4. `game/main.rs` autostart `{ cells: 5000 }`.
- **React regen point #1:** `npm run bevy:generate` + `npm run typecheck` in `rust/ui/react`; update `menu/constants.ts` presets + `NewGameMenu.tsx`.
- **Verify:** `cargo test` workspace-green; preview PNG sane for 3 seeds; `cargo run -p game` reaches menu, `game.new` generates without panic.

### M3 — Globe terrain rendering (~20%)

- **New:** `rendering/src/globe/mod.rs` (radius, chunk assignment), `globe/mesh.rs` (per-Delaunay-triangle sphere-projected subdivision, k so post-subdivision edges ≲2°; vertex attrs: position × R, `ATTRIBUTE_CELL_IDS: [u32;3]`, barycentric `[f32;3]`), `globe/transform.rs` (CPU `GlobeTransform { focus, flatten, radius }`, `globe_to_world`), `shaders/globe.wgsl` (this milestone: passthrough `globe_position` + `cell_texel`), rewritten `terrain/` as `bevy::pbr::Material` with custom vertex+fragment, `terrain/data_texture.rs` (2048-wide layout, same channels), `shaders/terrain.wgsl` (weights `exp(−sharpness·(1−b_i)²)` over 3 vertex cells; shore SDF ≈ signed barycentric land/water field × `CELL_SPACING` driving beach + foam; animated water kept; UVs = chunk gnomonic / 256), new `camera.rs` (`GlobeCamera { orientation: Quat, distance }`; pan = camera-local incremental rotations scaled by distance/R — parallel transport; `frame_map` aims at first unit's cell).
- **De-risk order inside M3:** (1) hard-coded icosphere + solid-color custom `Material` — proves Bevy 0.19 3D custom-material + vertex-shader path; (2) real chunks + cell ids + data texture; (3) subdivision + 25k-cell perf; (4) beach/foam.
- **Tests:** mesh invariants (|p|≈R, triangle↔corner duality, chunk totals, determinism); camera math.
- **Verify:** `CIVES_SCREENSHOT=/tmp/globe.png CIVES_SEED=42 cargo run -p game` — recognizable planet far, undistorted patch near (via `CIVES_VIEW`). Screenshot loop is the workhorse for M3–M7.

### M4 — Flatten transition + picking (~10%, riskiest per line)

- `shaders/globe.wgsl`: real `GlobeParams { focus, east, north, flatten, radius }`; `globe_position(p) = lerp(R·p̂, gnomonic(p̂, focus), flatten)` with `q = R·p̂/dot(p̂,f̂)` in the focus tangent frame; fade/cull fragments beyond ~75° from focus.
- `globe/transform.rs`: CPU mirror + `pick_cell` (decision 8); `picking.rs`: cursor → ray → `HoveredCell`.
- `camera.rs`: zoom drives `distance` + `flatten = smoothstep(d_far, d_near, distance)`; debug env to scrub flatten. A `GlobeUniform` resource + one system pushing params into every registered material.
- **Tests:** CPU round-trip — for random cells × flatten ∈ {0, .25, .5, 1}, `pick_cell(ray through globe_to_world(center))` returns that cell; gnomonic inverse identity.
- **Fallback** if mid-transition picking fights back: gate picking to flatten ≈ 0 / ≈ 1 during the (brief) animation.
- **Verify:** screenshot pair via `CIVES_SCREENSHOT_B`; interactively zoom in anywhere incl. poles — no curvature at closeup, no singularity, hover highlight tracks through the whole transition.

### M5 — Rivers + quads/decors on the globe (~15%)

- `rivers/`: ribbon per river — corner positions × R + tangent-plane jitter, Catmull-Rom on chords + renormalize, lift ~0.001·R; width/taper/delta logic verbatim; vertex shader imports `rendering::globe`.
- `quads/`: `QuadStore` keyed by cube-face `ChunkId` (via `nearest_cell`); `StaticQuad.base: [f32;3]`; bake emits base + corner offsets, vertex shader = globe transform then view-space billboard; y-sort deleted (depth buffer does it).
- `decors/placement.rs`: per-cell tree scatter + sphere ridge paths (decision 10); add `cell_blend(grid, dir) -> [(CellId, f32); 3]` to `globe/transform.rs` with barycentric unit tests.
- **Tests:** QuadStore CRUD on sphere chunks; decor determinism + edit locality; `cell_blend` weights sum-1/non-negative/dominated-by-containing-cell.
- **Verify:** screenshots — rivers hug Voronoi edges, deltas fade, tree density follows forests, ridges follow chains; `MapEdited` swaps decors only in touched chunks.

### M6 — Fog, borders, units, editor + game input (~10%)

- `shaders/fog.wgsl`: terrain fog from 3 vertex cells' a-channel blended by barycentrics; `fog_apply` sepia/darken verbatim; rivers/quads/units carry a flat per-vertex anchor cell id.
- `borders/`: territory mesh per decision 7 + `borders.wgsl` two-tone line + fill, zoom-scaled widths.
- `units/` billboard material (decision 6) + gizmo overlay at `globe_to_world` positions; path preview slerps cell centers.
- `terrain::apply_highlight/apply_fog`: texture patches by CellId (near-verbatim).
- `ui/src/editor/systems.rs`: brush = `cells_within(cell, size−1)` (React `SIZE_OPTIONS` unchanged); `ui/src/game/systems.rs`: dest = `HoveredCell`.
- **Tests:** territory-mesh builder (border edges exactly where owners differ; palette indices); editor paint cell sets.
- **Verify:** editor — paint terrain/borders at each brush size, select, fog toggle; game — select settler, path preview across a river costs more, next-turn walks it, fog follows.

### M7 — Equirect minimap + UI finish (~8%)

- `globe/id_texture.rs` (cube-map `R32Uint` array at `WorldMapCreated`), `minimap/` fullscreen-quad shader per decision 9 + CPU equirect river rasterizer, `ui/src/minimap/` (`pan` → focus, `viewChanged` footprint event, aspect 2.0), React SVG footprint overlay + cell presets. **React regen point #2.**
- **Tests:** equirect↔direction round-trip; footprint wrap-splitting; id-texture spot checks vs `nearest_cell`.
- **Verify:** minimap matches globe (continents/owners/fog); clicking re-aims camera incl. across the date line.

### M8 — Hardening + cleanup (~2%)

`grep -r "odd-r\|TileDirection\|tiles_in_range\|hex"` sweep; perf pass on Huge 25k (borders rebake < 2 ms, steady 60 fps); update `rust/` docs in CLAUDE.md (new `CIVES_VIEW=lat,long,distance`, `game.new` cells param, grid model); fixed-seed screenshot diffed across two runs (determinism).

---

## Risk register (ranked)

1. **Flatten math + picking consistency (M4)** — CPU/GPU formula mirroring + round-trip tests + endpoint-only picking fallback.
2. **Material2d → 3D `Material` migration (M3)** — de-risked by the icosphere spike as M3 step 1.
3. **Delaunator-on-sphere edge cases (M1)** — pole-fan closure, circumcenter signs; caught by Euler/valence/orientation invariants + golden hash.
4. **Borders redesign (M6)** — novel geometry, but last overlay, blocks nothing.
5. **Cube-face UV seams (M3)** — accepted; triplanar documented as fallback.
6. **M2 breadth** — mostly mechanical; the equirect preview PNG is the honesty checkpoint.

## Verification (end-to-end)

- Per milestone: `cargo test` (workspace), plus the listed interactive/screenshot check.
- Rendering milestones: `CIVES_SCREENSHOT=/tmp/out.png CIVES_SEED=<n> CIVES_VIEW=<lat,long,dist> cargo run -p game` at far/near zoom; `CIVES_SCREENSHOT_B` for transition pairs.
- Generation: `cargo run -p map_generation --example preview` equirect PNGs across seeds.
- After each `#[react_*]` change: `npm run bevy:generate` && `npm run typecheck` in `rust/ui/react`.
- Final: fixed-seed double-run screenshot diff (determinism), Huge-preset perf check, full editor + move-a-unit playthrough.
