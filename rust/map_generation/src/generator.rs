use std::collections::HashSet;
use std::f64::consts::PI;

use data::{Climate, LandForm, MapData, SeaLevel, TileDirection};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::complex_noise::ComplexNoise;
use crate::rivers::{RiverTracer, build_river_path};
use crate::tile_predicates::{are_wetlands_possible, is_forestable};

const HEIGHTMAP_NOISE_SCALES: [(f64, f64); 3] = [(0.015, 0.2), (0.06, 0.4), (0.4, 1.0)];
const MOUNTAIN_NOISE_SCALES: [(f64, f64); 3] = [(0.01, 1.5), (0.06, 0.8), (0.15, 0.5)];
const BRANCH_NOISE_SCALES: [(f64, f64); 2] = [(0.08, 1.0), (0.2, 0.6)];
const TEMPERATURE_NOISE_SCALES: [(f64, f64); 2] = [(0.012, 1.0), (0.07, 1.0)];
const HUMIDITY_NOISE_SCALES: [(f64, f64); 2] = [(0.025, 1.0), (0.2, 1.0)];
const FOREST_NOISE_SCALES: [(f64, f64); 3] = [(0.015, 1.0), (0.06, 1.0), (0.3, 1.0)];
const WETLANDS_NOISE_SCALES: [(f64, f64); 3] = [(0.021, 1.0), (0.08, 1.0), (0.2, 1.0)];

const MOUNTAINS_HEIGHT_THRESHOLD: f64 = 1.0;
const HILLS_HEIGHT_THRESHOLD: f64 = 0.25;
const COAST_DISTANCE_HEIGHT_STEP: f64 = 0.7;

const MOUNTAIN_TEMPERATURE_PENALTY: f64 = 0.2;
const HILLS_TEMPERATURE_PENALTY: f64 = 0.1;
const COASTAL_MODERATION_MAX_DISTANCE: f64 = 3.0;

const HUMIDITY_WIND_PASSES: u32 = 4;
const HUMIDITY_CONSUMPTION_RATE: f64 = 0.05;
const HILLS_HUMIDITY_TRANSFER: f64 = 0.2;
const RAIN_SHADOW_FACTOR: f64 = 0.6;
const RAIN_SHADOW_SECONDARY_FACTOR: f64 = 0.75;

const ARCTIC_TEMPERATURE: f64 = 0.07;
const TUNDRA_TEMPERATURE: f64 = 0.2;
const DESERT_HUMIDITY: f64 = 0.45;
const SAVANNA_HUMIDITY: f64 = 0.55;
const TEMPERATE_TEMPERATURE: f64 = 0.5;
const TROPICAL_HUMIDITY: f64 = 0.8;

const FOREST_THRESHOLD: f64 = -0.2;
const TROPICAL_FOREST_BONUS: f64 = 0.3;

const RIVER_SOURCE_CHANCE_HILLS: f64 = 0.08;
const RIVER_SOURCE_CHANCE_MOUNTAINS: f64 = 0.3;

pub struct GeneratorOptions {
    pub width: u32,
    pub height: u32,
    pub seed: u64,
    pub uniformity: f64,
    pub sea_level: f64,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            width: 80,
            height: 50,
            seed: 0,
            uniformity: 0.5,
            sea_level: 0.0,
        }
    }
}

pub fn generate_map(options: &GeneratorOptions) -> MapData {
    let mut generator = Generator::new(options);
    generator.generate_heightmap();
    generator.generate_mountain_ranges();
    generator.assign_land_forms();
    generator.fix_shallow_water();
    generator.adjust_heightmap();
    generator.generate_temperature();
    generator.generate_humidity();
    generator.assign_climates();
    generator.place_forests();
    generator.place_rivers();
    generator.place_wetlands();
    generator.map
}

struct Generator<'a> {
    options: &'a GeneratorOptions,
    map: MapData,
    heights: Vec<f64>,
    temperature: Vec<f64>,
    humidity: Vec<f64>,
    distance_to_coast: Vec<f64>,
    rng: Pcg64Mcg,
}

impl<'a> Generator<'a> {
    fn new(options: &'a GeneratorOptions) -> Self {
        let tiles_count = (options.width * options.height) as usize;
        Self {
            options,
            map: MapData::new(options.width, options.height),
            heights: vec![0.0; tiles_count],
            temperature: vec![0.0; tiles_count],
            humidity: vec![0.0; tiles_count],
            distance_to_coast: vec![0.0; tiles_count],
            rng: Pcg64Mcg::seed_from_u64(options.seed),
        }
    }

    fn width(&self) -> u32 {
        self.options.width
    }

    fn height(&self) -> u32 {
        self.options.height
    }

    /// Latitude in [0, 1]: 0 at the equator (middle row), 1 at the poles.
    fn latitude(&self, y: u32) -> f64 {
        let half_height = (self.height() / 2) as f64;
        ((y as f64 - half_height) / half_height).abs()
    }

    fn generate_heightmap(&mut self) {
        let size = self.width().max(self.height()) as f64;
        let noise_layers_count = size.powf(0.4).floor() as usize;

        let noise_scales: Vec<(f64, f64)> = (0..noise_layers_count)
            .map(|i| {
                (
                    0.6f64.powi(i as i32 + 4),
                    1.0 + self.options.uniformity * i as f64,
                )
            })
            .collect();
        let max_value: f64 = noise_scales.iter().map(|(_, intensity)| intensity).sum();
        let sea_level_cut = max_value * self.options.sea_level;

        let coastline_noise = ComplexNoise::new(&noise_scales, &mut self.rng);
        let heightmap_noise = ComplexNoise::new(&HEIGHTMAP_NOISE_SCALES, &mut self.rng);

        for (x, y) in self.map.coords() {
            let value = coastline_noise.at(x as f64, y as f64);
            if value > sea_level_cut {
                self.map.get_mut(x, y).sea_level = SeaLevel::None;
                self.heights[self.map.index(x, y)] = heightmap_noise.at(x as f64, y as f64) / 2.0;
            }
        }
    }

    fn generate_mountain_ranges(&mut self) {
        let mountain_noise = ComplexNoise::new(&MOUNTAIN_NOISE_SCALES, &mut self.rng);
        let branch_noise = ComplexNoise::new(&BRANCH_NOISE_SCALES, &mut self.rng);

        let ridge_count = (self.width().max(self.height()) as f64 / 3.5).floor() as u32;

        for _ in 0..ridge_count {
            let start_x = self.rng.random_range(0..self.width());
            let start_y = self.rng.random_range(0..self.height());
            if self.map.get(start_x, start_y).sea_level != SeaLevel::None {
                continue;
            }

            let angle = self.rng.random::<f64>() * PI * 2.0;
            let dir_x = angle.cos();
            let dir_y = angle.sin();

            let ridge_length = (self.rng.random::<f64>()
                * self.width().min(self.height()) as f64
                / 2.0)
                .floor() as u32
                + 7;

            let mut cur_x = start_x as f64;
            let mut cur_y = start_y as f64;

            for step in 0..ridge_length {
                let noise_angle = mountain_noise.at(
                    cur_x / self.width() as f64,
                    cur_y / self.height() as f64,
                ) * PI
                    / 2.0
                    + (step as f64 * 0.4).sin() * 0.7;

                let adjusted_dir_x = dir_x * noise_angle.cos() - dir_y * noise_angle.sin();
                let adjusted_dir_y = dir_x * noise_angle.sin() + dir_y * noise_angle.cos();

                cur_x += adjusted_dir_x;
                cur_y += adjusted_dir_y;

                let Some((tile_x, tile_y)) = self.tile_at(cur_x, cur_y) else {
                    break;
                };
                if self.map.get(tile_x, tile_y).sea_level != SeaLevel::None {
                    continue;
                }

                let height_increase = 2.0 * (1.0 - step as f64 / ridge_length as f64)
                    * (0.7 + 0.3 * self.rng.random::<f64>());
                self.raise_ridge_tile(tile_x, tile_y, height_increase, 0.1);

                if step > 3 && self.rng.random::<f64>() < 0.2 {
                    let branch_angle =
                        angle + (self.rng.random::<f64>() * 2.0 - 1.0) * PI / 2.0;
                    let branch_length = ridge_length / 3 + 2;
                    self.create_mountain_branch(
                        tile_x,
                        tile_y,
                        branch_angle,
                        branch_length,
                        height_increase * 0.7,
                        &branch_noise,
                    );
                }
            }
        }
    }

    fn create_mountain_branch(
        &mut self,
        start_x: u32,
        start_y: u32,
        direction: f64,
        length: u32,
        start_height: f64,
        noise: &ComplexNoise,
    ) {
        let dir_x = direction.cos();
        let dir_y = direction.sin();

        let mut cur_x = start_x as f64;
        let mut cur_y = start_y as f64;

        for step in 0..length {
            let noise_angle =
                noise.at(cur_x / self.width() as f64, cur_y / self.height() as f64) * PI * 0.7;

            let adjusted_dir_x = dir_x * noise_angle.cos() - dir_y * noise_angle.sin();
            let adjusted_dir_y = dir_x * noise_angle.sin() + dir_y * noise_angle.cos();

            cur_x += adjusted_dir_x * 0.8;
            cur_y += adjusted_dir_y * 0.8;

            let Some((tile_x, tile_y)) = self.tile_at(cur_x, cur_y) else {
                break;
            };
            if self.map.get(tile_x, tile_y).sea_level != SeaLevel::None {
                continue;
            }

            let height_increase = start_height * 0.8f64.powi(step as i32);
            self.raise_ridge_tile(tile_x, tile_y, height_increase, 0.35);
        }
    }

    fn tile_at(&self, x: f64, y: f64) -> Option<(u32, u32)> {
        let tile_x = x.floor();
        let tile_y = y.floor();
        let in_bounds = tile_x >= 0.0
            && tile_x < self.width() as f64
            && tile_y >= 0.0
            && tile_y < self.height() as f64;
        in_bounds.then_some((tile_x as u32, tile_y as u32))
    }

    fn raise_ridge_tile(&mut self, x: u32, y: u32, height_increase: f64, falloff: f64) {
        self.heights[self.map.index(x, y)] += height_increase;
        let neighbours: Vec<(u32, u32)> = self.map.neighbours(x, y).collect();
        for (nx, ny) in neighbours {
            if self.map.get(nx, ny).sea_level == SeaLevel::None {
                self.heights[self.map.index(nx, ny)] += height_increase * falloff;
            }
        }
    }

    fn assign_land_forms(&mut self) {
        for (x, y) in self.map.coords() {
            let height = self.heights[self.map.index(x, y)];
            if height > MOUNTAINS_HEIGHT_THRESHOLD {
                self.map.get_mut(x, y).land_form = LandForm::Mountains;
            } else if height > HILLS_HEIGHT_THRESHOLD {
                self.map.get_mut(x, y).land_form = LandForm::Hills;
            }
        }
    }

    fn fix_shallow_water(&mut self) {
        for (x, y) in self.map.coords() {
            if self.map.get(x, y).sea_level != SeaLevel::None {
                continue;
            }
            let neighbours: Vec<(u32, u32)> = self.map.neighbours(x, y).collect();
            for (nx, ny) in neighbours {
                if self.map.get(nx, ny).sea_level == SeaLevel::Deep {
                    self.map.get_mut(nx, ny).sea_level = SeaLevel::Shallow;
                }
            }
        }
    }

    /// Makes the heightmap suitable for river placement — the deeper into
    /// land the higher. Also computes the distance to coast of every tile.
    fn adjust_heightmap(&mut self) {
        let mut current_tiles = self.find_coastline();
        let mut visited: HashSet<(u32, u32)> = current_tiles.iter().copied().collect();
        let mut next_tiles: HashSet<(u32, u32)> = HashSet::new();
        let mut distance = 0.0;

        while !current_tiles.is_empty() {
            distance += 1.0;
            for &(x, y) in &current_tiles {
                for (nx, ny) in self.map.neighbours(x, y) {
                    if self.map.get(nx, ny).sea_level != SeaLevel::None
                        || visited.contains(&(nx, ny))
                    {
                        continue;
                    }
                    visited.insert((nx, ny));
                    next_tiles.insert((nx, ny));
                    let index = self.map.index(nx, ny);
                    self.heights[index] += distance * COAST_DISTANCE_HEIGHT_STEP;
                    self.distance_to_coast[index] = distance;
                }
            }
            current_tiles = next_tiles.drain().collect();
        }
    }

    fn find_coastline(&self) -> Vec<(u32, u32)> {
        self.map
            .coords()
            .filter(|&(x, y)| {
                self.map.get(x, y).sea_level == SeaLevel::None
                    && self
                        .map
                        .neighbours(x, y)
                        .any(|(nx, ny)| self.map.get(nx, ny).sea_level != SeaLevel::None)
            })
            .collect()
    }

    fn generate_temperature(&mut self) {
        let noise = ComplexNoise::new(&TEMPERATURE_NOISE_SCALES, &mut self.rng);

        // First pass: base temperature from latitude, moderated by water and
        // cooled by elevation.
        for (x, y) in self.map.coords() {
            let latitude = self.latitude(y);
            let value = noise.at(x as f64, y as f64);
            let base = (1.0 - latitude) / 2.0;
            let noise_part = ((value + 1.0) / 2.0) * (1.0 - latitude);

            let mut temperature = base.max((base + noise_part).min(1.0));

            let tile = self.map.get(x, y);
            if tile.sea_level != SeaLevel::None {
                // Water warms cold areas and cools warm areas
                if temperature < 0.4 {
                    temperature = (temperature + 0.1).min(0.4);
                } else if temperature > 0.7 {
                    temperature = (temperature - 0.1).max(0.7);
                }
            }

            match tile.land_form {
                LandForm::Mountains => temperature -= MOUNTAIN_TEMPERATURE_PENALTY,
                LandForm::Hills => temperature -= HILLS_TEMPERATURE_PENALTY,
                LandForm::Plains => {}
            }

            self.temperature[self.map.index(x, y)] = temperature.clamp(0.0, 1.0);
        }

        // Second pass: coastal moderation from nearby water bodies.
        let snapshot = self.temperature.clone();
        for (x, y) in self.map.coords() {
            if self.map.get(x, y).sea_level != SeaLevel::None {
                continue;
            }
            let index = self.map.index(x, y);
            let distance_to_coast = self.distance_to_coast[index];
            if distance_to_coast > COASTAL_MODERATION_MAX_DISTANCE {
                continue;
            }

            let mut water_neighbours = 0;
            let mut average_water_temperature = 0.0;
            for (nx, ny) in self.map.neighbours(x, y) {
                if self.map.get(nx, ny).sea_level != SeaLevel::None {
                    water_neighbours += 1;
                    average_water_temperature += snapshot[self.map.index(nx, ny)];
                }
            }

            if water_neighbours > 0 {
                average_water_temperature /= water_neighbours as f64;
                let moderation_strength = 0.5 / (distance_to_coast + 1.0);
                self.temperature[index] = self.temperature[index] * (1.0 - moderation_strength)
                    + average_water_temperature * moderation_strength;
            }
        }
    }

    fn generate_humidity(&mut self) {
        let noise = ComplexNoise::new(&HUMIDITY_NOISE_SCALES, &mut self.rng);

        // First pass: base humidity from latitude bands, water is saturated.
        for (x, y) in self.map.coords() {
            let latitude_x = self.latitude(y) * 10.0;
            let base = if latitude_x < PI * 1.5 {
                (latitude_x.cos() + 1.0) / 2.0 - 0.5
            } else {
                0.0
            };
            let noise_part = (noise.at(x as f64, y as f64) + 1.0) / 2.0;
            let index = self.map.index(x, y);
            self.humidity[index] = (base * 0.4 + noise_part).clamp(0.0, 1.0);

            if self.map.get(x, y).sea_level != SeaLevel::None {
                self.humidity[index] = 1.0;
            }
        }

        // Second pass: wind transports moisture from water inland; mountains
        // and hills block the transfer.
        let wind_strength = 1.0 - 15.0 / self.width() as f64;
        for _ in 0..HUMIDITY_WIND_PASSES {
            let snapshot = self.humidity.clone();

            for (x, y) in self.map.coords() {
                let tile = self.map.get(x, y);
                if tile.sea_level != SeaLevel::None {
                    continue;
                }
                let index = self.map.index(x, y);
                let mut new_humidity = snapshot[index];

                let mut contributing_neighbours = 0;
                let mut humidity_contribution = 0.0;
                for (nx, ny) in self.map.neighbours(x, y) {
                    let neighbour_humidity = snapshot[self.map.index(nx, ny)];
                    if neighbour_humidity <= new_humidity {
                        continue;
                    }
                    contributing_neighbours += 1;
                    let mut contribution = (neighbour_humidity - new_humidity) * wind_strength;
                    match tile.land_form {
                        LandForm::Mountains => contribution = 0.0,
                        LandForm::Hills => contribution *= HILLS_HUMIDITY_TRANSFER,
                        LandForm::Plains => {}
                    }
                    humidity_contribution += contribution;
                }

                if contributing_neighbours > 0 {
                    new_humidity += humidity_contribution / contributing_neighbours as f64;
                    new_humidity =
                        (new_humidity * (1.0 - HUMIDITY_CONSUMPTION_RATE)).clamp(0.0, 1.0);
                    self.humidity[index] = new_humidity;
                }
            }
        }

        // Final pass: mountains create rain shadows on their lee side.
        for (x, y) in self.map.coords() {
            if self.map.get(x, y).land_form != LandForm::Mountains {
                continue;
            }
            let tile_distance = self.distance_to_coast[self.map.index(x, y)];

            let neighbours: Vec<(u32, u32)> = self.map.neighbours(x, y).collect();
            for (nx, ny) in neighbours {
                if self.map.get(nx, ny).sea_level != SeaLevel::None {
                    continue;
                }
                let neighbour_index = self.map.index(nx, ny);
                let neighbour_distance = self.distance_to_coast[neighbour_index];
                if neighbour_distance <= tile_distance {
                    continue;
                }
                self.humidity[neighbour_index] *= RAIN_SHADOW_FACTOR;

                // The effect continues beyond, but weakens
                let second_neighbours: Vec<(u32, u32)> = self.map.neighbours(nx, ny).collect();
                for (sx, sy) in second_neighbours {
                    if self.map.get(sx, sy).sea_level != SeaLevel::None {
                        continue;
                    }
                    let second_index = self.map.index(sx, sy);
                    if self.distance_to_coast[second_index] > neighbour_distance {
                        self.humidity[second_index] *= RAIN_SHADOW_SECONDARY_FACTOR;
                    }
                }
            }
        }
    }

    fn assign_climates(&mut self) {
        for (x, y) in self.map.coords() {
            if self.map.get(x, y).sea_level != SeaLevel::None {
                continue;
            }
            let index = self.map.index(x, y);
            let temperature = self.temperature[index];
            let humidity = self.humidity[index];

            let climate = if temperature < TUNDRA_TEMPERATURE {
                if temperature < ARCTIC_TEMPERATURE {
                    Climate::Arctic
                } else {
                    Climate::Tundra
                }
            } else if humidity < DESERT_HUMIDITY {
                Climate::Desert
            } else if humidity < SAVANNA_HUMIDITY {
                Climate::Savanna
            } else if temperature < TEMPERATE_TEMPERATURE {
                Climate::Temperate
            } else if humidity > TROPICAL_HUMIDITY {
                Climate::Tropical
            } else {
                Climate::Savanna
            };

            self.map.get_mut(x, y).climate = climate;
        }
    }

    fn place_forests(&mut self) {
        let noise = ComplexNoise::new(&FOREST_NOISE_SCALES, &mut self.rng);
        for (x, y) in self.map.coords() {
            let tile = self.map.get(x, y);
            let bonus = if tile.climate == Climate::Tropical {
                TROPICAL_FOREST_BONUS
            } else {
                0.0
            };
            if noise.at(x as f64, y as f64) + bonus > FOREST_THRESHOLD && is_forestable(tile) {
                self.map.get_mut(x, y).forest = true;
            }
        }
    }

    fn place_rivers(&mut self) {
        let mut river_sources: Vec<(u32, u32)> = Vec::new();
        for (x, y) in self.map.coords() {
            let land_form = self.map.get(x, y).land_form;
            if land_form == LandForm::Plains {
                continue;
            }
            let chance = match land_form {
                LandForm::Mountains => RIVER_SOURCE_CHANCE_MOUNTAINS,
                _ => RIVER_SOURCE_CHANCE_HILLS,
            };
            let index = self.map.index(x, y);
            let threshold = 1.0
                - chance / self.distance_to_coast[index].powf(0.2)
                - self.humidity[index] / 50.0;
            if self.rng.random::<f64>() > threshold {
                river_sources.push((x, y));
            }
        }

        let mut tracer = RiverTracer::new();
        for (x, y) in river_sources {
            if !self.map.get(x, y).river_parts.is_empty() {
                continue;
            }
            let touches_water = self
                .map
                .neighbours(x, y)
                .any(|(nx, ny)| self.map.get(nx, ny).sea_level != SeaLevel::None);
            if touches_water {
                continue;
            }
            let direction_index = (self.rng.random::<f64>() * 5.0).round() as usize;
            let direction = TileDirection::ALL[direction_index];
            build_river_path(&mut self.map, &mut tracer, &self.heights, (x, y), direction);
        }
        self.map.rivers = tracer.finish();
    }

    fn place_wetlands(&mut self) {
        let noise = ComplexNoise::new(&WETLANDS_NOISE_SCALES, &mut self.rng);
        for (x, y) in self.map.coords() {
            if noise.at(x as f64, y as f64) > 0.0 && are_wetlands_possible(self.map.get(x, y)) {
                self.map.get_mut(x, y).wetlands = true;
            }
        }
    }
}
