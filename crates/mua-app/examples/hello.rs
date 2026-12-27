// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The smallest complete game this engine can run.
//!
//! A block the player moves, a block that bounces on its own, a HUD, and a
//! sound when they touch. Forty lines of game, no engine plumbing — which is
//! the entire point of `mua-app`.
//!
//! ```bash
//! cargo run --example hello -p mua-app            # until Escape
//! cargo run --example hello -p mua-app -- 120     # 120 frames, then exit
//! ```

use mua_app::{App, AppConfig, AppError, Context, Game, RenderContext};
use mua_audio::Sound;
use mua_platform::Key;

struct Hello {
    player_x: f32,
    ball: (f32, f32),
    velocity: (f32, f32),
    bounces: u32,
    blip: Sound,
}

impl Hello {
    fn new() -> Self {
        // A short descending blip, generated rather than loaded so the example
        // has no asset to ship.
        let rate = 48_000;
        let samples = (0..rate / 12)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let envelope = (1.0 - t * 12.0).max(0.0);
                (t * 880.0 * std::f32::consts::TAU).sin() * envelope * 0.25
            })
            .collect();
        Self {
            player_x: 600.0,
            ball: (640.0, 200.0),
            velocity: (260.0, 190.0),
            bounces: 0,
            blip: Sound::from_samples(rate, samples),
        }
    }
}

impl Game for Hello {
    fn update(&mut self, ctx: &mut Context<'_>) {
        if ctx.input.pressed(Key::Escape) {
            ctx.quit();
        }
        let (width, height) = (ctx.size.0 as f32, ctx.size.1 as f32);

        // `axis` is the shape movement code wants: -1, 0 or 1.
        self.player_x += ctx.input.axis(Key::A, Key::D) * 520.0 * ctx.dt;
        self.player_x = self.player_x.clamp(0.0, width - 120.0);

        self.ball.0 += self.velocity.0 * ctx.dt;
        self.ball.1 += self.velocity.1 * ctx.dt;

        let mut hit = false;
        if self.ball.0 < 0.0 || self.ball.0 > width - 24.0 {
            self.velocity.0 = -self.velocity.0;
            self.ball.0 = self.ball.0.clamp(0.0, width - 24.0);
            hit = true;
        }
        if self.ball.1 < 0.0 || self.ball.1 > height - 24.0 {
            self.velocity.1 = -self.velocity.1;
            self.ball.1 = self.ball.1.clamp(0.0, height - 24.0);
            hit = true;
        }
        if hit {
            self.bounces += 1;
            if let Some(audio) = ctx.audio {
                audio.with_mixer(|mixer| mixer.play(&self.blip));
            }
        }
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) {
        let (width, height) = (ctx.size.0 as f32, ctx.size.1 as f32);
        ctx.batch.rect(self.player_x, height - 48.0, 120.0, 20.0, [90, 180, 255, 255]);
        ctx.batch.rect(self.ball.0, self.ball.1, 24.0, 24.0, [255, 210, 90, 255]);
        ctx.batch.border(0.0, 0.0, width, height, 2.0, [60, 70, 90, 255]);

        ctx.batch.text(ctx.font, "MUA ENGINE", 16.0, 16.0, 3.0, [255, 255, 255, 255]);
        ctx.batch.text(
            ctx.font,
            &format!("A / D to move\nbounces {}\nframe {}", self.bounces, ctx.frame),
            16.0,
            56.0,
            2.0,
            [150, 200, 255, 255],
        );
    }
}

fn main() -> Result<(), AppError> {
    let frames: Option<u64> = std::env::args().nth(1).and_then(|a| a.parse().ok());
    let app = App::new(AppConfig {
        title: "MUA Engine — hello",
        width: 1280,
        height: 720,
        max_frames: frames,
        ..AppConfig::default()
    })?;
    println!("audio device: {}", if app.has_audio_device() { "yes" } else { "silent" });
    app.run(Hello::new())
}
