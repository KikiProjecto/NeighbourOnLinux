# Original cinematic scenes

`app/src/scenes.rs` supplies four original camera vignettes: **The Last Lit
Window** (fresh attempt, 7.2 seconds), **A Way Below** (basement gate opening,
4.6 seconds), **The Street Was Still There** (escape, 5.4 seconds), and
**When the Sky Arrived** (first safe storm arrival, 5.2 seconds). These
stories and shots are original to this procedural game.

## Runtime integration

The module exports `ScenesPlugin`, `SceneSet::Presentation`, and this exact
one-shot resource, initialized by the plugin:

```rust
#[derive(Resource, Default)]
pub struct SceneRequests {
    pub suppress_intro: bool,
}
```

`main.rs` declares the module and installs `scenes::ScenesPlugin`
alongside the gameplay/UI plugins. `Session.in_scene` and
`LaunchOptions.reduced_motion` both default to `false`.
The module reads the existing `Session`, `PuzzleProgress`, `Inventory`,
`AppScreen`, `LaunchOptions`, `ButtonInput<KeyCode>`, and `Time<Real>` resources.
It also checks `BasementProgress` when that resource exists. The normal game
plugins provide these resources; the scene Startup systems run after
`GameSet::Setup`. Storm arrival additionally reads `WeatherState`, `HousePlan`
and the authoritative player/Neighbor states.

The lifecycle is checked in PreUpdate after Bevy input and before
`GameSet::Controls`, so changes made by the preceding frame's UI/save work are
seen before fixed physics. In Update, lifecycle checks, completion, camera
override, and overlay rendering form `SceneSet::Presentation`, ordered after
`GameSet::Presentation`. UI that reads scene flags or presents the HUD must use
`.after(scenes::SceneSet::Presentation)` in Update. Saving in PostUpdate runs
after this entire Update sequence.

Gameplay input returns early while `session.in_scene`, clearing its cached
movement/jump input and releasing the cursor. UI keyboard/button handlers ignore
scene input; gameplay HUD, menus, help and map overlays hide until the scene
finishes. Terminal menus appear only after `in_scene` becomes false.
Escape, Space, Enter and Numpad Enter belong to the sequencer while a scene runs.
A skip is accepted only after a full presentation frame, a release of all four keys,
and a 250 ms grace period. Accepted press edges are consumed before Update UI.

Authoritative movement, AI, interactions, object physics, puzzles, weather and
clock systems honor `session.paused`/`in_scene` and terminal outcomes. Explicit
reset requests still belong to the game reset system; an observed attempt
change cancels the previous scene.
The sequencer writes only presentation, `in_scene`, `paused`, and consumed skip
input edges. It grants no items, changes no outcome or puzzle state, and never
moves an actor.

## Fresh attempts, retries, and saves

Startup establishes a baseline even if the application starts directly in
Gameplay. Merely moving from Home to Gameplay does not trigger an intro. An
intro requires a changed `Session.attempts`, Exploring, no capture memory,
and no house puzzle, inventory, or underground progression. New Game
increments attempts, resets progression/inventory, and clears `last_capture`.
`RetryRequested` and terminal R retries are observed before the game consumes
them, so retries skip the intro even without capture memory. Retained
`last_capture: Some(...)` also suppresses the intro as a fallback.
Already-open gates and terminal outcomes accompanying an attempt change are
baselined; their presentation cues are not inferred as new transitions.

`save::restore` restores authoritative resources for **any** save, including an
unprogressed checkpoint, then sets:

```rust
scene_requests.suppress_intro = true;
```

This happens in the same restore operation, after assigning the loaded state
and new attempt number. The next lifecycle check cancels active presentation,
baselines attempt, gate, and outcome together, and clears the flag. Thus a load
does not replay an intro, a basement reveal, or an escape ending. A PostUpdate
restore is consumed in the next PreUpdate before fixed simulation. A restore
performed in Update must finish before `SceneSet::Presentation`.

Storm arrival requires rain ≥ 0.75, cloud cover ≥ 0.8, no held keyboard keys,
grounded movement at no more than 1 m/s horizontally and 0.25 m/s vertically,
an above-ground position and open sky, including decorative roof checks. Every
Neighbor must be at least 8 m away, below 0.6 awareness and outside Chase. It waits
through another scene, menus or pause, and cancels if a chase starts. It runs at
most once per attempt. Loading consumes this cue even if the saved weather is still clear;
a later storm cannot unexpectedly replay it. The camera returns to the player's
existing view and neither skipping nor completion changes actor positions,
equipment, weather or puzzle state. See [WEATHER.md](WEATHER.md).

Scene flags, elapsed time, overlays and cinematic camera transforms are
transient. Saves store a safe authoritative player checkpoint and progression;
they omit Neighbor/cinematic poses and skip checkpoint writes while `in_scene`.
Loading starts an Exploring Gameplay session with `in_scene = false` and
`paused = false`, resets the Neighbor, and consumes scene cues. Home/Settings
remain paused during ordinary navigation. See [SAVES.md](SAVES.md).

Return Home or opening Settings cancels a scene and leaves the screen paused.
Returning to Gameplay does not replay that cancelled cue. Outcome changes also
cancel incompatible scenes, with a new Escaped edge taking precedence over an
intro or basement reveal. Natural completion and skipping use the same release
path: Exploring resumes with `paused = false`, terminal outcomes keep
`paused = true`, and `in_scene` becomes false. The current gameplay/menu camera
wins on release; a stored transform provides a fallback if there is no other
camera writer.

## Rendering and diagnostics

The overlay is built once, targeted at the existing `GameCamera`, with reusable
letterbox bars, title, caption, and skip hint. Its font uses the UI's bundled
`include_bytes!("../assets/fonts/FiraSans-Medium.ttf")` path. The scenes need no
additional external assets or dependencies, and spawn no entities per frame or scene.
The overlay is hidden and removed from layout when inactive.

Reduced motion keeps one static camera pose throughout each scene, including
caption changes; only the overall fade changes. Normal scenes use eased camera
movement and fades between shots. Timing uses real time rather than virtual
game time, so pausing the virtual clock cannot strand a scene. All scenes finish
within 7.2 seconds of accumulated real frame time after their first presentation
frame; a long frame finishes immediately instead of extending the pause.

Overview, screenshots, frame-limited runs, encounter profiling, inspection, and
showcase modes bypass scene activation, the scene's font loading, and overlay creation.

## Headless verification

```sh
cargo test --manifest-path app/Cargo.toml --locked scenes::tests
```

These fixtures are included in the verified Windows GNU suite; see
[POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results. They retain the real
gameplay controls, fixed physics, neighbor AI,
interactions, basement progression, retry handling, camera presentation, and
world clock. Only renderer/asset-dependent Startup construction is replaced.
Tests cover skip/natural authoritative equivalence, the three primary skip keys
and Numpad Enter for storm arrival; frozen physics/AI/input/clock state; held
launch keys; cancellation;
fresh/reset versus captured retry behavior; complete diagnostic bypass; load
suppression; static reduced-motion poses and caption changes; reusable font and
overlay entities; real-time duration bounds; terminal handoff; storm safety,
chase cancellation and load suppression; and authored camera-path clearance
with settled opening/closing holds. They do not establish a rendered quality or
performance pass.
