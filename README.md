# sunrise-rs

A sunrise ("OK to wake") clock for a kid's room, driving a 64×32 HUB75 LED
matrix from an ESP32. Built emulator-first on
[Panelbench](../panelbench/README.md): the whole dawn ramp is designed in a
browser by scrubbing a clock slider — no 6am testing required.

## The day, as light

| Phase | When | Panel |
|---|---|---|
| Night | after bed, before dawn | near-dark, stars, dim red clock |
| Dawn | 30 min before wake | horizon glow grows, sun climbs, countdown dots |
| Wake | wake → +60 min | sun up, pulsing green "OK to wake" bar |
| Day | until dusk | bright sky, sun high |
| Dusk | 30 min before bed | reverse ramp into purple |

## Crates

- `sunrise-core` — `no_std`, zero-dep state machine: `State { clock_min,
  wake_min, bed_min }`, `update(state, Event)`, `phase()` deriving the light
  phase. Time is injected; the core never reads a clock.
- `sunrise-render` — `no_std` renderer against
  `embedded_graphics::DrawTarget<Color = Rgb888>`. One entry point:
  `render(&State, anim_millis, &mut target)`. Paints every pixel.
- `sunrise-web` — the Panelbench adapter (~60 lines). Controls: a
  sweep-the-day toggle (full day in ~72 s), and Clock / Wake / Bed sliders.

## Run the emulator

Expects the [panelbench](../panelbench/README.md) repo as a sibling directory:

```sh
scripts/bench.sh test            # build wasm + Node smoke suite (no browser)
scripts/bench.sh shots [millis]  # contact-sheet PNGs (sweep maps minute*50,
                                 #   e.g. 20250 = 6:45 mid-dawn)
scripts/bench.sh serve           # open in the shared browser viewer
```

## Deploy (Coolify)

`site/` is the complete static site: the vendored Panelbench viewer plus the
**committed** wasm artifact (`app.wasm`). The Dockerfile is nginx-only — no
Rust toolchain at deploy time, and the build context never needs the sibling
panelbench repo (which Coolify's builder wouldn't have).

After changing render/core code:

```sh
scripts/bench.sh site   # rebuild wasm + resync vendored viewer into site/
git add site && git commit
```

Coolify setup: new resource → this repo → build pack **Dockerfile** → port
**80** → health check path `/healthz` (the nginx config answers it; the
image's HEALTHCHECK uses it too, mirroring recipe-rs).

## Firmware (planned)

The hardware side reuses the flight-rs stack wholesale: `flight-hal`'s
`Matrix` trait, the `matrix_shim` HUB75 C bridge, and a board module with the
pin map (Waveshare ESP32-S3-RGB-Matrix or MatrixPortal S3 — pinouts already
known from flight-rs). The firmware shell will be: SNTP for wall-clock,
`update(state, Event::SetClock(...))` each minute, render loop at frame rate.
Keep the esp toolchain scoped inside `firmware/` (its own workspace) so root
`cargo` stays host-native.
