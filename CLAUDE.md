# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Cives Orbis is a turn-based strategy game inspired by the Civilization series. The repository contains **two implementations**:

- **TypeScript original** (`src/`) — the full, playable web game (React + PixiJS + Web Worker). This is the reference implementation.
- **Rust rewrite** (`rust/`) — an early-stage Bevy port. Map generation and map rendering work; simulation, AI, UI, and persistence are stubs.

The TS project is the source of truth for game rules and data. When porting to Rust, consult the corresponding TS module rather than inventing behavior.

---

# TypeScript original (`src/`)

## Commands

- Dev server: `npm run dev`
- Build: `npm run build`
- Tests: `npm test` (vitest run); single test: `vitest run src/core/combat.spec.ts`
- Don't run code linting unasked (`npm run lint` exists).
- Asset/data pipelines: `npm run build:atlas`, `build:assets`, `build:schemas` (regenerate JSON schemas after changing `Json*` types; `-- JsonBuildings` for one schema), `build:techtree`.

## Architecture

Two-thread architecture, **enforced by eslint-plugin-boundaries** (`eslint.config.js`):

- **worker side** (`src/core/`, `src/ai/`, `src/map-generators/`) — all game logic runs in a Web Worker. No DOM.
- **main side** (`src/ui/`, `src/renderer/`, `src/bridge/`, `src/utils/`) — React UI and PixiJS renderer.
- **`src/shared/`** — plain-data types/enums, the only module both sides may import. Main and worker code cannot import each other; they exchange only `shared` types.

### Bridge (main ↔ worker)

- `bridge/bridge.ts` exports the single `bridge` object — the entire API the UI/renderer may call, namespaced (`bridge.game`, `.units`, `.cities`, …). Commands are promise-based RPC over `postMessage`; commands containing `.get` are memoized, any mutating command clears the cache.
- The worker (`core/core.worker.ts`, `HANDLERS` map) executes commands on the `Game` singleton, then flushes the `Collector` (`core/serialization/collector.ts`) — a change buffer of dirty tiles/units/cities — back as channeled change events plus a `nextTask` hint.
- Live `*Core` objects never cross the boundary: `core/serialization/channel.ts` converts them to flat `*Channeled` DTOs (types in `shared/`). Full save/load is `core/serialization/dump.ts`.
- On the main side, changes fan out to RxJS observables (`makeObservable("tiles.updated")` etc.) consumed via `useObservable`/`useSubscription` in React and direct subscriptions in the renderer.

### Key entry points

- Game core: `core/game.ts` (`Game`: map, players, unitsManager, citiesManager, turn). Domain classes use a `*Core` suffix (`TileCore`, `UnitCore`, `CityCore`, `PlayerCore`).
- Turn loop: `Game.nextPlayer()` / `nextTurn()`; AI players auto-play, human players stop the loop; `getNextTask` prompts pending units/cities/tech, driven by `ui/nextTurn.ts`.
- AI: `ai/ai-player.ts` (`AIPlayer`) with `AISystem` subclasses (military, production, settling, …) executing `AiTask`s from `ai/tasks/`.
- Renderer: `renderer/renderer.ts` (`GameRenderer`) with per-concern drawers; UI boot: `ui/main.tsx`.
- UI-thread reactive state: RxJS services (`ui/mapUi.ts`, `ui/nextTurn.ts`); Zustand only for ephemeral UI state (`ui/uiState.ts`, city view, game menu). Game state itself lives only in the worker.

### Game data

JSON content in `src/data/*.json` (buildings, units, techs, …), validated at lint time against generated schemas in `src/data/schemas/` (from `Json*` types in `core/data/jsonTypes.ts` via `build:schemas`). Loaded in the worker by `core/data/dataManager.ts` (`dataManager`), which resolves cross-entity references before `game.new`/`game.load`.

## Code style

- Strict TypeScript; path alias `@/` for imports (e.g. `import { Game } from "@/core/game"`)
- React functional components with hooks; Tailwind for CSS
- File naming: lowercase-hyphen for utilities, PascalCase for components
- Prefer async/await; always use curly braces; prefer early exit over nested ifs
- Extract magic numbers to constants at the top of the file
- Extract core game logic into separate classes/files
- Comment only non-trivial implementation
- Ignore backward compatibility completely
- Tests for core game logic in colocated `.spec.ts` files (helpers in `core/tests/`)

## Requirement docs

Some modules have a colocated `.md` requirements file (currently `src/ai/ai-military.md`, `src/ai/ai-settling.md`). The implementation must follow these; do not invent requirements that aren't stated; if asked for a requirement change, update the doc too.

---

# Rust rewrite (`rust/`)

Cargo workspace (edition 2024, Bevy 0.19). Run from `rust/`.

**The Rust version deliberately breaks TS parity on world shape**: the world is a **sphere tiled by an irregular relaxed-Voronoi cell grid** (no hexes, no map edges, no poles the player can perceive), rendered as a 3D globe that unrolls into a flat map when zooming in (see `docs/plans/2026-07-14-globe-pivot.md`). Game rules that assumed hex geometry are redesigned for the 5–9-neighbour cell graph rather than ported; the TS project remains the reference for grid-independent rules and content data only.

## Commands

- Run the game: `cargo run -p game` (env vars: `CIVES_SEED` for a fixed seed; `CIVES_CELLS` overrides the autostarted world size; `CIVES_VIEW=lat,long,height` — degrees, degrees, world units above the surface — positions the camera; `CIVES_SCREENSHOT=out.png` captures a screenshot and exits, with `CIVES_SCREENSHOT_AT`/`CIVES_SCREENSHOT_B` timing controls — the visual-inspection path for rendering work). Requires a built React bundle: `npm run build` in `rust/ui/react/` (once, or `npm run watch` during UI work — hot reloads).
- Tests: `cargo test` (grid invariants in `data/tests/`, generation invariants in `map_generation/tests/`, sim + rendering unit tests); single crate: `cargo test -p data`
- Equirectangular map preview PNG (generation eyeballing without Bevy): `cargo run -p map_generation --example preview -- [cells] [seed] [out.png]`
- React bindings: after changing any `#[react_message]`/`#[react_event]`/`#[react_request]` type, run `npm run bevy:generate` in `rust/ui/react/` to regenerate `src/bevy.ts` (wraps `cargo run -p game -- --export-bindings`), then `npm run typecheck`.
- Textures: source PNGs live in `rust/game/assets-src/textures/`; the game loads only the generated KTX2 (UASTC + zstd, full mip chains) from `rust/game/assets/textures/`. After changing a source, regenerate with `python rust/tools/ktx2.py` (needs `toktx` from KTX-Software; `-f` re-encodes everything) and commit both trees. The 9 terrain textures are baked into one layered `terrain/array.ktx2` — the script owns the layer order, which must match the shader's terrain ids.

## Crates

- `data` — shared vocabulary (serde, no Bevy): the spherical cell grid plus map/tile/river types. `SphereGrid::build(cells, seed)` (`grid/`): Fibonacci lattice + jitter + Lloyd relaxation + spherical Delaunay (stereographic projection + `delaunator`); dense `CellId`/`CornerId`/`EdgeId` into CSR arrays, per-cell lists CCW and index-aligned (`neighbours(c)[i]`, `edges_of(c)[i]` and corner pair `(corners_of(c)[i], corners_of(c)[(i+1)%deg])` describe the same boundary edge); corners are valence-3 Voronoi vertices. Queries: `cells_within` (BFS), `nearest_cell[_from]` (exact greedy Delaunay walk), `hop_lower_bound` (admissible A* heuristic), `edge_between`. `MapData { grid, tiles, river_edges, rivers }` — rivers live on edges, not cells. Invariant tests (Euler formula, valence, CSR alignment, determinism, golden topology hash) in `data/tests/grid_invariants.rs`. Also unit/nation JSON loaders.
- `map_generation` — deterministic (seeded `rand_pcg`) terrain/climate/rivers generation on the sphere: 3D simplex noise at cell centers, latitude from the +Z generation axis, mountain ridges as parallel-transported great-circle walks, rivers as descents over the corner graph. `GeneratorOptions { cells, seed, uniformity, sea_level }`.
- `rendering` — Bevy 3D globe rendering. The world is drawn on the sphere and every world-space material's vertex shader routes through `globe_position()` (`shaders/globe.wgsl`, CPU mirror `GlobeTransform`): an azimuthal-equidistant "flatten" lerp around the camera focus, driven by zoom — flat map when close, true globe when far. Terrain (`terrain/`, `globe/`): the spherical Delaunay triangulation baked into cube-face-chunked meshes, each vertex carrying its triangle's 3 cell ids + center positions; the fragment blends the 3 cells by distance (Gaussian), samples the terrain array texture triplanarly, and reads per-cell state from a 2048-wide data texture (r=terrain id, g=flags, b=highlight, a=fog) — edits/fog/highlight patch the texture, meshes never rebake. Camera (`camera.rs`): `GlobeCamera` quaternion orbit (no pole singularity), zoom drives distance + flatten. Picking (`picking.rs` + `GlobeTransform::pick_cell`): flatten-aware ray inversion. Static sprites go through the `QuadStore` (`quads/`): stable-id CRUD store of sphere-anchored billboards, baked per cube-face chunk, drawn as surface-tangent decals with alpha masking (no sorting); decor placement (`decors/`) seeds trees per cell and mountain ridges per component, diffing on edits. Rivers (`rivers/`) are Catmull-Rom ribbons along corner paths. Borders (`borders/`) are a vertex-colored territory mesh rebuilt on `SimState` change. Units (`units/`) are CPU-positioned decal quads + gizmo overlays. Minimap (`minimap/`) is a CPU-rasterized equirect image (stylized flat colors + fog + owners) with the camera footprint as gizmos. Public editing/interaction API: `MapEdited { cells }` (fire after mutating `WorldMap`), `HoveredCell`, `HighlightedCells`, `WorldPointerBlocked`, `WorldInputSet`, `QuadProducersSet`. Map lifecycle: whatever creates a `WorldMap` resource fires `WorldMapCreated` and systems in `MapSetupSet` build the scene the same frame; `clear_map_scene(&mut World)` is the single teardown. Systems touching the map are gated on `resource_exists::<WorldMap>`.
- `sim` — deterministic simulation core, Bevy-free: `GameState` (players, units, per-cell ownership), A* pathfinding over the cell graph (turn-aware half-AP costs, `hop_lower_bound` heuristic), movement costs keyed off river edges, BFS visibility/exploration.
- `ai` — **stub**. Planned: bots acting against `sim` as regular clients.
- `ui` — bevy-react bridge (local path dep at `/home/tul/Projects/bevy-react`) + the main menu + the map editor. `GameUiPlugin` loads the React bundle from `ui/react/dist/`; typed channels live in `ui/src/{menu,editor,minimap}/messages.rs` (`#[react_message]`/`#[react_event]`/`#[react_request]` with ts-rs-generated TS bindings in `ui/react/src/bevy.ts`); editor systems (brush paint via BFS `cells_within`, cell select, highlight, pointer-capture sync) in `ui/src/editor/systems.rs`. Game lifecycle (`ui/src/menu/`): menu/screen state lives only in React (zustand, `ui/react/src/store/`); Rust receives `game.new { cells, seaLevel }`/`game.destroy`/`game.quit` commands and reports back via the `game.stateChanged` event + `game.getState` request. `apply_game_commands` (PreUpdate, exclusive — deliberately, so `WorldMap` never appears/vanishes mid-Update) is the single lifecycle driver; its `destroy_game` is the one teardown path (delegates to `rendering::clear_map_scene`). Destroy and create never share a frame — a restart tears down, then builds next frame. The React app (`ui/react/`) has the main menu (ESC toggles in-game) with cell-count map sizes (Tiny 1k … Huge 25k) and the editor's Tile/Tiles-painter/Borders tabs; editor + minimap render only while a game runs, and remount per game. Left click paints/selects, right/middle drag pans. `ui/react/build.mjs` deliberately builds the vendor bundle itself with package aliases — the `file:`-linked bevy-react workspace has its own react copy that would otherwise get double-bundled.
- `persistence` — **stub**. Planned: save/load DTOs for `sim` state.
- `game` — the binary; assembles Bevy plugins and handles `--export-bindings`. Boots to the main menu with no map; games are created at runtime through `ui::menu`. `CIVES_SCREENSHOT`/`CIVES_AUTOSTART` autostart a default 5000-cell game for CLI inspection (`CIVES_AUTOSTART=0` forces the menu even when screenshotting; `CIVES_CELLS` overrides the size).

## Conventions

- Sim state is plain structs, not ECS: `MapData` is a value stored in a single Bevy `Resource`; rendering derives ECS entities (meshes/billboards) from it rather than modeling cells as entities. Keep `sim` and `data` Bevy-free.
- Each crate's `lib.rs` is a thin re-export hub (`mod x; pub use x::*;`); every file starts with a `//!` doc comment stating its role.
- World scale: `CELL_SPACING = 256` world units mean cell spacing (`rendering::globe`), radius grows with cell count (`globe_radius`). Grid/topology math lives in `data` (`SphereGrid`); flatten/picking math in `rendering/src/globe/transform.rs`, which must stay formula-identical to `shaders/globe.wgsl`.
- Keep generation and sim deterministic — seeded RNG only (`Pcg64Mcg`, salted per consumer), no iteration over hash maps where order leaks into output; invariant tests in `data/tests/` and `map_generation/tests/` guard this.


## Notes for agents

- Don't create new git branches or commits. The user is responsible for working with git. You are allowed to execute git diff and other non-mutating commands.
- If you find any linting issue, try to fix it immidiately.
- If you find any broken unit test, ask user if a fix for it is needed.
