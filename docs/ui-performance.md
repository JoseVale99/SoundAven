# UI performance exercise

The ignored `ui_perf::full_ui_performance` test builds the real SoundAven
view using Iced's software renderer, sends wheel events through its event
pipeline, applies synthetic EQ strokes and cycles through themes, profile
search and settings sections. It renders 48 frames per scenario at 1000 × 700
with 32 generated in-memory personal presets. It does not start or alter the
audio backend. Its configuration directory must be isolated.

On Linux, from the repository root:

```sh
scratch=$(mktemp -d)
SOUNDAVEN_PERF_ISOLATED=1 XDG_CONFIG_HOME="$scratch" \
  cargo test --locked --bin timbryx full_ui_performance -- --ignored --nocapture
rm -rf "$scratch"
```

## Fedora observation, 2026-12-29

One baseline run (80de764 with the measurement harness) and one final
run after the cache split, hidden-player event guard, and debug layout
optimization. Numbers are approximate wall-clock milliseconds per full
frame; lower is better.

| Scenario | Baseline p95 | Final p95 |
| --- | ---: | ---: |
| Spectrum | 111.17 | 96.79 |
| Drag 31 bands | 124.74 | 60.92 |
| Gallery scrolling | 51.43 | 27.97 |
| Theme cycling | 47.79 | 42.58 |
| Profile search | 119.06 | 121.71 |
| Navigation | 51.02 | 48.24 |

Process memory high-water mark after all scenarios: 28.69 → 27.54 MiB.
All 48 gallery wheel events were captured in both runs. The data is from
an isolated software-rendering test, not an installed desktop session.
The screenshot path allocates and redraws a full framebuffer each frame;
the real window normally redraws damaged regions only. These measurements
are not an FPS guarantee, and system workloads introduce variance. Profile
search showed no demonstrated improvement. Test the live app independently
on Fedora and Windows.
