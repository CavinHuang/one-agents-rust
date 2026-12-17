//! The living backdrop: a slow scene drawn over the whole window, under its
//! popovers. Nothing asks for a frame while the window is hidden, while the
//! scene is frozen, or while the system asks for less motion.
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, Hsla, Path, PathBuilder, Pixels, Point, Task,
    TestSupportExt as _, Window, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgb, size, white,
};
use rust_i18n::t;

use super::AppShell;

/// A scene. The rates are the ones One gives its presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// A plain surface, with nothing drawn over it.
    Off,
    /// Slanting rain, drops sliding down the glass, a glow from the sea and
    /// the occasional fork of lightning.
    Rainy,
    /// Bright specks that drift and pulse, and scatter when an agent finishes.
    Fireflies,
    /// Stars in three depths over dark clouds, with brand-coloured meteors.
    Starfall,
    /// Blurred lights around the edges of the window, and a sweep of light.
    Bokeh,
}

impl Preset {
    /// The scene's name in the interface language.
    pub fn title(self) -> String {
        match self {
            Preset::Off => t!("scene.off"),
            Preset::Rainy => t!("scene.rainy"),
            Preset::Fireflies => t!("scene.fireflies"),
            Preset::Starfall => t!("scene.starfall"),
            Preset::Bokeh => t!("scene.bokeh"),
        }
        .to_string()
    }

    /// Frames a second the scene moves at. A plain surface does not move.
    fn fps(self) -> f32 {
        match self {
            Preset::Off => 0.,
            Preset::Rainy => 30.,
            Preset::Fireflies => 20.,
            Preset::Starfall => 12.,
            Preset::Bokeh => 15.,
        }
    }
}

#[derive(Clone, Copy)]
struct PaintStyle {
    brand: Hsla,
    light: bool,
    rain_level: u8,
    lightning_level: u8,
}

/// The scene, and when its next frame is due.
pub struct Backdrop {
    preset: Preset,
    /// Keep the current frame and ask for no other.
    eco: bool,
    rain_level: u8,
    lightning_level: u8,
    scene: Rc<RefCell<Scene>>,
    /// The wait for the next frame while one is pending, and when it ends.
    tick: Option<Task<()>>,
    due: Option<Instant>,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self::new(Preset::Rainy)
    }
}

impl Backdrop {
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            eco: false,
            rain_level: 2,
            lightning_level: 1,
            scene: Rc::default(),
            tick: None,
            due: None,
        }
    }

    pub fn preset(&self) -> Preset {
        self.preset
    }

    /// Whether the scene is frozen.
    pub fn eco(&self) -> bool {
        self.eco
    }

    /// Seconds the scene has run.
    pub fn elapsed(&self) -> f32 {
        self.scene.borrow().t
    }

    pub fn set_preset(&mut self, preset: Preset) {
        if self.preset != preset {
            self.preset = preset;
            self.tick = None;
            self.scene.borrow_mut().reset();
        }
    }

    pub fn set_eco(&mut self, eco: bool) {
        self.eco = eco;
    }

    /// Update the appearance of the preview; nothing is persisted.
    pub(super) fn configure(&mut self, rain_level: u8, lightning_level: u8) {
        self.rain_level = rain_level.min(4);
        self.lightning_level = lightning_level.min(4);
    }

    /// Move the scene forward by `seconds` without waiting for them, in frames
    /// of its own rate. For a screenshot of a scene in motion. It does nothing
    /// until the scene has been painted once at its size.
    pub fn step(&mut self, seconds: f32) {
        let fps = self.preset.fps();
        let mut scene = self.scene.borrow_mut();
        if fps == 0. || scene.built != Some(self.preset) {
            return;
        }
        let mut left = seconds;
        while left > 0. {
            let frame = (1. / fps).min(left);
            scene.step(frame, self.preset);
            left -= frame;
        }
        // Real time starts again from here.
        scene.hold();
    }

    /// Whether a strike of lightning is in the scene right now.
    pub fn striking(&self) -> bool {
        self.scene.borrow().lightning.is_some()
    }

    /// Whether a sweep of light is crossing the window right now.
    pub fn sweeping(&self) -> bool {
        self.scene.borrow().sweep.is_some()
    }

    /// An agent has just finished at `center`, in window coordinates: the
    /// fireflies near it scatter.
    pub fn finished_at(&self, center: Point<Pixels>) {
        let (x, y) = (center.x.as_f32(), center.y.as_f32());
        let mut scene = self.scene.borrow_mut();
        for fly in &mut scene.flies {
            let (dx, dy) = (fly.x - x, fly.y - y);
            let distance = (dx * dx + dy * dy).sqrt();
            if distance < STARTLE_RADIUS {
                fly.scare = fly.scare.max(1. - distance / STARTLE_RADIUS);
                // A speck that sits right on the point leaves the way it was heading.
                fly.away = if distance < 1. {
                    (fly.heading.cos(), fly.heading.sin())
                } else {
                    (dx / distance, dy / distance)
                };
            }
        }
    }

    /// An agent has just finished: three meteors cross the star field.
    pub fn celebrate(&self) {
        self.scene.borrow_mut().burst();
    }

    /// The scene, painted over everything under the popovers. The glow from
    /// the sea starts `left` points in: it belongs to the main pane alone.
    pub(super) fn render(
        &self,
        left: f32,
        now: Instant,
        watched: bool,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.preset == Preset::Off {
            return None;
        }
        let scene = self.scene.clone();
        // A frozen scene keeps its frame, and so does one under reduced motion.
        let (preset, frozen) = (self.preset, self.eco || cx.reduce_motion());
        let style = PaintStyle {
            brand: cx.theme().primary,
            light: !cx.theme().is_dark(),
            rain_level: self.rain_level,
            lightning_level: self.lightning_level,
        };
        Some(
            div()
                .id("backdrop")
                .test_support()
                .absolute()
                .inset_0()
                .child(
                    canvas(
                        |bounds, _, _| bounds,
                        move |bounds, _, window, _| {
                            let mut scene = scene.borrow_mut();
                            if frozen {
                                scene.hold();
                            } else {
                                scene.advance(now, preset, bounds, watched);
                            }
                            scene.paint(preset, left, style, bounds, window);
                        },
                    )
                    // A canvas left to itself is as tall as its content, which
                    // is nothing.
                    .absolute()
                    .inset_0(),
                )
                .into_any_element(),
        )
    }

    /// Ask for the frame that follows the one drawn at `now`, if the window is
    /// `watched`: on screen and active. A frame is only asked for while the
    /// scene moves and someone can be watching.
    ///
    /// The wait is counted from the frame being drawn, so the rate holds
    /// steady however long a frame takes to paint, and however often other
    /// things make the window redraw in between.
    pub(super) fn schedule(
        &mut self,
        now: Instant,
        watched: bool,
        _window: &Window,
        cx: &mut Context<AppShell>,
    ) {
        let fps = self.preset.fps();
        let frame = if fps == 0. || self.eco || cx.reduce_motion() {
            None
        } else {
            // Meteors are the one thing in the scenes that moves quickly.
            let fast = self.preset == Preset::Starfall && !self.scene.borrow().meteors.is_empty();
            Some(if fast {
                METEOR_FRAME
            } else {
                Duration::from_nanos(1_000_000_000 / u64::from(fps as u16))
            })
        };
        // A frame costs a redraw of the whole window, so the scene only moves
        // while someone can be watching. In the background, covered, or left
        // alone, it holds its frame and asks for nothing.
        let Some(frame) = frame.filter(|_| watched) else {
            self.tick = None;
            self.due = None;
            return;
        };
        // A pending frame is kept unless this one would be due sooner.
        if self.tick.is_some() && self.due.is_some_and(|due| due <= now + frame) {
            return;
        }
        self.due = Some(now + frame);
        self.tick = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(frame).await;
            this.update(cx, |this, cx| {
                this.backdrop.tick = None;
                this.backdrop.due = None;
                cx.notify();
            })
            .ok();
        }));
    }
}

/// The interval the star field keeps while a meteor is in it.
const METEOR_FRAME: Duration = Duration::from_nanos(33_333_333);
/// How far a finished agent scatters the fireflies, in points.
const STARTLE_RADIUS: f32 = 260.;

/// How far the rain leans to the left for every point it falls.
const RAIN_LEAN: f32 = 0.18;
/// One depth of rain: how many drops a scene of a million square points
/// holds, how fast they fall, how long they are, how much of that is the
/// bright head, and how bright the head and the two tones of the tail are.
#[derive(Clone, Copy)]
struct RainLayer {
    per_mpx: f32,
    speed: f32,
    length: (f32, f32),
    head: f32,
    head_share: f32,
    tail: (f32, f32),
    width: f32,
}

const RAIN_LAYERS: [RainLayer; 3] = [
    RainLayer {
        per_mpx: 40.,
        speed: 400.,
        length: (22., 41.),
        head: 0.12,
        head_share: 0.3,
        tail: (0.025, 0.05),
        width: 1.,
    },
    RainLayer {
        per_mpx: 20.,
        speed: 830.,
        length: (41., 85.),
        head: 0.28,
        head_share: 0.45,
        tail: (0.025, 0.075),
        width: 1.5,
    },
    RainLayer {
        per_mpx: 8.,
        speed: 1300.,
        length: (110., 250.),
        head: 0.3,
        head_share: 0.45,
        tail: (0.03, 0.09),
        width: 1.5,
    },
];
const RAIN_INK: u32 = 0xc7e2f7;
/// Drops on the glass a scene of a million square points holds.
const GLASS_PER_MPX: f32 = 3.;
/// How long the glow from the sea reaches up the main pane.
const HAZE_HEIGHT: f32 = 18.;
const HAZE_INK: u32 = 0xffd6ff;
/// How long a strike of lightning lasts, and how much of that is its flash.
const LIGHTNING_LIFE: f32 = 0.45;
const LIGHTNING_INK: u32 = 0xe8dcfa;
const FLIES_PER_MPX: f32 = 18.;
/// A band of stars: how many a scene of a million square points holds, how
/// wide they are and how bright.
#[derive(Clone, Copy)]
struct StarBand {
    per_mpx: f32,
    radius: f32,
    alpha: f32,
}

const STAR_BANDS: [StarBand; 3] = [
    StarBand {
        per_mpx: 140.,
        radius: 0.6,
        alpha: 0.22,
    },
    StarBand {
        per_mpx: 50.,
        radius: 0.9,
        alpha: 0.4,
    },
    StarBand {
        per_mpx: 16.,
        radius: 1.3,
        alpha: 0.75,
    },
];
const CLOUD_INKS: [u32; 3] = [0x504aa0, 0x783c96, 0x286e82];
const LIGHTS_PER_MPX: f32 = 22.;
const BOKEH_INKS: [u32; 5] = [0xffb86c, 0x8be9fd, 0xff79c6, 0xbd93f4, 0x50fa7b];
/// How long a sweep of light takes to cross the window, and how wide it is.
const SWEEP_LIFE: f32 = 2.2;
const SWEEP_WIDTH: f32 = 220.;

/// Everything a scene keeps between frames.
#[derive(Default)]
struct Scene {
    size: (f32, f32),
    /// The preset the particles belong to.
    built: Option<Preset>,
    /// When the scene last advanced.
    last: Option<Instant>,
    /// Seconds the scene has run.
    t: f32,
    rng: Rng,
    rain: [Vec<Raindrop>; 3],
    glass: Vec<GlassDrop>,
    flies: Vec<Firefly>,
    stars: Vec<Star>,
    clouds: Vec<Cloud>,
    lights: Vec<Light>,
    meteors: Vec<Meteor>,
    next_meteor: f32,
    lightning: Option<Lightning>,
    next_strike: f32,
    sweep: Option<Sweep>,
    next_sweep: f32,
}

#[derive(Debug)]
struct Raindrop {
    x: f32,
    y: f32,
    length: f32,
    seed: u64,
}

/// A drop on the glass, with the trail it has left above it.
#[derive(Debug)]
struct GlassDrop {
    x: f32,
    y: f32,
    length: f32,
    pace: f32,
    phase: f32,
}

#[derive(Debug)]
struct Firefly {
    x: f32,
    y: f32,
    heading: f32,
    pace: f32,
    phase: f32,
    rate: f32,
    /// How much of a fright is left, and which way it sends the speck.
    scare: f32,
    away: (f32, f32),
}

#[derive(Debug)]
struct Star {
    x: f32,
    y: f32,
    depth: usize,
    phase: f32,
    rate: f32,
}

#[derive(Debug)]
struct Cloud {
    x: f32,
    y: f32,
    radius: f32,
    tint: usize,
}

#[derive(Debug)]
struct Light {
    x: f32,
    y: f32,
    radius: f32,
    tint: usize,
    phase: f32,
    vx: f32,
    vy: f32,
}

#[derive(Debug)]
struct Meteor {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
}

#[derive(Debug)]
struct Lightning {
    bolt: Vec<(f32, f32)>,
    forks: Vec<Vec<(f32, f32)>>,
    age: f32,
}

#[derive(Debug)]
struct Sweep {
    age: f32,
}

impl Scene {
    fn reset(&mut self) {
        let rng = self.rng;
        *self = Scene {
            rng,
            ..Scene::default()
        };
    }

    /// Move the scene to `now`. Time only passes while the window is being
    /// watched: a scene that was left alone picks up where it stopped.
    fn advance(&mut self, now: Instant, preset: Preset, bounds: Bounds<Pixels>, watched: bool) {
        let size = (
            bounds.size.width.as_f32().max(1.),
            bounds.size.height.as_f32().max(1.),
        );
        if self.size != size || self.built != Some(preset) {
            self.size = size;
            self.built = Some(preset);
            self.fill(preset);
        }
        if !watched {
            self.hold();
            return;
        }
        // A long gap is a frame that took a while. The scene moves on from
        // where it was instead of jumping.
        let step = self
            .last
            .map_or(0., |last| (now - last).as_secs_f32().min(0.1));
        self.last = Some(now);
        self.step(step, preset);
    }

    /// Move everything in the scene forward by `step` seconds.
    fn step(&mut self, step: f32, preset: Preset) {
        self.t += step;
        let (width, height) = self.size;
        let t = self.t;
        match preset {
            Preset::Off => {}
            Preset::Rainy => {
                for (drops, depth) in self.rain.iter_mut().zip(RAIN_LAYERS) {
                    for drop in drops {
                        drop.y += depth.speed * step;
                        drop.x -= depth.speed * RAIN_LEAN * step;
                        // A drop that has fallen out comes back in above the top.
                        if drop.y - drop.length > height {
                            drop.y = -self.rng.between(drop.length, height * 0.6);
                            drop.x = self.rng.between(0., width + height * RAIN_LEAN);
                        }
                    }
                }
                for drop in &mut self.glass {
                    // Drops on the glass stop and go.
                    let push = 0.5 + 0.5 * (t * drop.pace + drop.phase).sin();
                    drop.y += 30. * drop.pace * push * push * step;
                    if drop.y - drop.length > height {
                        drop.y = self.rng.between(0.2 * height, 0.6 * height);
                        drop.x = self.rng.between(0., width);
                        drop.length = self.rng.between(50., 140.);
                    }
                }
                if let Some(lightning) = &mut self.lightning {
                    lightning.age += step;
                    if lightning.age > LIGHTNING_LIFE {
                        self.lightning = None;
                    }
                }
                self.next_strike -= step;
                if self.next_strike <= 0. {
                    self.strike();
                    self.next_strike = self.rng.between(25., 70.);
                }
            }
            Preset::Fireflies => {
                for fly in &mut self.flies {
                    fly.heading += (self.rng.unit() - 0.5) * 3. * step;
                    fly.x += fly.heading.cos() * fly.pace * step;
                    fly.y += fly.heading.sin() * fly.pace * step;
                    if fly.scare > 0. {
                        fly.x += fly.away.0 * 150. * fly.scare * step;
                        fly.y += fly.away.1 * 150. * fly.scare * step;
                        fly.scare = (fly.scare - step / 1.2).max(0.);
                    }
                    // The field wraps around on every side.
                    fly.x = fly.x.rem_euclid(width);
                    fly.y = fly.y.rem_euclid(height);
                }
            }
            Preset::Starfall => {
                self.next_meteor -= step;
                if self.next_meteor <= 0. {
                    self.spawn_meteor();
                    self.next_meteor = self.rng.between(5., 11.);
                }
                for meteor in &mut self.meteors {
                    meteor.age += step;
                    meteor.x += meteor.vx * step;
                    meteor.y += meteor.vy * step;
                }
                self.meteors.retain(|meteor| meteor.age < meteor.life);
            }
            Preset::Bokeh => {
                let (full_width, full_height) = (width + 240., height + 240.);
                for light in &mut self.lights {
                    // The lights drift, and come back in on the other side.
                    light.x = (light.x + 120. + light.vx * step).rem_euclid(full_width) - 120.;
                    light.y = (light.y + 120. + light.vy * step).rem_euclid(full_height) - 120.;
                }
                if let Some(sweep) = &mut self.sweep {
                    sweep.age += step;
                    if sweep.age > SWEEP_LIFE {
                        self.sweep = None;
                    }
                }
                self.next_sweep -= step;
                if self.next_sweep <= 0. {
                    self.sweep = Some(Sweep { age: 0. });
                    self.next_sweep = self.rng.between(14., 36.);
                }
            }
        }
    }

    /// Stop the clock: nothing passes until the scene is watched again.
    fn hold(&mut self) {
        self.last = None;
    }

    /// Seed the scene for `preset` at its size.
    fn fill(&mut self, preset: Preset) {
        let (width, height) = self.size;
        let million = width * height / 1e6;
        self.rain = Default::default();
        self.glass.clear();
        self.flies.clear();
        self.stars.clear();
        self.clouds.clear();
        self.lights.clear();
        self.meteors.clear();
        self.lightning = None;
        self.sweep = None;
        let count = |per_mpx: f32, rng: &mut Rng| (per_mpx * million + rng.unit()).floor() as usize;
        match preset {
            Preset::Off => {}
            Preset::Rainy => {
                for (drops, depth) in self.rain.iter_mut().zip(RAIN_LAYERS) {
                    for _ in 0..count(depth.per_mpx, &mut self.rng) {
                        let length = self.rng.between(depth.length.0, depth.length.1);
                        drops.push(Raindrop {
                            x: self.rng.between(0., width + height * RAIN_LEAN),
                            y: self.rng.between(-height, height),
                            length,
                            seed: self.rng.bits(),
                        });
                    }
                }
                for _ in 0..count(GLASS_PER_MPX, &mut self.rng) {
                    self.glass.push(GlassDrop {
                        x: self.rng.between(0., width),
                        y: self.rng.between(0., height),
                        length: self.rng.between(50., 140.),
                        pace: self.rng.between(0.6, 1.6),
                        phase: self.rng.between(0., std::f32::consts::TAU),
                    });
                }
                self.next_strike = self.rng.between(12., 40.);
            }
            Preset::Fireflies => {
                for _ in 0..count(FLIES_PER_MPX, &mut self.rng) {
                    self.flies.push(Firefly {
                        x: self.rng.between(0., width),
                        y: self.rng.between(0., height),
                        heading: self.rng.between(0., std::f32::consts::TAU),
                        pace: self.rng.between(6., 18.),
                        phase: self.rng.between(0., std::f32::consts::TAU),
                        rate: self.rng.between(0.4, 1.1),
                        scare: 0.,
                        away: (0., 0.),
                    });
                }
            }
            Preset::Starfall => {
                for (depth, band) in STAR_BANDS.iter().enumerate() {
                    for _ in 0..count(band.per_mpx, &mut self.rng) {
                        self.stars.push(Star {
                            x: self.rng.between(0., width),
                            y: self.rng.between(0., height),
                            depth,
                            phase: self.rng.between(0., std::f32::consts::TAU),
                            rate: self.rng.between(0.2, 0.9),
                        });
                    }
                }
                for (index, (across, down)) in [(0.22, 0.3), (0.62, 0.72), (0.86, 0.22)]
                    .into_iter()
                    .enumerate()
                {
                    self.clouds.push(Cloud {
                        x: width * across,
                        y: height * down,
                        radius: [0.42, 0.36, 0.28][index] * width.min(height),
                        tint: index,
                    });
                }
                self.next_meteor = self.rng.between(1.5, 4.);
            }
            Preset::Bokeh => {
                for _ in 0..count(LIGHTS_PER_MPX, &mut self.rng) {
                    let radius = self.rng.between(34., 120.);
                    // Only around the edges: the middle of the window is left
                    // for reading.
                    let (x, y) = loop {
                        let x = self.rng.between(0., width);
                        let y = self.rng.between(0., height);
                        let dx = (x - width / 2.) / (width / 2.);
                        let dy = (y - height / 2.) / (height / 2.);
                        if dx * dx + dy * dy > 0.45 {
                            break (x, y);
                        }
                    };
                    self.lights.push(Light {
                        x,
                        y,
                        radius,
                        tint: (self.rng.bits() % BOKEH_INKS.len() as u64) as usize,
                        phase: self.rng.between(0., std::f32::consts::TAU),
                        vx: self.rng.between(-9., 9.),
                        vy: self.rng.between(-6., 6.),
                    });
                }
                self.next_sweep = self.rng.between(6., 14.);
            }
        }
    }

    /// A strike: a jagged line from the top of the window down to somewhere
    /// above its bottom, with its fine teeth on it.
    fn strike(&mut self) {
        let (width, height) = self.size;
        let reach = height * self.rng.between(0.5, 0.8);
        let mut points = vec![(self.rng.between(0.15, 0.85) * width, 0.)];
        while points.last().is_some_and(|(_, y)| *y < reach) {
            let (x, y) = *points.last().expect("the bolt has a first point");
            points.push((
                x + self.rng.between(-30., 30.),
                y + self.rng.between(24., 52.),
            ));
        }
        points.last_mut().expect("the bolt has a first point").1 = reach;
        let forks: Vec<Vec<(f32, f32)>> = (0..2).map(|_| self.fork(&points)).collect();
        self.lightning = Some(Lightning {
            bolt: teeth(&points, &mut self.rng),
            forks: forks
                .iter()
                .map(|fork| teeth(fork, &mut self.rng))
                .collect(),
            age: 0.,
        });
    }

    /// A branch that leaves the bolt part-way down.
    fn fork(&mut self, bolt: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let at = bolt.len() / 4 + (self.rng.bits() as usize) % (bolt.len() / 2);
        let (mut x, mut y) = bolt[at.min(bolt.len() - 1)];
        let side = if self.rng.bits() & 1 == 0 { -1. } else { 1. };
        let mut fork = vec![(x, y)];
        for _ in 0..5 {
            x += side * self.rng.between(8., 26.);
            y += self.rng.between(12., 28.);
            fork.push((x, y));
        }
        fork
    }

    fn spawn_meteor(&mut self) {
        let (width, _) = self.size;
        let speed = self.rng.between(700., 1000.);
        let angle = self.rng.between(0.6, 0.95);
        self.meteors.push(Meteor {
            x: self.rng.between(0.2 * width, 1.1 * width),
            y: -20.,
            vx: -speed * angle.cos(),
            vy: speed * angle.sin(),
            age: 0.,
            life: self.rng.between(0.6, 1.1),
        });
    }

    fn burst(&mut self) {
        for _ in 0..3 {
            self.spawn_meteor();
        }
    }

    /// Draw the scene into `bounds`.
    fn paint(
        &self,
        preset: Preset,
        left: f32,
        style: PaintStyle,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        match preset {
            Preset::Off => {}
            Preset::Rainy => {
                if !style.light {
                    self.paint_haze(bounds, left, window);
                }
                if style.rain_level > 0 {
                    let rain = ink(if style.light { 0x7c6858 } else { RAIN_INK });
                    let glass = if style.light { rain } else { white() };
                    let strength = [0., 0.62, 1.0, 1.22, 1.44][usize::from(style.rain_level)];
                    self.paint_glass(bounds, glass, strength, window);
                    self.paint_rain(bounds, rain, strength, window);
                }
                if style.lightning_level > 0
                    && let Some(strike) = &self.lightning
                {
                    let strength = [0., 1.0, 1.18, 1.42, 1.70][usize::from(style.lightning_level)];
                    paint_lightning(bounds, strike, strength, window);
                }
            }
            Preset::Fireflies => self.paint_flies(bounds, style.brand, window),
            Preset::Starfall => self.paint_stars(bounds, style.brand, window),
            Preset::Bokeh => self.paint_bokeh(bounds, left, window),
        }
    }

    /// The glow from the sea: a band along the bottom of the main pane, with
    /// two mounds on it that drift from side to side.
    fn paint_haze(&self, bounds: Bounds<Pixels>, left: f32, window: &mut Window) {
        let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
        let pane = width - left;
        if pane < 120. {
            return;
        }
        let centre = left + pane * (0.5 + 0.1 * (self.t / 19.).sin());
        let (low, high) = ((pane * 0.84).min(610.), (pane * 0.52).min(383.));
        let haze = ink(HAZE_INK);
        window.paint_quad(fill(
            rect(left, height - HAZE_HEIGHT, pane, HAZE_HEIGHT),
            haze.opacity(0.0047),
        ));
        mound(window, centre, height - 13., low, 13., 0.0047, 0.0116);
        mound(window, centre, height - 8., high, 8., 0.0116, 0.0233);
    }

    fn paint_glass(&self, bounds: Bounds<Pixels>, ink: Hsla, strength: f32, window: &mut Window) {
        if self.glass.is_empty() {
            return;
        }
        let mut trails = PathBuilder::stroke(px(1.));
        for drop in &self.glass {
            trails.move_to(at(bounds, drop.x, drop.y - drop.length));
            trails.line_to(at(bounds, drop.x, drop.y));
            disc(
                window,
                at(bounds, drop.x, drop.y),
                1.,
                ink.opacity(0.12 * strength),
            );
        }
        window.paint_path(finish(trails), ink.opacity(0.045 * strength));
    }

    fn paint_rain(&self, bounds: Bounds<Pixels>, rain: Hsla, strength: f32, window: &mut Window) {
        let frame = (self.t * Preset::Rainy.fps()).round() as u32;
        let fall = 1. / (1. + RAIN_LEAN * RAIN_LEAN).sqrt();
        const SEGMENTS: usize = 4;
        for (drops, depth) in self.rain.iter().zip(RAIN_LAYERS) {
            let (mut dim, mut lit) = (
                PathBuilder::stroke(px(depth.width)),
                PathBuilder::stroke(px(depth.width)),
            );
            let mut heads = PathBuilder::stroke(px(depth.width));
            let (mut any_dim, mut any_lit, mut any_heads) = (false, false, false);
            for drop in drops {
                let (x, y) = (drop.x, drop.y);
                // A point `along` the drop's path, back up towards its tail.
                let back = |along: f32| at(bounds, x + along * RAIN_LEAN * fall, y - along * fall);
                heads.move_to(at(bounds, x, y));
                heads.line_to(back(drop.length * depth.head_share));
                any_heads = true;
                // The tail is four segments that flicker between two tones.
                let tail = drop.length * (1. - depth.head_share);
                for segment in 0..SEGMENTS {
                    let from =
                        drop.length * depth.head_share + tail * segment as f32 / SEGMENTS as f32;
                    let to = from + tail / SEGMENTS as f32;
                    // The tail flickers between two tones, four segments deep.
                    if (segment + flicker(drop.seed, frame) as usize).is_multiple_of(2) {
                        dim.move_to(back(from));
                        dim.line_to(back(to));
                        any_dim = true;
                    } else {
                        lit.move_to(back(from));
                        lit.line_to(back(to));
                        any_lit = true;
                    }
                }
            }
            if any_dim {
                window.paint_path(finish(dim), rain.opacity(depth.tail.0 * strength));
            }
            if any_lit {
                window.paint_path(finish(lit), rain.opacity(depth.tail.1 * strength));
            }
            if any_heads {
                window.paint_path(finish(heads), rain.opacity(depth.head * strength));
            }
        }
    }

    fn paint_flies(&self, bounds: Bounds<Pixels>, brand: Hsla, window: &mut Window) {
        if self.flies.is_empty() {
            return;
        }
        let mut trails = PathBuilder::stroke(px(1.));
        for fly in &self.flies {
            let pulse = 0.5 + 0.5 * (self.t * fly.rate * std::f32::consts::TAU + fly.phase).sin();
            let bright = 0.08 + 0.92 * pulse * pulse;
            let here = at(bounds, fly.x, fly.y);
            trails.move_to(at(
                bounds,
                fly.x - fly.heading.cos() * fly.pace * 0.3,
                fly.y - fly.heading.sin() * fly.pace * 0.3,
            ));
            trails.line_to(here);
            glow(window, here, 7., brand, 0.24 * bright, 5);
            disc(window, here, 1.4, white().opacity(0.9 * bright));
        }
        window.paint_path(finish(trails), brand.opacity(0.3));
    }

    fn paint_stars(&self, bounds: Bounds<Pixels>, brand: Hsla, window: &mut Window) {
        for cloud in &self.clouds {
            glow(
                window,
                at(bounds, cloud.x, cloud.y),
                cloud.radius,
                ink(CLOUD_INKS[cloud.tint]),
                0.06,
                8,
            );
        }
        for star in &self.stars {
            let band = STAR_BANDS[star.depth];
            let twinkle =
                0.55 + 0.45 * (self.t * star.rate * std::f32::consts::TAU + star.phase).sin();
            disc(
                window,
                at(bounds, star.x, star.y),
                band.radius,
                white().opacity(band.alpha * twinkle),
            );
        }
        for meteor in &self.meteors {
            let fade = (meteor.age / 0.15).min(1.) * (1. - meteor.age / meteor.life).sqrt();
            let length = 160. * (meteor.age / 0.25).min(1.);
            let speed = meteor.vx.hypot(meteor.vy).max(1.);
            let (dx, dy) = (meteor.vx / speed, meteor.vy / speed);
            for third in 0..3 {
                let (from, to) = (length * third as f32 / 3., length * (third + 1) as f32 / 3.);
                window.paint_path(
                    line(
                        at(bounds, meteor.x - dx * from, meteor.y - dy * from),
                        at(bounds, meteor.x - dx * to, meteor.y - dy * to),
                        1.5,
                    ),
                    brand.opacity([0.85, 0.4, 0.14][third] * fade),
                );
            }
            disc(
                window,
                at(bounds, meteor.x, meteor.y),
                1.6,
                white().opacity(fade),
            );
        }
    }

    fn paint_bokeh(&self, bounds: Bounds<Pixels>, left: f32, window: &mut Window) {
        let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
        let (cx, cy, rx, ry) = (
            left + (width - left) / 2.,
            height / 2.,
            (width - left) * 0.3,
            height * 0.3,
        );
        for light in &self.lights {
            let (dx, dy) = ((light.x - cx) / rx, (light.y - cy) / ry);
            // The middle of the main pane stays quiet.
            let calm = smoothstep(0.55, 1.25, (dx * dx + dy * dy).sqrt());
            let breathe = 1. + 0.06 * (self.t * 0.3 + light.phase).sin();
            glow(
                window,
                at(bounds, light.x, light.y),
                light.radius * breathe,
                ink(BOKEH_INKS[light.tint]),
                0.07 * calm,
                8,
            );
        }
        if let Some(sweep) = &self.sweep {
            paint_sweep(bounds, sweep, window);
        }
    }
}

/// Which tone a drop's tail starts on. It changes from frame to frame.
fn flicker(seed: u64, frame: u32) -> u32 {
    let mixed =
        (seed ^ u64::from(frame).wrapping_mul(0x9E37_79B9)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (mixed >> 63) as u32
}

/// How bright a strike of lightning is `age` seconds after it began.
fn strike_brightness(age: f32) -> f32 {
    const FLASH: f32 = 0.06;
    if age < FLASH {
        1.
    } else {
        (1. - (age - FLASH) / (LIGHTNING_LIFE - FLASH))
            .clamp(0., 1.)
            .powi(2)
    }
}

/// 0 below `from`, 1 above `to`, and a smooth climb between.
fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let share = ((value - from) / (to - from)).clamp(0., 1.);
    share * share * (3. - 2. * share)
}

/// A point `x` right and `y` down from the window's top-left corner.
fn at(bounds: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    bounds.origin + point(px(x), px(y))
}

/// A rectangle in the same coordinates.
fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

/// A colour, given as `rrggbb`.
fn ink(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn finish(path: PathBuilder) -> Path {
    path.build().expect("a polyline is a valid path")
}

/// A stroked line segment.
fn line(from: Point<Pixels>, to: Point<Pixels>, width: f32) -> Path {
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(from);
    path.line_to(to);
    finish(path)
}

/// A stroked line through `points`.
fn polyline(points: &[Point<Pixels>], width: f32) -> Path {
    let mut path = PathBuilder::stroke(px(width));
    for (index, at) in points.iter().enumerate() {
        if index == 0 {
            path.move_to(*at);
        } else {
            path.line_to(*at);
        }
    }
    finish(path)
}

/// A filled polygon.
fn polygon(points: &[Point<Pixels>]) -> Path {
    let mut path = PathBuilder::fill();
    for (index, at) in points.iter().enumerate() {
        if index == 0 {
            path.move_to(*at);
        } else {
            path.line_to(*at);
        }
    }
    path.close();
    finish(path)
}

fn disc(window: &mut Window, center: Point<Pixels>, radius: f32, color: Hsla) {
    if radius <= 0. || color.a <= 0. {
        return;
    }
    window.paint_quad(
        fill(
            Bounds::new(
                center - point(px(radius), px(radius)),
                size(px(radius * 2.), px(radius * 2.)),
            ),
            color,
        )
        .corner_radii(Corners::all(px(radius))),
    );
}

/// A disc that is `peak` bright in its middle and fades smoothly to nothing
/// at its rim: `rings` circles stacked from the rim inward, each adding a
/// little more than the one around it.
fn glow(
    window: &mut Window,
    center: Point<Pixels>,
    radius: f32,
    color: Hsla,
    peak: f32,
    rings: usize,
) {
    let rings_f = rings as f32;
    for ring in 0..rings {
        let inward = 1. - ring as f32 / rings_f;
        disc(
            window,
            center,
            radius * inward.sqrt(),
            color.opacity(peak * (2. * ring as f32 + 1.) / (rings_f * rings_f)),
        );
    }
}

/// A mound of light along the bottom of the main pane: flat in the middle,
/// dropping to `outer` within the last thirty points on each side.
fn mound(
    window: &mut Window,
    centre: f32,
    top: f32,
    half: f32,
    height: f32,
    outer: f32,
    peak: f32,
) {
    const RAMP: f32 = 30.;
    if half < RAMP * 2. {
        return;
    }
    let haze = ink(HAZE_INK);
    window.paint_quad(fill(
        rect(centre - half + RAMP, top, (half - RAMP) * 2., height),
        haze.opacity(peak),
    ));
    window.paint_quad(fill(
        rect(centre - half, top, RAMP, height),
        linear_gradient(
            90.,
            linear_color_stop(haze.opacity(outer), 0.),
            linear_color_stop(haze.opacity(peak), 1.),
        ),
    ));
    window.paint_quad(fill(
        rect(centre + half - RAMP, top, RAMP, height),
        linear_gradient(
            90.,
            linear_color_stop(haze.opacity(peak), 0.),
            linear_color_stop(haze.opacity(outer), 1.),
        ),
    ));
}

fn paint_lightning(
    bounds: Bounds<Pixels>,
    lightning: &Lightning,
    strength: f32,
    window: &mut Window,
) {
    let flash =
        strength * strike_brightness(lightning.age) * (0.8 + 0.2 * (lightning.age * 95.).sin());
    if flash < 0.02 {
        return;
    }
    let ink = ink(LIGHTNING_INK);
    // A wide halo, a bright body, and a white heart.
    for (width, share, color) in [(16., 0.1, ink), (5., 0.4, ink), (1.8, 1., white())] {
        for line in std::iter::once(&lightning.bolt).chain(lightning.forks.iter()) {
            let points: Vec<Point<Pixels>> = line.iter().map(|(x, y)| at(bounds, *x, *y)).collect();
            window.paint_path(
                polyline(&points, width),
                color.opacity((share * flash).min(1.)),
            );
        }
    }
    // The whole window lights up with it.
    window.paint_quad(fill(bounds, ink.opacity(0.06 * flash)));
}

/// The fine teeth of a lightning line: every segment is broken at a point a
/// little to one side of its middle.
fn teeth(points: &[(f32, f32)], rng: &mut Rng) -> Vec<(f32, f32)> {
    let mut toothed = Vec::with_capacity(points.len() * 2);
    for pair in points.windows(2) {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        toothed.push((ax, ay));
        let along = rng.between(0.35, 0.65);
        // Sideways is at right angles to the segment.
        let (dx, dy) = (bx - ax, by - ay);
        let length = (dx * dx + dy * dy).sqrt().max(1.);
        let off = rng.between(-9., 9.);
        toothed.push((
            ax + dx * along - dy / length * off,
            ay + dy * along + dx / length * off,
        ));
    }
    if let Some(last) = points.last() {
        toothed.push(*last);
    }
    toothed
}

/// A wide band of light that crosses the window from one side to the other.
fn paint_sweep(bounds: Bounds<Pixels>, sweep: &Sweep, window: &mut Window) {
    let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    // Along the band, and across it.
    let (dx, dy) = (0.35f32.cos(), 0.35f32.sin());
    let (nx, ny) = (-dy, dx);
    let reach = (width * nx.abs() + height * ny.abs()) / 2. + SWEEP_WIDTH;
    let along = -reach + 2. * reach * sweep.age / SWEEP_LIFE;
    let fade = (std::f32::consts::PI * sweep.age / SWEEP_LIFE).sin();
    let (cx, cy) = (width / 2. + nx * along, height / 2. + ny * along);
    let long = width + height;
    let near = |along: f32, across: f32| {
        at(
            bounds,
            cx + dx * along + nx * across,
            cy + dy * along + ny * across,
        )
    };
    let light = white().opacity(0.035 * fade);
    let across = (nx.atan2(ny).to_degrees() + 360.) % 360.;
    let half = SWEEP_WIDTH / 2.;
    window.paint_path(
        polygon(&[
            near(-long, -half),
            near(long, -half),
            near(long, 0.),
            near(-long, 0.),
        ]),
        linear_gradient(
            across,
            linear_color_stop(white().opacity(0.), 0.),
            linear_color_stop(light, 1.),
        ),
    );
    window.paint_path(
        polygon(&[
            near(-long, 0.),
            near(long, 0.),
            near(long, half),
            near(-long, half),
        ]),
        linear_gradient(
            across,
            linear_color_stop(light, 0.),
            linear_color_stop(white().opacity(0.), 1.),
        ),
    );
}

/// A small, seeded random source: a scene reads the same every time it is
/// built, so a screenshot can be compared with another.
#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        Self(0x9E37_79B9_7F4A_7C15)
    }
}

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn bits(&mut self) -> u64 {
        self.next()
    }

    /// Somewhere from 0 up to, but not including, 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.
    }

    /// Somewhere from `from` to `to`.
    fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)))
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn each_scene_moves_at_the_rate_of_its_preset() {
        assert_eq!(Preset::Rainy.fps(), 30.);
        assert_eq!(Preset::Fireflies.fps(), 20.);
        assert_eq!(Preset::Starfall.fps(), 12.);
        assert_eq!(Preset::Bokeh.fps(), 15.);
        assert_eq!(Preset::Off.fps(), 0.);
    }

    #[test]
    fn the_random_source_reads_the_same_every_time() {
        let (mut first, mut second) = (Rng::default(), Rng::default());
        for _ in 0..200 {
            let value = first.unit();
            assert_eq!(value, second.unit());
            assert!((0. ..1.).contains(&value));
        }
        let mut third = Rng::default();
        assert!((2. ..4.).contains(&third.between(2., 4.)));
        assert_eq!(third.between(5., 5.), 5.);
    }

    #[test]
    fn a_scene_holds_what_its_size_calls_for() {
        let mut scene = Scene::default();
        scene.advance(Instant::now(), Preset::Rainy, window(1826., 1009.), true);
        let million = 1826. * 1009. / 1e6;
        let drops: usize = scene.rain.iter().map(Vec::len).sum();
        assert!((drops as f32 - 68. * million).abs() <= 4., "{drops}");
        assert!((scene.glass.len() as f32 - GLASS_PER_MPX * million).abs() <= 1.);
        for (drops, depth) in scene.rain.iter().zip(RAIN_LAYERS) {
            assert!(
                drops
                    .iter()
                    .all(|drop| (depth.length.0..=depth.length.1).contains(&drop.length))
            );
        }
        scene.advance(
            Instant::now(),
            Preset::Fireflies,
            window(1826., 1009.),
            true,
        );
        assert!((scene.flies.len() as f32 - FLIES_PER_MPX * million).abs() <= 1.);
        assert!(scene.rain.iter().all(Vec::is_empty));
        assert!(scene.glass.is_empty());
    }

    #[test]
    fn rain_falls_along_its_slope_and_comes_back_above_the_top() {
        let mut scene = Scene::default();
        let start = Instant::now();
        scene.advance(start, Preset::Rainy, window(1000., 600.), true);
        let before: Vec<(f32, f32)> = scene.rain[2].iter().map(|drop| (drop.x, drop.y)).collect();
        scene.advance(
            start + Duration::from_millis(33),
            Preset::Rainy,
            window(1000., 600.),
            true,
        );
        for (drop, (x, y)) in scene.rain[2].iter().zip(&before) {
            if drop.y < 0. {
                continue;
            }
            assert!(drop.y > *y, "{drop:?} was {x} {y}");
            assert!(
                near((x - drop.x) / (drop.y - y), RAIN_LEAN),
                "{drop:?} was {x} {y}"
            );
        }
        // A drop that has left through the bottom is back above the top.
        for drop in &mut scene.rain[2] {
            drop.y -= 2000.;
        }
        scene.advance(
            start + Duration::from_millis(66),
            Preset::Rainy,
            window(1000., 600.),
            true,
        );
        assert!(scene.rain[2].iter().all(|drop| drop.y < 0.));
    }

    #[test]
    fn a_strike_flashes_then_fades_inside_the_window() {
        assert_eq!(strike_brightness(0.02), 1.);
        assert!(strike_brightness(0.2) > strike_brightness(0.35));
        assert_eq!(strike_brightness(LIGHTNING_LIFE), 0.);
        let mut scene = Scene {
            size: (1200., 800.),
            ..Scene::default()
        };
        for _ in 0..20 {
            scene.strike();
            let lightning = scene.lightning.take().expect("a strike");
            assert!(lightning.bolt.len() >= 12, "{lightning:?}");
            assert_eq!(lightning.forks.len(), 2);
            assert!(lightning.forks.iter().all(|fork| fork.len() >= 10));
            for (x, y) in lightning
                .bolt
                .iter()
                .chain(lightning.forks.iter().flatten())
            {
                assert!(
                    *x >= -60. && *x <= 1260. && *y >= 0. && *y <= 800.,
                    "{x} {y}"
                );
            }
        }
    }

    #[test]
    fn a_finished_agent_scatters_the_fireflies_near_it() {
        let backdrop = Backdrop::new(Preset::Fireflies);
        {
            let mut scene = backdrop.scene.borrow_mut();
            scene.advance(
                Instant::now(),
                Preset::Fireflies,
                window(2000., 1000.),
                true,
            );
            for fly in &mut scene.flies {
                (fly.x, fly.y) = (1000., 500.);
            }
        }
        backdrop.finished_at(point(px(1000.), px(500.)));
        assert!(
            backdrop
                .scene
                .borrow()
                .flies
                .iter()
                .all(|fly| fly.scare == 1. && near(fly.away.0.hypot(fly.away.1), 1.))
        );
        let mut scene = backdrop.scene.borrow_mut();
        let start = Instant::now();
        for tick in 1..=14 {
            scene.advance(
                start + Duration::from_millis(100 * tick),
                Preset::Fireflies,
                window(2000., 1000.),
                true,
            );
        }
        assert!(scene.flies.iter().all(|fly| fly.scare == 0.));
    }

    #[test]
    fn a_finished_agent_sends_three_meteors_across_the_stars() {
        let mut scene = Scene {
            size: (1200., 800.),
            ..Scene::default()
        };
        scene.burst();
        assert_eq!(scene.meteors.len(), 3);
        assert!(
            scene
                .meteors
                .iter()
                .all(|meteor| meteor.vx < 0. && meteor.vy > 0.)
        );
    }

    #[test]
    fn the_calm_middle_fades_smoothly_into_the_edges() {
        assert_eq!(smoothstep(0.55, 1.25, 0.), 0.);
        assert_eq!(smoothstep(0.55, 1.25, 2.), 1.);
        assert!(near(smoothstep(0.55, 1.25, 0.9), 0.5));
    }
}
