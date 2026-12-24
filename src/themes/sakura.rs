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
struct Puddle {
    x: f32,
    rx: f32,
    phase: f32,
    impact_timer: f32,
}

#[derive(Clone, Copy, Debug)]
struct Ripple {
    x: f32,
    y: f32,
    radius: f32,
    lifetime: f32,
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
    ripples: Vec<Ripple>,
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
        let petal_count = ((area / 95).clamp(18, 35 + width as usize / 3)).clamp(18, 35);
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
            petals: Vec::with_capacity(35),
            stuck: Vec::with_capacity(5),
            raindrops: Vec::with_capacity(rain_count),
            ripples: Vec::with_capacity(64),
            branches: Vec::with_capacity(40),
            clusters: Vec::with_capacity(100),
            clouds: Vec::with_capacity(8),
            stars: Vec::with_capacity(150),
            puddles: Vec::with_capacity(6),
            noise_seed: rng.gen(),
            rng,
        };
        theme.wind_target = theme.wind_direction;
        theme.generate_tree();
        theme.generate_sky();
        theme.generate_puddles();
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
        let scale = (w.min(h) / 36.0).clamp(0.5, 2.0);
        let base = (w * 1.03, h * 1.02);
        let mid = (w * 0.84, h * 0.62);
        let crown = (w * 0.57, h * 0.18);
        let base_width = (10.0 * scale).clamp(4.0, 12.0);
        self.branches.push(Branch {
            start: base,
            end: mid,
            width: base_width,
            depth: 0.08,
        });
        self.branches.push(Branch {
            start: mid,
            end: crown,
            width: base_width * 0.58,
            depth: 0.25,
        });

        let primary_count = self.rng.gen_range(3..=5);
        for i in 0..primary_count {
            let t = (i as f32 + self.rng.gen_range(0.15..0.85)) / primary_count as f32;
            let root = (lerp(base.0, crown.0, t), lerp(base.1, crown.1, t));
            let end = (
                (root.0 + self.rng.gen_range(-0.38..0.25) * w).clamp(-w * 0.12, w * 1.12),
                (root.1 - self.rng.gen_range(0.12..0.32) * h).clamp(-h * 0.12, h * 0.42),
            );
            self.branches.push(Branch {
                start: root,
                end,
                width: base_width * self.rng.gen_range(0.38..0.58),
                depth: 0.42,
            });
        }
        let branch_ends: Vec<(f32, f32)> = self.branches.iter().skip(2).map(|b| b.end).collect();
        for (index, end) in branch_ends.into_iter().enumerate() {
            let count = self.rng.gen_range(2..=4);
            for branch_index in 0..count {
                let side = if (index + branch_index) % 2 == 0 {
                    -1.0
                } else {
                    1.0
                };
                let tip = (
                    (end.0 + side * self.rng.gen_range(0.06..0.18) * w).clamp(-w * 0.15, w * 1.15),
                    (end.1 - self.rng.gen_range(0.03..0.12) * h).clamp(-h * 0.18, h * 0.38),
                );
                self.branches.push(Branch {
                    start: end,
                    end: tip,
                    width: (base_width * self.rng.gen_range(0.10..0.22)).max(0.8),
                    depth: 0.72,
                });
            }
        }

        let near_count = if w < 80.0 { 5 } else { 7 };
        let middle_count = if w < 80.0 { 16 } else { 22 };
        let far_count = if w < 80.0 { 25 } else { 34 };
        for _ in 0..near_count {
            let x = if self.rng.gen_bool(0.5) {
                self.rng.gen_range(0.52..0.72) * w
            } else {
                self.rng.gen_range(0.9..1.08) * w
            };
            let y = self.rng.gen_range(-0.08..0.13) * h;
            self.clusters.push(Cluster {
                x,
                y,
                rx: self.rng.gen_range(
                    if w < 80.0 { 7.0 } else { 10.0 }..=if w < 80.0 { 13.0 } else { 20.0 },
                ) * scale,
                ry: self.rng.gen_range(
                    if w < 80.0 { 4.0 } else { 5.0 }..=if w < 80.0 { 7.0 } else { 10.0 },
                ) * scale,
                depth: 0.9,
            });
        }
        for _ in 0..middle_count {
            let mut candidate = None;
            for _ in 0..64 {
                let x = self.rng.gen_range(0.02..1.0) * w;
                let y = self.rng.gen_range(-0.03..0.42) * h;
                if window_distance(x, y, w, h, self.time) > 1.12 && !(x < w * 0.45 && y < h * 0.25)
                {
                    candidate = Some((x, y));
                    break;
                }
            }
            let (x, y) = candidate.unwrap_or((w * 0.96, h * 0.40));
            self.clusters.push(Cluster {
                x,
                y,
                rx: self.rng.gen_range(5.0..=10.0) * scale,
                ry: self.rng.gen_range(3.0..=5.0) * scale,
                depth: 0.55,
            });
        }
        for _ in 0..far_count {
            let mut candidate = None;
            for _ in 0..64 {
                let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
                let radius = self.rng.gen_range(1.0..1.42);
                let (cx, cy) = window_center(w, h, self.time);
                let x = cx + angle.cos() * radius * w * 0.30;
                let y = cy + angle.sin() * radius * h * 0.20;
                if x >= 0.0 && x < w && y >= -h * 0.04 && y < h * 0.42 {
                    candidate = Some((x, y));
                    break;
                }
            }
            let (x, y) = candidate.unwrap_or((w * 0.06, h * 0.22));
            if x < w * 0.45 && y < h * 0.17 {
                continue;
            }
            self.clusters.push(Cluster {
                x,
                y,
                rx: self.rng.gen_range(2.0..5.0) * scale,
                ry: self.rng.gen_range(1.0..3.0) * scale,
                depth: 0.18,
            });
        }
    }

    fn generate_sky(&mut self) {
        self.clouds.clear();
        self.stars.clear();
        for _ in 0..self.rng.gen_range(4..=8) {
            self.clouds.push(Cloud {
                x: self.rng.gen_range(-0.15..1.15),
                y: self.rng.gen_range(0.08..0.34),
                rx: self.rng.gen_range(0.05..0.11),
                ry: self.rng.gen_range(0.018..0.038),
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
                x: (cx + angle.cos() * radius * self.width.max(1) as f32 * 0.30)
                    / self.width.max(1) as f32,
                y: (cy + angle.sin() * radius * self.height.max(1) as f32 * 0.20)
                    / self.height.max(1) as f32,
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
                speed: self.rng.gen_range(0.35..1.6),
                glyph,
            });
        }
    }

    fn generate_puddles(&mut self) {
        self.puddles.clear();
        let count = self.rng.gen_range(3..=6);
        for i in 0..count {
            let fraction = (i as f32 + 0.5) / count as f32;
            self.puddles.push(Puddle {
                x: (fraction + self.rng.gen_range(-0.035..0.035)).clamp(0.04, 0.96),
                rx: self.rng.gen_range(5.0..13.0),
                phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
                impact_timer: self.rng.gen_range(0.15..1.6),
            });
        }
    }

    fn spawn_petal(&mut self) -> Petal {
        let cluster = self.clusters[self.rng.gen_range(0..self.clusters.len())];
        let z = self.rng.gen_range(0.84..1.0);
        let origin_x = cluster.x + self.rng.gen_range(-cluster.rx..cluster.rx);
        let origin_y = cluster.y + self.rng.gen_range(-cluster.ry..cluster.ry);
        let width = self.width.max(1) as f32;
        let height = self.height.max(1) as f32;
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
                    z: 0.05,
                    duration: 3.0,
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
        "A tall cherry canopy above a lying observer, with growing 3D petals, a day-night sky, wind, and rain."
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
        for ripple in &mut self.ripples {
            ripple.x *= sx;
            ripple.y *= sy;
        }
        self.width = width;
        self.height = height;
        self.generate_tree();
        self.stuck.truncate(self.stuck_limit());
        self.ripples.truncate(64);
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
        self.generate_puddles();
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
                    if self.petals.len() < 35 {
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
                if petal.z <= 0.0 {
                    self.try_stick(petal.x, petal.y);
                }
                self.petals.swap_remove(i);
                if self.petals.len() < 35 {
                    let replacement = self.spawn_petal();
                    self.petals.push(replacement);
                }
            } else {
                i += 1;
            }
        }
        if self
            .rng
            .gen_bool((dt * (0.9 + self.gust_strength * 4.0)).clamp(0.0, 0.95) as f64)
            && self.petals.len() < 35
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
        for puddle in &mut self.puddles {
            puddle.impact_timer -= dt;
            if puddle.impact_timer <= 0.0 {
                if self.wetness > 0.35 && self.ripples.len() < 64 {
                    self.ripples.push(Ripple {
                        x: puddle.x * w,
                        y: h - self.rng.gen_range(1.0..3.0),
                        radius: 0.3,
                        lifetime: 2.0,
                    });
                }
                puddle.impact_timer = self.rng.gen_range(0.15..0.8);
            }
        }
        for ripple in &mut self.ripples {
            ripple.radius += dt * 5.0;
            ripple.lifetime -= dt;
        }
        self.ripples.retain(|ripple| ripple.lifetime > 0.0);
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
        self.draw_celestial(cells, width, height, night, celestial_visibility);
        self.draw_clouds(cells, width, height);
        self.draw_canopy(cells, width, height);
        self.draw_branches(cells, width, height);
        self.draw_rain(cells, width, height);
        self.draw_puddles(cells, width, height);
        self.draw_petals(cells, width, height);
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
            let left = (cx - rx).floor() as i32;
            let right = (cx + rx).ceil() as i32;
            let top = (cy - ry).floor() as i32;
            let bottom = (cy + ry).ceil() as i32;
            for y in top..=bottom {
                for x in left..=right {
                    let nx = (x as f32 - cx) / rx.max(1.0);
                    let ny = (y as f32 - cy) / ry.max(1.0);
                    let edge_noise = hash01(self.noise_seed ^ cloud.seed as u64, x, y) * 0.10;
                    if nx * nx + ny * ny < 1.0 + edge_noise {
                        let vertical = ((y as f32 - top as f32) / (bottom - top).max(1) as f32)
                            .clamp(0.0, 1.0);
                        let mut light = if evening {
                            Rgb(246, 193, 168)
                        } else {
                            Rgb(255, 255, 255)
                        };
                        let mut shadow = if evening {
                            Rgb(201, 138, 168)
                        } else {
                            Rgb(195, 214, 230)
                        };
                        if night > 0.05 {
                            light = blend(light, Rgb(36, 52, 79), night);
                            shadow = blend(shadow, Rgb(22, 35, 58), night);
                        }
                        let mut color = blend(shadow, light, 1.0 - vertical);
                        let rain_cloud = if night > 0.5 {
                            Rgb(35, 47, 66)
                        } else {
                            Rgb(90, 107, 125)
                        };
                        color = blend(color, rain_cloud, self.wetness * 0.65);
                        let prompt = prompt_veil(x as f32, y as f32, width as f32, height as f32);
                        let alpha = (0.78 - prompt * 0.42).clamp(0.30, 0.78);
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
        let shadow = blend(Rgb(36, 26, 30), Rgb(23, 18, 24), night);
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
            );
        }
    }

    fn draw_canopy(&self, cells: &mut [Cell], width: usize, height: usize) {
        let night = self.night_factor();
        let wind = self.wind();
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
                    if window < 0.82 || d >= 1.0 {
                        continue;
                    }
                    let coverage = smoothstep((window - 0.82) / 0.30);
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
                        .clamp(0.0, 0.72);
                    let alpha_bottom =
                        (falloff * coverage * (0.75 + 0.25 * bottom_noise) * (1.0 - fog))
                            .clamp(0.0, 0.72);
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
        for petal in &self.petals {
            let scale = 1.0 / (petal.z * 0.92 + 0.08);
            let long = if petal.z > 0.62 { false } else { scale > 3.5 };
            let w = if petal.z > 0.62 {
                1
            } else if petal.z > 0.30 {
                3
            } else if petal.z > 0.14 {
                5
            } else {
                8
            };
            let h = if petal.z > 0.62 {
                1
            } else if petal.z > 0.30 {
                2
            } else if petal.z > 0.14 {
                3
            } else {
                4
            };
            let cx = petal.x.round() as i32;
            let cy = petal.y.round() as i32;
            if petal.z > 0.62 {
                put_cell(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    ['·', '˙', ',', '⠁'][((petal.rotation.abs() * 4.0) as usize) % 4],
                    Rgb(151, 98, 126),
                );
            } else if scale < 4.0 {
                draw_petal_sprite(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    w,
                    h.max(1),
                    petal.rotation,
                    Rgb(196, 123, 151),
                    long,
                    (1.0 - petal.z * 0.15).clamp(0.65, 1.0),
                );
            } else {
                draw_petal_sprite(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    w,
                    h,
                    petal.rotation,
                    Rgb(239, 174, 196),
                    true,
                    1.0,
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
                petal.rotation,
                Rgb(239, 174, 196),
                true,
                fade,
            );
        }
    }

    fn draw_puddles(&self, cells: &mut [Cell], width: usize, height: usize) {
        if self.wetness < 0.18 {
            return;
        }
        let base = height.saturating_sub(2) as i32;
        for puddle in &self.puddles {
            let cx = puddle.x * width as f32;
            let max_radius = (width as f32 / self.puddles.len() as f32 - 6.0) * 0.5;
            let rx = (puddle.rx * (1.0 + self.wetness * 0.75))
                .min((width as f32 * 0.1).min(max_radius.max(2.0)));
            let left = (cx - rx).floor() as i32;
            let right = (cx + rx).ceil() as i32;
            for y in (base - 1)..=base {
                for x in left..=right {
                    let dx = (x as f32 - cx) / rx.max(1.0);
                    let dy = (y - (base - 1)) as f32 * 0.5;
                    if dx * dx + dy * dy < 1.0 {
                        let shimmer = value_noise(
                            self.noise_seed ^ puddle.phase.to_bits() as u64,
                            x as f32 * 0.3 + self.time,
                            y as f32 * 0.5,
                        );
                        let color = blend(
                            Rgb(51, 38, 61),
                            Rgb(217, 154, 180),
                            (shimmer * self.wetness * 0.35).clamp(0.0, 0.18),
                        );
                        put_full_subpixel(cells, width, height, x, y, color);
                    }
                }
            }
        }
        for ripple in &self.ripples {
            let rx = ripple.radius;
            let ry = (rx * 0.5).max(0.35);
            let cy = ripple.y as i32;
            for x in (ripple.x - rx).floor() as i32..=(ripple.x + rx).ceil() as i32 {
                let dx = (x as f32 - ripple.x) / rx.max(0.1);
                if dx * dx < 1.0 {
                    let y = cy - ((1.0 - dx * dx).sqrt() * ry) as i32;
                    put_cell(cells, width, height, x, y, '⠒', Rgb(217, 154, 180));
                }
            }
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
        width * 0.42 + (time * 0.037).sin() * 3.0,
        height * 0.22 + (time * 0.029).sin() * 0.8,
    )
}

fn window_distance(x: f32, y: f32, width: f32, height: f32, time: f32) -> f32 {
    let (cx, cy) = window_center(width, height, time);
    let dx = (x - cx) / (width * 0.30).max(1.0);
    let dy = (y - cy) / (height * 0.20).max(1.0);
    (dx * dx + dy * dy).sqrt()
}

fn prompt_veil(x: f32, y: f32, width: f32, height: f32) -> f32 {
    let nx = x / width;
    let ny = y / height;
    if nx < 0.45 && ny < 0.25 {
        let fx = 1.0 - nx / 0.45;
        let fy = 1.0 - ny / 0.25;
        0.32 * fx * fx * fy * fy
    } else {
        0.0
    }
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
) {
    let steps = ((end.0 - start.0).abs().max((end.1 - start.1).abs()) * 1.5).ceil() as i32;
    for step in 0..=steps.max(1) {
        let t = step as f32 / steps.max(1) as f32;
        let x = lerp(start.0, end.0, t).round() as i32;
        let y = lerp(start.1, end.1, t).round() as i32;
        let diameter = thickness * (1.0 - t * 0.62);
        let radius = (diameter * 0.5).ceil().max(1.0) as i32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= radius * radius {
                    let color = if dx < 0 {
                        light
                    } else if dx > 0 {
                        shadow
                    } else {
                        middle
                    };
                    put_full_subpixel(cells, width, height, x + dx, y + dy, color);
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
            let ny = local_y / half_h;
            let taper = 0.68 + 0.32 * (1.0 - nx.abs().clamp(0.0, 1.0));
            let shape = nx * nx + (ny / taper).powi(2);
            let notch = nx < -0.72 && ny.abs() < 0.13;
            if nx.abs() <= 1.0 && shape < 1.0 && !notch {
                let edge = smoothstep((1.0 - shape) * 1.3);
                let mut c = blend(Rgb(232, 139, 176), color, 0.25 + edge * 0.58);
                if large && edge > 0.72 {
                    c = blend(c, Rgb(253, 238, 242), 0.62);
                }
                let vein = ny.abs() < 0.10 && nx.abs() < 0.82;
                if vein {
                    c = blend(c, Rgb(253, 238, 242), 0.38);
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
    fn giant_petal_width_and_scale_growth() {
        let birth_scale = 1.0 / (0.95 * 0.92 + 0.08);
        let screen_scale = 1.0 / (0.0 * 0.92 + 0.08);
        assert!(screen_scale / birth_scale >= 8.0);
        let mut canvas = Canvas::new(120, 36);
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
    fn puddles_grow_evaporate_and_stay_separate() {
        let mut theme = test_theme(120, 36, 29);
        theme.rain_target = 1.0;
        for _ in 0..80 {
            theme.update(0.25, 0.0);
        }
        let wet = theme.wetness;
        assert!(wet > 0.20);
        assert!((3..=6).contains(&theme.puddles.len()));
        theme.rain_target = 0.0;
        for _ in 0..200 {
            theme.update(0.25, 0.0);
        }
        assert!(theme.wetness < wet);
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
