// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Input as *state*, not as a stream of events.
//!
//! A game asks "is the fire button down" and "was it pressed this frame". The
//! window gives a stream of key-down and key-up events, and every game that
//! works from that stream directly ends up keeping this struct anyway —
//! usually twice, slightly differently, in two subsystems.

use std::collections::HashSet;

use mua_math::Vec2;
use mua_platform::{Button, Event, Key};

/// What the player is doing right now.
#[derive(Clone, Debug, Default)]
pub struct Input {
    down: HashSet<Key>,
    pressed: HashSet<Key>,
    released: HashSet<Key>,
    buttons_down: HashSet<Button>,
    buttons_pressed: HashSet<Button>,
    buttons_released: HashSet<Button>,
    mouse: Vec2,
    mouse_delta: Vec2,
    wheel: f32,
    focused: bool,
}

impl Input {
    /// Fresh, with nothing held.
    #[must_use]
    pub fn new() -> Self {
        Self { focused: true, ..Self::default() }
    }

    /// Clears the one-frame edges, keeping what is held.
    ///
    /// Called at the **start** of a frame, before events are fed in — the same
    /// ordering bug the GUI had: clearing at the end of a frame throws away
    /// edges that arrived after the game looked.
    pub fn begin_frame(&mut self) {
        self.pressed.clear();
        self.released.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.mouse_delta = Vec2::ZERO;
        self.wheel = 0.0;
    }

    /// Folds one window event into the state.
    pub fn handle(&mut self, event: &Event) {
        match *event {
            Event::KeyDown(key) => {
                // Auto-repeat sends KeyDown again while held. A game asking
                // "was it pressed this frame" means the *edge*, so a repeat
                // must not look like one — otherwise holding a key fires a
                // weapon as fast as the keyboard repeats.
                if self.down.insert(key) {
                    self.pressed.insert(key);
                }
            }
            Event::KeyUp(key) => {
                if self.down.remove(&key) {
                    self.released.insert(key);
                }
            }
            Event::MouseDown(button) => {
                if self.buttons_down.insert(button) {
                    self.buttons_pressed.insert(button);
                }
            }
            Event::MouseUp(button) => {
                if self.buttons_down.remove(&button) {
                    self.buttons_released.insert(button);
                }
            }
            Event::MouseMoved { x, y } => {
                let position = Vec2::new(x as f32, y as f32);
                self.mouse_delta += position - self.mouse;
                self.mouse = position;
            }
            Event::MouseWheel { delta } => self.wheel += delta,
            Event::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    // Everything releases when focus is lost. Otherwise the
                    // player alt-tabs mid-stride and comes back still walking
                    // — the single most common input bug in anything
                    // windowed.
                    self.down.clear();
                    self.buttons_down.clear();
                }
            }
            _ => {}
        }
    }

    /// `true` while `key` is held.
    #[must_use]
    pub fn held(&self, key: Key) -> bool {
        self.down.contains(&key)
    }

    /// `true` on the frame `key` went down.
    #[must_use]
    pub fn pressed(&self, key: Key) -> bool {
        self.pressed.contains(&key)
    }

    /// `true` on the frame `key` came up.
    #[must_use]
    pub fn released(&self, key: Key) -> bool {
        self.released.contains(&key)
    }

    /// `true` while `button` is held.
    #[must_use]
    pub fn button_held(&self, button: Button) -> bool {
        self.buttons_down.contains(&button)
    }

    /// `true` on the frame `button` went down.
    #[must_use]
    pub fn button_pressed(&self, button: Button) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// `true` on the frame `button` came up.
    #[must_use]
    pub fn button_released(&self, button: Button) -> bool {
        self.buttons_released.contains(&button)
    }

    /// Pointer position in client pixels, origin top-left.
    #[must_use]
    pub const fn mouse(&self) -> Vec2 {
        self.mouse
    }

    /// How far the pointer moved this frame.
    #[must_use]
    pub const fn mouse_delta(&self) -> Vec2 {
        self.mouse_delta
    }

    /// Wheel notches this frame, positive away from the user.
    #[must_use]
    pub const fn wheel(&self) -> f32 {
        self.wheel
    }

    /// `true` while the window has keyboard focus.
    #[must_use]
    pub const fn focused(&self) -> bool {
        self.focused
    }

    /// `-1`, `0` or `1` from a pair of keys — the shape movement code wants.
    #[must_use]
    pub fn axis(&self, negative: Key, positive: Key) -> f32 {
        f32::from(self.held(positive)) - f32::from(self.held(negative))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_a_key_is_an_edge_once() {
        // Auto-repeat sends KeyDown again while held. Treating a repeat as a
        // press fires a weapon as fast as the keyboard repeats.
        let mut input = Input::new();
        input.begin_frame();
        input.handle(&Event::KeyDown(Key::Space));
        assert!(input.pressed(Key::Space) && input.held(Key::Space));

        input.handle(&Event::KeyDown(Key::Space));
        assert!(input.held(Key::Space));

        input.begin_frame();
        input.handle(&Event::KeyDown(Key::Space));
        assert!(!input.pressed(Key::Space), "a repeat is not a new press");
        assert!(input.held(Key::Space));
    }

    #[test]
    fn releasing_is_an_edge_too() {
        let mut input = Input::new();
        input.handle(&Event::KeyDown(Key::Escape));
        input.begin_frame();
        input.handle(&Event::KeyUp(Key::Escape));
        assert!(input.released(Key::Escape));
        assert!(!input.held(Key::Escape));
        input.begin_frame();
        assert!(!input.released(Key::Escape), "edges last one frame");
    }

    #[test]
    fn losing_focus_releases_everything() {
        // Otherwise the player alt-tabs mid-stride and comes back walking.
        let mut input = Input::new();
        input.handle(&Event::KeyDown(Key::W));
        input.handle(&Event::MouseDown(Button::Left));
        input.handle(&Event::Focused(false));
        assert!(!input.held(Key::W));
        assert!(!input.button_held(Button::Left));
        assert!(!input.focused());
    }

    #[test]
    fn the_pointer_reports_position_and_this_frames_movement() {
        let mut input = Input::new();
        input.handle(&Event::MouseMoved { x: 100, y: 50 });
        input.begin_frame();
        input.handle(&Event::MouseMoved { x: 110, y: 50 });
        input.handle(&Event::MouseMoved { x: 120, y: 60 });
        assert_eq!(input.mouse(), Vec2::new(120.0, 60.0));
        assert_eq!(input.mouse_delta(), Vec2::new(20.0, 10.0), "deltas accumulate within a frame");
        input.begin_frame();
        assert_eq!(input.mouse_delta(), Vec2::ZERO);
    }

    #[test]
    fn the_wheel_accumulates_within_a_frame() {
        let mut input = Input::new();
        input.begin_frame();
        input.handle(&Event::MouseWheel { delta: 1.0 });
        input.handle(&Event::MouseWheel { delta: 2.0 });
        assert!((input.wheel() - 3.0).abs() < 1e-6);
        input.begin_frame();
        assert!(input.wheel().abs() < 1e-6);
    }

    #[test]
    fn an_axis_is_minus_one_zero_or_one() {
        let mut input = Input::new();
        assert!(input.axis(Key::A, Key::D).abs() < 1e-6);
        input.handle(&Event::KeyDown(Key::D));
        assert!((input.axis(Key::A, Key::D) - 1.0).abs() < 1e-6);
        input.handle(&Event::KeyDown(Key::A));
        assert!(input.axis(Key::A, Key::D).abs() < 1e-6, "both held cancels");
        input.handle(&Event::KeyUp(Key::D));
        assert!((input.axis(Key::A, Key::D) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn mouse_buttons_have_the_same_edges_as_keys() {
        let mut input = Input::new();
        input.begin_frame();
        input.handle(&Event::MouseDown(Button::Left));
        assert!(input.button_pressed(Button::Left) && input.button_held(Button::Left));
        input.begin_frame();
        input.handle(&Event::MouseUp(Button::Left));
        assert!(input.button_released(Button::Left));
        assert!(!input.button_held(Button::Left));
    }
}
