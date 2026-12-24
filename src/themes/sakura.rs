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
    z: f32,
    duration: f32,
    drift: f32,
    flutter: f32,
    phase: f32,
    rotation: i32,
}

#[derive(Clone, Copy, Debug)]
struct StuckPetal {
    x: f32,
    y: f32,
    lifetime: f32,
    exit: u8,
    phase: f32,
    rotation: i32,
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

        let near_count = if w < 80.0 { 6 } else { 9 };
        let middle_count = if w < 80.0 { 20 } else { 28 };
        let far_count = if w < 80.0 { 28 } else { 44 };
        for _ in 0..near_count {
            let side_left = self.rng.gen_bool(0.5);
            let x = if side_left {
                self.rng.gen_range(-0.08..0.18) * w
            } else {
                self.rng.gen_range(0.82..1.08) * w
            };
            let y = self.rng.gen_range(-0.03..0.28) * h;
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
            self.clusters.push(Cluster {
                x: self.rng.gen_range(0.05..0.98) * w,
                y: self.rng.gen_range(-0.02..0.38) * h,
                rx: self.rng.gen_range(5.0..=10.0) * scale,
                ry: self.rng.gen_range(3.0..=5.0) * scale,
                depth: 0.55,
            });
        }
        for _ in 0..far_count {
            let x = self.rng.gen_range(0.03..0.97) * w;
            let y = self.rng.gen_range(-0.04..0.42) * h;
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
            self.stars.push(Star {
                x: self.rng.gen_range(0.12..0.88),
                y: self.rng.gen_range(0.02..0.48),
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
        Petal {
            x: cluster.x + self.rng.gen_range(-cluster.rx..cluster.rx),
            y: cluster.y + self.rng.gen_range(-cluster.ry..cluster.ry),
            z,
            duration: self.rng.gen_range(6.0..14.0),
            drift: self.rng.gen_range(-0.24..0.24),
            flutter: self.rng.gen_range(0.8..2.6),
            phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            rotation: self.rng.gen_range(-1..=1),
        }
    }

    fn stuck_limit(&self) -> usize {
        if self.width < 80 {
            2
        } else {
            5
        }
    }

    fn try_stick(&mut self, x: f32, y: f32) {
        if self.stuck.len() >= self.stuck_limit() {
            return;
        }
        let prompt = x < self.width as f32 * 0.45 && y < self.height as f32 * 0.25;
        if prompt || !self.rng.gen_bool(0.55) {
            return;
        }
        self.stuck.push(StuckPetal {
            x: x.clamp(0.0, self.width as f32 - 1.0),
            y: y.clamp(0.0, self.height as f32 - 1.0),
            lifetime: self.rng.gen_range(5.0..25.0),
            exit: self.rng.gen_range(0..3),
            phase: self.rng.gen_range(0.0..std::f32::consts::TAU),
            rotation: self.rng.gen_range(-1..=1),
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
        let blend = smoothstep(t.fract());
        let j = (i + 1) % 4;
        let (top_a, bottom_a) = cycle_palette(i);
        let (top_b, bottom_b) = cycle_palette(j);
        (mix(top_a, top_b, blend), mix(bottom_a, bottom_b, blend))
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
            let elapsed = 1.0 - petal.z;
            petal.z -= dt / petal.duration;
            let center_x = w * 0.52;
            let progress = elapsed.clamp(0.0, 1.0);
            let to_center_x = (petal.x - center_x) / w;
            petal.x += (wind * 0.20
                + petal.drift
                + (self.time * petal.flutter + petal.phase).sin() * 0.35
                - to_center_x * progress * 0.08)
                * dt
                * (1.0 / (petal.z * 0.92 + 0.08));
            petal.y += (1.8 + progress * 7.0) * dt;
        }

        let mut i = 0;
        while i < self.petals.len() {
            let petal = self.petals[i];
            if petal.z <= 0.0 || petal.y > h + 4.0 || petal.x < -12.0 || petal.x > w + 12.0 {
                self.try_stick(petal.x, petal.y.min(h - 1.0));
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
        let rain_dark = 1.0 - self.wetness * 0.48;
        for y in 0..height {
            let v = y as f32 / height.max(1) as f32;
            let mut sky = mix(top, bottom, smoothstep(v));
            sky = scale_rgb(sky, rain_dark);
            for x in 0..width {
                let veil = prompt_veil(x as f32, y as f32, width as f32, height as f32);
                let c = mix(sky, Rgb(12, 19, 38), veil);
                let i = y * width + x;
                cells[i] = full_cell(c);
            }
        }

        if night > 0.05 {
            self.draw_stars(cells, width, height, night);
        }
        self.draw_clouds(cells, width, height);
        self.draw_branches(cells, width, height);
        self.draw_canopy(cells, width, height);
        self.draw_celestial(cells, width, height, night);
        self.draw_rain(cells, width, height);
        self.draw_petals(cells, width, height);
        self.draw_puddles(cells, width, height);
    }
}

impl SakuraTheme {
    fn draw_celestial(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        let phase = self.day_phase.rem_euclid(1.0);
        let angle = phase * std::f32::consts::TAU;
        let cx = width as f32 * (0.56 + angle.cos() * 0.22);
        let cy = height as f32 * (0.16 - angle.sin().clamp(-1.0, 1.0) * 0.06);
        let cx = cx.clamp(width as f32 * 0.30, width as f32 * 0.82);
        let cy = cy.clamp(height as f32 * 0.08, height as f32 * 0.23);
        let radius = (width.min(height) as f32 / 12.0).clamp(3.0, 5.0);
        let sun_visible = ((1.0 - night) * (1.0 - self.wetness * 0.65)).clamp(0.0, 1.0);
        if sun_visible > 0.05 {
            for ring in (1..=6).rev() {
                let halo = ring as f32;
                let alpha = sun_visible * (0.04 + 0.025 * halo);
                let color = mix(Rgb(247, 215, 116), Rgb(255, 243, 196), 0.65);
                draw_filled_disc(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    radius + halo,
                    scale_rgb(color, alpha),
                );
            }
            draw_filled_disc(cells, width, height, cx, cy, radius, Rgb(255, 243, 196));
            draw_filled_disc(
                cells,
                width,
                height,
                cx - radius * 0.12,
                cy - radius * 0.12,
                radius * 0.72,
                Rgb(247, 215, 116),
            );
        }
        let moon_visible = night * (1.0 - self.wetness * 0.55);
        if moon_visible > 0.05 {
            let moon_radius = (width.min(height) as f32 / 13.0).clamp(2.0, 4.0);
            for ring in (1..=5).rev() {
                let halo = ring as f32;
                draw_filled_disc(
                    cells,
                    width,
                    height,
                    cx,
                    cy,
                    moon_radius + halo,
                    scale_rgb(Rgb(216, 226, 246), moon_visible * 0.035 * halo),
                );
            }
            draw_filled_disc(
                cells,
                width,
                height,
                cx,
                cy,
                moon_radius,
                Rgb(238, 242, 250),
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
                );
            }
        }
    }

    fn draw_stars(&self, cells: &mut [Cell], width: usize, height: usize, night: f32) {
        for star in &self.stars {
            let twinkle =
                (0.82 + 0.18 * (self.time * star.speed + star.phase).sin()).clamp(0.0, 1.0);
            let alpha = night * twinkle * (1.0 - self.wetness * 0.7);
            if alpha > 0.05 {
                put_cell(
                    cells,
                    width,
                    height,
                    (star.x * width as f32) as i32,
                    (star.y * height as f32) as i32,
                    star.glyph,
                    scale_rgb(Rgb(223, 232, 255), alpha),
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
                            light = mix(light, Rgb(36, 52, 79), night);
                            shadow = mix(shadow, Rgb(22, 35, 58), night);
                        }
                        light = scale_rgb(light, 1.0 - self.wetness * 0.55);
                        shadow = scale_rgb(shadow, 1.0 - self.wetness * 0.55);
                        let color = mix(shadow, light, 1.0 - vertical);
                        let prompt = prompt_veil(x as f32, y as f32, width as f32, height as f32);
                        let alpha = (0.78 - prompt * 0.42).clamp(0.30, 0.78);
                        put_full_subpixel(cells, width, height, x, y, scale_rgb(color, alpha));
                    }
                }
            }
        }
    }

    fn draw_branches(&self, cells: &mut [Cell], width: usize, height: usize) {
        let night = self.night_factor();
        let light = mix(Rgb(74, 52, 54), Rgb(74, 55, 72), night);
        let middle = mix(Rgb(46, 33, 36), Rgb(55, 42, 61), night);
        let shadow = mix(Rgb(23, 17, 20), Rgb(34, 27, 41), night);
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
            let sway = (wind * (0.20 + cluster.depth * 0.85)).clamp(-2.0, 2.0);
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
                    let dx = (x as f32 - cx) / rx.max(1.0);
                    let dy = (y as f32 - cy) / ry.max(1.0);
                    let d = dx * dx + dy * dy;
                    let noise = hash01(self.noise_seed, x / 3, y / 3);
                    if d < 1.0 + (noise - 0.5) * 0.16 {
                        let band = smoothstep(1.0 - d);
                        let mut color = if noise > 0.92 && cluster.depth > 0.50 {
                            Rgb(251, 220, 230)
                        } else if noise > 0.62 {
                            Rgb(239, 174, 196)
                        } else if noise > 0.32 {
                            Rgb(196, 123, 151)
                        } else {
                            Rgb(122, 68, 89)
                        };
                        if night > 0.05 {
                            color = mix(color, Rgb(74, 48, 73), night * 0.38);
                        }
                        if cluster.depth < 0.30 {
                            color = mix(color, Rgb(168, 132, 158), 0.35);
                        }
                        let edge = (1.0 - d).clamp(0.0, 1.0);
                        color = mix(Rgb(122, 68, 89), color, 0.55 + band * 0.45);
                        if edge > 0.15 {
                            put_full_subpixel(cells, width, height, x, y, color);
                        }
                        if noise > 0.995 && cluster.depth > 0.7 {
                            put_full_subpixel(cells, width, height, x, y, Rgb(232, 182, 76));
                        }
                    }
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
            let color = scale_rgb(Rgb(168, 196, 220), alpha);
            put_cell(cells, width, height, x, y, glyph, color);
            if drop.length > 2.1 {
                put_cell(
                    cells,
                    width,
                    height,
                    x - wind.signum() as i32,
                    y - 1,
                    glyph,
                    color,
                );
            }
            if drop.length > 3.0 {
                put_cell(
                    cells,
                    width,
                    height,
                    x - wind.signum() as i32 * 2,
                    y - 2,
                    '·',
                    color,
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
                    ['·', '˙', ',', '⠁'][petal.rotation.rem_euclid(4) as usize],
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
                );
            }
        }
        for petal in &self.stuck {
            let x = petal.x.round() as i32;
            let y = petal.y.round() as i32;
            let fade = (petal.lifetime / 2.0).clamp(0.25, 1.0);
            draw_petal_sprite(
                cells,
                width,
                height,
                x,
                y,
                if width < 80 { 7 } else { 9 },
                if width < 80 { 3 } else { 5 },
                petal.rotation,
                scale_rgb(Rgb(239, 174, 196), fade),
                true,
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
            let rx = puddle.rx * (1.0 + self.wetness * 0.75);
            let left = (cx - rx).floor() as i32;
            let right = (cx + rx).ceil() as i32;
            for y in (base - 1)..=base {
                for x in left..=right {
                    let dx = (x as f32 - cx) / rx.max(1.0);
                    let dy = (y - (base - 1)) as f32 * 0.5;
                    if dx * dx + dy * dy < 1.0 {
                        let shimmer = ((dx * 13.0 + self.time * 2.0 + puddle.phase).sin()) > 0.82;
                        let color = if shimmer {
                            Rgb(217, 154, 180)
                        } else {
                            Rgb(51, 38, 61)
                        };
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

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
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

fn draw_filled_disc(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    color: Rgb,
) {
    let r = radius.ceil() as i32;
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= radius as i32 * radius as i32 {
                put_full_subpixel(
                    cells,
                    width,
                    height,
                    cx.round() as i32 + x,
                    cy.round() as i32 + y,
                    color,
                );
            }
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
        let radius = (thickness * (1.0 - t * 0.62)).ceil().max(1.0) as i32;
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
    rotation: i32,
    color: Rgb,
    large: bool,
) {
    let left = -w / 2;
    let right = w - w / 2;
    let top = -h / 2;
    let bottom = h - h / 2;
    for y in top..=bottom {
        for x in left..=right {
            let nx = x as f32 / w.max(1) as f32 * 2.0;
            let ny = y as f32 / h.max(1) as f32 * 2.0;
            let ellipse = nx * nx + ny * ny;
            let notch = y == bottom && nx.abs() < 0.25;
            let rotated = if rotation == 0 {
                0
            } else {
                (nx * rotation as f32).round() as i32
            };
            if ellipse < 1.0 && !notch {
                let edge = (1.0 - ellipse).clamp(0.0, 1.0);
                let mut c = mix(Rgb(174, 103, 133), color, 0.55 + edge * 0.45);
                if large && edge > 0.78 {
                    c = mix(c, Rgb(255, 224, 233), 0.55);
                }
                if large && y == 0 && x.abs() <= w / 5 {
                    c = mix(c, Rgb(255, 237, 242), 0.38);
                }
                put_full_subpixel(cells, width, height, cx + x + rotated, cy + y, c);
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
            0,
            Rgb(239, 174, 196),
            true,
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
