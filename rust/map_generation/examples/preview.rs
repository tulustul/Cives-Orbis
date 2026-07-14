//! Renders a generated globe as an equirectangular PNG for eyeballing the
//! output before any Bevy rendering exists.
//! Usage: cargo run -p map_generation --example preview -- [cells] [seed] [out.png]

use data::{Climate, LandForm, MapData, SeaLevel, TileData};
use map_generation::{GeneratorOptions, generate_map};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 512;
/// Interpolation steps per river edge when rasterizing paths.
const RIVER_STEPS: u32 = 8;

fn main() {
    let mut args = std::env::args().skip(1);
    let cells: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(5000);
    let seed: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(42);
    let out = args.next().unwrap_or_else(|| "preview.png".to_string());

    let map = generate_map(&GeneratorOptions {
        cells,
        seed,
        ..Default::default()
    });

    let mut image = image::RgbImage::new(WIDTH, HEIGHT);
    let mut hint = data::CellId(0);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let direction = pixel_direction(x, y);
            // Scanline coherence makes the hinted greedy walk near-O(1).
            hint = map.grid.nearest_cell_from(hint, direction);
            image.put_pixel(x, y, image::Rgb(tile_color(map.get(hint))));
        }
    }
    rasterize_rivers(&map, &mut image);

    image.save(&out).expect("failed to write PNG");
    println!("{cells} cells seed={seed} -> {out} ({WIDTH}x{HEIGHT} equirectangular)");
}

/// Equirectangular pixel -> unit-sphere direction (+Z = north pole).
fn pixel_direction(x: u32, y: u32) -> [f32; 3] {
    let longitude = (x as f64 + 0.5) / WIDTH as f64 * std::f64::consts::TAU;
    let latitude = (0.5 - (y as f64 + 0.5) / HEIGHT as f64) * std::f64::consts::PI;
    [
        (latitude.cos() * longitude.cos()) as f32,
        (latitude.cos() * longitude.sin()) as f32,
        latitude.sin() as f32,
    ]
}

/// Unit-sphere direction -> equirectangular pixel.
fn direction_pixel(direction: [f32; 3]) -> (u32, u32) {
    let longitude = (direction[1] as f64)
        .atan2(direction[0] as f64)
        .rem_euclid(std::f64::consts::TAU);
    let latitude = (direction[2] as f64).clamp(-1.0, 1.0).asin();
    let x = (longitude / std::f64::consts::TAU * WIDTH as f64) as u32 % WIDTH;
    let y = ((0.5 - latitude / std::f64::consts::PI) * HEIGHT as f64)
        .clamp(0.0, HEIGHT as f64 - 1.0) as u32;
    (x, y)
}

fn rasterize_rivers(map: &MapData, image: &mut image::RgbImage) {
    const RIVER: image::Rgb<u8> = image::Rgb([40, 90, 180]);
    for river in &map.rivers.rivers {
        for pair in river.path.windows(2) {
            let a = map.grid.corners[pair[0].0 as usize];
            let b = map.grid.corners[pair[1].0 as usize];
            for step in 0..=RIVER_STEPS {
                let t = step as f32 / RIVER_STEPS as f32;
                let point = [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ];
                let (x, y) = direction_pixel(point);
                image.put_pixel(x, y, RIVER);
            }
        }
    }
}

fn tile_color(tile: &TileData) -> [u8; 3] {
    match tile.sea_level {
        SeaLevel::Deep => return [24, 62, 120],
        SeaLevel::Shallow => return [45, 107, 176],
        SeaLevel::None => {}
    }
    if tile.land_form == LandForm::Mountains {
        return [138, 132, 128];
    }
    let base = match tile.climate {
        Climate::Tropical => [26, 130, 62],
        Climate::Savanna => [176, 166, 76],
        Climate::Desert => [222, 198, 130],
        Climate::Temperate => [92, 152, 70],
        Climate::Tundra => [150, 158, 138],
        Climate::Arctic => [235, 240, 244],
    };
    let mut color = base;
    if tile.land_form == LandForm::Hills {
        color = color.map(|c| (c as f32 * 0.85) as u8);
    }
    if tile.forest {
        color = color.map(|c| (c as f32 * 0.72) as u8);
    }
    if tile.wetlands {
        color = [color[0] / 2, color[1], color[2].saturating_add(30)];
    }
    color
}
