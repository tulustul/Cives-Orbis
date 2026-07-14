//! The generation pipeline: heightmap → mountain ridges → land forms → water
//! depth → coast distances → temperature → humidity → climates → forests →
//! rivers → wetlands, all on the spherical cell grid, deterministic per seed.

use std::f64::consts::PI;

use data::{CellId, Climate, LandForm, MapData, SeaLevel, SphereGrid};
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
    pub cells: u32,
    pub seed: u64,
    pub uniformity: f64,
    pub sea_level: f64,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            cells: 5000,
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
    crate::rivers::straighten_rivers(&mut generator.map);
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
    /// Scales unit-sphere positions so one noise unit ≈ one cell spacing,
    /// keeping per-cell feature sizes equal to the old per-tile ones.
    noise_radius: f64,
    rng: Pcg64Mcg,
}

impl<'a> Generator<'a> {
    fn new(options: &'a GeneratorOptions) -> Self {
        let grid = SphereGrid::build(options.cells, options.seed);
        let cells = grid.cell_count as usize;
        Self {
            options,
            map: MapData::new(grid),
            heights: vec![0.0; cells],
            temperature: vec![0.0; cells],
            humidity: vec![0.0; cells],
            distance_to_coast: vec![0.0; cells],
            noise_radius: (options.cells as f64 / (4.0 * PI)).sqrt(),
            rng: Pcg64Mcg::seed_from_u64(options.seed),
        }
    }

    /// ≈ the longer edge of the old rectangular maps (8:5-ish aspect), the
    /// scale several knobs were tuned against.
    fn size_proxy(&self) -> f64 {
        (self.options.cells as f64).sqrt() * 1.26
    }

    fn center(&self, cell: CellId) -> [f64; 3] {
        let c = self.map.grid.centers[cell.0 as usize];
        [c[0] as f64, c[1] as f64, c[2] as f64]
    }

    /// Cell center scaled into noise space.
    fn noise_point(&self, cell: CellId) -> [f64; 3] {
        let c = self.center(cell);
        [
            c[0] * self.noise_radius,
            c[1] * self.noise_radius,
            c[2] * self.noise_radius,
        ]
    }

    /// Latitude in [0, 1] against the +Z generation axis: 0 at the equator,
    /// 1 at the poles. Only generation has a privileged axis; rendering
    /// never does.
    fn latitude(&self, cell: CellId) -> f64 {
        self.center(cell)[2].clamp(-1.0, 1.0).asin().abs() / (PI / 2.0)
    }

    fn generate_heightmap(&mut self) {
        let noise_layers_count = self.size_proxy().powf(0.4).floor() as usize;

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

        for cell in self.map.grid.cells() {
            let point = self.noise_point(cell);
            if coastline_noise.at3(point) > sea_level_cut {
                self.map.get_mut(cell).sea_level = SeaLevel::None;
                self.heights[cell.0 as usize] = heightmap_noise.at3(point) / 2.0;
            }
        }
    }

    fn generate_mountain_ranges(&mut self) {
        let mountain_noise = ComplexNoise::new(&MOUNTAIN_NOISE_SCALES, &mut self.rng);
        let branch_noise = ComplexNoise::new(&BRANCH_NOISE_SCALES, &mut self.rng);

        let ridge_count = (self.size_proxy() / 3.5).floor() as u32;
        // One walk step ≈ one cell, like the old one-tile steps.
        let step_arc = (4.0 * PI / self.options.cells as f64).sqrt();

        for _ in 0..ridge_count {
            let start = CellId(self.rng.random_range(0..self.map.grid.cell_count));
            if self.map.get(start).sea_level != SeaLevel::None {
                continue;
            }

            let angle = self.rng.random::<f64>() * PI * 2.0;
            let ridge_length =
                (self.rng.random::<f64>() * self.size_proxy() * 0.625 / 2.0).floor() as u32 + 7;

            let mut position = self.center(start);
            let mut direction = tangent_at(position, angle);
            let mut cell = start;

            for step in 0..ridge_length {
                let noise_angle = mountain_noise.at3(position) * PI / 2.0
                    + (step as f64 * 0.4).sin() * 0.7;
                let turned = rotate_tangent(position, direction, noise_angle);
                (position, direction) = advance(position, turned, step_arc);
                cell = self.map.grid.nearest_cell_from(cell, [
                    position[0] as f32,
                    position[1] as f32,
                    position[2] as f32,
                ]);
                if self.map.get(cell).sea_level != SeaLevel::None {
                    continue;
                }

                let height_increase = 2.0 * (1.0 - step as f64 / ridge_length as f64)
                    * (0.7 + 0.3 * self.rng.random::<f64>());
                self.raise_ridge_cell(cell, height_increase, 0.1);

                if step > 3 && self.rng.random::<f64>() < 0.2 {
                    let branch_angle = (self.rng.random::<f64>() * 2.0 - 1.0) * PI / 2.0;
                    let branch_length = ridge_length / 3 + 2;
                    self.create_mountain_branch(
                        cell,
                        rotate_tangent(position, direction, branch_angle),
                        branch_length,
                        height_increase * 0.7,
                        step_arc,
                        &branch_noise,
                    );
                }
            }
        }
    }

    fn create_mountain_branch(
        &mut self,
        start: CellId,
        start_direction: [f64; 3],
        length: u32,
        start_height: f64,
        step_arc: f64,
        noise: &ComplexNoise,
    ) {
        let mut position = self.center(start);
        let mut direction = start_direction;
        let mut cell = start;

        for step in 0..length {
            let noise_angle = noise.at3(position) * PI * 0.7;
            let turned = rotate_tangent(position, direction, noise_angle);
            (position, direction) = advance(position, turned, step_arc * 0.8);
            cell = self.map.grid.nearest_cell_from(cell, [
                position[0] as f32,
                position[1] as f32,
                position[2] as f32,
            ]);
            if self.map.get(cell).sea_level != SeaLevel::None {
                continue;
            }

            let height_increase = start_height * 0.8f64.powi(step as i32);
            self.raise_ridge_cell(cell, height_increase, 0.35);
        }
    }

    fn raise_ridge_cell(&mut self, cell: CellId, height_increase: f64, falloff: f64) {
        self.heights[cell.0 as usize] += height_increase;
        let neighbours: Vec<CellId> = self.map.grid.neighbours(cell).to_vec();
        for neighbour in neighbours {
            if self.map.get(neighbour).sea_level == SeaLevel::None {
                self.heights[neighbour.0 as usize] += height_increase * falloff;
            }
        }
    }

    fn assign_land_forms(&mut self) {
        for cell in self.map.grid.cells() {
            let height = self.heights[cell.0 as usize];
            if height > MOUNTAINS_HEIGHT_THRESHOLD {
                self.map.get_mut(cell).land_form = LandForm::Mountains;
            } else if height > HILLS_HEIGHT_THRESHOLD {
                self.map.get_mut(cell).land_form = LandForm::Hills;
            }
        }
    }

    fn fix_shallow_water(&mut self) {
        for cell in self.map.grid.cells() {
            if self.map.get(cell).sea_level != SeaLevel::None {
                continue;
            }
            let neighbours: Vec<CellId> = self.map.grid.neighbours(cell).to_vec();
            for neighbour in neighbours {
                if self.map.get(neighbour).sea_level == SeaLevel::Deep {
                    self.map.get_mut(neighbour).sea_level = SeaLevel::Shallow;
                }
            }
        }
    }

    /// Makes the heightmap suitable for river placement — the deeper into
    /// land the higher. Also computes the distance to coast of every cell.
    fn adjust_heightmap(&mut self) {
        let mut visited = vec![false; self.map.grid.cell_count as usize];
        let mut current_cells = self.find_coastline();
        for &cell in &current_cells {
            visited[cell.0 as usize] = true;
        }
        let mut distance = 0.0;

        while !current_cells.is_empty() {
            distance += 1.0;
            let mut next_cells = Vec::new();
            for &cell in &current_cells {
                for &neighbour in self.map.grid.neighbours(cell) {
                    if self.map.get(neighbour).sea_level != SeaLevel::None
                        || visited[neighbour.0 as usize]
                    {
                        continue;
                    }
                    visited[neighbour.0 as usize] = true;
                    next_cells.push(neighbour);
                    self.heights[neighbour.0 as usize] += distance * COAST_DISTANCE_HEIGHT_STEP;
                    self.distance_to_coast[neighbour.0 as usize] = distance;
                }
            }
            current_cells = next_cells;
        }
    }

    fn find_coastline(&self) -> Vec<CellId> {
        self.map
            .grid
            .cells()
            .filter(|&cell| {
                self.map.get(cell).sea_level == SeaLevel::None
                    && self
                        .map
                        .grid
                        .neighbours(cell)
                        .iter()
                        .any(|&n| self.map.get(n).sea_level != SeaLevel::None)
            })
            .collect()
    }

    fn generate_temperature(&mut self) {
        let noise = ComplexNoise::new(&TEMPERATURE_NOISE_SCALES, &mut self.rng);

        // First pass: base temperature from latitude, moderated by water and
        // cooled by elevation.
        for cell in self.map.grid.cells() {
            let latitude = self.latitude(cell);
            let value = noise.at3(self.noise_point(cell));
            let base = (1.0 - latitude) / 2.0;
            let noise_part = ((value + 1.0) / 2.0) * (1.0 - latitude);

            let mut temperature = base.max((base + noise_part).min(1.0));

            let tile = self.map.get(cell);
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

            self.temperature[cell.0 as usize] = temperature.clamp(0.0, 1.0);
        }

        // Second pass: coastal moderation from nearby water bodies.
        let snapshot = self.temperature.clone();
        for cell in self.map.grid.cells() {
            if self.map.get(cell).sea_level != SeaLevel::None {
                continue;
            }
            let distance_to_coast = self.distance_to_coast[cell.0 as usize];
            if distance_to_coast > COASTAL_MODERATION_MAX_DISTANCE {
                continue;
            }

            let mut water_neighbours = 0;
            let mut average_water_temperature = 0.0;
            for &neighbour in self.map.grid.neighbours(cell) {
                if self.map.get(neighbour).sea_level != SeaLevel::None {
                    water_neighbours += 1;
                    average_water_temperature += snapshot[neighbour.0 as usize];
                }
            }

            if water_neighbours > 0 {
                average_water_temperature /= water_neighbours as f64;
                let moderation_strength = 0.5 / (distance_to_coast + 1.0);
                self.temperature[cell.0 as usize] = self.temperature[cell.0 as usize]
                    * (1.0 - moderation_strength)
                    + average_water_temperature * moderation_strength;
            }
        }
    }

    fn generate_humidity(&mut self) {
        let noise = ComplexNoise::new(&HUMIDITY_NOISE_SCALES, &mut self.rng);

        // First pass: base humidity from latitude bands, water is saturated.
        for cell in self.map.grid.cells() {
            let latitude_x = self.latitude(cell) * 10.0;
            let base = if latitude_x < PI * 1.5 {
                (latitude_x.cos() + 1.0) / 2.0 - 0.5
            } else {
                0.0
            };
            let noise_part = (noise.at3(self.noise_point(cell)) + 1.0) / 2.0;
            self.humidity[cell.0 as usize] = (base * 0.4 + noise_part).clamp(0.0, 1.0);

            if self.map.get(cell).sea_level != SeaLevel::None {
                self.humidity[cell.0 as usize] = 1.0;
            }
        }

        // Second pass: wind transports moisture from water inland; mountains
        // and hills block the transfer.
        let wind_strength = 1.0 - 15.0 / (self.options.cells as f64).sqrt();
        for _ in 0..HUMIDITY_WIND_PASSES {
            let snapshot = self.humidity.clone();

            for cell in self.map.grid.cells() {
                let tile = self.map.get(cell);
                if tile.sea_level != SeaLevel::None {
                    continue;
                }
                let mut new_humidity = snapshot[cell.0 as usize];

                let mut contributing_neighbours = 0;
                let mut humidity_contribution = 0.0;
                for &neighbour in self.map.grid.neighbours(cell) {
                    let neighbour_humidity = snapshot[neighbour.0 as usize];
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
                    self.humidity[cell.0 as usize] = new_humidity;
                }
            }
        }

        // Final pass: mountains create rain shadows on their lee side.
        for cell in self.map.grid.cells() {
            if self.map.get(cell).land_form != LandForm::Mountains {
                continue;
            }
            let cell_distance = self.distance_to_coast[cell.0 as usize];

            let neighbours: Vec<CellId> = self.map.grid.neighbours(cell).to_vec();
            for neighbour in neighbours {
                if self.map.get(neighbour).sea_level != SeaLevel::None {
                    continue;
                }
                let neighbour_distance = self.distance_to_coast[neighbour.0 as usize];
                if neighbour_distance <= cell_distance {
                    continue;
                }
                self.humidity[neighbour.0 as usize] *= RAIN_SHADOW_FACTOR;

                // The effect continues beyond, but weakens
                let second_neighbours: Vec<CellId> =
                    self.map.grid.neighbours(neighbour).to_vec();
                for second in second_neighbours {
                    if self.map.get(second).sea_level != SeaLevel::None {
                        continue;
                    }
                    if self.distance_to_coast[second.0 as usize] > neighbour_distance {
                        self.humidity[second.0 as usize] *= RAIN_SHADOW_SECONDARY_FACTOR;
                    }
                }
            }
        }
    }

    fn assign_climates(&mut self) {
        for cell in self.map.grid.cells() {
            if self.map.get(cell).sea_level != SeaLevel::None {
                continue;
            }
            let temperature = self.temperature[cell.0 as usize];
            let humidity = self.humidity[cell.0 as usize];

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

            self.map.get_mut(cell).climate = climate;
        }
    }

    fn place_forests(&mut self) {
        let noise = ComplexNoise::new(&FOREST_NOISE_SCALES, &mut self.rng);
        for cell in self.map.grid.cells() {
            let tile = self.map.get(cell);
            let bonus = if tile.climate == Climate::Tropical {
                TROPICAL_FOREST_BONUS
            } else {
                0.0
            };
            if noise.at3(self.noise_point(cell)) + bonus > FOREST_THRESHOLD && is_forestable(tile) {
                self.map.get_mut(cell).forest = true;
            }
        }
    }

    fn place_rivers(&mut self) {
        let mut river_sources: Vec<CellId> = Vec::new();
        for cell in self.map.grid.cells() {
            let land_form = self.map.get(cell).land_form;
            if land_form == LandForm::Plains {
                continue;
            }
            let chance = match land_form {
                LandForm::Mountains => RIVER_SOURCE_CHANCE_MOUNTAINS,
                _ => RIVER_SOURCE_CHANCE_HILLS,
            };
            let threshold = 1.0
                - chance / self.distance_to_coast[cell.0 as usize].powf(0.2)
                - self.humidity[cell.0 as usize] / 50.0;
            if self.rng.random::<f64>() > threshold {
                river_sources.push(cell);
            }
        }

        let mut tracer = RiverTracer::new();
        for cell in river_sources {
            if self.map.cell_touches_river(cell) {
                continue;
            }
            let touches_water = self
                .map
                .grid
                .neighbours(cell)
                .iter()
                .any(|&n| self.map.get(n).sea_level != SeaLevel::None);
            if touches_water {
                continue;
            }
            let slot = (self.rng.random::<f64>() * (self.map.grid.degree(cell) - 1) as f64)
                .round() as usize;
            build_river_path(&mut self.map, &mut tracer, &self.heights, cell, slot);
        }
        self.map.rivers = tracer.finish();
    }

    fn place_wetlands(&mut self) {
        let noise = ComplexNoise::new(&WETLANDS_NOISE_SCALES, &mut self.rng);
        for cell in self.map.grid.cells() {
            if noise.at3(self.noise_point(cell)) > 0.0
                && are_wetlands_possible(self.map.get(cell), self.map.cell_touches_river(cell))
            {
                self.map.get_mut(cell).wetlands = true;
            }
        }
    }
}

/// Unit tangent at `position` for a heading angle in its local (east, north)
/// frame.
fn tangent_at(position: [f64; 3], angle: f64) -> [f64; 3] {
    let reference = if position[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let east = normalize(cross(reference, position));
    let north = cross(position, east);
    [
        east[0] * angle.cos() + north[0] * angle.sin(),
        east[1] * angle.cos() + north[1] * angle.sin(),
        east[2] * angle.cos() + north[2] * angle.sin(),
    ]
}

/// Rotates a tangent vector around the surface normal (Rodrigues, unit axis).
fn rotate_tangent(position: [f64; 3], tangent: [f64; 3], angle: f64) -> [f64; 3] {
    let (sin, cos) = angle.sin_cos();
    let k = position;
    let kxt = cross(k, tangent);
    let kdt = k[0] * tangent[0] + k[1] * tangent[1] + k[2] * tangent[2];
    [
        tangent[0] * cos + kxt[0] * sin + k[0] * kdt * (1.0 - cos),
        tangent[1] * cos + kxt[1] * sin + k[1] * kdt * (1.0 - cos),
        tangent[2] * cos + kxt[2] * sin + k[2] * kdt * (1.0 - cos),
    ]
}

/// Advances along a great circle by `arc` radians and parallel-transports the
/// direction to the new point.
fn advance(position: [f64; 3], direction: [f64; 3], arc: f64) -> ([f64; 3], [f64; 3]) {
    let (sin, cos) = arc.sin_cos();
    let new_position = normalize([
        position[0] * cos + direction[0] * sin,
        position[1] * cos + direction[1] * sin,
        position[2] * cos + direction[2] * sin,
    ]);
    let transported = [
        direction[0] * cos - position[0] * sin,
        direction[1] * cos - position[1] * sin,
        direction[2] * cos - position[2] * sin,
    ];
    (new_position, normalize(transported))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(a: [f64; 3]) -> [f64; 3] {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / length, a[1] / length, a[2] / length]
}
