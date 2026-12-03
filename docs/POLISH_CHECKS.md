# Verification and polish

**Latest executed checks: December 3, 2026.** The current Windows native candidate passes formatting, Clippy, all **258 tests**, build, self-test and quiet renderer checks in both graphics presets. Fresh screenshots and the README slideshow were generated from this binary. Linux/Flatpak results below remain historical.

## Candidate and environment

| Item | Recorded value |
| --- | --- |
| Platform | Windows x86_64; GNU Rust host with the portable LLVM-MinGW setup in [BUILDING_WINDOWS.md](BUILDING_WINDOWS.md) |
| Compiler | `rustc 1.100.1 (20ddd0171 2026-11-25)`; the project declares Rust 1.97.1 as its minimum |
| Renderer | Intel UHD Graphics, Vulkan, Intel driver `101.7040` |
| Build | Locked Cargo development profile: project optimization 1, dependency optimization 2, debug information off |
| Candidate identity | Source was uncommitted at capture time; subsequent source commit and full source/binary SHA-256 fingerprints are in the [capture manifest](screenshots/capture-manifest.json) |
| Captures | 25 normal-preset PNGs and one low-preset storm PNG, all 1280×720; 14-frame 800×494 screenshot slideshow |

The source fingerprint covers Rust source, Cargo manifest/lockfile and bundled assets. The capture-time Git head preceded the implementation commit; both are recorded rather than attributing the expanded build to its earlier parent. Screenshot arguments and per-image hashes accompany the fingerprint.

## Executed checks

| Check | Result | What it establishes |
| --- | --- | --- |
| `cargo fmt --check` | Pass | Current Rust formatting |
| Locked Clippy, all targets, `-D warnings` | Pass | Current source passes the configured lint check |
| Locked test suite | **258 passed, 0 failed**, 7.05 seconds of test execution | Unit and ECS contracts across progression, interactions, persistence, presentation and diagnostics |
| Locked native development build | Pass | The combined current modules compile and link |
| `--self-test` | Pass | **4,960 authored pieces, 974 colliders, 43 named room volumes**, six floors, service grounds, umbrella glide, day/night and 12-chamber underground layout |
| Normal-preset captures | **25 successful captures**, exit 0 | GPU pipelines compiled and the requested views produced PNGs |
| Low-preset storm capture | Pass, exit 0 | Low rendering path produced a 1280×720 diagnostic PNG |
| Normal and low `--frames 120 --quiet` | Both pass, exit 0 | Bounded native windowed startup/render smoke in both presets |
| Capture log review | No `WARN`, `ERROR` or panic messages in the 25 normal capture logs | No reported warnings/errors in those runs; this is not an exhaustive runtime guarantee |
| PNG/GIF validation | 26 readable 1280×720 PNGs; 14-frame looping GIF | Preview assets are current, valid and generated from the reviewed PNGs |

The suite includes the corrected tower approach and clearance-filtered routes, so the earlier **257/258** result is superseded. It also covers one-action E arbitration, movement and retry, menus/save validation, scene handoff, optional-secret independence, equipment rules, glazing sight/collision, weather shelter and bounded resource lifecycles, plus generated PCM/music behavior. Test success does not substitute for a complete playthrough or listening review.

The local ignored logs use `capture/docs-refresh-*.log`; individual render logs were staged under `capture/docs-2026-12-03/`. Distributable evidence is the [gallery](screenshots/README.md), its manifest and the source tests. These logs are not required runtime assets.

## Reproduce the native checks

On Windows, first set up the compiler environment described in [BUILDING_WINDOWS.md](BUILDING_WINDOWS.md). From the repository root:

```powershell
cargo +stable-x86_64-pc-windows-gnu fmt --manifest-path app/Cargo.toml --check
cargo +stable-x86_64-pc-windows-gnu clippy --manifest-path app/Cargo.toml --locked --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-gnu test --manifest-path app/Cargo.toml --locked
cargo +stable-x86_64-pc-windows-gnu build --manifest-path app/Cargo.toml --locked
.\app\target\debug\hello-neighbor.exe --self-test
.\app\target\debug\hello-neighbor.exe --frames 120 --quiet
.\app\target\debug\hello-neighbor.exe --frames 120 --low-graphics --quiet
.\app\target\debug\hello-neighbor.exe --overview --weather storm --low-graphics --time 14 --screenshot low-graphics.png --quiet
```

For Linux, use the same Cargo subcommands without the explicit GNU-host toolchain and run `./app/target/debug/hello-neighbor`. Those are reproduction commands; a new Linux execution is not recorded for this candidate.

## Visual review and current limits

The new gallery covers Home, the first-person camera/hands and sparse HUD, four daylight states, rooms/fixtures, the Neighbor, service grounds, front glazing, rain/tornado, the underground rooms/map and the low-preset storm. All normal images were inspected together as a contact sheet; representative menu, gameplay, house, bathroom, equipment, tornado and low-preset images were also reviewed at full size. The GIF uses those captures without altering their game content; only resizing, quantization and a separate caption strip are applied.

The Home menu, visible first-person hands, running shower, shaped house surfaces, practical lights, rain and distant funnel render in these views. This is still a procedural prototype: silhouette refinement, consistent surface scale, moving shadow contact, hand/fixture alignment and animation comfort remain ongoing art checks in the [visual quality plan](research/VISUAL_QUALITY_PLAN.md).

**Known equipment-inspection issue:** `--view equipment --showcase` stages ownership/open switches, but overview visibility hides the hand/tool meshes. The native diagnostic reports `rendered_hands=0/28` and `rendered_tools=0/66`; the published equipment PNG demonstrates storage only. Ordinary first-person hands are visible in `gameplay.png`. The equipment inspection needs a visibility correction and a fresh action capture before it can verify visible umbrella/lighter operation.

The front-glazing image shows the pane location, not an actual breaking sequence. Showcase underground images open the entrance, restore circuits and expose the map. These are staged render inspections, not proof of puzzle completion. The simulation clock and explicit weather continue during warmup, so captures are reproducible views rather than byte-identical frozen frames.

The following still need separate evidence:

- A fresh human escape playthrough, including optional content ignored/collected, capture/retry and return routes.
- Ordinary Home/New Game/pause/settings/save → close/relaunch → Load behavior and comfort review on the integrated native app. Automated tests cover these contracts; a complete manual pass is not recorded here.
- Audible balance, spatial cues, storm masking, device behavior and audio-enabled performance. Quiet captures initialize no output device; PCM tests do not establish subjective sound quality.
- Current frame-time/resource measurements on named target hardware. Screenshot and smoke success do not establish a frame-rate target.
- Clean Linux and installed Flatpak validation of the current source, including save/preferences locations and bundled font notices.

## Historical Linux and Flatpak evidence

The November 21, 2026 Linux candidate passed its then-current formatting, Clippy, build, unit suite, self-test, native smoke and later Flatpak build/install/packaged checks. Its later native suite had **48 tests**, and its packaged self-test reported **3,019 pieces, 778 colliders and 34 room volumes**. Those counts describe that earlier candidate.

The recorded x86_64 Flatpak bundle was **14,432,864 bytes (13.77 MiB)**; its installed app payload was **75,635,712 bytes**. The Freedesktop 26.08 runtime is a separate dependency. Historical Intel Iris Xe/Linux profiling included substantial outliers and does not establish current Windows or expanded-game performance. See [PERFORMANCE.md](PERFORMANCE.md) for raw CSVs, hardware, limitations and package details. The current screenshot files have replaced the earlier gallery.

Track remaining work in [ROADMAP.md](../ROADMAP.md) and the [detailed development roadmap](DEVELOPMENT_ROADMAP.md).
