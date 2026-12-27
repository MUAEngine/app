<!--
  SPDX-License-Identifier: MIT
  Copyright (c) 2026 Maifee Ul Asad
-->

# MUA Engine — app

> Author: **Maifee Ul Asad** · License: **MIT**

The loop a game plugs into: window, input, timing, rendering and audio, wired
together once.

---

## Why this is a separate repository

Every sample in this engine wrote its own loop — open a window, make a device,
poll events, step time, draw, present. About eighty lines each, and they had
each **drifted**: different event handling, different timesteps, no audio in
most of them, no profiler in any.

This is the layer that ties subsystems together, which is what L4 means. It is
the first crate in the engine that depends on `core`, `render` **and** `audio`
at once, and that is exactly why it does not belong in any of them.

```rust
impl Game for Pong {
    fn update(&mut self, ctx: &mut Context) {
        self.x += ctx.input.axis(Key::A, Key::D) * 200.0 * ctx.dt;
        if ctx.input.pressed(Key::Escape) { ctx.quit(); }
    }

    fn render(&mut self, ctx: &mut RenderContext) {
        ctx.batch.rect(self.x, 300.0, 64.0, 16.0, [255, 255, 255, 255]);
        ctx.batch.text(ctx.font, "SCORE 0", 16.0, 16.0, 3.0, [255; 4]);
    }
}

App::new(AppConfig { title: "pong", ..AppConfig::default() })?.run(Pong::new())?;
```

```bash
make run              # the hello example, until Escape
make run ARGS="120"   # 120 frames, then exit
```

## Fixed update, variable render

```text
poll events  →  Input state       held / pressed / released
fixed step   →  Game::update      as many as the clock owes, capped
variable     →  Game::render      once, with the leftover alpha
present      →  profiler frame boundary
```

`update` runs at a fixed rate and `render` runs once per frame with
`RenderContext::alpha` saying how far between updates it is. Not an aesthetic
choice: physics stepped on a variable `dt` is not reproducible, and the
engine's determinism requirement (NFR-06) is written against a fixed step.

**The catch-up is capped at five updates.** A frame that took a second — a
breakpoint, a window drag, a laptop waking — must not run sixty updates to
catch up, because that takes longer than a second and the next frame then owes
even more. That is the spiral of death, and the cap is the whole defence. The
debt is **dropped**, not kept: keeping it is what turns one stall into a
permanently slow game.

## Input is state, not a stream

A game asks "is fire held" and "was it pressed this frame". The window gives a
stream of key events, and every game written against that stream directly ends
up keeping this struct anyway — usually twice, slightly differently, in two
subsystems.

| Decision | Why |
|----------|-----|
| Edges cleared at the **start** of a frame | Clearing at the end throws away edges that arrived after the game looked — the same ordering bug `mua-gui` had with its active widget |
| Auto-repeat is **not** a new press | Holding a key would otherwise fire a weapon as fast as the keyboard repeats |
| Losing focus releases everything | Otherwise the player alt-tabs mid-stride and comes back still walking. The most common input bug in anything windowed |
| `axis(negative, positive)` returns -1, 0 or 1 | The shape movement code actually wants |

## What it does for you

- Opens the window and the GL device, and **advertises when audio is silent**
  rather than failing: a machine with no sound card runs the game.
- Keeps a `SpriteBatch` and the built-in font ready, cleared each frame, drawn
  after `render` returns. A 2D game never touches the RHI.
- Wraps every phase in a profiler scope — `app.input`, `app.update`,
  `app.render`, `app.present` — so the first question about a slow frame is
  already answered.
- Clears the frame even when nothing is drawn, because a double-buffered
  surface otherwise shows what was there **two** frames ago.

## What it does not do yet

- **One window.** No second window, no fullscreen toggle.
- **GL only.** The device is `GlDevice` concretely rather than generic, because
  window presentation is backend-specific and pretending otherwise would be a
  lie with a type parameter on it.
- **No scene, no editor.** Both are the next pieces of work.
- **No frame pacing beyond the fixed step.** No vsync control, no frame limiter.

## Related

- [core](https://github.com/MUAEngine/core) — ECS, math, time, VFS, assets, profiler
- [render](https://github.com/MUAEngine/render) — RHI, backends, sprites
- [audio](https://github.com/MUAEngine/audio) — mixer and device output
- [samples](https://github.com/MUAEngine/samples) — runnable examples
