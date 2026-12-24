use rand::{rngs::StdRng, Rng, SeedableRng};

use crate::engine::{canvas::Cell, Canvas, Rgb, Theme};

const MORNING_TOP: Rgb = Rgb(127, 178, 217);
const MORNING_BOTTOM: Rgb = Rgb(242, 201, 164);
const DAY_TOP: Rgb = Rgb(74, 144, 196);
const DAY_BOTTOM: Rgb = Rgb(168, 212, 236);
const EVENING_TOP: Rgb = Rgb(58, 63, 107);
const EVENING_BOTTOM: Rgb = Rgb(217, 123, 90);
const NIGHT_TOP: Rgb = Rgb(7, 13, 31);
const NIGHT_BOTTOM: Rgb = Rgb(22, 33, 61);

#[derive(Clone, Copy, Debug)]
struct Branch {
    start: (f32, f32),
    end: (f32, f32),
    width: f32,
    depth: f32,
}

#[derive(Clone, Copy, Debug)]
struct Cluster {
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    depth: f32,
}

#[derive(Clone, Copy, Debug)]
struct Cloud {
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    speed: f32,
    seed: u32,
}

#[derive(Clone, Copy, Debug)]
struct Star {
    x: f32,
    y: f32,
    phase: f32,
    speed: f32,
    glyph: char,
}

#[derive(Clone, Copy, Debug)]
struct Petal {
    x: f32,
    y: f32,
    origin_x: f32,
    origin_y: f32,
    target_x: f32,
    target_y: f32,
    z: f32,
    duration: f32,
    stick_cooldown: f32,
    drift: f32,
    flutter: f32,
    phase: f32,
    rotation: f32,
}

#[derive(Clone, Copy, Debug)]
struct StuckPetal {
    x: f32,
    y: f32,
    lifetime: f32,
    exit: u8,
    phase: f32,
    rotation: f32,
}

#[derive(Clone, Copy, Debug)]
struct Raindrop {
    x: f32,
    y: f32,
    speed: f32,
    length: f32,
    alpha: f32,
}

#[derive(Clone, Copy, Debug)]
struct LensSplash {
    x: f32,
    y: f32,
    age: f32,
    radius: f32,
    lifetime: f32,
    satellites: u8,
    seed: u32,
}

#[derive(Clone, Copy, Debug)]
struct LensDrop {
    x: f32,
    y: f32,
    lifetime: f32,
    duration: f32,
    speed: f32,
    trail: f32,
    phase: f32,
}

pub struct SakuraTheme {
    width: u16,
    height: u16,
    time: f32,
    day_phase: f32,
    day_duration: f32,
    moon_phase: f32,
    wind_direction: f32,
    wind_target: f32,
    wind_time: f32,
    gust_timer: f32,
    gust_duration: f32,
    gust_strength: f32,
    weather_timer: f32,
    rain_target: f32,
    wetness: f32,
    petals: Vec<Petal>,
    stuck: Vec<StuckPetal>,
    raindrops: Vec<Raindrop>,
    lens_splashes: Vec<LensSplash>,
    lens_drops: Vec<LensDrop>,
    lens_impact_timer: f32,
    lens_splash_limit: usize,
    lens_drop_limit: usize,
    branches: Vec<Branch>,
    clusters: Vec<Cluster>,
    clouds: Vec<Cloud>,
    stars: Vec<Star>,
    noise_seed: u64,
    rng: StdRng,
}

impl SakuraTheme {
    pub fn new(width: u16, height: u16) -> Self {
        Self::with_rng(width, height, StdRng::from_entropy())
    }

    fn with_rng(width: u16, height: u16, mut rng: StdRng) -> Self {
        let area = width as usize * height as usize;
        let petal_count = (area / 95).clamp(24, 38);
        let rain_count = (area / 9).clamp(220, 1500);
        let mut theme = Self {
            width,
            height,
            time: 0.0,
            day_phase: rng.gen(),
            day_duration: rng.gen_range(240.0..360.0),
            moon_phase: rng.gen_range(0.0..1.0),
            wind_direction: if rng.gen_bool(0.5) { 1.0 } else { -1.0 },
            wind_target: 0.0,
            wind_time: rng.gen_range(0.0..1000.0),
            gust_timer: rng.gen_range(15.0..45.0),
            gust_duration: 0.0,
            gust_strength: 0.0,
            weather_timer: rng.gen_range(0.0..180.0),
            rain_target: 0.0,
            wetness: 0.0,
            petals: Vec::with_capacity(38),
            stuck: Vec::with_capacity(5),
            raindrops: Vec::with_capacity(rain_count),
            lens_splashes: Vec::with_capacity(14),
            lens_drops: Vec::with_capacity(8),
            lens_impact_timer: rng.gen_range(0.05..0.35),
            lens_splash_limit: rng.gen_range(6..=14),
            lens_drop_limit: rng.gen_range(4..=8),
            branches: Vec::with_capacity(40),
            clusters: Vec::with_capacity(100),
            clouds: Vec::with_capacity(8),
            stars: Vec::with_capacity(150),
            noise_seed: rng.gen(),
            rng,
        };
        theme.wind_target = theme.wind_direction;
        theme.generate_tree();
        theme.generate_sky();
        for _ in 0..petal_count {
            let petal = theme.spawn_petal();
            theme.petals.push(petal);
        }
        for _ in 0..rain_count {
            theme.raindrops.push(Raindrop {
                x: theme.rng.gen_range(0.0..width.max(1) as f32),
                y: theme.rng.gen_range(0.0..height.max(1) as f32),
                speed: theme.rng.gen_range(25.0..45.0),
                length: theme.rng.gen_range(1.0..4.0),
                alpha: theme.rng.gen_range(0.35..0.75),
            });
        }
        theme
    }

    fn generate_tree(&mut self) {
        self.branches.clear();
        self.clusters.clear();
        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        let scale = (w.min(h) / 36.0).clamp(0.7, 1.35);
        let base = (w * 1.03, h * 1.02);
        let mid = (
            w * (0.87 + self.rng.gen_range(-0.018..0.018)),
            h * (0.68 + self.rng.gen_range(-0.025..0.025)),
        );
        let crown = (
            w * (0.68 + self.rng.gen_range(-0.035..0.035)),
            h * (0.22 + self.rng.gen_range(-0.025..0.025)),
        );
        let base_width = (8.0 * scale).clamp(5.0, 9.0);
        self.branches.push(Branch {
            start: base,
            end: mid,
            width: base_width,
            depth: 0.08,
        });
        self.branches.push(Branch {
            start: mid,
            end: crown,
            width: base_width * 0.30,
            depth: 0.25,
        });

        let primary_count = self.rng.gen_range(3..=4);
        for i in 0..primary_count {
            let t = (i as f32 + self.rng.gen_range(0.15..0.85)) / primary_count as f32;
            let root = if t < 0.68 {
                let trunk_t = t / 0.68;
                (lerp(base.0, mid.0, trunk_t), lerp(base.1, mid.1, trunk_t))
            } else {
                let trunk_t = (t - 0.68) / 0.32;
                (lerp(mid.0, crown.0, trunk_t), lerp(mid.1, crown.1, trunk_t))
            };
            let end = (
                (root.0 + self.rng.gen_range(-0.18..0.14) * w).clamp(-w * 0.12, w * 1.12),
                (root.1 - self.rng.gen_range(0.08..0.18) * h).clamp(-h * 0.12, h * 0.42),
            );
            self.branches.push(Branch {
                start: root,
                end,
                width: base_width * self.rng.gen_range(0.14..0.21),
                depth: 0.42,
            });
        }
        let branch_ends: Vec<(f32, f32)> = self.branches.iter().skip(2).map(|b| b.end).collect();
        for (index, end) in branch_ends.into_iter().enumerate() {
            let count = self.rng.gen_range(1..=2);
            for branch_index in 0..count {
                let side = if (index + branch_index) % 2 == 0 {
                    -1.0
                } else {
                    1.0
                };
                let tip = (
                    (end.0 + side * self.rng.gen_range(0.03..0.09) * w).clamp(-w * 0.15, w * 1.15),
                    (end.1 - self.rng.gen_range(0.02..0.07) * h).clamp(-h * 0.18, h * 0.38),
                );
                self.branches.push(Branch {
                    start: end,
                    end: tip,
                    width: (base_width * self.rng.gen_range(0.08..0.12)).max(0.65),
                    depth: 0.72,
                });
            }
        }

        self.branches.extend([
            Branch {
                start: crown,
                end: (w * 0.12, h * 0.02),
                width: base_width * 0.12,
                depth: 0.48,
            },
            Branch {
                start: crown,
                end: (w * 0.92, h * 0.01),
                width: base_width * 0.12,
                depth: 0.48,
            },
        ]);

        let near_count = if w < 80.0 { 6 } else { 8 };
        let middle_count = if w < 80.0 { 18 } else { 24 };
        let far_count = if w < 80.0 { 25 } else { 34 };
        let near_positions = [
            (-0.08, 0.12),
            (0.08, -0.05),
            (0.22, -0.12),
            (0.42, -0.15),
            (0.62, -0.15),
            (0.82, -0.12),
            (0.98, -0.04),
            (1.08, 0.14),
        ];
        for &(x, y) in near_positions.iter().take(near_count) {
            let compact_edge = if w < 100.0 && x > 0.5 { 0.9 } else { 1.0 };
            self.clusters.push(Cluster {
                x: (x + self.rng.gen_range(-0.025..0.025)) * w,
                y: (y + self.rng.gen_range(-0.025..0.025)) * h,
                rx: self.rng.gen_range(
                    if w < 80.0 { 7.0 } else { 10.0 }..=if w < 80.0 { 13.0 } else { 18.0 },
                ) * scale
                    * compact_edge,
                ry: self
                    .rng
                    .gen_range(if w < 80.0 { 4.0 } else { 5.0 }..=if w < 80.0 { 7.0 } else { 9.0 })
                    * scale
                    * compact_edge,
                depth: 0.9,
            });
        }
        let window_angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
        let skeleton = self.branches.clone();
        for index in 0..middle_count {
            let mut candidate = None;
            for _ in 0..64 {
                let angle = window_angle
                    + index as f32 * std::f32::consts::TAU / middle_count as f32
                    + self.rng.gen_range(-0.12..0.12);
                let radius = self.rng.gen_range(1.12..1.34);
                let (cx, cy) = window_center(w, h, self.time);
                let x = cx + angle.cos() * radius * w * 0.24;
                let y = cy + angle.sin() * radius * h * 0.16;
                if x >= -w * 0.05
                    && x < w * 1.05
                    && y >= -h * 0.12
                    && y < h * 0.45
                    && !(x < w * 0.45 && y < h * 0.25)
                {
                    candidate = Some((x, y));
                    break;
                }
            }
            let angle = window_angle + index as f32 * std::f32::consts::TAU / middle_count as f32;
            let (cx, cy) = window_center(w, h, self.time);
            let (x, y) =
                candidate.unwrap_or((cx + angle.cos() * w * 0.31, cy + angle.sin() * h * 0.22));
            let rx = self.rng.gen_range(5.0..=9.0) * scale;
            let ry = self.rng.gen_range(3.0..=5.0) * scale;
            self.clusters.push(Cluster {
                x,
                y,
                rx,
                ry,
                depth: 0.55,
            });
            if index % 4 == 0 {
                let attach = skeleton
                    .iter()
                    .map(|branch| {
                        let dx = branch.end.0 - branch.start.0;
                        let dy = branch.end.1 - branch.start.1;
                        let length_sq = dx * dx + dy * dy;
                        let t = if length_sq <= f32::EPSILON {
                            0.0
                        } else {
                            (((x - branch.start.0) * dx + (y - branch.start.1) * dy) / length_sq)
                                .clamp(0.0, 1.0)
                        };
                        (branch.start.0 + dx * t, branch.start.1 + dy * t)
                    })
                    .min_by(|a, b| {
                        ((a.0 - x).powi(2) + (a.1 - y).powi(2))
                            .total_cmp(&((b.0 - x).powi(2) + (b.1 - y).powi(2)))
                    })
                    .unwrap_or((w * 0.7, h * 0.2));
                let dx = x - attach.0;
                let dy = y - attach.1;
                let distance = ((dx / rx.max(1.0)).powi(2) + (dy / ry.max(1.0)).powi(2))
                    .sqrt()
                    .max(1.0);
                let end = (x - dx / distance * 0.78, y - dy / distance * 0.78);
                self.branches.push(Branch {
                    start: attach,
                    end,
                    width: 0.55,
                    depth: 0.78,
                });
            }
        }
        let side_count = if w < 80.0 { 10 } else { 15 };
        for index in 0..far_count {
            let mut candidate = None;
            for _ in 0..64 {
                let (x, y) = if index < side_count {
                    (
                        ((index as f32 + self.rng.gen_range(0.1..0.9)) / side_count as f32)
                            * w
                            * 0.13,
                        self.rng.gen_range(0.17..0.21) * h,
                    )
                } else if index < side_count * 2 {
                    (
                        (0.75
                            + (index as f32 - side_count as f32 + self.rng.gen_range(0.1..0.9))
                                / side_count as f32
                                * 0.25)
                            * w,
                        self.rng.gen_range(0.01..0.11) * h,
                    )
                } else {
                    let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
                    let radius = self.rng.gen_range(0.96..1.32);
                    let (cx, cy) = window_center(w, h, self.time);
                    (
                        cx + angle.cos() * radius * w * 0.24,
                        cy + angle.sin() * radius * h * 0.16,
                    )
                };
                if x >= 0.0
                    && x < w
                    && y >= -h * 0.04
                    && y < h * 0.42
                    && window_distance(x, y, w, h, self.time) > 1.0
                {
                    candidate = Some((x, y));
                    break;
                }
            }
            let (cx, cy) = window_center(w, h, self.time);
            let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
            let (x, y) =
                candidate.unwrap_or((cx + angle.cos() * w * 0.29, cy + angle.sin() * h * 0.19));
            self.clusters.push(Cluster {
                x,
                y,
                rx: if index < side_count * 2 {
                    self.rng.gen_range(2.8..4.2) * scale
                } else {
                    self.rng.gen_range(2.0..4.0) * scale
                },
                ry: if index < side_count {
                    self.rng.gen_range(3.2..4.2) * scale
                } else if index < side_count * 2 {
                    self.rng.gen_range(1.7..2.5) * scale
                } else {
                    self.rng.gen_range(1.0..2.0) * scale
                },
                depth: 0.18,
            });
        }

        self.clusters.push(Cluster {
            x: w * (0.09 + self.rng.gen_range(-0.015..0.015)),
            y: h * 0.29,
            rx: 4.2 * scale,
            ry: 3.8 * scale,
            depth: 0.18,
        });

        let (window_x, window_y) = window_center(w, h, self.time);
        let window_rx = w * 0.26;
        let window_ry = h * 0.18;
        let rim_count = if w < 100.0 { 9 } else { 15 };
        for index in 0..rim_count {
            let t = index as f32 / (rim_count - 1) as f32 * 1.9 - 0.95;
            self.clusters.push(Cluster {
                x: window_x + t * window_rx,
                y: window_y + window_ry * (1.0 - t * t).sqrt() + 5.0 * scale,
                rx: 4.8 * scale,
                ry: 2.8 * scale,
                depth: 0.60,
            });
        }

        let terminal_ends: Vec<(f32, f32)> = self
            .branches
            .iter()
            .enumerate()
            .filter(|(index, branch)| {
                let has_child = self.branches.iter().enumerate().any(|(other, child)| {
                    other != *index
                        && ((branch.end.0 - child.start.0).powi(2)
                            + (branch.end.1 - child.start.1).powi(2))
                        .sqrt()
                            <= 1.5
                });
                !has_child
                    && branch.end.0 >= 0.0
                    && branch.end.0 < w
                    && branch.end.1 >= 0.0
                    && branch.end.1 < h
            })
            .map(|(_, branch)| branch.end)
            .collect();
        for (x, y) in terminal_ends {
            if !self.clusters.iter().any(|cluster| {
                let dx = (x - cluster.x) / cluster.rx.max(1.0);
                let dy = (y - cluster.y) / cluster.ry.max(1.0);
                dx * dx + dy * dy <= 1.0
            }) {
                self.clusters.push(Cluster {
                    x,
                    y,
                    rx: 4.0 * scale,
                    ry: 2.2 * scale,
                    depth: 0.55,
                });
            }
        }
    }

    fn generate_sky(&mut self) {
        self.clouds.clear();
        self.stars.clear();
        for _ in 0..self.rng.gen_range(4..=8) {
            let width = self.width.max(1) as f32;
            let height = self.height.max(1) as f32;
            let (cx, cy) = window_center(width, height, 0.0);
            let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
            let radius = self.rng.gen_range(0.12..0.78);
            self.clouds.push(Cloud {
                x: (cx + angle.cos() * radius * width * 0.20) / width,
                y: (cy + angle.sin() * radius * height * 0.12) / height,
                rx: self.rng.gen_range(0.055..0.09),
                ry: self.rng.gen_range(0.035..0.06),
                speed: self.rng.gen_range(0.4..1.8),
                seed: self.rng.gen(),
            });
        }
        for _ in 0..self.rng.gen_range(70..=150) {
            let glyph = match self.rng.gen_range(0..20) {
                0..=4 => '·',
                5..=10 => '˙',
                11..=15 => '⠁',
                16..=19 => '✦',
                _ => '·',
            };
            let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
            let radius = self.rng.gen::<f32>().sqrt() * 0.84;
            let (cx, cy) = window_center(self.width.max(1) as f32, self.height.max(1) as f32, 0.0);
            self.stars.push(Star {
                x: (cx + angle.cos() * radius * self.width.max(1) as f32 * 0.24)
                    / self.width.max(1) as f32,
                y: (cy + angle.sin() * radius * self.height.max(1) as f32 * 0.16)
                    / self.height.max(1) as f32,
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
                speed: self.rng.gen_range(0.35..1.6),
                glyph,
            });
        }
    }

    fn lens_impact_position(&mut self) -> (f32, f32) {
        let width = self.width.max(1) as f32;
        let height = self.height.max(1) as f32;
        let prompt_width = width * 0.45;
        let prompt_height = height * 0.25;
        if self.rng.gen_bool(0.12) {
            return (
                self.rng.gen_range(0.0..width),
                self.rng.gen_range(0.0..height),
            );
        }
        for _ in 0..12 {
            let x = self.rng.gen_range(0.03..0.97) * width;
            let y = self.rng.gen_range(0.04..0.96) * height;
            if x >= prompt_width || y >= prompt_height {
                return (x, y);
            }
        }
        (width * 0.72, height * 0.58)
    }

    fn spawn_lens_impact(&mut self) {
        let (x, y) = self.lens_impact_position();
        if self.lens_splashes.len() < self.lens_splash_limit {
            self.lens_splashes.push(LensSplash {
                x,
                y,
                age: 0.0,
                radius: self.rng.gen_range(2.0..4.2),
                lifetime: self.rng.gen_range(0.8..1.8),
                satellites: self.rng.gen_range(4..=8),
                seed: self.rng.gen(),
            });
        }
        let drop_chance = self.rng.gen_range(0.30..=0.50);
        if self.lens_drops.len() < self.lens_drop_limit && self.rng.gen_bool(drop_chance) {
            let lifetime = self.rng.gen_range(3.0..10.0);
            self.lens_drops.push(LensDrop {
                x,
                y,
                lifetime,
                duration: lifetime,
                speed: self.rng.gen_range(0.35..1.6),
                trail: self.rng.gen_range(3.0..8.0),
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            });
        }
    }

    fn spawn_petal(&mut self) -> Petal {
        let width = self.width.max(1) as f32;
        let height = self.height.max(1) as f32;
        let mut spawn = None;
        for _ in 0..16 {
            let cluster = self.clusters[self.rng.gen_range(0..self.clusters.len())];
            let origin_x = cluster.x + self.rng.gen_range(-cluster.rx..cluster.rx);
            let origin_y = cluster.y + self.rng.gen_range(-cluster.ry..cluster.ry);
            if !(origin_x < width * 0.45 && origin_y < height * 0.25) {
                spawn = Some((cluster, origin_x, origin_y));
                break;
            }
        }
        let (_, origin_x, origin_y) = spawn.unwrap_or_else(|| {
            let cluster = self
                .clusters
                .iter()
                .copied()
                .find(|cluster| cluster.x >= width * 0.45 || cluster.y >= height * 0.25)
                .unwrap_or(self.clusters[0]);
            (cluster, cluster.x, cluster.y)
        });
        let z = self.rng.gen_range(0.84..1.0);
        let mut target_x = self.rng.gen_range(0.08..0.92) * width;
        let mut target_y = self.rng.gen_range(0.18..0.82) * height;
        if target_x < width * 0.45 && target_y < height * 0.25 {
            target_x = width * self.rng.gen_range(0.48..0.92);
            target_y = height * self.rng.gen_range(0.28..0.82);
        }
        Petal {
            x: origin_x,
            y: origin_y,
            origin_x,
            origin_y,
            target_x,
            target_y,
            z,
            duration: self.rng.gen_range(6.0..14.0),
            stick_cooldown: 0.0,
            drift: self.rng.gen_range(-0.24..0.24),
            flutter: self.rng.gen_range(0.8..2.6),
            phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            rotation: self.rng.gen_range(-0.65..0.65),
        }
    }

    fn stuck_limit(&self) -> usize {
        if self.width < 100 {
            2
        } else {
            5
        }
    }

    fn try_stick(&mut self, x: f32, y: f32) {
        if self.stuck.len() >= self.stuck_limit() {
            return;
        }
        let in_bounds = x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32;
        let prompt = x < self.width as f32 * 0.45 && y < self.height as f32 * 0.25;
        if !in_bounds || prompt || !self.rng.gen_bool(0.55) {
            return;
        }
        self.stuck.push(StuckPetal {
            x,
            y,
            lifetime: self.rng.gen_range(5.0..25.0),
            exit: self.rng.gen_range(0..3),
            phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            rotation: self.rng.gen_range(-0.65..0.65),
        });
    }

    fn detach_stuck(&mut self, fraction: f32) {
        let mut index = 0;
        while index < self.stuck.len() {
            if self.rng.gen_bool(fraction.clamp(0.0, 1.0) as f64) {
                let stuck = self.stuck.swap_remove(index);
                let petal = Petal {
                    x: stuck.x,
                    y: stuck.y,
                    origin_x: stuck.x,
                    origin_y: stuck.y,
                    target_x: stuck.x + self.wind_direction * self.rng.gen_range(10.0..30.0),
                    target_y: stuck.y - self.rng.gen_range(4.0..12.0),
                    z: 1.0,
                    duration: self.rng.gen_range(9.0..13.0),
                    stick_cooldown: 6.0,
                    drift: self.wind_direction * self.rng.gen_range(0.4..0.9),
                    flutter: 1.8,
                    phase: stuck.phase,
                    rotation: stuck.rotation,
                };
                self.petals.push(petal);
            } else {
                index += 1;
            }
        }
    }

    fn night_factor(&self) -> f32 {
        night_amount(self.day_phase)
    }

    fn petal_color(&self) -> Rgb {
        let day = Rgb(239, 174, 196);
        let evening = Rgb(232, 139, 139);
        let night = Rgb(122, 90, 130);
        let warm = blend(day, evening, evening_warmth(self.day_phase));
        let color = blend(warm, night, self.night_factor());
        blend(color, Rgb(92, 104, 119), self.wetness * 0.92)
    }

    fn wind(&self) -> f32 {
        let t = self.wind_time;
        let noise = 0.55 * (t * 0.071).sin()
            + 0.28 * (t * 0.113 + 1.7).sin()
            + 0.17 * (t * 0.037 + 4.1).sin();
        self.wind_direction * (0.9 + noise * 0.45 + self.gust_strength * 3.2)
    }

    fn sky_palette(&self) -> (Rgb, Rgb) {
        let phase = self.day_phase.rem_euclid(1.0);
        let t = phase * 4.0;
        let i = t.floor() as usize;
        let transition = smoothstep(t.fract());
        let j = (i + 1) % 4;
        let (top_a, bottom_a) = cycle_palette(i);
        let (top_b, bottom_b) = cycle_palette(j);
        (
            blend(top_a, top_b, transition),
            blend(bottom_a, bottom_b, transition),
        )
    }
}

impl Theme for SakuraTheme {
    fn id(&self) -> &'static str {
        "sakura"
    }
    fn name(&self) -> &'static str {
        "Sakura"
    }
    fn description(&self) -> &'static str {
        "A connected cherry-blossom canopy above an open day-night sky, with depth-tinted petals, volumetric clouds, gusts, and rain splashing and running down the lens."
    }

    fn resize(&mut self, width: u16, height: u16) {
        let old_w = self.width.max(1) as f32;
        let old_h = self.height.max(1) as f32;
        let sx = width as f32 / old_w;
        let sy = height as f32 / old_h;
        for petal in &mut self.petals {
            petal.x *= sx;
            petal.y *= sy;
        }
        for petal in &mut self.stuck {
            petal.x *= sx;
            petal.y *= sy;
        }
        for drop in &mut self.raindrops {
            drop.x *= sx;
            drop.y *= sy;
        }
        for splash in &mut self.lens_splashes {
            splash.x *= sx;
            splash.y *= sy;
            splash.radius *= sx.min(sy);
        }
        for drop in &mut self.lens_drops {
            drop.x *= sx;
            drop.y *= sy;
            drop.trail *= sy;
        }
        self.width = width;
        self.height = height;
        self.generate_tree();
        self.stuck.truncate(self.stuck_limit());
        self.lens_splashes.truncate(self.lens_splash_limit);
        self.lens_drops.truncate(self.lens_drop_limit);
        let desired_rain = (width as usize * height as usize / 9).clamp(220, 1500);
        self.raindrops.truncate(desired_rain);
        while self.raindrops.len() < desired_rain {
            self.raindrops.push(Raindrop {
                x: self.rng.gen_range(0.0..width.max(1) as f32),
                y: self.rng.gen_range(0.0..height.max(1) as f32),
                speed: self.rng.gen_range(25.0..45.0),
                length: self.rng.gen_range(1.0..4.0),
                alpha: self.rng.gen_range(0.35..0.75),
            });
        }
    }

    fn update(&mut self, dt: f32, _activity_intensity: f32) {
        let dt = dt.clamp(0.0, 0.25);
        self.time += dt;
        self.day_phase = (self.day_phase + dt / self.day_duration).rem_euclid(1.0);
        self.wind_time += dt;

        if self.gust_duration > 0.0 {
            self.gust_duration = (self.gust_duration - dt).max(0.0);
        } else {
            self.gust_timer -= dt;
            if self.gust_timer <= 0.0 {
                self.wind_target *= -1.0;
                self.gust_duration = self.rng.gen_range(3.0..7.0);
                self.gust_timer = self.rng.gen_range(15.0..45.0);
                let detach = self.rng.gen_range(0.5..0.8);
                self.detach_stuck(detach);
                let burst = self.rng.gen_range(5..=10);
                for _ in 0..burst {
                    if self.petals.len() < 38 {
                        let petal = self.spawn_petal();
                        self.petals.push(petal);
                    }
                }
            }
        }
        self.wind_direction += (self.wind_target - self.wind_direction) * (dt / 4.0).min(1.0);
        let gust_target = if self.gust_duration > 0.0 { 1.0 } else { 0.0 };
        self.gust_strength += (gust_target - self.gust_strength) * (dt * 0.75).min(1.0);

        self.weather_timer -= dt;
        if self.weather_timer <= 0.0 {
            self.rain_target = if self.rain_target > 0.0 {
                0.0
            } else {
                self.rng.gen_range(0.65..1.0)
            };
            self.weather_timer = if self.rain_target > 0.0 {
                self.rng.gen_range(45.0..120.0)
            } else {
                self.rng.gen_range(60.0..180.0)
            };
        }
        let weather_rate = if self.rain_target > self.wetness {
            0.10
        } else {
            0.055
        };
        self.wetness += (self.rain_target - self.wetness) * (weather_rate * dt).min(1.0);

        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        let wind = self.wind();
        for petal in &mut self.petals {
            petal.z -= dt / petal.duration;
            petal.stick_cooldown = (petal.stick_cooldown - dt).max(0.0);
            let progress = smoothstep(1.0 - petal.z);
            let sway = (self.time * petal.flutter + petal.phase).sin() * 1.8 * progress;
            petal.x = lerp(petal.origin_x, petal.target_x, progress)
                + sway
                + wind * progress * 1.2
                + petal.drift * progress * 4.0;
            petal.y = lerp(petal.origin_y, petal.target_y, progress)
                + (self.time * petal.flutter * 0.7 + petal.phase).sin() * progress;
        }

        let mut i = 0;
        while i < self.petals.len() {
            let petal = self.petals[i];
            if petal.z <= 0.0 || petal.y > h + 6.0 || petal.x < -12.0 || petal.x > w + 12.0 {
                if petal.z <= 0.0 && petal.stick_cooldown <= 0.0 {
                    self.try_stick(petal.x, petal.y);
                }
                self.petals.swap_remove(i);
                if self.petals.len() < 38 {
                    let replacement = self.spawn_petal();
                    self.petals.push(replacement);
                }
            } else {
                i += 1;
            }
        }
        if self
            .rng
            .gen_bool((dt * (2.2 + self.gust_strength * 4.0)).clamp(0.0, 0.95) as f64)
            && self.petals.len() < 38
        {
            let petal = self.spawn_petal();
            self.petals.push(petal);
        }

        for petal in &mut self.stuck {
            petal.lifetime -= dt;
            if petal.exit == 0 && petal.lifetime < 1.5 {
                petal.x += wind * dt * 2.0;
                petal.y -= dt * 0.5;
            } else if petal.exit == 1 && petal.lifetime < 3.0 {
                petal.y += dt * 1.5;
            }
        }
        self.stuck.retain(|petal| petal.lifetime > 0.0);
        for cloud in &mut self.clouds {
            cloud.x += wind.signum() * cloud.speed * dt / w;
            if cloud.x > 1.15 {
                cloud.x = -0.15;
            }
            if cloud.x < -0.15 {
                cloud.x = 1.15;
            }
        }
        for drop in &mut self.raindrops {
            drop.x += wind * 0.16 * dt;
            drop.y += drop.speed * dt;
            if drop.y >= h || drop.x < -2.0 || drop.x > w + 2.0 {
                drop.x = self.rng.gen_range(0.0..w);
                drop.y = -self.rng.gen_range(0.0..h * 0.25);
                drop.speed = self.rng.gen_range(25.0..45.0);
                drop.length = self.rng.gen_range(1.0..4.0);
            }
        }
        if self.wetness > 0.18 {
            self.lens_impact_timer -= dt;
            let mut impacts = 0;
            while self.lens_impact_timer <= 0.0 && impacts < 4 {
                self.spawn_lens_impact();
                self.lens_impact_timer +=
                    self.rng.gen_range(0.08..0.18) / self.wetness.clamp(0.25, 1.0);
                impacts += 1;
            }
        }
        for splash in &mut self.lens_splashes {
            splash.age += dt;
        }
        self.lens_splashes
            .retain(|splash| splash.age < splash.lifetime);
        for drop in &mut self.lens_drops {
            drop.lifetime -= dt;
            drop.y += drop.speed * dt;
            drop.x += (self.time * 0.7 + drop.phase).sin() * dt * 0.16;
        }
        self.lens_drops
            .retain(|drop| drop.lifetime > 0.0 && drop.y < h + 2.0);
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.resize(self.width, self.height);
        canvas.clear();
        if self.width == 0 || self.height == 0 {
            return;
        }
        let width = self.width as usize;
        let height = self.height as usize;
        let cells = canvas.cells_mut();
        let (top, bottom) = self.sky_palette();
        let night = self.night_factor();
        let rain_dark = self.wetness * 0.48;
        for y in 0..height {
            let v = y as f32 / height.max(1) as f32;
            let sky = blend(top, bottom, smoothstep(v));
            let sky = blend(sky, Rgb(44, 55, 71), rain_dark);
            for x in 0..width {
                let veil = prompt_veil(x as f32, y as f32, width as f32, height as f32);
                let c = blend(sky, Rgb(12, 19, 38), veil);
                let i = y * width + x;
                cells[i] = full_cell(c);
            }
        }

        let celestial_visibility = 1.0 - smoothstep((self.wetness - 0.35) / 0.65);
        if night > 0.05 && celestial_visibility > 0.05 {
            self.draw_stars(cells, width, height, night * celestial_visibility);
        }
        self.draw_clouds(cells, width, height);
        self.draw_celestial(cells, width, height, night, celestial_visibility);
        self.draw_branches(cells, width, height);
        self.draw_canopy(cells, width, height);
        self.draw_rain(cells, width, height);
        self.draw_petals(cells, width, height);
        self.draw_lens_effects(cells, width, height);
    }
}

impl SakuraTheme {
    fn draw_celestial(
        &self,
        cells: &mut [Cell],
        width: usize,
        height: usize,
        night: f32,
        visibility: f32,
    ) {
        let phase = self.day_phase.rem_euclid(1.0);
        let angle = phase * std::f32::consts::TAU;
        let (window_x, window_y) = window_center(width as f32, height as f32, self.time);
        let cx = (window_x + angle.cos() * width as f32 * 0.055)
            .clamp(width as f32 * 0.32, width as f32 * 0.55);
        let cy = (window_y + angle.sin() * height as f32 * 0.045)
            .clamp(height as f32 * 0.12, height as f32 * 0.32);
        let radius = (width.min(height) as f32 / 12.0).clamp(2.5, 3.5);
        let sun_visible = (1.0 - night).clamp(0.0, 1.0) * visibility;
        if sun_visible > 0.05 {
            draw_halo(
                cells,
                width,
                height,
                cx,
                cy,
                radius + 4.0,
                Rgb(247, 215, 116),
                0.35 * sun_visible,
                self.time,
            );
            let core = blend(Rgb(247, 215, 116), Rgb(255, 243, 196), 0.85);
            draw_filled_disc(
                cells,
                width,
                height,
                cx,
                cy,
                radius,
                core,
                sun_visible,
                self.time,
            );
        }
        let moon_visible = night * visibility;
        if moon_visible > 0.05 {
            let moon_radius = (width.min(height) as f32 / 14.0).clamp(2.0, 3.0);
            draw_halo(
                cells,
                width,
                height,
                cx,
                cy,
                moon_radius + 3.5,
                Rgb(216, 226, 246),
                0.25 * moon_visible,
                self.time,
            );
            draw_filled_disc(
                cells,
                width,
                height,
                cx,
                cy,
                moon_radius,
                Rgb(238, 242, 250),
                moon_visible,
                self.time,
            );
            if self.moon_phase < 0.5 {
                draw_filled_disc(
                    cells,
                    width,
                    height,
                    cx + moon_radius * 0.48,
                    cy - moon_radius * 0.08,
                    moon_radius * 0.78,
                    Rgb(26, 36, 64),
                    moon_visible,
                    self.time,
                );
            }
        }
    }

    fn draw_stars(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        for star in &self.stars {
            let twinkle =
                (0.82 + 0.18 * (self.time * star.speed + star.phase).sin()).clamp(0.0, 1.0);
            let alpha = night * twinkle;
            let x = (star.x * width as f32) as i32;
            let y = (star.y * height as f32) as i32;
            if alpha > 0.05
                && window_distance(x as f32, y as f32, width as f32, height as f32, self.time)
                    < 0.92
            {
                put_blended_cell(
                    cells,
                    width,
                    height,
                    x,
                    y,
                    star.glyph,
                    Rgb(223, 232, 255),
                    alpha,
                );
            }
        }
    }

    fn draw_clouds(&self, cells: &mut [Cell], width: usize, height: usize) {
        let night = self.night_factor();
        let evening = self.day_phase > 0.30 && self.day_phase < 0.63;
        for cloud in &self.clouds {
            let cx = cloud.x * width as f32;
            let cy = cloud.y * height as f32;
            let rx = cloud.rx * width as f32;
            let ry = cloud.ry * height as f32;
            let lobe_count = 5 + cloud.seed as usize % 5;
            let (light, shadow) = if evening {
                (Rgb(246, 193, 168), Rgb(201, 138, 168))
            } else {
                (Rgb(255, 255, 255), Rgb(185, 207, 226))
            };
            let light = blend(light, Rgb(42, 58, 86), night);
            let shadow = blend(shadow, Rgb(26, 39, 64), night);
            let rain_cloud = if night > 0.5 {
                Rgb(35, 47, 66)
            } else {
                Rgb(90, 107, 125)
            };
            for lobe in 0..lobe_count {
                let seed = cloud.seed as u64 ^ (lobe as u64).wrapping_mul(0x9e37_79b9);
                let lateral = (lobe as f32 / (lobe_count - 1) as f32) * 1.25 - 0.625;
                let offset_x = (hash01(seed, lobe as i32, 0) - 0.5) * 0.20;
                let offset_y = if lobe == 0 || lobe + 1 == lobe_count {
                    0.08 + hash01(seed, 0, lobe as i32) * 0.10
                } else {
                    -0.12 - hash01(seed, 1, lobe as i32) * 0.22
                };
                let lobe_cx = cx + (lateral + offset_x) * rx;
                let lobe_cy = cy + offset_y * ry;
                let lobe_rx = rx
                    * if lobe == 0 || lobe + 1 == lobe_count {
                        0.42
                    } else {
                        0.34
                    };
                let lobe_ry = ry
                    * if lobe == 0 || lobe + 1 == lobe_count {
                        0.62
                    } else {
                        0.78
                    };
                let left = (lobe_cx - lobe_rx - 1.0).floor() as i32;
                let right = (lobe_cx + lobe_rx + 1.0).ceil() as i32;
                let top = (lobe_cy - lobe_ry - 1.0).floor() as i32;
                let bottom = (lobe_cy + lobe_ry + 1.0).ceil() as i32;
                for y in top..=bottom {
                    for x in left..=right {
                        let nx = (x as f32 - lobe_cx) / lobe_rx.max(1.0);
                        let ny = (y as f32 - lobe_cy) / lobe_ry.max(1.0);
                        let noise =
                            value_noise(self.noise_seed ^ seed, x as f32 / 3.0, y as f32 / 3.0);
                        let distance = nx * nx + ny * ny + (noise - 0.5) * 0.10;
                        let alpha = smoothstep((1.0 - distance) * 4.0) * 0.68;
                        if alpha <= 0.02 {
                            continue;
                        }
                        let vertical = ((y as f32 - top as f32) / (bottom - top).max(1) as f32)
                            .clamp(0.0, 1.0);
                        let mut color = blend(shadow, light, 1.0 - vertical * 0.72);
                        color = blend(color, rain_cloud, self.wetness * 0.65);
                        if x < (width as f32 * 0.45) as i32 && y < (height as f32 * 0.25) as i32 {
                            continue;
                        }
                        put_blended_subpixel(cells, width, height, x, y, color, alpha);
                    }
                }
            }
        }
    }

    fn draw_branches(&self, cells: &mut [Cell], width: usize, height: usize) {
        let night = self.night_factor();
        let light = blend(Rgb(90, 64, 56), Rgb(58, 44, 51), night);
        let middle = blend(Rgb(61, 43, 43), Rgb(42, 32, 38), night);
        let shadow = blend(Rgb(42, 30, 34), Rgb(23, 18, 24), night);
        let wind = self.wind();
        for branch in &self.branches {
            let sway = wind * (1.0 - branch.depth) * 0.38;
            draw_thick_branch(
                cells,
                width,
                height,
                (branch.start.0 + sway, branch.start.1),
                (branch.end.0 + sway * 1.8, branch.end.1),
                branch.width,
                light,
                middle,
                shadow,
                self.time,
            );
        }
    }

    fn draw_canopy(&self, cells: &mut [Cell], width: usize, height: usize) {
        let night = self.night_factor();
        let wind = self.wind();
        let roof_rows = height * 2 / 5;
        for y in 0..height {
            for x in 0..width {
                let x_f = x as f32;
                let y_f = y as f32;
                let in_prompt = x_f < width as f32 * 0.50 && y_f < height as f32 * 0.28;
                let window = window_distance(x_f, y_f, width as f32, height as f32, self.time);
                if in_prompt
                    || y >= roof_rows
                    || window < 1.0
                    || canopy_edge_open(self.noise_seed, x, y, width, height)
                {
                    continue;
                }

                let noise_top = value_noise(
                    self.noise_seed ^ 0xbb67_ae85,
                    (x_f - wind * 0.18) / 3.5,
                    y_f / 2.6,
                );
                let noise_bottom = value_noise(
                    self.noise_seed ^ 0x3c6e_f372,
                    (x_f - wind * 0.18) / 3.5,
                    (y_f + 0.5) / 2.6,
                );
                let depth = (0.38 + 0.22 * (y_f / height as f32)).clamp(0.35, 0.62);
                let alpha_top = (0.58 + noise_top * 0.20).clamp(0.0, 0.82);
                let alpha_bottom = (0.58 + noise_bottom * 0.20).clamp(0.0, 0.82);
                let top = blossom_color(noise_top, depth, night, self.day_phase);
                let bottom = blossom_color(noise_bottom, depth, night, self.day_phase);
                let cell = &mut cells[y * width + x];
                let top = blend(cell.fg, top, alpha_top);
                let bottom = blend(cell.bg, bottom, alpha_bottom);
                cell.ch = '▀';
                cell.fg = top;
                cell.bg = bottom;
                cell.ambient_fg = top;
                cell.ambient_bg = bottom;
            }
        }

        for cluster in &self.clusters {
            let sway = (wind * (0.2 + cluster.depth * 0.95)).clamp(-4.0, 4.0);
            let cx = cluster.x + sway;
            let cy = cluster.y;
            let rx = cluster.rx;
            let ry = cluster.ry;
            let left = (cx - rx - 1.0).floor() as i32;
            let right = (cx + rx + 1.0).ceil() as i32;
            let top = (cy - ry - 1.0).floor() as i32;
            let bottom = (cy + ry + 1.0).ceil() as i32;
            for y in top..=bottom {
                for x in left..=right {
                    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                        continue;
                    }
                    let dx = (x as f32 - cx) / rx.max(1.0);
                    let dy = (y as f32 - cy) / ry.max(1.0);
                    let d = dx * dx + dy * dy;
                    let window =
                        window_distance(x as f32, y as f32, width as f32, height as f32, self.time);
                    let in_prompt =
                        x < (width as f32 * 0.50) as i32 && y < (height as f32 * 0.28) as i32;
                    if window < 1.0
                        || d >= 1.0
                        || (in_prompt && cluster.depth > 0.2)
                        || (y as usize >= roof_rows
                            && cluster.depth < 0.6
                            && !(in_prompt && cluster.depth <= 0.2))
                        || y as usize + 1 == roof_rows
                            && (x < (width as f32 * 0.10) as i32
                                || x >= (width as f32 * 0.94) as i32
                                || (x as usize) >= width * 54 / 100
                                    && (x as usize) < width * 68 / 100)
                        || cluster.depth < 0.6
                            && canopy_edge_open(
                                self.noise_seed,
                                x as usize,
                                y as usize,
                                width,
                                height,
                            )
                    {
                        continue;
                    }
                    let coverage = smoothstep((window - 1.0) / 0.25);
                    let falloff = smoothstep((1.0 - d) * 3.0);
                    let noise_top = value_noise(self.noise_seed, x as f32 / 4.0, y as f32 / 4.0);
                    let noise_bottom = value_noise(
                        self.noise_seed ^ 0x9e37_79b9,
                        x as f32 / 4.0,
                        (y as f32 + 0.5) / 4.0,
                    );
                    let detail_top = value_noise(
                        self.noise_seed ^ 0xbf58_476d,
                        x as f32 / 2.0,
                        y as f32 / 2.0,
                    );
                    let detail_bottom = value_noise(
                        self.noise_seed ^ 0x94d0_49bb,
                        x as f32 / 2.0,
                        (y as f32 + 0.5) / 2.0,
                    );
                    let top_noise = noise_top * 0.72 + detail_top * 0.28;
                    let bottom_noise = noise_bottom * 0.72 + detail_bottom * 0.28;
                    let fog = if cluster.depth < 0.3 { 0.45 } else { 0.0 };
                    let cell = &mut cells[y as usize * width + x as usize];
                    let bg_top = cell.fg;
                    let bg_bottom = cell.bg;
                    let alpha_top = (falloff * coverage * (0.75 + 0.25 * top_noise) * (1.0 - fog))
                        .clamp(0.0, 0.82);
                    let alpha_bottom =
                        (falloff * coverage * (0.75 + 0.25 * bottom_noise) * (1.0 - fog))
                            .clamp(0.0, 0.82);
                    let top_rose = blossom_color(top_noise, cluster.depth, night, self.day_phase);
                    let bottom_rose =
                        blossom_color(bottom_noise, cluster.depth, night, self.day_phase);
                    let top_color = blend(bg_top, top_rose, alpha_top);
                    let bottom_color = blend(bg_bottom, bottom_rose, alpha_bottom);
                    cell.ch = '▀';
                    cell.fg = top_color;
                    cell.bg = bottom_color;
                    cell.ambient_fg = top_color;
                    cell.ambient_bg = bottom_color;
                }
            }
        }
    }

    fn draw_rain(&self, cells: &mut [Cell], width: usize, height: usize) {
        if self.wetness < 0.10 {
            return;
        }
        let count = (self.raindrops.len() as f32 * self.wetness).clamp(220.0, 420.0) as usize;
        let wind = self.wind();
        let glyph = if wind > 0.8 {
            '╲'
        } else if wind < -0.8 {
            '╱'
        } else {
            '│'
        };
        for drop in self.raindrops.iter().take(count.min(self.raindrops.len())) {
            let x = drop.x as i32;
            let y = drop.y as i32;
            let alpha = drop.alpha * self.wetness;
            put_blended_cell(cells, width, height, x, y, glyph, Rgb(168, 196, 220), alpha);
            if drop.length > 2.1 {
                put_blended_cell(
                    cells,
                    width,
                    height,
                    x - wind.signum() as i32,
                    y - 1,
                    glyph,
                    Rgb(168, 196, 220),
                    alpha,
                );
            }
            if drop.length > 3.0 {
                put_blended_cell(
                    cells,
                    width,
                    height,
                    x - wind.signum() as i32 * 2,
                    y - 2,
                    '·',
                    Rgb(168, 196, 220),
                    alpha,
                );
            }
        }
    }

    fn draw_petals(&self, cells: &mut [Cell], width: usize, height: usize) {
        let color = self.petal_color();
        let wind_rotation = (self.wind() * 0.16).clamp(-0.7, 0.7);
        for petal in &self.petals {
            let scale = 1.0 / (petal.z * 0.92 + 0.08);
            let w = if petal.z > 0.62 {
                1
            } else if petal.z > 0.30 {
                4
            } else if petal.z > 0.14 {
                6
            } else {
                9
            };
            let h = if petal.z > 0.62 {
                1
            } else if petal.z > 0.30 {
                2
            } else if petal.z > 0.14 {
                4
            } else {
                5
            };
            let cx = petal.x.round() as i32;
            let cy = petal.y.round() as i32;
            let rotation = (petal.rotation * 0.15 + wind_rotation).clamp(-0.70, 0.70);
            if petal.z > 0.62 {
                put_cell(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    ['·', '˙', ',', '⠁'][((petal.rotation.abs() * 4.0) as usize) % 4],
                    color,
                );
            } else {
                draw_petal_sprite(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    w,
                    h.max(1),
                    rotation,
                    color,
                    scale > 4.0,
                    (1.0 - petal.z * 0.15).clamp(0.65, 1.0),
                );
            }
        }
        for petal in &self.stuck {
            let x = petal.x.round() as i32;
            let y = petal.y.round() as i32;
            let fade = (petal.lifetime / 2.0).clamp(0.0, 1.0);
            draw_petal_sprite(
                cells,
                width,
                height,
                x,
                y,
                if width < 100 { 7 } else { 9 },
                if width < 100 { 4 } else { 5 },
                (petal.rotation * 0.15 + wind_rotation).clamp(-0.70, 0.70),
                color,
                true,
                fade,
            );
        }
    }

    fn draw_lens_effects(&self, cells: &mut [Cell], width: usize, height: usize) {
        for splash in &self.lens_splashes {
            let progress = (splash.age / splash.lifetime).clamp(0.0, 1.0);
            let fade = (1.0 - smoothstep((progress - 0.68) / 0.32)).max(0.18);
            let scale = (splash.radius / 3.0).clamp(0.85, 1.2);
            let radius_x = (1.5 + progress * 2.0) * scale;
            let radius_y = (1.0 + progress) * scale;
            let extent_x = radius_x.ceil() as i32;
            let extent_y = radius_y.ceil() as i32;
            for dy in -extent_y..=extent_y {
                for dx in -extent_x..=extent_x {
                    let radial =
                        ((dx as f32 / radius_x).powi(2) + (dy as f32 / radius_y).powi(2)).sqrt();
                    if (radial - 1.0).abs() > 0.16 {
                        continue;
                    }
                    let x = splash.x.round() as i32 + dx;
                    let y = splash.y.round() as i32 + dy;
                    put_contrast_subpixel(
                        cells,
                        width,
                        height,
                        x,
                        y,
                        22,
                        (0.86 * fade).clamp(0.42, 0.86),
                    );
                }
            }

            let center_alpha = (0.94 * (1.0 - progress * 0.48) * fade).clamp(0.48, 0.94);
            for dy in -1..=0 {
                for dx in -1..=0 {
                    put_contrast_subpixel(
                        cells,
                        width,
                        height,
                        splash.x.round() as i32 + dx,
                        splash.y.round() as i32 + dy,
                        38,
                        center_alpha,
                    );
                }
            }
            put_contrast_subpixel(
                cells,
                width,
                height,
                splash.x.round() as i32 - 1,
                splash.y.round() as i32 - 1,
                42,
                center_alpha,
            );

            for satellite in 0..splash.satellites {
                let seed = splash.seed as u64;
                let angle = (satellite as f32 / splash.satellites as f32) * std::f32::consts::TAU
                    + hash01(seed, satellite as i32, 0) * 0.7;
                let distance = 1.25 + hash01(seed, 0, satellite as i32) * 1.25;
                let x = splash.x + angle.cos() * distance * 1.5;
                let y = splash.y + angle.sin() * distance * 0.85;
                put_contrast_cell(
                    cells,
                    width,
                    height,
                    x.round() as i32,
                    y.round() as i32,
                    22,
                    (0.84 * fade).clamp(0.38, 0.84),
                );
            }
        }
        for drop in &self.lens_drops {
            let opacity = (drop.lifetime / drop.duration).clamp(0.0, 1.0);
            let trail_steps = drop.trail.ceil() as i32;
            for step in 1..=trail_steps {
                let fraction = step as f32 / (trail_steps + 1) as f32;
                let drift = (self.time * 0.7 + drop.phase).sin() * step as f32 * 0.15;
                put_contrast_subpixel(
                    cells,
                    width,
                    height,
                    (drop.x - drift).round() as i32,
                    (drop.y - step as f32).round() as i32,
                    13,
                    (opacity * (1.0 - fraction * 0.55) * 0.78).clamp(0.30, 0.78),
                );
            }
            let cx = drop.x.round() as i32;
            let cy = drop.y.round() as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = dx as f32 / 1.2;
                    let ny = (dy as f32 - 0.1) / 1.5;
                    if nx * nx + ny * ny <= 1.0 {
                        put_contrast_subpixel(
                            cells,
                            width,
                            height,
                            cx + dx,
                            cy + dy,
                            25,
                            (opacity * 0.88).clamp(0.40, 0.88),
                        );
                    }
                }
            }
            put_contrast_subpixel(
                cells,
                width,
                height,
                cx - 1,
                cy - 1,
                34,
                (opacity * 0.9).clamp(0.45, 0.9),
            );
        }
    }
}

fn cycle_palette(index: usize) -> (Rgb, Rgb) {
    match index % 4 {
        0 => (MORNING_TOP, MORNING_BOTTOM),
        1 => (DAY_TOP, DAY_BOTTOM),
        2 => (EVENING_TOP, EVENING_BOTTOM),
        _ => (NIGHT_TOP, NIGHT_BOTTOM),
    }
}

fn night_amount(phase: f32) -> f32 {
    let around = 1.0 - (phase - 0.82).abs() / 0.18;
    smoothstep(around).clamp(0.0, 1.0)
}

fn evening_warmth(phase: f32) -> f32 {
    let distance = ((phase - 0.5).abs() / 0.16).clamp(0.0, 1.0);
    1.0 - smoothstep(distance)
}

fn blossom_color(noise: f32, depth: f32, night: f32, phase: f32) -> Rgb {
    let (day, dark) = if noise > 0.997 {
        (Rgb(232, 182, 76), Rgb(185, 138, 160))
    } else if noise > 0.92 && depth > 0.72 {
        (Rgb(251, 220, 230), Rgb(185, 138, 160))
    } else if noise > 0.64 {
        (Rgb(239, 174, 196), Rgb(138, 90, 116))
    } else if noise > 0.32 {
        (Rgb(196, 123, 151), Rgb(93, 58, 82))
    } else {
        (Rgb(122, 68, 89), Rgb(51, 34, 47))
    };
    let warm = blend(day, Rgb(217, 138, 122), evening_warmth(phase));
    let night_color = blend(warm, dark, night);
    let fog = if depth < 0.3 { 0.45 } else { 0.0 };
    blend(night_color, Rgb(168, 132, 158), fog)
}

fn window_center(width: f32, height: f32, time: f32) -> (f32, f32) {
    (
        width * 0.40 + (time * 0.037).sin() * 3.0,
        height * 0.20 + (time * 0.029).sin() * 0.8,
    )
}

fn window_distance(x: f32, y: f32, width: f32, height: f32, time: f32) -> f32 {
    let (cx, cy) = window_center(width, height, time);
    let dx = (x - cx) / (width * 0.26).max(1.0);
    let dy = (y - cy) / (height * 0.18).max(1.0);
    (dx * dx + dy * dy).sqrt()
}

fn canopy_edge_open(seed: u64, x: usize, y: usize, width: usize, height: usize) -> bool {
    let roof_rows = height * 2 / 5;
    let edge_density = if width < 100 { 1.0 } else { 0.90 };
    y + 1 == roof_rows
        && (x < width * 15 / 100
            || x >= width * 92 / 100
            || x >= width * 54 / 100 && x < width * 68 / 100
            || (x as u64 + seed) % 7 == 0
            || (x < width * 27 / 100 || x >= width * 55 / 100)
                && hash01(seed, x as i32, y as i32) < edge_density)
}

fn prompt_veil(x: f32, y: f32, width: f32, height: f32) -> f32 {
    let nx = x / width;
    let ny = y / height;
    let fx = smoothstep((0.50 - nx) / 0.15);
    let fy = smoothstep((0.31 - ny) / 0.14);
    0.34 * fx * fy
}

fn smoothstep(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t
}

fn value_noise(seed: u64, x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smoothstep(x - ix as f32);
    let fy = smoothstep(y - iy as f32);
    let top = lerp(hash01(seed, ix, iy), hash01(seed, ix + 1, iy), fx);
    let bottom = lerp(hash01(seed, ix, iy + 1), hash01(seed, ix + 1, iy + 1), fx);
    lerp(top, bottom, fy)
}

fn blend(background: Rgb, foreground: Rgb, alpha: f32) -> Rgb {
    let t = alpha.clamp(0.0, 1.0);
    Rgb(
        lerp(background.0 as f32, foreground.0 as f32, t) as u8,
        lerp(background.1 as f32, foreground.1 as f32, t) as u8,
        lerp(background.2 as f32, foreground.2 as f32, t) as u8,
    )
}

fn color_luminance(color: Rgb) -> f32 {
    0.2126 * color.0 as f32 + 0.7152 * color.1 as f32 + 0.0722 * color.2 as f32
}

fn contrast_water_tint(background: Rgb, minimum_delta: u8, alpha: f32) -> Rgb {
    let bright = Rgb(224, 239, 250);
    let dark = Rgb(30, 46, 66);
    let luminance = color_luminance(background);
    let bright_room = (color_luminance(bright) - luminance).abs();
    let dark_room = (luminance - color_luminance(dark)).abs();
    let endpoint = if bright_room >= dark_room {
        bright
    } else {
        dark
    };
    let room = bright_room.max(dark_room);
    let required = (minimum_delta as f32 + 5.0) / alpha.max(0.05);
    blend(
        background,
        endpoint,
        (required / room.max(1.0)).clamp(0.0, 1.0),
    )
}

fn put_contrast_subpixel(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    minimum_delta: u8,
    alpha: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    let alpha = alpha.clamp(0.05, 1.0);
    let tint = contrast_water_tint(cell.fg, minimum_delta, alpha);
    let fg = blend(cell.fg, tint, alpha);
    let tint_bg = contrast_water_tint(cell.bg, minimum_delta, alpha);
    let bg = blend(cell.bg, tint_bg, alpha);
    cell.ch = '▀';
    cell.fg = fg;
    cell.bg = bg;
    cell.ambient_fg = fg;
    cell.ambient_bg = bg;
}

fn put_contrast_cell(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    minimum_delta: u8,
    alpha: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    let alpha = alpha.clamp(0.05, 1.0);
    let tint = contrast_water_tint(cell.fg, minimum_delta, alpha);
    cell.ch = '⠁';
    cell.fg = blend(cell.fg, tint, alpha);
    cell.ambient_fg = cell.fg;
}

fn full_cell(color: Rgb) -> Cell {
    Cell {
        ch: '▀',
        fg: color,
        bg: color,
        ambient_fg: color,
        ambient_bg: color,
        ..Cell::default()
    }
}

fn put_full_subpixel(cells: &mut [Cell], width: usize, height: usize, x: i32, y: i32, color: Rgb) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = '▀';
    cell.fg = color;
    cell.bg = color;
    cell.ambient_fg = color;
    cell.ambient_bg = color;
}

fn put_cell(cells: &mut [Cell], width: usize, height: usize, x: i32, y: i32, ch: char, color: Rgb) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = ch;
    cell.fg = color;
    cell.ambient_fg = color;
}

#[allow(clippy::too_many_arguments)]
fn put_blended_cell(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    ch: char,
    color: Rgb,
    alpha: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = ch;
    cell.fg = blend(cell.fg, color, alpha);
    cell.ambient_fg = cell.fg;
}

fn put_blended_subpixel(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    color: Rgb,
    alpha: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = '▀';
    cell.fg = blend(cell.fg, color, alpha);
    cell.bg = blend(cell.bg, color, alpha);
    cell.ambient_fg = cell.fg;
    cell.ambient_bg = cell.bg;
}

#[allow(clippy::too_many_arguments)]
fn draw_filled_disc(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    color: Rgb,
    alpha: f32,
    time: f32,
) {
    let yr = radius.ceil() as i32;
    let xr = (radius * 2.0).ceil() as i32;
    for dy in -yr..=yr {
        for dx in -xr..=xr {
            let nx = (dx as f32 * 0.5) / radius.max(0.1);
            let ny = dy as f32 / radius.max(0.1);
            if nx * nx + ny * ny <= 1.0 {
                let x = cx.round() as i32 + dx;
                let y = cy.round() as i32 + dy;
                if window_distance(x as f32, y as f32, width as f32, height as f32, time) <= 1.0 {
                    put_blended_subpixel(cells, width, height, x, y, color, alpha);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_halo(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    color: Rgb,
    max_alpha: f32,
    time: f32,
) {
    let yr = radius.ceil() as i32;
    let xr = (radius * 2.0).ceil() as i32;
    for dy in -yr..=yr {
        for dx in -xr..=xr {
            let radial = ((dx as f32 * 0.5).powi(2) + (dy as f32).powi(2)).sqrt();
            if radial > radius {
                continue;
            }
            let x = cx.round() as i32 + dx;
            let y = cy.round() as i32 + dy;
            if window_distance(x as f32, y as f32, width as f32, height as f32, time) > 1.0 {
                continue;
            }
            let alpha = max_alpha * (1.0 - radial / radius.max(0.1));
            put_blended_subpixel(cells, width, height, x, y, color, alpha);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_thick_branch(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    start: (f32, f32),
    end: (f32, f32),
    thickness: f32,
    light: Rgb,
    middle: Rgb,
    shadow: Rgb,
    time: f32,
) {
    let steps = ((end.0 - start.0).abs().max((end.1 - start.1).abs()) * 1.5).ceil() as i32;
    for step in 0..=steps.max(1) {
        let t = step as f32 / steps.max(1) as f32;
        let x = lerp(start.0, end.0, t).round() as i32;
        let y = lerp(start.1, end.1, t).round() as i32;
        let diameter = thickness * (1.0 - t * 0.62);
        let radius = (diameter * 0.5).max(0.5);
        let extent = radius.ceil() as i32;
        for dy in -extent..=extent {
            for dx in -extent..=extent {
                if (dx * dx + dy * dy) as f32 <= radius * radius {
                    if window_distance(
                        (x + dx) as f32,
                        (y + dy) as f32,
                        width as f32,
                        height as f32,
                        time,
                    ) < 1.0
                    {
                        continue;
                    }
                    let base_color = if dx < 0 {
                        light
                    } else if dx > 0 {
                        shadow
                    } else {
                        middle
                    };
                    let groove = ((x + dx) as f32 * 0.77 + (y + dy) as f32 * 0.38 + t * 1.7)
                        .sin()
                        .abs();
                    let knot = ((x + dx) as f32 * 0.19 + (y + dy) as f32 * 0.43).sin()
                        * ((x + dx) as f32 * 0.31 - (y + dy) as f32 * 0.16).cos();
                    let color = if groove > 0.93 {
                        blend(base_color, shadow, 0.32)
                    } else if knot > 0.92 {
                        blend(base_color, light, 0.24)
                    } else {
                        base_color
                    };
                    let prompt = prompt_veil(
                        (x + dx) as f32,
                        (y + dy) as f32,
                        width as f32,
                        height as f32,
                    );
                    if prompt > 0.01 {
                        put_blended_subpixel(
                            cells,
                            width,
                            height,
                            x + dx,
                            y + dy,
                            color,
                            1.0 - prompt,
                        );
                    } else {
                        put_full_subpixel(cells, width, height, x + dx, y + dy, color);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_petal_sprite(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    cx: i32,
    cy: i32,
    w: i32,
    h: i32,
    rotation: f32,
    color: Rgb,
    large: bool,
    alpha: f32,
) {
    let extent = ((w * w + h * h) as f32).sqrt().ceil() as i32;
    let cos = rotation.cos();
    let sin = rotation.sin();
    let half_w = (w as f32 * 0.5).max(0.5);
    let half_h = (h as f32 * 0.5).max(0.5);
    for dy in -extent..=extent {
        for dx in -extent..=extent {
            let local_x = dx as f32 * cos + dy as f32 * sin;
            let local_y = -dx as f32 * sin + dy as f32 * cos;
            let nx = local_x / half_w;
            let u = ((nx + 1.0) * 0.5).clamp(0.0, 1.0);
            let ny = local_y / half_h;
            let profile = (0.035 + 0.965 * (std::f32::consts::PI * u).sin().max(0.0).powf(0.72))
                * (1.0 - 0.72 * u.powi(6));
            let shape = (ny / profile.max(0.04)).powi(2);
            let notch = u < 0.20 && ny.abs() < (0.20 - u) * 0.34;
            if (-1.0..=1.0).contains(&nx) && shape < 1.0 && !notch {
                let edge = smoothstep((1.0 - shape) * 1.3);
                let mut c = blend(
                    Rgb(253, 238, 242),
                    color,
                    smoothstep(u * 0.86 + edge * 0.14),
                );
                if large && edge > 0.72 {
                    c = blend(c, Rgb(253, 238, 242), 0.62);
                }
                let vein_center = 0.12 * (u - 0.5) + 0.08 * (u - 0.5).powi(2);
                let vein = (ny - vein_center).abs() < 0.055 && u > 0.12 && u < 0.92;
                if vein {
                    c = blend(c, blend(color, Rgb(117, 65, 93), 0.65), 0.72);
                }
                put_blended_subpixel(cells, width, height, cx + dx, cy + dy, c, alpha);
            }
        }
    }
}

fn hash01(seed: u64, x: i32, y: i32) -> f32 {
    let mut value = seed
        ^ (x as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value as u32) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_theme(width: u16, height: u16, seed: u64) -> SakuraTheme {
        SakuraTheme::with_rng(width, height, StdRng::seed_from_u64(seed))
    }

    fn canopy_mask(theme: &SakuraTheme, width: usize, height: usize, sky: Rgb) -> Vec<bool> {
        let mut canvas = Canvas::new(width as u16, height as u16);
        canvas.cells_mut().fill(full_cell(sky));
        theme.draw_canopy(canvas.cells_mut(), width, height);
        canvas
            .cells_mut()
            .iter()
            .map(|cell| cell.fg != sky || cell.bg != sky)
            .collect()
    }

    #[test]
    fn resize_extremes_and_small_sizes_do_not_panic() {
        let mut theme = test_theme(80, 24, 7);
        let mut canvas = Canvas::new(80, 24);
        for (width, height) in [(20, 10), (80, 24), (120, 36), (200, 50)] {
            theme.resize(width, height);
            theme.update(0.033, 0.0);
            theme.render(&mut canvas);
            assert_eq!((canvas.width, canvas.height), (width, height));
            assert_eq!(canvas.cells_mut().len(), width as usize * height as usize);
        }
        theme.resize(0, 0);
        theme.render(&mut canvas);
        assert_eq!((canvas.width, canvas.height), (0, 0));
    }

    #[test]
    fn seeds_change_phase_and_geometry() {
        let first = test_theme(120, 36, 10);
        let second = test_theme(120, 36, 11);
        assert_ne!(first.day_phase, second.day_phase);
        assert_ne!(first.day_duration, second.day_duration);
        assert_ne!(first.branches[2].end, second.branches[2].end);
        assert_ne!(first.clusters[0].x, second.clusters[0].x);
    }

    #[test]
    fn forced_day_has_no_stars_and_forced_night_has_only_clear_stars() {
        let mut theme = test_theme(120, 36, 13);
        theme.day_phase = 0.25;
        let mut canvas = Canvas::new(120, 36);
        theme.draw_stars(canvas.cells_mut(), 120, 36, 0.0);
        assert!(canvas.cells_mut().iter().all(|cell| {
            cell.ch != '·' && cell.ch != '˙' && cell.ch != '⠁' && cell.ch != '✦'
        }));

        theme.day_phase = 0.82;
        canvas.clear();
        theme.draw_stars(canvas.cells_mut(), 120, 36, theme.night_factor());
        let clear = |color: Rgb| color.0 >= 120 && color.1 >= 120 && color.2 >= 120;
        assert!(canvas
            .cells_mut()
            .iter()
            .all(|cell| { !matches!(cell.ch, '·' | '˙' | '⠁' | '✦') || clear(cell.fg) }));
    }

    #[test]
    fn halo_blends_without_reducing_background_luminance() {
        let background = Rgb(80, 100, 150);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        draw_halo(
            canvas.cells_mut(),
            120,
            36,
            48.0,
            7.0,
            8.0,
            Rgb(255, 225, 140),
            0.35,
            0.0,
        );
        let luminance = |color: Rgb| {
            0.2126 * color.0 as f32 + 0.7152 * color.1 as f32 + 0.0722 * color.2 as f32
        };
        assert!(canvas
            .cells_mut()
            .iter()
            .all(|cell| luminance(cell.fg) >= luminance(background)));
    }

    #[test]
    fn full_rain_hides_celestial_bodies_and_stars() {
        let mut theme = test_theme(120, 36, 71);
        theme.day_phase = 0.82;
        theme.wetness = 1.0;
        let background = Rgb(44, 55, 71);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        let visibility = 1.0 - smoothstep((theme.wetness - 0.35) / 0.65);
        theme.draw_stars(
            canvas.cells_mut(),
            120,
            36,
            theme.night_factor() * visibility,
        );
        theme.draw_celestial(
            canvas.cells_mut(),
            120,
            36,
            theme.night_factor(),
            visibility,
        );
        assert!(canvas
            .cells_mut()
            .iter()
            .all(|cell| cell.fg == background && cell.bg == background));
    }

    #[test]
    fn crescent_moon_has_a_lit_limb_and_shadow_inside_the_sky_window() {
        let mut theme = test_theme(120, 36, 73);
        theme.day_phase = 0.82;
        theme.moon_phase = 0.2;
        let (cx, cy) = window_center(120.0, 36.0, theme.time);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(Rgb(7, 13, 31)));
        theme.draw_celestial(canvas.cells_mut(), 120, 36, 1.0, 1.0);
        let moon_pixels = canvas
            .cells_mut()
            .iter()
            .filter(|cell| cell.fg.0 > 190 && cell.fg.1 > 190 && cell.fg.2 > 190);
        assert!(moon_pixels.count() > 0);
        let shadow_found = (cy.floor() as i32 - 4..=cy.ceil() as i32 + 4).any(|y| {
            (cx.floor() as i32 - 8..=cx.ceil() as i32 + 8)
                .any(|x| canvas.cell(x as u16, y as u16).fg == Rgb(26, 36, 64))
        });
        assert!(shadow_found, "the crescent shadow should be visible");
    }

    #[test]
    fn gust_tilts_petals_and_sways_near_blossoms() {
        let mut theme = test_theme(120, 36, 79);
        theme.wind_direction = 1.0;
        theme.wind_time = 0.0;
        theme.gust_strength = 1.0;
        let wind = theme.wind();
        let petal_tilt = (wind * 0.16).clamp(-0.70, 0.70).abs();
        let canopy_sway = (wind * (0.2 + 0.9 * 0.95)).clamp(-4.0, 4.0).abs();
        assert!((25.0_f32.to_radians()..=40.0_f32.to_radians()).contains(&petal_tilt));
        assert!((2.0..=4.0).contains(&canopy_sway));
    }

    #[test]
    fn giant_petal_width_and_scale_growth() {
        let birth_scale = 1.0 / (0.95 * 0.92 + 0.08);
        let screen_scale = 1.0 / (0.0 * 0.92 + 0.08);
        assert!(screen_scale / birth_scale >= 8.0);
        let mut canvas = Canvas::new(120, 36);
        let sprite_background = Rgb(30, 40, 50);
        canvas.cells_mut().fill(full_cell(sprite_background));
        draw_petal_sprite(
            canvas.cells_mut(),
            120,
            36,
            60,
            18,
            9,
            5,
            15.0_f32.to_radians(),
            Rgb(239, 174, 196),
            true,
            1.0,
        );
        let occupied = |x: usize, y: usize| canvas.cell(x as u16, y as u16).fg != sprite_background;
        let xs: Vec<_> = (0..120)
            .filter(|x| (0..36).any(|y| occupied(*x, y)))
            .collect();
        let ys: Vec<_> = (0..36)
            .filter(|y| (0..120).any(|x| occupied(x, *y)))
            .collect();
        assert!(!xs.is_empty() && !ys.is_empty());
        assert!(xs.windows(2).all(|pair| pair[1] == pair[0] + 1));
        assert!(ys.windows(2).all(|pair| pair[1] == pair[0] + 1));
        let bounding_width = canvas.cells_mut()[18 * 120..19 * 120]
            .iter()
            .filter(|cell| cell.fg.0 > 150)
            .count();
        assert!(bounding_width >= 7);
    }

    #[test]
    fn stuck_limit_excludes_prompt_and_gusts_detach() {
        let mut theme = test_theme(120, 36, 23);
        theme.stuck.clear();
        theme.try_stick(10.0, 5.0);
        assert!(theme.stuck.is_empty());
        theme.try_stick(100.0, 20.0);
        assert!(theme.stuck.len() <= theme.stuck_limit());
        let before = theme.stuck.len();
        theme.detach_stuck(1.0);
        assert!(theme.stuck.is_empty());
        assert!(theme.petals.len() >= before);
    }

    #[test]
    fn detached_petals_cannot_restick_during_the_six_second_cooldown() {
        let mut theme = test_theme(120, 36, 101);
        theme.petals.clear();
        theme.stuck.clear();
        theme.stuck.push(StuckPetal {
            x: 100.0,
            y: 20.0,
            lifetime: 10.0,
            exit: 0,
            phase: 0.0,
            rotation: 0.0,
        });
        theme.detach_stuck(1.0);
        assert_eq!(theme.petals.len(), 1);
        assert_eq!(theme.petals[0].stick_cooldown, 6.0);
        for _ in 0..23 {
            theme.update(0.25, 0.0);
        }
        assert!(theme.stuck.is_empty());
        assert!(theme.petals[0].stick_cooldown > 0.0);
        theme.petals[0].z = -0.01;
        theme.update(0.0, 0.0);
        assert!(theme.stuck.is_empty());
    }

    #[test]
    fn lens_impacts_stay_within_randomized_limits_and_avoid_the_prompt() {
        let mut theme = test_theme(120, 36, 29);
        assert!((6..=14).contains(&theme.lens_splash_limit));
        assert!((4..=8).contains(&theme.lens_drop_limit));
        let mut outside_prompt = 0;
        for _ in 0..400 {
            let (x, y) = theme.lens_impact_position();
            assert!((0.0..120.0).contains(&x));
            assert!((0.0..36.0).contains(&y));
            if x >= 54.0 || y >= 9.0 {
                outside_prompt += 1;
            }
        }
        assert!(outside_prompt >= 360);
        theme.wetness = 1.0;
        theme.rain_target = 1.0;
        theme.weather_timer = 1000.0;
        for _ in 0..80 {
            theme.update(0.25, 0.0);
        }
        assert!(!theme.lens_splashes.is_empty());
        assert!(theme.lens_splashes.len() >= 6);
        assert!(theme.lens_splashes.len() <= theme.lens_splash_limit);
        assert!(theme
            .lens_splashes
            .iter()
            .all(|splash| (0.8..1.8).contains(&splash.lifetime)
                && (4..=8).contains(&splash.satellites)));
        assert!(!theme.lens_drops.is_empty());
        assert!(theme.lens_drops.len() >= 4);
        assert!(theme.lens_drops.len() <= theme.lens_drop_limit);
        assert!(theme
            .lens_drops
            .iter()
            .all(|drop| (3.0..=8.0).contains(&drop.trail)));
        let prompt_safe_splashes = theme
            .lens_splashes
            .iter()
            .filter(|splash| splash.x >= 54.0 || splash.y >= 9.0)
            .count();
        assert!(prompt_safe_splashes * 5 >= theme.lens_splashes.len() * 4);
        let prompt_safe_drops = theme
            .lens_drops
            .iter()
            .filter(|drop| drop.x >= 54.0 || drop.y >= 9.0)
            .count();
        assert!(prompt_safe_drops * 5 >= theme.lens_drops.len() * 4);
    }

    #[test]
    fn lens_splashes_and_drops_are_translucent_and_not_ground_effects() {
        let mut theme = test_theme(120, 36, 59);
        theme.wetness = 1.0;
        let background = Rgb(74, 144, 196);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        theme.lens_splashes.push(LensSplash {
            x: 60.0,
            y: 16.0,
            age: 0.35,
            radius: 3.0,
            lifetime: 1.2,
            satellites: 4,
            seed: 71,
        });
        theme.lens_drops.push(LensDrop {
            x: 74.0,
            y: 16.0,
            lifetime: 5.0,
            duration: 8.0,
            speed: 1.0,
            trail: 3.0,
            phase: 0.0,
        });
        theme.draw_lens_effects(canvas.cells_mut(), 120, 36);
        let center_delta =
            (color_luminance(canvas.cell(60, 16).fg) - color_luminance(background)).abs();
        let ring_delta =
            (color_luminance(canvas.cell(62, 16).fg) - color_luminance(background)).abs();
        assert!(
            center_delta >= 35.0,
            "splash center contrast was {center_delta}"
        );
        assert!(ring_delta >= 20.0, "splash ring contrast was {ring_delta}");
        let satellite_count = canvas
            .cells_mut()
            .iter()
            .filter(|cell| cell.ch == '⠁')
            .count();
        assert!(satellite_count >= 4);
        assert!(
            canvas.cell(74, 13).fg != background,
            "the lens trail should remain visible"
        );
        assert!(
            (14..=18).any(|y| (73..=75).any(|x| canvas.cell(x, y).fg != background)),
            "the lens droplet should have a visible body"
        );
        assert!(canvas
            .cells_mut()
            .iter()
            .any(|cell| cell.fg != background || cell.bg != background));
        assert!(canvas.cells_mut()[35 * 120..36 * 120]
            .iter()
            .all(|cell| cell.fg == background && cell.bg == background));

        theme.wetness = 0.0;
        theme.rain_target = 0.0;
        theme.weather_timer = 1000.0;
        theme.lens_splashes.clear();
        theme.lens_drops.clear();
        theme.lens_splashes.push(LensSplash {
            x: 60.0,
            y: 16.0,
            age: 0.0,
            radius: 3.0,
            lifetime: 0.8,
            satellites: 3,
            seed: 7,
        });
        theme.lens_drops.push(LensDrop {
            x: 74.0,
            y: 16.0,
            lifetime: 4.0,
            duration: 4.0,
            speed: 1.0,
            trail: 3.0,
            phase: 0.0,
        });
        for _ in 0..20 {
            theme.update(0.25, 0.0);
        }
        assert!(theme.lens_splashes.is_empty());
        assert!(theme.lens_drops.is_empty());
    }

    #[test]
    fn clouds_have_rounded_vertical_volume() {
        let mut theme = test_theme(120, 36, 61);
        theme.day_phase = 0.25;
        theme.clouds.truncate(1);
        theme.clouds[0].x = 0.70;
        theme.clouds[0].y = 0.20;
        theme.clouds[0].rx = 0.10;
        theme.clouds[0].ry = 0.07;
        let background = Rgb(74, 144, 196);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        theme.draw_clouds(canvas.cells_mut(), 120, 36);
        let cloud_rows: Vec<_> = (0..14)
            .filter(|y| {
                canvas.cells_mut()[y * 120..(y + 1) * 120]
                    .iter()
                    .any(|cell| cell.fg != background)
            })
            .collect();
        assert!(
            cloud_rows.len() >= 4,
            "cloud height was {} rows",
            cloud_rows.len()
        );
        assert!(cloud_rows.windows(2).all(|pair| pair[1] == pair[0] + 1));
        let mut cloud_tones: Vec<_> = canvas
            .cells_mut()
            .iter()
            .map(|cell| cell.fg)
            .filter(|color| *color != background)
            .collect();
        cloud_tones.sort_by_key(|color| (color.0, color.1, color.2));
        cloud_tones.dedup();
        assert!(cloud_tones.len() >= 3, "cloud should have multiple tones");

        theme.clouds[0].x = 0.25;
        theme.clouds[0].y = 0.10;
        canvas.cells_mut().fill(full_cell(background));
        theme.draw_clouds(canvas.cells_mut(), 120, 36);
        assert!((0..9).all(|y| {
            canvas.cells_mut()[y * 120..y * 120 + 54]
                .iter()
                .all(|cell| cell.fg == background && cell.bg == background)
        }));
    }

    #[test]
    fn daytime_sun_remains_visible_above_clouds_inside_the_window() {
        let mut theme = test_theme(120, 36, 63);
        theme.day_phase = 0.0;
        let (window_x, window_y) = window_center(120.0, 36.0, theme.time);
        let cx = window_x + 120.0 * 0.055;
        let cy = window_y;
        theme.clouds.truncate(1);
        theme.clouds[0].x = cx / 120.0;
        theme.clouds[0].y = cy / 36.0;
        theme.clouds[0].rx = 0.12;
        theme.clouds[0].ry = 0.09;
        let background = Rgb(74, 144, 196);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        theme.draw_clouds(canvas.cells_mut(), 120, 36);
        theme.draw_celestial(canvas.cells_mut(), 120, 36, 0.0, 1.0);
        let center = canvas.cell(cx.round() as u16, cy.round() as u16);
        assert!(center.fg.0 > 230 && center.fg.1 > 200 && center.fg.2 > 150);
    }

    #[test]
    fn canopy_coverage_preserves_a_sky_window_and_populates_both_corners() {
        for seed in [31, 71, 113] {
            for (width, height, coverage_range, side_minimum) in
                [(120, 36, 0.38..=0.50, 0.30), (80, 24, 0.35..=0.48, 0.30)]
            {
                let mut theme = test_theme(width, height, seed);
                theme.day_phase = 0.25;
                let sky = Rgb(74, 144, 196);
                let mut canvas = Canvas::new(width, height);
                canvas.cells_mut().fill(full_cell(sky));
                theme.draw_canopy(canvas.cells_mut(), width as usize, height as usize);
                let is_pink = |cell: &Cell| cell.fg != sky || cell.bg != sky;
                let top_rows = height as usize * 2 / 5;
                let pink_count = canvas.cells_mut()[..width as usize * top_rows]
                    .iter()
                    .filter(|cell| is_pink(cell))
                    .count();
                let coverage = pink_count as f32 / (width as usize * top_rows) as f32;
                assert!(
                    coverage_range.contains(&coverage),
                    "{width}x{height} canopy coverage was {:.1}%",
                    coverage * 100.0
                );

                let left_side = (0..8.min(height as usize))
                    .flat_map(|y| (0..width as usize / 4).map(move |x| y * width as usize + x))
                    .filter(|index| is_pink(&canvas.cells_mut()[*index]))
                    .count();
                let right_side = (0..8.min(height as usize))
                    .flat_map(|y| {
                        (width as usize * 3 / 4..width as usize)
                            .map(move |x| y * width as usize + x)
                    })
                    .filter(|index| is_pink(&canvas.cells_mut()[*index]))
                    .count();
                let side_area = (8.min(height as usize) * (width as usize / 4)) as f32;
                assert!(
                    left_side as f32 / side_area >= side_minimum,
                    "{width}x{height} left roof coverage {:.1}%",
                    left_side as f32 / side_area * 100.0
                );
                assert!(
                    right_side as f32 / side_area >= side_minimum,
                    "{width}x{height} right roof coverage {:.1}%",
                    right_side as f32 / side_area * 100.0
                );

                let (cx, cy) = window_center(width as f32, height as f32, theme.time);
                let window_width = if width == 120 { 24 } else { 16 };
                let window_height = if width == 120 { 5 } else { 4 };
                for y in
                    cy.floor() as i32 - window_height / 2..=cy.ceil() as i32 + window_height / 2
                {
                    for x in
                        cx.floor() as i32 - window_width / 2..=cx.ceil() as i32 + window_width / 2
                    {
                        assert!(
                            canvas.cell(x as u16, y as u16).fg == sky,
                            "canopy closed window at ({x},{y}) for {width}x{height}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn canopy_is_one_dense_component_without_enclosed_sky_holes() {
        let width = 120usize;
        let height = 36usize;
        let sky = Rgb(74, 144, 196);
        for seed in [31, 71, 113] {
            let theme = test_theme(width as u16, height as u16, seed);
            let canopy = canopy_mask(&theme, width, height, sky);
            let total = canopy.iter().filter(|covered| **covered).count();
            let mut visited = vec![false; canopy.len()];
            let mut largest = 0;
            let mut components = Vec::new();
            for start in 0..canopy.len() {
                if !canopy[start] || visited[start] {
                    continue;
                }
                let mut queue = std::collections::VecDeque::from([start]);
                visited[start] = true;
                let mut size = 0;
                let (mut min_x, mut max_x, mut min_y, mut max_y) = (width, 0, height, 0);
                while let Some(index) = queue.pop_front() {
                    size += 1;
                    let x = index % width;
                    let y = index / width;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                                continue;
                            }
                            let next = ny as usize * width + nx as usize;
                            if canopy[next] && !visited[next] {
                                visited[next] = true;
                                queue.push_back(next);
                            }
                        }
                    }
                }
                largest = largest.max(size);
                components.push((size, min_x, min_y, max_x, max_y));
            }
            assert!(
                largest * 10 >= total * 9,
                "seed {seed} canopy largest component is {largest}/{total}: {components:?}"
            );

            let mut empty_seen = vec![false; canopy.len()];
            for start in 0..canopy.len() {
                if canopy[start] || empty_seen[start] {
                    continue;
                }
                let mut queue = std::collections::VecDeque::from([start]);
                empty_seen[start] = true;
                let mut reaches_edge = false;
                let mut touches_window = false;
                while let Some(index) = queue.pop_front() {
                    let x = index % width;
                    let y = index / width;
                    reaches_edge |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
                    touches_window |= window_distance(
                        x as f32,
                        y as f32,
                        width as f32,
                        height as f32,
                        theme.time,
                    ) < 1.0;
                    for (nx, ny) in [
                        (x as i32 - 1, y as i32),
                        (x as i32 + 1, y as i32),
                        (x as i32, y as i32 - 1),
                        (x as i32, y as i32 + 1),
                    ] {
                        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                            continue;
                        }
                        let next = ny as usize * width + nx as usize;
                        if !canopy[next] && !empty_seen[next] {
                            empty_seen[next] = true;
                            queue.push_back(next);
                        }
                    }
                }
                assert!(
                    reaches_edge || touches_window,
                    "seed {seed} has enclosed sky outside the window near ({},{})",
                    start % width,
                    start / width
                );
            }
        }
    }

    #[test]
    fn canopy_clusters_form_edge_or_branch_anchored_components() {
        for seed in [31, 71, 113] {
            let theme = test_theme(120, 36, seed);
            let clusters = &theme.clusters;
            let mut visited = vec![false; clusters.len()];
            for start in 0..clusters.len() {
                if visited[start] {
                    continue;
                }
                let mut stack = vec![start];
                visited[start] = true;
                let mut anchored = false;
                while let Some(index) = stack.pop() {
                    let cluster = clusters[index];
                    anchored |= cluster.x - cluster.rx <= 0.0
                        || cluster.x + cluster.rx >= 120.0
                        || cluster.y - cluster.ry <= 0.0
                        || cluster.y + cluster.ry >= 36.0
                        || theme.branches.iter().any(|branch| {
                            let dx = (branch.end.0 - cluster.x) / cluster.rx.max(1.0);
                            let dy = (branch.end.1 - cluster.y) / cluster.ry.max(1.0);
                            dx * dx + dy * dy <= 1.0
                        });
                    for next in 0..clusters.len() {
                        if visited[next] {
                            continue;
                        }
                        let other = clusters[next];
                        let dx = (cluster.x - other.x) / (cluster.rx + other.rx).max(1.0);
                        let dy = (cluster.y - other.y) / (cluster.ry + other.ry).max(1.0);
                        if dx * dx + dy * dy <= 1.0 {
                            visited[next] = true;
                            stack.push(next);
                        }
                    }
                }
                assert!(
                    anchored,
                    "seed {seed} has a blossom cluster group isolated from branches and edges"
                );
            }
        }
    }

    #[test]
    fn every_branch_is_connected_and_ends_in_foliage() {
        let theme = test_theme(120, 36, 97);
        let point_distance =
            |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        let distance_to_branch = |point: (f32, f32), branch: &Branch| {
            let dx = branch.end.0 - branch.start.0;
            let dy = branch.end.1 - branch.start.1;
            let length_sq = dx * dx + dy * dy;
            let t = if length_sq <= f32::EPSILON {
                0.0
            } else {
                (((point.0 - branch.start.0) * dx + (point.1 - branch.start.1) * dy) / length_sq)
                    .clamp(0.0, 1.0)
            };
            point_distance(point, (branch.start.0 + dx * t, branch.start.1 + dy * t))
        };
        let connected = |a: &Branch, b: &Branch| {
            distance_to_branch(a.start, b) <= 1.5
                || distance_to_branch(a.end, b) <= 1.5
                || distance_to_branch(b.start, a) <= 1.5
                || distance_to_branch(b.end, a) <= 1.5
        };
        let mut visited = vec![false; theme.branches.len()];
        let mut queue = std::collections::VecDeque::from([0usize]);
        visited[0] = true;
        while let Some(index) = queue.pop_front() {
            for (other, branch) in theme.branches.iter().enumerate() {
                if !visited[other] && connected(&theme.branches[index], branch) {
                    visited[other] = true;
                    queue.push_back(other);
                }
            }
        }
        assert!(visited.iter().all(|connected| *connected));

        for (index, branch) in theme.branches.iter().enumerate() {
            let has_child = theme.branches.iter().enumerate().any(|(other, child)| {
                other != index && point_distance(branch.end, child.start) <= 1.5
            });
            if has_child {
                continue;
            }
            let ends_in_blossom = theme.clusters.iter().any(|cluster| {
                let dx = (branch.end.0 - cluster.x) / cluster.rx.max(1.0);
                let dy = (branch.end.1 - cluster.y) / cluster.ry.max(1.0);
                dx * dx + dy * dy <= 1.0
            });
            assert!(ends_in_blossom, "branch {index} ends in open sky");
        }
    }

    #[test]
    fn branches_stay_below_the_visual_area_and_daylight_floor() {
        let mut theme = test_theme(120, 36, 47);
        theme.day_phase = 0.25;
        assert!((8.0..=11.0).contains(&theme.branches[0].width));
        let base = Rgb(74, 144, 196);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(base));
        theme.draw_branches(canvas.cells_mut(), 120, 36);
        theme.draw_canopy(canvas.cells_mut(), 120, 36);
        let branches: Vec<_> = canvas
            .cells_mut()
            .iter()
            .filter(|cell| cell.fg.0 < 105 && cell.fg.1 < 100 && cell.fg.2 < 100)
            .collect();
        assert!(
            (90..=220).contains(&branches.len()),
            "tree area was {} cells",
            branches.len()
        );
        assert!(branches
            .iter()
            .all(|cell| { cell.fg.0 >= 0x2a && cell.fg.1 >= 0x1e && cell.fg.2 >= 0x22 }));
        let mut bark_tones: Vec<_> = branches.iter().map(|cell| cell.fg).collect();
        bark_tones.sort_by_key(|color| (color.0, color.1, color.2));
        bark_tones.dedup();
        assert!(bark_tones.len() >= 4, "bark needs visible texture tones");
        let compact = test_theme(80, 24, 47);
        assert!((5.0..=7.0).contains(&compact.branches[0].width));
    }

    #[test]
    fn petals_change_color_at_night_and_have_an_asymmetric_silhouette() {
        let mut theme = test_theme(120, 36, 53);
        theme.day_phase = 0.25;
        let day = theme.petal_color();
        theme.day_phase = 0.82;
        let night = theme.petal_color();
        let luminance = |color: Rgb| {
            0.2126 * color.0 as f32 + 0.7152 * color.1 as f32 + 0.0722 * color.2 as f32
        };
        assert!(luminance(night) <= luminance(day) * 0.60);
        theme.wetness = 1.0;
        let rainy = theme.petal_color();
        assert!(luminance(rainy) <= luminance(day) * 0.60);
        assert!((rainy.0 as i16 - rainy.1 as i16).abs() < 40);

        let base = Rgb(30, 40, 50);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(base));
        draw_petal_sprite(
            canvas.cells_mut(),
            120,
            36,
            60,
            18,
            9,
            5,
            0.0,
            day,
            true,
            1.0,
        );
        let left = (0..=4)
            .filter(|dx| canvas.cell((60 - dx) as u16, 18).fg != base)
            .count();
        let right = (0..=4)
            .filter(|dx| canvas.cell((60 + dx) as u16, 18).fg != base)
            .count();
        assert_ne!(left, right, "the petal sprite should taper asymmetrically");
    }

    #[test]
    fn prompt_area_has_no_near_or_middle_canopy_and_small_petals_remain_visible() {
        let mut theme = test_theme(120, 36, 67);
        theme.day_phase = 0.25;
        let background = Rgb(74, 144, 196);
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(background));
        theme.clusters.retain(|cluster| cluster.depth > 0.2);
        theme.draw_canopy(canvas.cells_mut(), 120, 36);
        assert!((0..6).all(|y| {
            canvas.cells_mut()[y * 120..y * 120 + 45]
                .iter()
                .all(|cell| cell.fg == background && cell.bg == background)
        }));

        let mut theme = test_theme(120, 36, 67);
        theme.petals.retain(|petal| {
            petal.z > 0.62
                && petal.x >= 0.0
                && petal.x < 120.0
                && petal.y >= 0.0
                && petal.y < 36.0
                && !(petal.x < 54.0 && petal.y < 9.0)
        });
        let mut canvas = Canvas::new(120, 36);
        theme.draw_petals(canvas.cells_mut(), 120, 36);
        let small = canvas
            .cells_mut()
            .iter()
            .filter(|cell| matches!(cell.ch, '·' | '˙' | ',' | '⠁'))
            .count();
        assert!(small >= 6, "only {small} distant petals are visible");
    }

    #[test]
    fn canopy_has_no_near_black_pixels_and_no_sparkle_petal_glyph() {
        let mut theme = test_theme(120, 36, 31);
        theme.day_phase = 0.25;
        let mut canvas = Canvas::new(120, 36);
        canvas.cells_mut().fill(full_cell(Rgb(74, 144, 196)));
        theme.draw_canopy(canvas.cells_mut(), 120, 36);
        assert!(canvas.cells_mut().iter().all(|cell| cell.ch != '✧'));
        for cluster in &theme.clusters {
            let cx = cluster.x;
            let cy = cluster.y;
            let rx = cluster.rx;
            let ry = cluster.ry;
            for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
                for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
                    let dx = (x as f32 - cx) / rx.max(1.0);
                    let dy = (y as f32 - cy) / ry.max(1.0);
                    if dx * dx + dy * dy < 1.0 && x >= 0 && y >= 0 && x < 120 && y < 36 {
                        let cell = canvas.cell(x as u16, y as u16);
                        if cell.ch != '▀' {
                            continue;
                        }
                        assert!(
                            cell.fg == Rgb(18, 12, 42)
                                || !(cell.fg.0 < 60 && cell.fg.1 < 35 && cell.fg.2 < 60),
                            "near-black canopy pixel at ({x},{y}) fg={:?}",
                            cell.fg
                        );
                    }
                }
            }
        }
    }
}
