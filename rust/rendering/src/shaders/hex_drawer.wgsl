// Shared helpers for HexLayer drawers (player borders; unit/city ranges
// later). Ported from the TS hex drawers' fragment shaders
// (`src/renderer/politicsDrawer.ts` etc.): `point` is the fragment's offset
// from the hex center scaled so every edge center lies at distance 0.5 —
// exactly the mesh UVs `hex_drawer.rs` bakes.
//
// All symbols are `hexd_`-prefixed: importers keep their own copies of common
// helpers and naga_oil must not collide with them.

#define_import_path rendering::hex_drawer

const HEXD_HALF_SQRT3: f32 = 0.8660254;

// Signed distances toward the hex edges, both 0 at the center and 0.5 on an
// edge: x over all six edges (> 0.5 means the fragment is in the quad corners
// OUTSIDE the hexagon — discard it, so the quads tile the plane exactly), y
// over only the edges whose bit is set in `mask`. Bits follow
// `data::TileDirection` order (NW=0, NE=1, E=2, SE=3, SW=4, W=5); `point` is
// y-up, so NW faces up-left.
fn hexd_distances(point: vec2<f32>, mask: u32) -> vec2<f32> {
    var normals = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, HEXD_HALF_SQRT3),
        vec2<f32>(0.5, HEXD_HALF_SQRT3),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.5, -HEXD_HALF_SQRT3),
        vec2<f32>(-0.5, -HEXD_HALF_SQRT3),
        vec2<f32>(-1.0, 0.0),
    );
    var all = 0.0;
    var masked = 0.0;
    for (var i = 0u; i < 6u; i++) {
        let distance = dot(point, normals[i]);
        all = max(all, distance);
        if (mask & (1u << i)) != 0u {
            masked = max(masked, distance);
        }
    }
    return vec2<f32>(all, masked);
}
