// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The loop itself.

use std::time::{Duration, Instant};

use mua_audio_out::AudioPlayer;
use mua_platform::{display_available, Event, Window, WindowDesc};
use mua_profile as profile;
use mua_rhi::{ClearValue, CullMode, Device, DrawCall, RhiError, TextureFormat, Viewport};
use mua_rhi_gl::GlDevice;
use mua_sprite::{Camera2d, Font, SpriteBatch};

use crate::input::Input;

/// Why the application could not start, or stopped badly.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppError {
    /// There is no display to open a window on.
    NoDisplay,
    /// The window could not be created.
    Window(String),
    /// The graphics device could not be created.
    Device(String),
    /// A draw or present failed.
    Render(RhiError),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoDisplay => write!(f, "no display: set DISPLAY, or run a headless sample"),
            Self::Window(detail) => write!(f, "could not open a window: {detail}"),
            Self::Device(detail) => write!(f, "could not create a graphics device: {detail}"),
            Self::Render(e) => write!(f, "rendering failed: {e}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<RhiError> for AppError {
    fn from(e: RhiError) -> Self {
        Self::Render(e)
    }
}

/// How the application starts.
pub struct AppConfig {
    /// Window title.
    pub title: &'static str,
    /// Window width in pixels.
    pub width: u32,
    /// Window height in pixels.
    pub height: u32,
    /// Fixed updates per second.
    pub update_hz: u32,
    /// Audio sample rate, or `None` for no audio at all.
    pub sample_rate: Option<u32>,
    /// Colour the frame starts as.
    pub clear: [f32; 4],
    /// Start with the profiler recording.
    pub profile: bool,
    /// Stop after this many frames. For tests and for `--frames N`.
    pub max_frames: Option<u64>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "MUA Engine",
            width: 1280,
            height: 720,
            update_hz: 60,
            sample_rate: Some(48_000),
            clear: [0.07, 0.08, 0.12, 1.0],
            profile: true,
            max_frames: None,
        }
    }
}

/// What a game is told during `update`.
pub struct Context<'a> {
    /// What the player is doing.
    pub input: &'a Input,
    /// Seconds per fixed update — **constant**, which is what makes a
    /// simulation reproducible.
    pub dt: f32,
    /// Seconds since the application started.
    pub elapsed: f32,
    /// Frames presented so far.
    pub frame: u64,
    /// Current window size.
    pub size: (u32, u32),
    /// The audio mixer, or `None` when audio was disabled.
    pub audio: Option<&'a AudioPlayer>,
    quit: &'a mut bool,
}

impl Context<'_> {
    /// Asks the loop to stop after this frame.
    pub fn quit(&mut self) {
        *self.quit = true;
    }
}

/// What a game is given during `render`.
pub struct RenderContext<'a> {
    /// A 2D batch, already cleared, drawn after the game returns.
    ///
    /// Everything a HUD needs, and the whole of a 2D game. A 3D game ignores
    /// it and uses [`RenderContext::device`].
    pub batch: &'a mut SpriteBatch,
    /// The built-in font.
    pub font: &'a Font,
    /// The device, for a game drawing its own geometry.
    pub device: &'a mut GlDevice,
    /// Window size in pixels.
    pub size: (u32, u32),
    /// How far between fixed updates this frame is, in `[0, 1)`.
    ///
    /// For interpolating a position between the last two updates, which is
    /// what stops a 60 Hz simulation from looking stepped on a 144 Hz display.
    pub alpha: f32,
    /// Seconds since the application started.
    pub elapsed: f32,
    /// The frame about to be presented.
    pub frame: u64,
}

/// What a game implements.
///
/// `update` and `render` are separate because they run at different rates —
/// see the crate documentation.
pub trait Game {
    /// One fixed simulation step.
    fn update(&mut self, ctx: &mut Context<'_>);

    /// Draws one frame.
    ///
    /// The default draws nothing, for a game that only wants the 2D batch.
    fn render(&mut self, ctx: &mut RenderContext<'_>) {
        let _ = ctx;
    }

    /// Called for every window event, before `update`.
    ///
    /// Input is already folded into [`Context::input`]; this is for the events
    /// that are not input — a resize, a file drop, a close request a game wants
    /// to intercept.
    fn on_event(&mut self, event: &Event) {
        let _ = event;
    }
}

/// A window, a device, a mixer and a loop.
pub struct App {
    window: Window,
    device: GlDevice,
    audio: Option<AudioPlayer>,
    config: AppConfig,
}

impl App {
    /// Opens a window and creates a device.
    ///
    /// # Errors
    ///
    /// [`AppError::NoDisplay`] when there is no display server,
    /// [`AppError::Window`] or [`AppError::Device`] when either could not be
    /// created.
    pub fn new(config: AppConfig) -> Result<Self, AppError> {
        if !display_available() {
            return Err(AppError::NoDisplay);
        }
        let window = Window::new(&WindowDesc {
            title: config.title,
            width: config.width,
            height: config.height,
        })
        .map_err(|e| AppError::Window(e.to_string()))?;

        let device = GlDevice::with_window(window.raw_handle())
            .map_err(|e| AppError::Device(e.to_string()))?;

        // Audio is optional and its absence is never fatal: a machine with no
        // sound card runs the game silently. `start_or_silent` keeps game
        // timing identical either way.
        let audio = config.sample_rate.map(|rate| AudioPlayer::start_or_silent(rate).0);

        Ok(Self { window, device, audio, config })
    }

    /// `true` when audio is running on a real device.
    #[must_use]
    pub fn has_audio_device(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| !a.is_silent())
    }

    /// Runs until the game quits or the window closes.
    ///
    /// # Errors
    ///
    /// Returns the first rendering failure.
    #[allow(clippy::too_many_lines)]
    pub fn run<G: Game>(mut self, mut game: G) -> Result<(), AppError> {
        profile::set_enabled(self.config.profile);

        let font = Font::built_in();
        // The built-in font always draws itself; the `None` arm is for a
        // caller-supplied sheet, which this loop does not take yet.
        let font_pixels = font.build_texture().unwrap_or_default();
        let mut font_texture = self.device.create_texture(&mua_rhi::TextureDesc {
            label: "mua-app-font",
            width: font.atlas().width(),
            height: font.atlas().height(),
            format: TextureFormat::Rgba8Unorm,
            usage: mua_rhi::TextureUsage::COPY_DST,
        })?;
        self.device.upload_texture(&mut font_texture, &font_pixels)?;
        // Nearest: a 5×7 glyph filtered linearly is a smear.
        self.device.set_texture_filter(&mut font_texture, mua_rhi::TextureFilter::Nearest)?;

        let mut input = Input::new();
        let mut batch = SpriteBatch::with_capacity(1024);
        let mut size = (self.config.width, self.config.height);

        let step = Duration::from_secs_f64(1.0 / f64::from(self.config.update_hz.max(1)));
        let dt = step.as_secs_f32();
        // At most this many updates per frame. Beyond it the simulation falls
        // behind on purpose — because the alternative is the spiral of death,
        // where catching up costs more than the time being caught up on.
        let max_catch_up = 5;

        let started = Instant::now();
        let mut previous = started;
        let mut accumulator = Duration::ZERO;
        let mut frame = 0_u64;
        let mut quit = false;

        let frames_counter = profile::counter("app.frames");
        let updates_counter = profile::counter("app.updates");
        let quads_counter = profile::counter("app.hud_quads");

        while !quit {
            profile::begin_frame();
            let now = Instant::now();
            let real = now.saturating_duration_since(previous);
            previous = now;
            // A frame longer than a second is a stall — a breakpoint, a window
            // drag, a laptop waking. Pretending it was one step keeps the
            // simulation continuous rather than teleporting everything.
            accumulator += real.min(Duration::from_secs(1));

            {
                let _scope = profile::scope("app.input");
                input.begin_frame();
                for event in self.window.poll_events() {
                    match event {
                        Event::CloseRequested => quit = true,
                        Event::Resized { width, height } => {
                            size = (width.max(1), height.max(1));
                        }
                        _ => {}
                    }
                    input.handle(&event);
                    game.on_event(&event);
                }
            }

            {
                let _scope = profile::scope("app.update");
                let mut steps = 0;
                while accumulator >= step && steps < max_catch_up {
                    let mut ctx = Context {
                        input: &input,
                        dt,
                        elapsed: started.elapsed().as_secs_f32(),
                        frame,
                        size,
                        audio: self.audio.as_ref(),
                        quit: &mut quit,
                    };
                    game.update(&mut ctx);
                    accumulator -= step;
                    steps += 1;
                    updates_counter.add(1);
                }
                if steps == max_catch_up {
                    // Dropped rather than owed: keeping the debt is what turns
                    // one stall into a permanently slow game.
                    accumulator = Duration::ZERO;
                }
            }

            {
                let _scope = profile::scope("app.render");

                // Cleared *before* the game draws, not after. A game that
                // renders its own 3D into the window — which is what
                // `RenderContext::device` is for — would otherwise have it
                // wiped by the clear that came with the HUD's draw.
                let clear = ClearValue::Color {
                    r: self.config.clear[0],
                    g: self.config.clear[1],
                    b: self.config.clear[2],
                    a: self.config.clear[3],
                };
                self.device.draw_to_window(
                    size.0,
                    size.1,
                    Some(clear),
                    &DrawCall {
                        vertices: &[],
                        indices: &[],
                        viewport: Viewport::full(size.0, size.1),
                        cull: CullMode::None,
                    },
                    &mua_math::Mat4::IDENTITY,
                )?;

                batch.clear();
                let alpha = accumulator.as_secs_f32() / dt.max(f32::EPSILON);
                {
                    let mut ctx = RenderContext {
                        batch: &mut batch,
                        font: &font,
                        device: &mut self.device,
                        size,
                        alpha: alpha.clamp(0.0, 1.0),
                        elapsed: started.elapsed().as_secs_f32(),
                        frame,
                    };
                    game.render(&mut ctx);
                }

                // The HUD goes on last and does **not** clear, so whatever
                // the game drew is still there underneath it.
                if !batch.is_empty() {
                    quads_counter.add(batch.quad_count() as u64);
                    let mvp = Camera2d::for_screen(size.0, size.1).matrix();
                    // An overlay: no depth test, so the HUD is not occluded by
                    // whatever the game drew in front of its plane.
                    self.device.draw_overlay_textured(
                        size.0,
                        size.1,
                        &DrawCall {
                            vertices: batch.vertices(),
                            indices: batch.indices(),
                            viewport: Viewport::full(size.0, size.1),
                            cull: CullMode::Back,
                        },
                        &mvp,
                        &font_texture,
                    )?;
                }
            }

            {
                let _scope = profile::scope("app.present");
                self.device.present().map_err(AppError::Render)?;
            }

            frame += 1;
            frames_counter.add(1);
            let _ = profile::end_frame();

            if self.config.max_frames.is_some_and(|limit| frame >= limit) {
                quit = true;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game that records what it was told.
    #[derive(Default)]
    struct Recorder {
        updates: u32,
        renders: u32,
        last_alpha: f32,
    }

    impl Game for Recorder {
        fn update(&mut self, ctx: &mut Context<'_>) {
            self.updates += 1;
            if self.updates >= 3 {
                ctx.quit();
            }
        }
        fn render(&mut self, ctx: &mut RenderContext<'_>) {
            self.renders += 1;
            self.last_alpha = ctx.alpha;
            ctx.batch.rect(0.0, 0.0, 10.0, 10.0, [255; 4]);
        }
    }

    #[test]
    fn a_default_config_is_a_sensible_window() {
        let config = AppConfig::default();
        assert_eq!(config.update_hz, 60);
        assert!(config.width >= 640 && config.height >= 480);
        assert_eq!(config.sample_rate, Some(48_000));
        assert!(config.max_frames.is_none(), "a game runs until it is closed");
    }

    #[test]
    fn errors_say_which_part_failed() {
        // "No display" is a shrug on a headless box; "device failed" is a bug
        // report. They must not read the same.
        assert!(AppError::NoDisplay.to_string().contains("no display"));
        assert!(AppError::Window("x".into()).to_string().contains("window"));
        assert!(AppError::Device("x".into()).to_string().contains("graphics device"));
    }

    #[test]
    fn running_without_a_display_fails_before_anything_else() {
        // The test machine may or may not have one. Either outcome is correct;
        // what matters is that the error is the *specific* one, so a headless
        // CI run does not look like a driver problem.
        match App::new(AppConfig { max_frames: Some(1), ..AppConfig::default() }) {
            Err(AppError::NoDisplay) => {}
            Err(other) => {
                let text = other.to_string();
                assert!(
                    text.contains("window") || text.contains("graphics device"),
                    "unexpected failure: {text}"
                );
            }
            Ok(app) => {
                // There is a display: run three frames and make sure the loop
                // actually drives the game.
                let mut recorder = Recorder::default();
                let _ = app.run(&mut recorder);
                assert!(recorder.renders > 0, "the loop never rendered");
            }
        }
    }

    impl<G: Game> Game for &mut G {
        fn update(&mut self, ctx: &mut Context<'_>) {
            (**self).update(ctx);
        }
        fn render(&mut self, ctx: &mut RenderContext<'_>) {
            (**self).render(ctx);
        }
        fn on_event(&mut self, event: &Event) {
            (**self).on_event(event);
        }
    }
}
