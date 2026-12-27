// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The loop a game plugs into.
//!
//! Every sample in this engine has so far written its own: open a window, make
//! a device, poll events, step time, draw, present, repeat. That is about
//! eighty lines each, and they had each drifted — different event handling,
//! different timestep, no audio in most of them, no profiler in any.
//!
//! This crate is that loop, written once:
//!
//! ```text
//! poll events  →  Input state       (held / pressed / released)
//! fixed step   →  Game::update      (as many as the clock owes, capped)
//! variable     →  Game::render      (once, with the leftover alpha)
//! present      →  profiler frame boundary
//! ```
//!
//! ```no_run
//! use mua_app::{App, AppConfig, Context, Game, RenderContext};
//! use mua_platform::Key;
//!
//! struct Pong { x: f32 }
//!
//! impl Game for Pong {
//!     fn update(&mut self, ctx: &mut Context) {
//!         self.x += ctx.input.axis(Key::A, Key::D) * 200.0 * ctx.dt;
//!         if ctx.input.pressed(Key::Escape) {
//!             ctx.quit();
//!         }
//!     }
//!
//!     fn render(&mut self, ctx: &mut RenderContext<'_>) {
//!         ctx.batch.rect(self.x, 300.0, 64.0, 16.0, [255, 255, 255, 255]);
//!     }
//! }
//!
//! App::new(AppConfig { title: "pong", ..AppConfig::default() })?
//!     .run(Pong { x: 100.0 })?;
//! # Ok::<(), mua_app::AppError>(())
//! ```
//!
//! # Fixed update, variable render
//!
//! `update` runs at a fixed rate; `render` runs once per frame with
//! [`RenderContext::alpha`] saying how far between updates it is. That is the
//! standard arrangement and it is not an aesthetic choice: physics that steps
//! on a variable `dt` is not reproducible, and the engine's determinism
//! requirement (NFR-06) is written against a fixed step.
//!
//! The catch-up is **capped**. A frame that took a second — a breakpoint, a
//! window drag, a laptop waking — must not run sixty updates to "catch up",
//! because that takes longer than a second and the next frame owes even more.
//! That is the spiral of death, and the cap is the whole defence.

mod input;
mod run;

pub use input::Input;
pub use run::{App, AppConfig, AppError, Context, Game, RenderContext};
