//! Prints a generated map as colored ASCII for eyeballing the output.
//! Usage: cargo run -p map_generation --example preview -- [width] [height] [seed]

use data::{Climate, LandForm, SeaLevel, TileData};
use map_generation::{GeneratorOptions, generate_map};

const RESET: &str = "\x1b[0m";
const RIVER_BG: &str = "\x1b[48;5;24m";

fn main() {
    let mut args = std::env::args().skip(1);
    let width: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(80);
    let height: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(50);
    let seed: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(42);

    let map = generate_map(&GeneratorOptions {
        width,
        height,
        seed,
        ..Default::default()
    });

    for y in 0..height {
        let mut line = String::new();
        if y % 2 == 1 {
            line.push(' ');
        }
        for x in 0..width {
            let tile = map.get(x, y);
            let (symbol, color) = tile_symbol(tile);
            if !tile.river_parts.is_empty() {
                line.push_str(RIVER_BG);
            }
            line.push_str(color);
            line.push(symbol);
            line.push_str(RESET);
            line.push(' ');
        }
        println!("{line}");
    }
    println!(
        "\n{}x{} seed={} | ≈ deep  ~ shallow  ▲ mountains  ∩ hills  ♣ forest  \" wetlands  · plains | blue bg = river",
        width, height, seed
    );
}

fn tile_symbol(tile: &TileData) -> (char, &'static str) {
    match tile.sea_level {
        SeaLevel::Deep => return ('≈', "\x1b[38;5;25m"),
        SeaLevel::Shallow => return ('~', "\x1b[38;5;45m"),
        SeaLevel::None => {}
    }
    let climate_color = match tile.climate {
        Climate::Tropical => "\x1b[38;5;41m",
        Climate::Savanna => "\x1b[38;5;178m",
        Climate::Desert => "\x1b[38;5;220m",
        Climate::Temperate => "\x1b[38;5;34m",
        Climate::Tundra => "\x1b[38;5;250m",
        Climate::Arctic => "\x1b[38;5;255m",
    };
    match tile.land_form {
        LandForm::Mountains => ('▲', "\x1b[38;5;245m"),
        LandForm::Hills if tile.forest => ('♠', climate_color),
        LandForm::Hills => ('∩', climate_color),
        LandForm::Plains if tile.forest => ('♣', climate_color),
        LandForm::Plains if tile.wetlands => ('"', climate_color),
        LandForm::Plains => ('·', climate_color),
    }
}
