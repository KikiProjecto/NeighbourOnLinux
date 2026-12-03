# Neighbour on Linux

An unofficial, original **Rust + Bevy 0.20.1** stealth-mystery fan prototype inspired primarily by the full-release Act 3 house. Explore a procedural world with shaped furniture, painted surfaces, animated fixtures, changing weather and a reactive pursuer. The layout, geometry and synthesized audio are original; this is a playable prototype rather than a reconstruction of the commercial game.

Explore a six-level impossible house, climb to its rooftop machinery, and follow the colored-key trail into a large underground maintenance labyrinth. A continuous morning-to-night cycle, reactive neighbor, environmental audio, and an original adaptive score shape each attempt.

> **December 3, 2026:** Windows native formatting, Clippy, build, self-test and **258 tests pass**. The latest Linux/Flatpak validation is from **November 21, 2026**, before these additions. See the [verification record](docs/POLISH_CHECKS.md) and [Windows setup](docs/BUILDING_WINDOWS.md).

## Preview

Fresh screenshots from the December 3, 2026 native build. The GIF cycles through still captures; it is not recorded gameplay. Inspection views stage the camera, and showcase views activate selected fixtures/equipment.

<p align="center">
  <a href="docs/screenshots/animated-gallery.gif">
    <img src="docs/screenshots/animated-gallery.gif" width="800" alt="Updated screenshot slideshow: Home, first-person play, house rooms, service grounds, equipment, rain, tornado and underground labyrinth">
  </a>
</p>

| Home and first-person play | Rooms and weather |
| --- | --- |
| [![Home menu with New Game, Load Game and Settings](docs/screenshots/menu.png)](docs/screenshots/menu.png) | [![Morning view of the six-level house and service grounds](docs/screenshots/morning.png)](docs/screenshots/morning.png) |
| [![First-person hands and unobstructed gameplay view](docs/screenshots/gameplay.png)](docs/screenshots/gameplay.png) | [![Active bathroom shower, shaped fixtures and warm lighting](docs/screenshots/bathroom-active.png)](docs/screenshots/bathroom-active.png) |
| [![Underground maintenance labyrinth and circuit clues](docs/screenshots/basement.png)](docs/screenshots/basement.png) | [![Distant tornado under dark clouds](docs/screenshots/weather.png)](docs/screenshots/weather.png) |

[Full screenshot gallery and capture recipes](docs/screenshots/README.md) · [Roadmap](ROADMAP.md) · [Project plan](docs/PROJECT_PLAN.md)

## What you can play

- First-person walking, sprinting, crouching, jumping, step-up collision, flashlight, and grab/place/drop/throw interactions for boxes, bottles, balls, and watering cans.
- An openable umbrella with animated folding ribs and controlled airborne descent, plus a pocket lighter with a moving lid, ignition, flame, and warm light.
- A first-run main menu, keyboard-operable pause/settings screens, a real local save slot, and independent saved audio/look/comfort preferences. See [SAVES.md](docs/SAVES.md).
- Original animated first-person hands, movement-driven Neighbor poses, forgiving jump timing, and smoothed eye height. Four original scenes cover arrival, basement opening, escape and storm arrival; each can be skipped, and reduced motion uses stationary shots.
- Six connected house levels, a rooftop tower gallery, stairs, surrounding neighborhood, and procedural neighbor with patrol, hearing, occluded sight, investigation, chase, search, and capture memory.
- Connected service garden, potting shed, rear courtyard, nursery greenhouse, garage and walkable garage roof route. Open side gates lead to workbenches, usable fixtures and more movable objects.
- A working progression: **blue key → archive → green key → greenhouse → red key → tower → stop windmill → disable generator → retrieve freezer keycard**.
- Use the crowbar and keycard to descend into a **48.4 × 48.4 m, 12-chamber underground labyrinth**. Read the entrance board, open the Tab map, restore three circuits, collect the service key, and escape through the service exit.
- Find the ventilation service alcove, read its balance card, and solve an optional three-wheel pressure puzzle for an original maintenance record. It never gates the main escape.
- Household targets across 14 types, including lamps, television, telephone, drawers, cupboard, books, paintings, sink, shower, kettle, mailbox, doorbell, and tower dial. Use **E** while aiming at an object. Shower and tap handles animate, water pressure rises and drains, and running water attracts the Neighbor.
- Breakable front-window panes: fast thrown objects or **B** with the crowbar shatter glass, produce sound and pooled shards, and open the pane's physical obstruction. Intact glass still transmits sight; its sill and frame remain after breaking.
- A separate five-minute weather cycle builds clouds, rain, wind, lightning, delayed thunder and a distant non-destructive tornado. Roof shelter affects rain and sound; exposed eligible surfaces become wet. Explicit weather modes are available for inspection.
- A two-minute default day/night cycle, spatial effects and weather/machinery sound layers, and an original adaptive score with **16 themes and two arrangements per theme**.
- Shared sculpted meshes, painted PBR maps, normal-quality contact shadows and supported ambient occlusion, plus practical interior lights. The low preset reduces rendering and weather detail.
- Compact English HUD, help/objectives, basement signage and map, procedural character animation, water/steam/dust effects, and a responsive low-graphics preset.

The prototype does **not** yet include the original hot-crowbar/magnet/shower puzzle, a rideable trolley, a general lift, wardrobe hiding, fear challenges, selectable inventory, keyhole peeking, a complete player body, or final authored assets. Menus support keyboard/pointer navigation and the listed preferences; full input remapping and controller support remain future work. The trolley starts and stops but is not rideable; the cupboard is a clue interaction. The custom kinematic collision controller is designed for this axis-aligned blockout, not general rigid-body simulation.

The house and implementation boundaries are described in [HOUSE_DESIGN.md](docs/HOUSE_DESIGN.md), [BASEMENT.md](docs/BASEMENT.md), and [ARCHITECTURE.md](docs/ARCHITECTURE.md). [Reference research](docs/HELLO_NEIGHBOR_RESEARCH.md) keeps retail Act 3, Alpha 4 and the Finale distinct. [The roadmap](ROADMAP.md) separates delivered features from planned work; native test coverage and profiling limits are in [POLISH_CHECKS.md](docs/POLISH_CHECKS.md) and [PERFORMANCE.md](docs/PERFORMANCE.md).

## Run the Flatpak

The package can be built as a local single-file `.flatpak` bundle. The **historical November 21, 2026** x86_64 bundle was **14,432,864 bytes (13.77 MiB)**, with a 75,635,712-byte installed application payload. These are measurements of that earlier package; the December 3 source has not been repackaged or retested on Linux. The Freedesktop runtime is a separate dependency, excluded from the bundle size. The recorded build used **Flatpak 1.18.4**, `flatpak-builder` **1.4.12**, and the **Freedesktop 26.08** runtime/SDK with its `rust-stable` extension.

Install the runtime and SDK extension if they are not already present:

```sh
flatpak install --user flathub org.freedesktop.Platform//26.08
flatpak install --user flathub org.freedesktop.Sdk//26.08
flatpak install --user flathub org.freedesktop.Sdk.Extension.rust-stable//26.08
```

Then build, install, and launch the bundle:

```sh
./build-flatpak.sh
flatpak install --user --bundle ./org.helloneighbor.HelloNeighbor.flatpak
flatpak run org.helloneighbor.HelloNeighbor
```

The script vendors the lockfile-pinned Cargo dependencies on the host and compiles them offline inside the Flatpak SDK. It also exports `.flatpak-repo/` and creates `org.helloneighbor.HelloNeighbor.flatpak` in the project root. To launch the packaged diagnostic without opening the game window:

```sh
flatpak run --command=hello-neighbor org.helloneighbor.HelloNeighbor --self-test
```

To uninstall the per-user app:

```sh
flatpak uninstall --user org.helloneighbor.HelloNeighbor
```

## Build and run natively

Requires Rust **1.97.1+**, a Vulkan-capable Linux graphics driver, and development libraries for Wayland/X11 and ALSA. The application enables both X11 and Wayland window backends.

```sh
cd app
cargo run --locked
```

For slower GPUs, use the opt-in **960×540 low-graphics** mode. It disables bloom, shadow maps and the added contact/AO passes, and reduces weather detail without changing the progression:

```sh
cargo run --locked -- --low-graphics
```

No game assets need to be downloaded at runtime. Fira Sans is bundled with its OFL notice; geometry, painted surfaces and sound are generated by the app.

For Windows development and the optional PowerShell launcher, see [BUILDING_WINDOWS.md](docs/BUILDING_WINDOWS.md).

## Controls

| Input | Action |
| --- | --- |
| WASD / mouse | Move / look |
| Space | Jump |
| Shift | Sprint |
| Ctrl or C | Crouch |
| E | Pick up, unlock, operate a machine, or use the tower ladder |
| Q / G | Drop / throw the carried object |
| V | Place the carried object on a supported surface under the reticle |
| U | Open / close the collected umbrella; open slows airborne descent |
| L | Switch the collected pocket lighter on / off |
| B | Strike a nearby front-window pane with the collected crowbar |
| F | Toggle flashlight |
| H | Show/hide objective and detailed control guide |
| Tab | Open/close underground map after reading the entrance board |
| M | Mute/restore music; ambience and effects remain separate |
| Esc | Pause / resume; return from settings; skip an active scene |
| Up / Down / Enter | Navigate / activate menu buttons |
| Left / Right | Adjust the focused setting |
| Space / Enter | Skip an active scene after its brief input guard |
| R | Retry after capture or completion |
| F10 | Exit |

## Checks and screenshot capture

From the repository root:

```sh
cargo fmt --manifest-path app/Cargo.toml --check
cargo clippy --manifest-path app/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path app/Cargo.toml --locked
cargo build --manifest-path app/Cargo.toml --locked
./app/target/debug/hello-neighbor --self-test
```

The current **258-test** suite covers progression, authored route clearance, interaction input ownership, save/menu/scene lifecycles, equipment, glass sight/collision, weather/shelter, bounded presentation pools and audio/music logic. The self-test reports **4,960 authored pieces, 974 colliders and 43 named room volumes** before runtime presentation hierarchies. See [POLISH_CHECKS.md](docs/POLISH_CHECKS.md) for the dated Windows run; earlier Linux performance data remains in [PERFORMANCE.md](docs/PERFORMANCE.md).

The binary also supports reproducible render captures and an opt-in encounter replay:

```sh
./app/target/debug/hello-neighbor --frames 120 --quiet
./app/target/debug/hello-neighbor --overview --time 9 --screenshot morning.png --quiet
./app/target/debug/hello-neighbor --view basement --showcase --screenshot basement.png --quiet
./app/target/debug/hello-neighbor --overview --weather rain --screenshot rain.png --quiet
./app/target/debug/hello-neighbor --view weather --weather tornado --screenshot weather.png --quiet
./app/target/debug/hello-neighbor --profile-encounter /tmp/encounter.csv --quiet
```

`--view` accepts `workshop`, `archive`, `station`, `tower`, `kitchen`, `living-room`, `bathroom`, `gallery`, `neighbor`, `basement`, `basement-lab`, `basement-vault`, `service-garden`, `garage`, `courtyard`, `equipment`, `glass` or `weather`. `--showcase` stages household fixtures/equipment and selected inspection states; it requires both `--view` and `--screenshot` and is not a normal progression run. Captures use a fixed **1280×720** target, including with `--low-graphics`. Diagnostic movement/look and menu input are gated, and player saves/preferences are bypassed; some object interaction handlers still accept keys. See the [gallery recipes and known equipment-view issue](docs/screenshots/README.md) and [interaction guide](docs/INTERACTIONS.md).

Useful options include `--time HOUR` (initial simulated hour in `[0,24)`), `--day-length SECONDS` (minimum 24; default 120), `--controls` (start with the H guide open), and independent `--music-volume`, `--ambience-volume`, and `--effects-volume` values in `[0,1]`. Look/comfort flags are `--mouse-sensitivity 0.3..2`, `--invert-y`, and `--reduced-motion`. `--data-dir DIRECTORY` selects an isolated save/preferences directory. `--quiet` disables audio-device initialization for silent tests and captures. Diagnostic/capture runs do not read or write player data; `--menu-preview --screenshot menu.png` captures the title screen.

`--weather dynamic|clear|rain|storm|tornado` selects the weather mode. Ordinary play defaults to the dynamic cycle. Diagnostic runs keep dynamic weather clear for reproducibility; select an explicit mode to capture rain or a storm. See [WEATHER.md](docs/WEATHER.md) for shelter, lightning and reduced-motion behavior.

## Documentation and next work

| Guide | Contents |
| --- | --- |
| [Roadmap](ROADMAP.md) / [Detailed roadmap](docs/DEVELOPMENT_ROADMAP.md) | Current delivery, evidence, remaining acceptance checks and priorities |
| [Project plan](docs/PROJECT_PLAN.md) / [Visual quality plan](docs/research/VISUAL_QUALITY_PLAN.md) | Dependencies, original art direction and proposed targets |
| [Interactions](docs/INTERACTIONS.md) / [Movement](docs/MOVEMENT.md) | Objects, equipment, controls and animation boundaries |
| [Saves](docs/SAVES.md) / [Scenes](docs/SCENES.md) / [Secrets](docs/SECRETS.md) | Checkpoint behavior, skippable scenes and optional puzzle |
| [Weather](docs/WEATHER.md) / [Music](docs/MUSIC.md) | Environmental effects, shelter, sound and adaptive score |
| [Architecture](docs/ARCHITECTURE.md) / [Verification](docs/POLISH_CHECKS.md) | Module ownership, simulation/render contracts and executed checks |

## Flatpak and release status

- Flatpak manifest: [`org.helloneighbor.HelloNeighbor.yml`](org.helloneighbor.HelloNeighbor.yml)
- AppStream metadata: [`org.helloneighbor.HelloNeighbor.metainfo.xml`](org.helloneighbor.HelloNeighbor.metainfo.xml)
- The **November 21** package passed build, install, packaged self-test and 120-frame windowed smoke validation. Current Linux/Flatpak verification remains open; details are in [PERFORMANCE.md](docs/PERFORMANCE.md).
- Bundle file: `org.helloneighbor.HelloNeighbor.flatpak` (generated locally; do not commit the binary—attach it to a GitHub Release).

## License and attribution

Hello Neighbor and its characters belong to their respective owners. This is an unofficial fan prototype, not affiliated with or endorsed by Dynamic Pixels or tinyBuild. Procedural geometry and synthesized sounds are original to this prototype; original game assets are not included. Project licensing is MIT; metadata licensing for the app icon is CC0.
