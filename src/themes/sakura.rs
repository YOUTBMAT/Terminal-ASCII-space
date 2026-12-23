use rand::{rngs::StdRng, Rng, SeedableRng};

use crate::engine::{canvas::Cell, Canvas, Rgb, Theme};

const PETAL_GLYPHS: [char; 4] = ['·', ',', '✧', '˙'];
const BLOSSOM_ANCHORS: [(f32, f32, f32); 7] = [
    (0.72, 0.12, 0.14),
    (0.88, 0.12, 0.13),
    (0.98, 0.24, 0.12),
    (0.68, 0.28, 0.13),
    (0.85, 0.34, 0.14),
    (0.99, 0.43, 0.12),
    (0.77, 0.49, 0.09),
];

#[derive(Clone, Copy)]
struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    flutter: f32,
    depth: f32,
}

#[derive(Clone, Copy)]
struct Raindrop {
    x: f32,
    y: f32,
    speed: f32,
}

#[derive(Clone, Copy)]
struct Blossom {
    x: f32,
    y: f32,
    radius_x: f32,
    radius_y: f32,
    depth: f32,
}

#[derive(Clone, Copy)]
struct AccumulatedPetal {
    x: u16,
    y_offset: u8,
    lifetime: f32,
}

#[derive(Clone, Copy)]
struct Puddle {
    x: f32,
    radius: f32,
    phase: f32,
}

pub struct SakuraTheme {
    width: u16,
    height: u16,
    time: f32,
    activity: f32,
    wetness: f32,
    rain_target: f32,
    weather_timer: f32,
    gust_timer: f32,
    gust_duration: f32,
    gust_strength: f32,
    petals: Vec<Petal>,
    raindrops: Vec<Raindrop>,
    blossoms: Vec<Blossom>,
    accumulation: Vec<AccumulatedPetal>,
    puddles: Vec<Puddle>,
    rng: StdRng,
}

impl SakuraTheme {
    pub fn new(width: u16, height: u16) -> Self {
        Self::with_rng(width, height, StdRng::from_entropy())
    }

    fn with_rng(width: u16, height: u16, mut rng: StdRng) -> Self {
        let area = width as usize * height as usize;
        let petal_count = (area / 90).clamp(12, 700);
        let rain_count = (area / 150).clamp(8, 500);
        let mut theme = Self {
            width,
            height,
            time: 0.0,
            activity: 0.0,
            wetness: 0.0,
            rain_target: 0.0,
            weather_timer: rng.gen_range(35.0..90.0),
            gust_timer: rng.gen_range(7.0..18.0),
            gust_duration: 0.0,
            gust_strength: 0.0,
            petals: Vec::with_capacity(petal_count),
            raindrops: Vec::with_capacity(rain_count),
            blossoms: Vec::with_capacity(32),
            accumulation: Vec::with_capacity(width as usize * 28 / 100),
            puddles: Vec::with_capacity(5),
            rng,
        };
        for _ in 0..petal_count {
            let mut petal = Petal {
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                phase: 0.0,
                flutter: 0.0,
                depth: 0.0,
            };
            theme.spawn_petal(&mut petal, true);
            theme.petals.push(petal);
        }
        for _ in 0..rain_count {
            theme.raindrops.push(Raindrop {
                x: theme.rng.gen_range(0.0..width.max(1) as f32),
                y: theme.rng.gen_range(0.0..height.max(1) as f32),
                speed: theme.rng.gen_range(8.0..18.0),
            });
        }
        for &(anchor_x, anchor_y, spread) in &BLOSSOM_ANCHORS {
            for _ in 0..4 {
                let x = (anchor_x + theme.rng.gen_range(-spread..spread)).clamp(0.0, 1.0);
                let y = (anchor_y + theme.rng.gen_range(-spread * 0.65..spread * 0.65))
                    .clamp(0.0, 0.72);
                theme.blossoms.push(Blossom {
                    x,
                    y,
                    radius_x: theme.rng.gen_range(spread * 0.6..spread * 1.3),
                    radius_y: theme.rng.gen_range(spread * 0.36..spread * 0.72),
                    depth: theme.rng.gen_range(0.0..1.0),
                });
            }
        }
        for index in 0..5 {
            theme.puddles.push(Puddle {
                x: theme.rng.gen_range(0.06..0.94),
                radius: theme.rng.gen_range(2.5..6.0),
                phase: index as f32 * 1.7 + theme.rng.gen_range(0.0..1.0),
            });
        }
        theme
    }

    fn spawn_petal(&mut self, petal: &mut Petal, initial: bool) {
        let from_canopy = self.rng.gen_bool(0.6);
        if from_canopy {
            petal.x = self.rng.gen_range(0.55..1.02) * self.width.max(1) as f32;
            petal.y = self.rng.gen_range(0.0..0.52) * self.height.max(1) as f32;
        } else {
            petal.x = self.rng.gen_range(0.0..1.0) * self.width.max(1) as f32;
            petal.y = if self.rng.gen_bool(0.72) {
                -self.rng.gen_range(0.0..self.height.max(1) as f32 * 0.15)
            } else {
                self.rng.gen_range(0.0..self.height.max(1) as f32)
            };
            if self.rng.gen_bool(0.5) {
                petal.x = self.width.saturating_sub(1) as f32 + self.rng.gen_range(0.0..5.0);
            }
        }
        petal.vx = self.rng.gen_range(-1.0..1.0);
        petal.vy = self.rng.gen_range(1.0..3.2);
        petal.phase = self.rng.gen_range(0.0..std::f32::consts::TAU);
        petal.flutter = self.rng.gen_range(1.2..4.0);
        petal.depth = self.rng.gen_range(0.0..1.0);
        if initial {
            petal.y = petal.y.clamp(0.0, self.height.saturating_sub(1) as f32);
        }
    }

    fn accumulation_limit(&self) -> usize {
        self.width as usize * 28 / 100
    }

    fn add_accumulated_petal(&mut self, x: f32) {
        if self.accumulation.len() < self.accumulation_limit() {
            self.accumulation.push(AccumulatedPetal {
                x: x.round().clamp(0.0, self.width.saturating_sub(1) as f32) as u16,
                y_offset: self.rng.gen_range(0..2),
                lifetime: self.rng.gen_range(24.0..65.0),
            });
        }
    }

    fn clear_accumulation(&mut self, fraction: f32) {
        let keep =
            (self.accumulation.len() as f32 * (1.0 - fraction.clamp(0.0, 1.0))).round() as usize;
        self.accumulation.truncate(keep);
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
        "Yozakura beneath a dusky night sky, with drifting petals, gusts, and occasional rain."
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
        for drop in &mut self.raindrops {
            drop.x *= x_scale;
            drop.y *= y_scale;
        }
        for accumulated in &mut self.accumulation {
            accumulated.x = (accumulated.x as f32 * x_scale)
                .round()
                .clamp(0.0, width.saturating_sub(1) as f32) as u16;
        }
        self.width = width;
        self.height = height;
        self.accumulation.truncate(self.accumulation_limit());
    }

    fn update(&mut self, dt: f32, activity_intensity: f32) {
        let dt = dt.clamp(0.0, 0.25);
        self.time += dt;
        self.activity += (activity_intensity.clamp(0.0, 12.0) - self.activity) * dt.min(1.0);

        self.weather_timer -= dt;
        if self.weather_timer <= 0.0 {
            self.rain_target = if self.rain_target > 0.0 {
                0.0
            } else {
                self.rng.gen_range(0.35..1.0)
            };
            self.weather_timer = self.rng.gen_range(35.0..120.0);
        }
        let weather_rate = if self.rain_target > self.wetness {
            0.045
        } else {
            0.025
        };
        self.wetness += (self.rain_target - self.wetness) * (weather_rate * dt).min(1.0);

        self.gust_timer -= dt;
        if self.gust_duration > 0.0 {
            self.gust_duration -= dt;
        } else if self.gust_timer <= 0.0 {
            self.gust_duration = self.rng.gen_range(3.0..7.0);
            self.gust_timer = self.rng.gen_range(8.0..22.0);
        }
        let target_gust = if self.gust_duration > 0.0 { 1.0 } else { 0.0 };
        self.gust_strength += (target_gust - self.gust_strength) * (0.8 * dt).min(1.0);
        if self.gust_strength > 0.75 {
            self.clear_accumulation(dt * 0.12);
        }

        let wind = 0.22 + self.activity * 0.06 + self.gust_strength * 2.4;
        for index in 0..self.petals.len() {
            let mut petal = self.petals[index];
            petal.phase += dt * petal.flutter;
            petal.x += (petal.vx + wind) * dt + petal.phase.sin() * dt * 0.9;
            petal.y += petal.vy * dt;
            if petal.y >= self.height as f32 - 1.0 {
                self.add_accumulated_petal(petal.x);
                self.spawn_petal(&mut petal, false);
            } else if petal.x < -2.0 || petal.x > self.width as f32 + 2.0 {
                self.spawn_petal(&mut petal, false);
            }
            self.petals[index] = petal;
        }

        let rain_wind = 0.25 + self.gust_strength * 1.8;
        for index in 0..self.raindrops.len() {
            let mut drop = self.raindrops[index];
            drop.x += rain_wind * dt;
            drop.y += drop.speed * dt;
            if drop.y >= self.height as f32 || drop.x >= self.width as f32 {
                drop.x = self.rng.gen_range(0.0..self.width.max(1) as f32);
                drop.y = -self.rng.gen_range(0.0..self.height.max(1) as f32 * 0.2);
                drop.speed = self.rng.gen_range(8.0..18.0);
            }
            self.raindrops[index] = drop;
        }
        for petal in &mut self.accumulation {
            petal.lifetime -= dt;
        }
        self.accumulation.retain(|petal| petal.lifetime > 0.0);
        if self.activity > 2.0
            && self
                .rng
                .gen_bool((self.activity * dt * 0.02).min(0.2) as f64)
        {
            if let Some(petal) = self.petals.first_mut() {
                petal.y = -1.0;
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
        let cells = canvas.cells_mut();
        let rain_cooling = self.wetness * 0.42;
        for y in 0..height {
            let t = y as f32 / height.max(1) as f32;
            let bg = Rgb(
                lerp(11.0, 29.0, t) as u8,
                lerp(16.0, 35.0, t) as u8,
                lerp(33.0, 58.0, t) as u8,
            );
            let clear_warm = (1.0 - self.wetness) * 0.16;
            let cooled = Rgb(
                (bg.0 as f32 * (1.0 - rain_cooling) + 13.0 * rain_cooling) as u8,
                (bg.1 as f32 * (1.0 - rain_cooling) + 21.0 * rain_cooling) as u8,
                (bg.2 as f32 * (1.0 - rain_cooling) + 34.0 * rain_cooling) as u8,
            );
            let sky = Rgb(
                (cooled.0 as f32 + 13.0 * clear_warm) as u8,
                (cooled.1 as f32 + 5.0 * clear_warm) as u8,
                (cooled.2 as f32 + 5.0 * clear_warm) as u8,
            );
            for x in 0..width {
                let index = y * width + x;
                cells[index] = Cell {
                    ch: '▀',
                    fg: sky,
                    bg: sky,
                    ambient_fg: sky,
                    ambient_bg: sky,
                    ..Cell::default()
                };
            }
        }

        for blossom in &self.blossoms {
            let center_x = blossom.x * width as f32;
            let center_y = blossom.y * height as f32;
            let radius_x = (blossom.radius_x * width as f32).max(1.0);
            let radius_y = (blossom.radius_y * height as f32).max(1.0);
            let left = (center_x - radius_x * 1.5).floor().max(0.0) as usize;
            let right = (center_x + radius_x * 1.5).ceil().min(width as f32) as usize;
            let top = (center_y - radius_y * 1.5).floor().max(0.0) as usize;
            let bottom = (center_y + radius_y * 1.5).ceil().min(height as f32) as usize;
            let depth_color = lerp(0.48, 1.0, blossom.depth);
            for y in top..bottom {
                for x in left..right {
                    let dx = ((x as f32 - center_x) * 0.5 / radius_x).powi(2);
                    let dy = ((y as f32 - center_y) / radius_y).powi(2);
                    let distance = dx + dy;
                    if distance < 1.0 {
                        let intensity = (1.0 - distance).sqrt() * depth_color;
                        let bg = Rgb(
                            (16.0 + intensity * 24.0) as u8,
                            (13.0 + intensity * 12.0) as u8,
                            (25.0 + intensity * 20.0) as u8,
                        );
                        let fg = Rgb(
                            (74.0 + intensity * 105.0) as u8,
                            (37.0 + intensity * 60.0) as u8,
                            (56.0 + intensity * 76.0) as u8,
                        );
                        let cell = &mut cells[y * width + x];
                        cell.ch = '▀';
                        cell.fg = fg;
                        cell.bg = bg;
                        cell.ambient_fg = fg;
                        cell.ambient_bg = bg;
                    }
                }
            }
        }

        let trunk = Rgb(35, 25, 38);
        let branch = Rgb(27, 19, 31);
        let w = self.width as f32;
        let h = self.height as f32;
        draw_branch(
            cells,
            width,
            height,
            (w * 1.03, h * 0.84),
            (w * 0.77, h * 0.38),
            trunk,
        );
        draw_branch(
            cells,
            width,
            height,
            (w * 0.77, h * 0.38),
            (w * 0.67, h * -0.02),
            trunk,
        );
        draw_branch(
            cells,
            width,
            height,
            (w * 0.86, h * 0.54),
            (w * 1.02, h * 0.26),
            branch,
        );
        draw_branch(
            cells,
            width,
            height,
            (w * 0.74, h * 0.35),
            (w * 0.48, h * 0.12),
            branch,
        );
        draw_branch(
            cells,
            width,
            height,
            (w * 0.66, h * 0.21),
            (w * 0.72, h * 0.01),
            branch,
        );

        if self.wetness > 0.25 {
            for puddle in &self.puddles {
                let center_x = puddle.x * width as f32;
                let center_y = height.saturating_sub(1) as f32;
                let radius = puddle.radius.min(width as f32 * 0.18).max(1.0);
                let phase = self.time * (1.2 + self.wetness) + puddle.phase;
                let left = (center_x - radius * 2.0).floor().max(0.0) as usize;
                let right = (center_x + radius * 2.0).ceil().min(width as f32) as usize;
                for x in left..right {
                    let dx = (center_x - x as f32) * 0.5;
                    let ellipse = (dx / radius).powi(2);
                    if ellipse < 1.0 {
                        let ripple =
                            ((ellipse.sqrt() * 5.0 - phase).sin() * 0.5 + 0.5) * self.wetness;
                        let color = Rgb(
                            (60.0 + ripple * 48.0) as u8,
                            (83.0 + ripple * 48.0) as u8,
                            (111.0 + ripple * 38.0) as u8,
                        );
                        put_cell(cells, width, height, x as i32, center_y as i32, '~', color);
                    }
                }
            }
        }

        if self.wetness > 0.02 {
            let drop_color = Rgb(76, 107, 133);
            for drop in &self.raindrops {
                let x = drop.x.floor() as i32;
                let y = drop.y.floor() as i32;
                put_cell(cells, width, height, x, y, '╱', drop_color);
                if self.wetness > 0.62 {
                    put_cell(cells, width, height, x, y - 1, '·', drop_color);
                }
            }
        }

        for (index, petal) in self.petals.iter().enumerate() {
            let x = petal.x.round() as i32;
            let y = petal.y.round() as i32;
            let glyph = PETAL_GLYPHS
                [((self.time * petal.flutter + petal.phase) as usize + index) % PETAL_GLYPHS.len()];
            let brightness = lerp(0.45, 1.0, petal.depth);
            let color = Rgb(
                (140.0 + brightness * 77.0) as u8,
                (71.0 + brightness * 89.0) as u8,
                (102.0 + brightness * 104.0) as u8,
            );
            put_cell(cells, width, height, x, y, glyph, color);
        }

        for petal in &self.accumulation {
            let y = self.height as i32 - 1 - petal.y_offset as i32;
            put_cell(
                cells,
                width,
                height,
                petal.x as i32,
                y,
                '·',
                Rgb(180, 112, 137),
            );
        }
    }
}

fn lerp(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t.clamp(0.0, 1.0)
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

fn draw_branch(
    cells: &mut [Cell],
    width: usize,
    height: usize,
    start: (f32, f32),
    end: (f32, f32),
    color: Rgb,
) {
    let (mut x0, mut y0) = (start.0.round() as i32, start.1.round() as i32);
    let (x1, y1) = (end.0.round() as i32, end.1.round() as i32);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        put_cell(
            cells,
            width,
            height,
            x0,
            y0,
            if (x1 - start.0.round() as i32).signum() == (y1 - start.1.round() as i32).signum() {
                '╲'
            } else {
                '╱'
            },
            color,
        );
        if x0 == x1 && y0 == y1 {
            break;
        }
        let twice_error = 2 * error;
        if twice_error >= dy {
            error += dy;
            x0 += sx;
        }
        if twice_error <= dx {
            error += dx;
            y0 += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_theme(width: u16, height: u16) -> SakuraTheme {
        SakuraTheme::with_rng(width, height, StdRng::seed_from_u64(7))
    }

    #[test]
    fn sakura_renders_and_resizes_across_extreme_terminal_sizes() {
        let mut theme = test_theme(80, 24);
        let mut canvas = Canvas::new(80, 24);
        for (width, height) in [(20, 10), (80, 24), (200, 50)] {
            theme.resize(width, height);
            theme.update(0.033, 0.0);
            theme.render(&mut canvas);
            assert_eq!((canvas.width, canvas.height), (width, height));
            assert_eq!(canvas.cells_mut().len(), width as usize * height as usize);
            assert!(canvas
                .cells_mut()
                .iter()
                .any(|cell| cell.ch == '╲' || cell.ch == '╱'));
            assert!(canvas.cells_mut().iter().all(|cell| cell.bg.0 < 60));
        }
        theme.resize(0, 0);
        theme.render(&mut canvas);
        assert_eq!((canvas.width, canvas.height), (0, 0));
    }

    #[test]
    fn accumulation_is_capped_and_gusts_clear_only_a_portion() {
        let mut theme = test_theme(80, 24);
        for x in 0..100 {
            theme.add_accumulated_petal(x as f32);
        }
        assert_eq!(theme.accumulation.len(), 22);
        theme.clear_accumulation(0.4);
        assert!(theme.accumulation.len() < 22);
        assert!(!theme.accumulation.is_empty());
    }

    #[test]
    fn wetness_rises_and_falls_and_controls_puddle_visibility() {
        let mut theme = test_theme(80, 24);
        theme.rain_target = 1.0;
        theme.weather_timer = 100.0;
        theme.update(0.25, 0.0);
        assert!(theme.wetness > 0.0);
        theme.rain_target = 0.0;
        for _ in 0..200 {
            theme.update(0.25, 0.0);
        }
        assert!(theme.wetness < 0.2);

        let mut canvas = Canvas::new(80, 24);
        theme.wetness = 0.0;
        theme.render(&mut canvas);
        assert!(!canvas.cells_mut().iter().any(|cell| cell.ch == '~'));
        theme.wetness = 0.8;
        theme.render(&mut canvas);
        assert!(canvas.cells_mut().iter().any(|cell| cell.ch == '~'));
    }
}
