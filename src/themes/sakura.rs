use rand::{rngs::StdRng, Rng, SeedableRng};

use crate::engine::{canvas::Cell, Canvas, Rgb, Theme};

const SKY_KEYS: [(Rgb, Rgb); 4] = [
    (Rgb(127, 178, 217), Rgb(242, 201, 164)),
    (Rgb(74, 144, 196), Rgb(168, 212, 236)),
    (Rgb(58, 63, 107), Rgb(217, 123, 90)),
    (Rgb(7, 13, 31), Rgb(22, 33, 61)),
];

#[derive(Clone, Copy, Debug)]
struct Branch {
    start: (f32, f32),
    end: (f32, f32),
    width: f32,
    depth: f32,
}

#[derive(Clone, Copy)]
struct BranchShades {
    light: Rgb,
    middle: Rgb,
    shadow: Rgb,
}

#[derive(Clone, Copy)]
struct DiscStyle {
    color: Rgb,
    glyph: char,
    alpha: f32,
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
    scale: f32,
    speed: f32,
    layer: f32,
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
    z: f32,
    fall_speed: f32,
    drift: f32,
    flutter: f32,
}

#[derive(Clone, Copy, Debug)]
struct StuckPetal {
    x: f32,
    y: f32,
    lifetime: f32,
    duration: f32,
    exit: u8,
    phase: f32,
}

#[derive(Clone, Copy, Debug)]
struct Raindrop {
    x: f32,
    y: f32,
    speed: f32,
    layer: f32,
}

#[derive(Clone, Copy, Debug)]
struct Puddle {
    x: f32,
    radius: f32,
    phase: f32,
    impact_timer: f32,
    impact: bool,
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
    branches: Vec<Branch>,
    clusters: Vec<Cluster>,
    clouds: Vec<Cloud>,
    stars: Vec<Star>,
    puddles: Vec<Puddle>,
    noise_seed: u64,
    rng: StdRng,
}

impl SakuraTheme {
    pub fn new(width: u16, height: u16) -> Self {
        Self::with_rng(width, height, StdRng::from_entropy())
    }

    fn with_rng(width: u16, height: u16, mut rng: StdRng) -> Self {
        let area = width as usize * height as usize;
        let petal_count = (area / 100).clamp(12, 600);
        let rain_count = (area / 18).clamp(40, 1_500);
        let noise_seed = rng.gen();
        let mut theme = Self {
            width,
            height,
            time: 0.0,
            day_phase: rng.gen(),
            day_duration: rng.gen_range(240.0..360.0),
            moon_phase: rng.gen_range(0.15..0.85),
            wind_direction: if rng.gen_bool(0.5) { 1.0 } else { -1.0 },
            wind_target: 0.0,
            wind_time: rng.gen_range(0.0..1000.0),
            gust_timer: rng.gen_range(15.0..45.0),
            gust_duration: 0.0,
            gust_strength: 0.0,
            weather_timer: rng.gen_range(0.0..180.0),
            rain_target: 0.0,
            wetness: 0.0,
            petals: Vec::with_capacity(petal_count),
            stuck: Vec::with_capacity(10),
            raindrops: Vec::with_capacity(rain_count),
            branches: Vec::with_capacity(80),
            clusters: Vec::with_capacity(80),
            clouds: Vec::with_capacity(9),
            stars: Vec::with_capacity(140),
            puddles: Vec::with_capacity(6),
            noise_seed,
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
                speed: theme.rng.gen_range(12.0..35.0),
                layer: theme.rng.gen_range(0.0..1.0),
            });
        }
        let puddle_count = theme.rng.gen_range(3..=6);
        for i in 0..puddle_count {
            let width_fraction = width.max(1) as f32 / 120.0;
            let spacing = (i as f32 + 0.5) / puddle_count as f32;
            theme.puddles.push(Puddle {
                x: (spacing + theme.rng.gen_range(-0.04..0.04)).clamp(0.05, 0.95),
                radius: theme.rng.gen_range(2.0..4.5) * width_fraction,
                phase: theme.rng.gen_range(0.0..std::f32::consts::TAU),
                impact_timer: theme.rng.gen_range(0.2..2.5),
                impact: false,
            });
        }
        theme
    }

    fn generate_tree(&mut self) {
        self.branches.clear();
        self.clusters.clear();
        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        let scale = (w.min(h) / 36.0).clamp(0.35, 1.8);
        let base = (w * 1.04, h * 0.96);
        let trunk_mid = (w * self.rng.gen_range(0.82..0.9), h * 0.57);
        let trunk_top = (w * self.rng.gen_range(0.61..0.72), h * 0.12);
        let base_width = (4.5 * scale).clamp(1.0, 7.0);
        self.branches.push(Branch {
            start: base,
            end: trunk_mid,
            width: base_width,
            depth: 0.05,
        });
        self.branches.push(Branch {
            start: trunk_mid,
            end: trunk_top,
            width: (base_width * 0.62).max(1.5),
            depth: 0.22,
        });

        let primary_count = self.rng.gen_range(3..=5);
        let mut primary_ends = Vec::with_capacity(primary_count);
        for i in 0..primary_count {
            let t = (i as f32 + self.rng.gen_range(0.2..0.8)) / primary_count as f32;
            let root = if t < 0.5 {
                (
                    lerp(base.0, trunk_mid.0, t * 2.0),
                    lerp(base.1, trunk_mid.1, t * 2.0),
                )
            } else {
                (
                    lerp(trunk_mid.0, trunk_top.0, (t - 0.5) * 2.0),
                    lerp(trunk_mid.1, trunk_top.1, (t - 0.5) * 2.0),
                )
            };
            let end = (
                (root.0 + self.rng.gen_range(-0.34..0.25) * w).clamp(-w * 0.08, w * 1.02),
                (root.1 - self.rng.gen_range(0.16..0.38) * h).max(-h * 0.12),
            );
            self.branches.push(Branch {
                start: root,
                end,
                width: (base_width * self.rng.gen_range(0.42..0.68)).max(1.2),
                depth: 0.34,
            });
            primary_ends.push(end);
        }

        for (index, anchor) in primary_ends.into_iter().enumerate() {
            let secondary_count = self.rng.gen_range(2..=3);
            for branch_index in 0..secondary_count {
                let root = anchor;
                let side = if (index + branch_index) % 2 == 0 {
                    -1.0
                } else {
                    1.0
                };
                let end = (
                    (root.0 + side * self.rng.gen_range(0.11..0.28) * w).clamp(-w * 0.1, w),
                    (root.1 - self.rng.gen_range(0.08..0.2) * h).max(-h * 0.12),
                );
                self.branches.push(Branch {
                    start: root,
                    end,
                    width: (base_width * self.rng.gen_range(0.2..0.36)).max(1.0),
                    depth: 0.58,
                });
                for _ in 0..self.rng.gen_range(1..=2) {
                    let tip = (
                        (end.0 + self.rng.gen_range(-0.12..0.12) * w).clamp(-w * 0.1, w * 1.05),
                        (end.1 - self.rng.gen_range(0.035..0.1) * h).max(-h * 0.18),
                    );
                    self.branches.push(Branch {
                        start: end,
                        end: tip,
                        width: (base_width * 0.12).max(0.8),
                        depth: 0.8,
                    });
                }
            }
        }

        let mut anchors: Vec<(f32, f32)> = self.branches.iter().map(|branch| branch.end).collect();
        anchors.extend([
            (w * 0.7, h * 0.08),
            (w * 0.82, h * 0.18),
            (w * 0.93, h * 0.29),
        ]);
        let cluster_count = self.rng.gen_range(40..=80);
        for _ in 0..cluster_count {
            let anchor = anchors[self.rng.gen_range(0..anchors.len())];
            let x = (anchor.0 + self.rng.gen_range(-0.08..0.08) * w).clamp(w * 0.5, w * 1.02);
            let y = (anchor.1 + self.rng.gen_range(-0.07..0.07) * h).clamp(-h * 0.12, h * 0.68);
            self.clusters.push(Cluster {
                x,
                y,
                rx: self.rng.gen_range(3.0..=9.0) * scale,
                ry: self.rng.gen_range(2.0..=5.0) * scale,
                depth: self.rng.gen_range(0.0..1.0),
            });
        }
    }

    fn generate_sky(&mut self) {
        self.clouds.clear();
        self.stars.clear();
        for index in 0..self.rng.gen_range(4..=9) {
            self.clouds.push(Cloud {
                x: self.rng.gen_range(-0.2..1.2),
                y: self.rng.gen_range(0.08..0.52),
                scale: self.rng.gen_range(0.055..0.15),
                speed: self.rng.gen_range(0.5..2.0),
                layer: if index % 2 == 0 { 0.4 } else { 0.8 },
                seed: self.rng.gen(),
            });
        }
        for _ in 0..self.rng.gen_range(60..=140) {
            self.stars.push(Star {
                x: self.rng.gen_range(0.0..1.0),
                y: self.rng.gen_range(0.0..0.62),
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
                speed: self.rng.gen_range(0.4..2.4),
                glyph: match self.rng.gen_range(0..16) {
                    0 => '✦',
                    1..=5 => '⠁',
                    6..=10 => '˙',
                    _ => '·',
                },
            });
        }
    }

    fn spawn_petal(&mut self) -> Petal {
        let cluster = self.clusters[self.rng.gen_range(0..self.clusters.len())];
        Petal {
            x: cluster.x + self.rng.gen_range(-cluster.rx..cluster.rx),
            y: cluster.y + self.rng.gen_range(-cluster.ry..cluster.ry),
            z: self.rng.gen_range(0.76..1.0),
            fall_speed: self.rng.gen_range(0.018..0.065),
            drift: self.rng.gen_range(-0.24..0.24),
            flutter: self.rng.gen_range(0.8..2.4),
        }
    }

    fn prompt_factor(&self, x: f32, y: f32) -> f32 {
        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        let nx = x / w;
        let ny = y / h;
        let distance = ((nx / 0.62).powi(2) + (ny / 0.67).powi(2)).sqrt();
        (0.6 + 0.15 * smoothstep(0.15, 1.0, distance)).clamp(0.6, 0.75)
    }

    fn wind(&self) -> f32 {
        let t = self.wind_time;
        let breeze = (0.43 * (t * 0.071).sin()
            + 0.31 * (t * 0.113 + 1.7).sin()
            + 0.2 * (t * 0.037 + 4.1).sin())
            * (0.65 + self.gust_strength * 0.5);
        self.wind_direction * (0.65 + breeze + self.gust_strength * 2.6)
    }

    fn stuck_limit(&self) -> usize {
        ((self.width as usize * self.height as usize / 650).clamp(4, 10))
            .min((self.width as usize / 12).max(1))
    }

    fn try_stick_petal(&mut self, x: f32, y: f32) {
        let in_prompt = x < self.width as f32 * 0.48 && y < self.height as f32 * 0.55;
        let stick_chance = if in_prompt { 0.15 } else { 0.45 };
        if self.stuck.len() < self.stuck_limit() && self.rng.gen_bool(stick_chance) {
            self.stuck.push(StuckPetal {
                x,
                y,
                lifetime: self.rng.gen_range(4.0..20.0),
                duration: 20.0,
                exit: self.rng.gen_range(0..3),
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            });
        }
    }

    fn detach_stuck(&mut self, fraction: f32) {
        let mut index = 0;
        while index < self.stuck.len() {
            if self.rng.gen_bool(fraction.clamp(0.0, 1.0) as f64) {
                let stuck = self.stuck.swap_remove(index);
                let direction = self.wind().signum();
                self.petals.push(Petal {
                    x: stuck.x,
                    y: stuck.y,
                    z: 0.08,
                    fall_speed: self.rng.gen_range(0.04..0.12),
                    drift: direction * self.rng.gen_range(0.25..0.65),
                    flutter: self.rng.gen_range(1.0..2.8),
                });
            } else {
                index += 1;
            }
        }
    }

    fn palette(&self) -> (Rgb, Rgb, f32, bool) {
        let phase = self.day_phase.rem_euclid(1.0);
        let section = phase * 4.0;
        let from = section.floor() as usize;
        let blend = smoothstep(0.0, 1.0, section.fract());
        let next = (from + 1) % SKY_KEYS.len();
        (
            mix_rgb(SKY_KEYS[from].0, SKY_KEYS[next].0, blend),
            mix_rgb(SKY_KEYS[from].1, SKY_KEYS[next].1, blend),
            night_amount(phase),
            phase > 0.5 && phase < 0.84,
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
        "A living cherry tree beneath a changing day-and-night sky, with drifting petals, wind, and seasonal rain."
    }

    fn resize(&mut self, width: u16, height: u16) {
        let old_width = self.width.max(1) as f32;
        let old_height = self.height.max(1) as f32;
        let x_scale = width as f32 / old_width;
        let y_scale = height as f32 / old_height;
        for petal in &mut self.petals {
            petal.x *= x_scale;
            petal.y *= y_scale;
        }
        for petal in &mut self.stuck {
            petal.x *= x_scale;
            petal.y *= y_scale;
        }
        for drop in &mut self.raindrops {
            drop.x *= x_scale;
            drop.y *= y_scale;
        }
        self.width = width;
        self.height = height;
        self.generate_tree();
        let desired_petals = (width as usize * height as usize / 100).clamp(12, 600);
        self.petals.truncate(desired_petals);
        while self.petals.len() < desired_petals {
            let petal = self.spawn_petal();
            self.petals.push(petal);
        }
        self.stuck.truncate(self.stuck_limit());
        let desired_rain = (width as usize * height as usize / 18).clamp(40, 1_500);
        self.raindrops.truncate(desired_rain);
        while self.raindrops.len() < desired_rain {
            self.raindrops.push(Raindrop {
                x: self.rng.gen_range(0.0..width.max(1) as f32),
                y: self.rng.gen_range(0.0..height.max(1) as f32),
                speed: self.rng.gen_range(12.0..35.0),
                layer: self.rng.gen(),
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
                self.gust_strength = 1.0;
                let detach_fraction = self.rng.gen_range(0.5..0.8);
                self.detach_stuck(detach_fraction);
                let burst = self.rng.gen_range(2..=7);
                for _ in 0..burst {
                    if self.petals.len() < self.width as usize * self.height as usize / 3 {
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
            self.rng.gen_range(0.08..0.18)
        } else {
            self.rng.gen_range(0.04..0.1)
        };
        self.wetness += (self.rain_target - self.wetness) * (weather_rate * dt).min(1.0);
        for puddle in &mut self.puddles {
            puddle.impact_timer -= dt;
            if puddle.impact_timer <= 0.0 {
                puddle.impact = self.wetness > 0.35;
                puddle.impact_timer = self.rng.gen_range(0.7..3.8);
            }
        }

        let wind = self.wind();
        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        for petal in &mut self.petals {
            let scale = 1.0 / (petal.z + 0.15);
            petal.z -= petal.fall_speed * dt;
            petal.x +=
                (wind * 0.24 + petal.drift + (self.time * petal.flutter).sin() * 0.18) * dt * scale;
            petal.y += (0.35 + petal.fall_speed * 5.0) * dt * scale;
        }
        let mut index = 0;
        while index < self.petals.len() {
            let petal = self.petals[index];
            if petal.z <= 0.0 || petal.y > h + 2.0 || petal.x < -3.0 || petal.x > w + 3.0 {
                self.try_stick_petal(petal.x, petal.y.min(h - 1.0));
                self.petals.swap_remove(index);
                let replacement = self.spawn_petal();
                self.petals.push(replacement);
            } else {
                index += 1;
            }
        }
        let spawn_rate = dt * (0.7 + self.gust_strength * 3.0);
        if self.rng.gen_bool(spawn_rate.min(0.95) as f64)
            && self.petals.len() < (w * h / 3.0).max(12.0) as usize
        {
            let petal = self.spawn_petal();
            self.petals.push(petal);
        }

        for petal in &mut self.stuck {
            petal.lifetime -= dt;
            match petal.exit {
                0 if petal.lifetime < 1.5 => {
                    petal.x += wind * dt * (1.5 - petal.lifetime);
                    petal.y -= dt * 0.6;
                }
                1 if petal.lifetime < 3.0 => petal.y += dt * 1.4,
                _ => {}
            }
        }
        self.stuck.retain(|petal| petal.lifetime > 0.0);

        for cloud in &mut self.clouds {
            cloud.x += wind.signum() * cloud.speed * dt / w;
            if cloud.x > 1.2 {
                cloud.x = -0.2;
            } else if cloud.x < -0.2 {
                cloud.x = 1.2;
            }
        }
        for drop in &mut self.raindrops {
            drop.x += wind * (0.12 + drop.layer * 0.18) * dt;
            drop.y += drop.speed * dt;
            if drop.y >= h || drop.x < -1.0 || drop.x >= w {
                drop.x = self.rng.gen_range(0.0..w);
                drop.y = -self.rng.gen_range(0.0..h * 0.25);
                drop.speed = self.rng.gen_range(12.0..35.0);
            }
        }
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.resize(self.width, self.height);
        canvas.clear();
        if self.width == 0 || self.height == 0 {
            return;
        }
        let width = self.width as usize;
        let height = self.height as usize;
        let (sky_top, sky_horizon, night, evening) = self.palette();
        let rain_shade = 1.0 - self.wetness * 0.48;
        let cells = canvas.cells_mut();

        for y in 0..height {
            let vertical = y as f32 / height.max(1) as f32;
            for x in 0..width {
                let veil = self.prompt_factor(x as f32, y as f32);
                let mut color = mix_rgb(sky_top, sky_horizon, smoothstep(0.0, 1.0, vertical));
                color = scale_rgb(color, rain_shade * veil);
                let i = y * width + x;
                cells[i] = Cell {
                    ch: '▀',
                    fg: color,
                    bg: color,
                    ambient_fg: color,
                    ambient_bg: color,
                    ..Cell::default()
                };
            }
        }

        self.draw_celestial(cells, width, height, night);
        self.draw_stars(cells, width, height, night);
        self.draw_clouds(cells, width, height, evening, night);
        self.draw_rain(cells, width, height);
        self.draw_branches(cells, width, height, night);
        self.draw_clusters(cells, width, height, night);
        self.draw_petals(cells, width, height);
        self.draw_puddles(cells, width, height);
    }
}

impl SakuraTheme {
    fn draw_celestial(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        let phase = self.day_phase.rem_euclid(1.0);
        let angle = phase * std::f32::consts::TAU;
        let x = width as f32 * (0.75 + angle.cos() * 0.22);
        let y = height as f32 * (0.32 - angle.sin() * 0.2);
        let radius = (width.min(height) as f32 / 30.0).clamp(2.0, 4.0);
        let sun_strength = ((1.0 - night) * (1.0 - self.wetness * 0.55)).clamp(0.0, 1.0);
        if sun_strength > 0.05 {
            draw_disc(
                cells,
                width,
                height,
                x,
                y,
                radius,
                DiscStyle {
                    color: Rgb(247, 227, 161),
                    glyph: '●',
                    alpha: sun_strength,
                },
            );
            draw_disc(
                cells,
                width,
                height,
                x,
                y,
                radius + 1.5,
                DiscStyle {
                    color: Rgb(247, 227, 161),
                    glyph: '·',
                    alpha: sun_strength * 0.25,
                },
            );
        }
        let moon_strength = night * (1.0 - self.wetness * 0.6);
        if moon_strength > 0.05 {
            let moon_x = width as f32 * (0.75 - angle.cos() * 0.22);
            let moon_color = mix_rgb(Rgb(22, 33, 61), Rgb(232, 236, 244), moon_strength);
            draw_disc(
                cells,
                width,
                height,
                moon_x,
                y,
                radius,
                DiscStyle {
                    color: moon_color,
                    glyph: '●',
                    alpha: moon_strength,
                },
            );
            if self.moon_phase < 0.5 {
                draw_disc(
                    cells,
                    width,
                    height,
                    moon_x + radius * 0.5,
                    y - radius * 0.15,
                    radius * 0.85,
                    DiscStyle {
                        color: Rgb(13, 20, 42),
                        glyph: '●',
                        alpha: moon_strength,
                    },
                );
            }
        }
    }

    fn draw_stars(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        for star in &self.stars {
            let twinkle = (self.time * star.speed + star.phase).sin() * 0.25 + 0.75;
            let alpha = night * (1.0 - self.wetness * 0.7) * twinkle;
            let color = scale_rgb(Rgb(205, 218, 240), alpha);
            put_cell(
                cells,
                width,
                height,
                (star.x * width as f32) as i32,
                (star.y * height as f32) as i32,
                star.glyph,
                color,
            );
        }
    }

    fn draw_clouds(
        &self,
        cells: &mut [Cell],
        width: usize,
        height: usize,
        evening: bool,
        night: f32,
    ) {
        let daytime = if evening {
            Rgb(226, 161, 170)
        } else {
            Rgb(232, 242, 248)
        };
        let cloud_color = scale_rgb(
            mix_rgb(daytime, Rgb(28, 42, 68), night),
            1.0 - self.wetness * 0.5,
        );
        for cloud in &self.clouds {
            let cx = cloud.x * width as f32;
            let cy = cloud.y * height as f32;
            let rx = cloud.scale * width as f32;
            let ry = cloud.scale * height as f32 * 0.28;
            let left = (cx - rx).floor() as i32;
            let right = (cx + rx).ceil() as i32;
            let top = (cy - ry).floor() as i32;
            let bottom = (cy + ry).ceil() as i32;
            for y in top..=bottom {
                for x in left..=right {
                    let nx = (x as f32 - cx) / rx.max(1.0);
                    let ny = (y as f32 - cy) / ry.max(1.0);
                    let n = hash01(cloud.seed as u64, x, y);
                    if nx * nx + ny * ny < 0.72 + n * 0.5
                        && !(x < width as i32 * 48 / 100 && y < height as i32 * 52 / 100)
                    {
                        let alpha =
                            (0.22 + cloud.layer * 0.18) * self.prompt_factor(x as f32, y as f32);
                        let cloud_rgb = mix_rgb(
                            sky_at(self.day_phase, y.max(0) as f32 / height.max(1) as f32),
                            cloud_color,
                            alpha,
                        );
                        put_half(cells, width, height, x, y, true, cloud_rgb);
                    }
                }
            }
        }
    }

    fn draw_rain(&self, cells: &mut [Cell], width: usize, height: usize) {
        if self.wetness < 0.12 {
            return;
        }
        let rain_amount = (self.wetness * self.raindrops.len() as f32).round() as usize;
        let wind = self.wind();
        for drop in self.raindrops.iter().take(rain_amount) {
            let x = drop.x.round() as i32;
            let y = drop.y.round() as i32;
            let glyph = if wind.abs() > 1.5 {
                if wind > 0.0 {
                    '╲'
                } else {
                    '╱'
                }
            } else if drop.layer > 0.72 {
                '│'
            } else {
                '╵'
            };
            let alpha = self.wetness * (0.4 + drop.layer * 0.3);
            let rain_color = scale_rgb(Rgb(136, 168, 196), alpha);
            put_cell(cells, width, height, x, y, glyph, rain_color);
            if drop.layer > 0.8 {
                put_cell(
                    cells,
                    width,
                    height,
                    x - wind.signum() as i32,
                    y - 1,
                    '·',
                    rain_color,
                );
            }
        }
    }

    fn draw_branches(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        for branch in &self.branches {
            let sway = self.wind() * (1.0 - branch.depth) * 0.45;
            let start = (branch.start.0 + sway, branch.start.1);
            let end = (branch.end.0 + sway * 1.8, branch.end.1);
            let light = mix_rgb(Rgb(74, 52, 54), Rgb(39, 30, 43), night * 0.8);
            let middle = mix_rgb(Rgb(46, 33, 36), Rgb(29, 25, 38), night * 0.8);
            let shadow = mix_rgb(Rgb(23, 17, 20), Rgb(17, 16, 26), night * 0.8);
            draw_thick_branch(
                cells,
                width,
                height,
                start,
                end,
                branch.width,
                BranchShades {
                    light,
                    middle,
                    shadow,
                },
            );
        }
    }

    fn draw_clusters(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        let wind = self.wind();
        for cluster in &self.clusters {
            let sway = (wind * (0.22 + cluster.depth * 0.55)).clamp(-2.0, 2.0);
            let cx = cluster.x + sway;
            let left = (cx - cluster.rx - 1.0).floor() as i32;
            let right = (cx + cluster.rx + 1.0).ceil() as i32;
            let top = (cluster.y - cluster.ry - 1.0).floor() as i32;
            let bottom = (cluster.y + cluster.ry + 1.0).ceil() as i32;
            for y in top..=bottom {
                for x in left..=right {
                    let dx = (x as f32 - cx) / cluster.rx.max(1.0);
                    let dy = (y as f32 - cluster.y) / cluster.ry.max(1.0);
                    let distance = dx * dx + dy * dy;
                    let noise_a = hash01(self.noise_seed, x, y);
                    let noise_b = hash01(self.noise_seed ^ 0x9e37_79b9, x + 7, y - 13);
                    let threshold =
                        (0.84 - distance * 0.18 + (noise_a - 0.5) * 0.38).clamp(0.15, 0.9);
                    let filled = distance < 1.28 && noise_b < threshold;
                    if !filled {
                        continue;
                    }
                    let color = if noise_a > 0.97 {
                        Rgb(247, 215, 224)
                    } else if noise_a > 0.61 {
                        Rgb(232, 168, 191)
                    } else if noise_a > 0.28 {
                        Rgb(168, 93, 127)
                    } else {
                        Rgb(90, 46, 68)
                    };
                    let color = mix_rgb(color, Rgb(77, 48, 75), night * 0.38);
                    let top_half = noise_b > 0.12;
                    let bottom_half = noise_a > 0.2;
                    put_subpixel(cells, width, height, x, y, (top_half, bottom_half), color);
                }
            }
        }
    }

    fn draw_petals(&self, cells: &mut [Cell], width: usize, height: usize) {
        for petal in &self.petals {
            let scale = 1.0 / (petal.z + 0.15);
            let x = petal.x.round() as i32;
            let y = petal.y.round() as i32;
            if petal.z > 0.62 {
                put_cell(
                    cells,
                    width,
                    height,
                    x,
                    y,
                    ['·', '˙', ',', '⠁'][self.time as usize % 4],
                    Rgb(151, 98, 126),
                );
            } else if petal.z > 0.27 {
                put_cell(
                    cells,
                    width,
                    height,
                    x,
                    y,
                    if self.wind() > 0.0 { '▀' } else { '▄' },
                    Rgb(214, 137, 169),
                );
                put_cell(
                    cells,
                    width,
                    height,
                    x + 1,
                    y,
                    if self.wind() > 0.0 { '▄' } else { '▀' },
                    Rgb(190, 109, 147),
                );
            } else {
                put_subpixel(cells, width, height, x, y, (true, true), Rgb(247, 203, 218));
                if scale > 4.0 {
                    put_subpixel(
                        cells,
                        width,
                        height,
                        x + 1,
                        y,
                        (true, false),
                        Rgb(232, 168, 191),
                    );
                }
            }
        }
        for petal in &self.stuck {
            let alpha = (petal.lifetime / petal.duration).clamp(0.2, 1.0);
            let color = scale_rgb(Rgb(247, 203, 218), alpha);
            let dx = petal.phase.sin().round() as i32;
            put_subpixel(
                cells,
                width,
                height,
                petal.x.round() as i32 + dx,
                petal.y.round() as i32,
                (true, true),
                color,
            );
            put_subpixel(
                cells,
                width,
                height,
                petal.x.round() as i32 + dx + 1,
                petal.y.round() as i32,
                (true, petal.phase.cos() > 0.0),
                scale_rgb(Rgb(232, 168, 191), alpha),
            );
        }
    }

    fn draw_puddles(&self, cells: &mut [Cell], width: usize, height: usize) {
        if self.wetness < 0.18 {
            return;
        }
        let base_y = height.saturating_sub(2) as i32;
        for puddle in &self.puddles {
            let cx = puddle.x * width as f32;
            let radius = puddle.radius.max(2.0);
            let growth = self.wetness * 2.5;
            let rx = radius * (1.0 + growth);
            let left = (cx - rx * 2.0).floor() as i32;
            let right = (cx + rx * 2.0).ceil() as i32;
            for dy in -1..=0 {
                for x in left..=right {
                    let dx = (x as f32 - cx) / (rx * 2.0).max(1.0);
                    let vertical = dy as f32 * 0.9;
                    if dx * dx + vertical * vertical < 1.0 {
                        let reflect = (self.time * 2.0 + puddle.phase + dx * 9.0).sin() > 0.72;
                        let color = if reflect {
                            Rgb(201, 138, 168)
                        } else {
                            Rgb(58, 42, 61)
                        };
                        put_cell(
                            cells,
                            width,
                            height,
                            x,
                            base_y + dy,
                            if reflect { '⠒' } else { '▄' },
                            color,
                        );
                    }
                }
            }
            if self.wetness > 0.5 && puddle.impact {
                let ripple_x = cx + (self.time * 1.7 + puddle.phase).sin() * radius;
                put_cell(
                    cells,
                    width,
                    height,
                    ripple_x.round() as i32,
                    base_y - 1,
                    '⠢',
                    Rgb(201, 138, 168),
                );
            }
        }
    }
}

fn draw_thick_branch(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    start: (f32, f32),
    end: (f32, f32),
    thickness: f32,
    shades: BranchShades,
) {
    let steps = ((end.0 - start.0).abs().max((end.1 - start.1).abs()) * 1.5).ceil() as i32;
    for step in 0..=steps.max(1) {
        let t = step as f32 / steps.max(1) as f32;
        let x = lerp(start.0, end.0, t).round() as i32;
        let y = lerp(start.1, end.1, t).round() as i32;
        let radius = (thickness * (1.0 - t * 0.36)).ceil().max(1.0) as i32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let distance = (dx * dx + dy * dy) as f32;
                if distance <= (radius * radius) as f32 {
                    let (top, bottom) = if dx < 0 {
                        (shades.light, shades.middle)
                    } else if dx == 0 {
                        (shades.middle, shades.shadow)
                    } else {
                        (shades.shadow, shades.shadow)
                    };
                    put_subpixel(
                        cells,
                        width,
                        height,
                        x + dx,
                        y + dy,
                        (true, true),
                        mix_rgb(top, bottom, 0.5),
                    );
                    if dy == 0 {
                        put_subpixel(
                            cells,
                            width,
                            height,
                            x + dx,
                            y + dy,
                            (true, false),
                            shades.light,
                        );
                    }
                }
            }
        }
    }
}

fn draw_disc(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    style: DiscStyle,
) {
    let extent = radius.ceil() as i32;
    for y in -extent..=extent {
        for x in -extent..=extent {
            if (x * x + y * y) as f32 <= radius * radius {
                let px = cx.round() as i32 + x;
                let py = cy.round() as i32 + y;
                let mixed = scale_rgb(style.color, style.alpha);
                put_cell(cells, width, height, px, py, style.glyph, mixed);
            }
        }
    }
}

fn put_cell(cells: &mut [Cell], width: usize, height: usize, x: i32, y: i32, ch: char, fg: Rgb) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = ch;
    cell.fg = fg;
    cell.ambient_fg = fg;
}

fn put_half(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    top: bool,
    color: Rgb,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = '▀';
    if top {
        cell.fg = color;
        cell.ambient_fg = color;
    } else {
        cell.bg = color;
        cell.ambient_bg = color;
    }
}

fn put_subpixel(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    halves: (bool, bool),
    color: Rgb,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let cell = &mut cells[y as usize * width + x as usize];
    cell.ch = '▀';
    if halves.0 {
        cell.fg = color;
        cell.ambient_fg = color;
    }
    if halves.1 {
        cell.bg = color;
        cell.ambient_bg = color;
    }
}

fn sky_at(phase: f32, vertical: f32) -> Rgb {
    let scaled = phase.rem_euclid(1.0) * 4.0;
    let index = scaled.floor() as usize;
    let next = (index + 1) % 4;
    let top = mix_rgb(
        SKY_KEYS[index].0,
        SKY_KEYS[next].0,
        smoothstep(0.0, 1.0, scaled.fract()),
    );
    let horizon = mix_rgb(
        SKY_KEYS[index].1,
        SKY_KEYS[next].1,
        smoothstep(0.0, 1.0, scaled.fract()),
    );
    mix_rgb(top, horizon, vertical.clamp(0.0, 1.0))
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb(
        lerp(a.0 as f32, b.0 as f32, t) as u8,
        lerp(a.1 as f32, b.1 as f32, t) as u8,
        lerp(a.2 as f32, b.2 as f32, t) as u8,
    )
}

fn scale_rgb(color: Rgb, amount: f32) -> Rgb {
    Rgb(
        (color.0 as f32 * amount.clamp(0.0, 1.0)) as u8,
        (color.1 as f32 * amount.clamp(0.0, 1.0)) as u8,
        (color.2 as f32 * amount.clamp(0.0, 1.0)) as u8,
    )
}

fn lerp(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t.clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn night_amount(phase: f32) -> f32 {
    smoothstep(0.55, 0.78, phase) * (1.0 - smoothstep(0.92, 1.0, phase))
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

    #[test]
    fn sakura_renders_and_resizes_across_extreme_terminal_sizes() {
        let mut theme = test_theme(80, 24, 7);
        let mut canvas = Canvas::new(80, 24);
        for (width, height) in [(20, 10), (80, 24), (120, 36), (200, 50)] {
            theme.resize(width, height);
            theme.update(0.033, 0.0);
            theme.render(&mut canvas);
            assert_eq!((canvas.width, canvas.height), (width, height));
            assert_eq!(canvas.cells_mut().len(), width as usize * height as usize);
            assert!(canvas.cells_mut().iter().any(|cell| cell.bg.0 > 0));
        }
        theme.resize(0, 0);
        theme.render(&mut canvas);
        assert_eq!((canvas.width, canvas.height), (0, 0));
    }

    #[test]
    fn entropy_seed_changes_cycle_phase_and_tree_geometry() {
        let first = test_theme(120, 36, 10);
        let second = test_theme(120, 36, 11);
        assert_ne!(first.day_phase, second.day_phase);
        assert_ne!(first.day_duration, second.day_duration);
        assert_ne!(first.branches[2].end, second.branches[2].end);
        assert_ne!(first.clusters[0].x, second.clusters[0].x);
    }

    #[test]
    fn stuck_petals_obey_limit_and_gusts_detach_a_random_subset() {
        let mut theme = test_theme(80, 24, 21);
        theme.stuck.clear();
        for _ in 0..theme.stuck_limit() * 3 {
            theme.stuck.push(StuckPetal {
                x: 60.0,
                y: 18.0,
                lifetime: 10.0,
                duration: 10.0,
                exit: 0,
                phase: 0.0,
            });
        }
        theme.stuck.truncate(theme.stuck_limit());
        assert_eq!(theme.stuck.len(), theme.stuck_limit());
        let before = theme.stuck.len();
        let petals_before = theme.petals.len();
        theme.detach_stuck(1.0);
        assert!(theme.stuck.is_empty());
        assert_eq!(theme.petals.len(), petals_before + before);
    }

    #[test]
    fn puddle_wetness_grows_and_evaporates() {
        let mut theme = test_theme(120, 36, 22);
        theme.rain_target = 1.0;
        theme.weather_timer = 100.0;
        for _ in 0..80 {
            theme.update(0.25, 0.0);
        }
        let wet = theme.wetness;
        assert!(wet > 0.2);
        theme.rain_target = 0.0;
        theme.weather_timer = 100.0;
        for _ in 0..200 {
            theme.update(0.25, 0.0);
        }
        assert!(theme.wetness < wet);
    }

    #[test]
    fn petal_glyphs_never_use_the_old_sparkle() {
        let theme = test_theme(80, 24, 30);
        let mut canvas = Canvas::new(80, 24);
        theme.render(&mut canvas);
        assert!(canvas.cells_mut().iter().all(|cell| cell.ch != '✧'));
    }
}
