# Bevy implementation guide

**Source review: December 3, 2026.** This describes the current Rust/Bevy 0.20.1 worktree. Windows GNU formatting, Clippy, tests, locked build and self-test have passed, along with normal/low native capture and smoke checks. See [POLISH_CHECKS.md](POLISH_CHECKS.md) and the [capture gallery](screenshots/README.md) for dated evidence and the known Equipment inspection visibility issue. Subjective audio/motion review, a complete manual playthrough, current performance measurements and Linux/Flatpak validation remain unchecked. The original game's assets are not bundled.

## Ownership and schedules

| State | Owner | Writers |
| --- | --- | --- |
| Player position, velocity, look, crouch, jump allowances | `Player` component | Input sampling, fixed movement, explicit tower climb / restart / checkpoint load |
| Neighbor perception, route, patrol, memory | `Neighbor` component | Fixed neighbor simulation, noise interactions, restart / checkpoint load |
| Geometry, room volumes, navigation graph | `HousePlan` resource | Startup authoring in `house.rs` |
| Static + dynamic collision snapshot | `CollisionWorld` resource | Fixed collision rebuild, restart and checkpoint restore |
| Intact panes, broken pane IDs and shard pool | `GlassState` resource and glass entities | Crowbar/loose-object impact, attempt reset / checkpoint load |
| Held / collected objects | `Pickup` component + `Inventory` resource | Interaction, fixed object motion, restart / checkpoint load |
| Umbrella/lighter flags and presentation blend | `EquipmentState` resource | Equipment input, inventory reconciliation, attempt reset / checkpoint load |
| Door / machine dependencies | `PuzzleProgress` resource | Interaction, restart / checkpoint load |
| Underground circuits, service key, map knowledge | `BasementProgress` resource | Basement interaction, attempt reset / checkpoint load |
| Optional pressure wheels and record | `SecretProgress` resource | Secret interaction, attempt reset / checkpoint load |
| Run result, pause, scene flag, notice, attempts | `Session` resource | Controls, gameplay, scene lifecycle, checkpoint restore, notice timer |
| Home / Gameplay / Settings and menu focus | `AppScreen` and UI resources | UI input; successful load enters Gameplay |
| Day, hour, day length (120 seconds by default) | `WorldClock` resource | Atmosphere plugin, New Game / checkpoint restore |
| Weather mode, 300-second cycle, gusts and transient lightning | `WeatherState` resource | Weather transition, attempt reset / checkpoint load |
| Render transforms, materials, visibility | Render entities | Presentation systems |
| Household controls, animation amount, timers | `InteractiveProp` and `PropPart` components | Props interaction / presentation, attempt reset |
| Neighbor pose | `Pose` resource and `Joint` components | Character presentation; gait follows actual displacement |
| First-person arms / hands | `AvatarPose` resource and `AvatarJoint` components | Camera-child presentation using displacement, velocity and action state |
| Render-only eye height | `EyeSmoothing` resource | Camera/flashlight presentation; collision height remains authoritative |
| Scene camera, captions and elapsed time | Scene director and `SceneRequests` | Scene lifecycle and real-time presentation; save restore suppresses replay |
| Checkpoint availability and disk requests | `SaveStatus`, `SaveRequests`, save runtime | UI requests; PostUpdate persistence |
| Live audio / look / motion preferences | `LaunchOptions`, version 1 preferences document | CLI, preference loading, Settings UI, persistence |
| Dust and foliage | `Dust` / `LeafSway` components | Effects presentation; impact cues / bounded lifetime |
| Short audio | `SoundCue` messages → Bevy `AudioPlayer` entities | Gameplay emits; audio plugin consumes |
| Score selection, crossfades, arrangement transport, mute | `MusicDirector` resource and at most two `MusicDeck` entities | Music plugin after presentation; consumes independent cue reader for ducking |

Input is sampled after Bevy's input update in `PreUpdate`. `GameSet::InputIsolation` clears held/pressed/released keyboard state in diagnostics before controls and interaction stages. The encounter replay runs after that isolation and supplies its own authored retry; ordinary desktop keys cannot mutate a capture. Menu input and scene lifecycle checks run before `GameSet::Controls`. Mouse deltas are applied once per rendered frame, with sensitivity and inverted-look preferences. Jump presses are latched for the fixed controller. The 60 Hz simulation explicitly chains motion history → collision snapshot → object motion → player → neighbor.

All E handlers run in the chained `GameSet::Interact` stages: `Begin` → `Core` → `Basement` → `Props` → `Secrets`. Begin clears the prompt and records the original E edge in `UseInput`; core includes pickups, house gates/machines, the ladder and restart. A selected target reserves its prompt even without a press, and `take_use_input` consumes an E edge once. Carry/release prompts also reserve the frame. Secret animation, rather than secret input, runs in `GameSet::Presentation`. B crowbar input runs after interactions and before presentation.

Weather transitions follow interactions and precede atmosphere lighting; finish lighting follows atmosphere. `SceneSet::Presentation` follows game presentation, then the HUD and audio read the final scene flags. Avatar/equipment spawning and poses run in `PostUpdate` before transform propagation; save processing follows equipment presentation. Sculpt replaces shared mesh handles after the first propagation and before bounds calculation. Finish prepares tangents before asset events/render extraction and classifies wet surfaces after bounds are available. Daylight and weather use game delta time and honor pause, scenes and results; scene duration uses `Time<Real>` while gameplay is paused.

## Files

- `main.rs`: validated CLI, preference loading before app construction, selected Bevy features, plugins and window.
- `house.rs` and `house/underground.rs`: authored house/maze geometry, furnishing, silhouettes, room volumes, real stair openings and graph links.
- `environment.rs`: connected garden, shed, courtyard, nursery, garage and roof geometry/navigation; stages additional loose objects after shared art is available.
- `equipment.rs`: wrist-attached folding umbrella and hinged lighter, bounded procedural animation, ignition/flame/light, tool input and carry priority.
- `mechanisms.rs`: state-driven machinery levers and an edge-hinged freezer door, following existing puzzle progress.
- `glass.rs`: selected front-window panes, B crowbar strikes, swept loose-object impacts, shared collision/perception overlay and a reusable shard pool.
- `weather.rs`: independent 300-second weather cycle, sheltered rain, bounded gusts, distant funnel, lightning/thunder and fixed effect pools. See [WEATHER.md](WEATHER.md).
- `basement.rs` and `basement/`: deterministic maze data, three-circuit/service-key/exit progression, practical lighting, lever/fan/case animation, English room signs and a native Tab maintenance map.
- `motion.rs`: fixed position history, interpolated camera/neighbor rendering and render-only eye-height easing; teleports and new attempts snap. See [MOVEMENT.md](MOVEMENT.md).
- `visuals.rs`: shared color grading and precomputed small sky cubemaps; gameplay only switches handles.
- `performance.rs`: opt-in fixed-resolution native encounter replay and CPU/GPU CSV timings.
- `world.rs`: shared AABB/ray math, procedural piece data, collision resource, BFS path graph.
- `player.rs`: bounded-substep kinematic controller, step-up/crouch clearance, 0.12-second jump buffer, 0.10-second coyote allowance and finite/bounded input time.
- `ai.rs`: patrol / investigate / chase / search, cone + occluded sight, hearing, route choice.
- `items.rs`: item types, colored locks and explicit puzzle prerequisites.
- `game.rs`: entity setup, interactions, gameplay schedules and procedural animated models.
- `atmosphere.rs`: continuous clock and interpolated sun/moon, fog and sky parameters.
- `ui.rs`: Home/pause/result/Settings menus, pointer and arrow/Enter navigation, focus/disabled states, responsive scrolling, owned storage indicators, contextual prompts and an H field-notes panel. The clock is hidden.
- `save.rs`: one version 1 checkpoint and independent version 1 preferences, validation, safe grounded checkpoints, save/load requests and diagnostic I/O bypass. See [SAVES.md](SAVES.md).
- `scenes.rs`: four original, skippable camera vignettes, including safe storm arrival, reusable captions/letterbox, real-time completion and reduced-motion still poses. See [SCENES.md](SCENES.md).
- `secrets.rs`: optional quiet-shift pressure-wheel puzzle and readable record in the existing ventilation niche. See [SECRETS.md](SECRETS.md).
- `props.rs`: 14 household interaction types, target selection, eased hierarchies, finite water/steam pools, clue feedback and repeat-attempt reset.
- `character.rs`: procedural articulated character, movement-driven gait, blended facing, breathing and blinking.
- `avatar.rs`: original procedural forearms, wrists, fingers and thumbs attached to `GameCamera`; reach/carry poses, movement restraint, pause/reset and visibility policy. No rendered torso or legs.
- `materials.rs`: shared 128×128 painted environmental albedo, tangent-normal and packed occlusion/roughness/metallic maps; retained 32×32 character fabrics and repeat sampling.
- `sculpt.rs`: one bounded cache of 70 render meshes: 64 bevel combinations, three smoother primitives and three foliage variants. Replaces eligible shared primitives once without changing colliders or transforms.
- `finish.rs`: tangent preparation, device-guarded SSAO, contact shadows, practical lights, shelter-aware exposure and shared dry/damp/wet surface handles.
- `effects.rs`: impact dust with a 128-entity cap and timed cleanup; leaf sway.
- `audio.rs`: synthesized WAV assets, appliance/environment/weather loops, spatial voices plus distance/occlusion gain, bounded one-shots and pause management.
- `music.rs`: original stereo themes/arrangements, state priorities, stable situation changes, bounded crossfade decks, cue ducking, music mute and retry/pause handling. See [MUSIC.md](MUSIC.md).
- `capture.rs`: asynchronous native Bevy screenshot capture, render-thread pipeline readiness shared with encounter profiling, and windowless self-test.

## Physics boundary

The bounded-substep AABB controller supports the authored axis-aligned architecture, stairs and loose boxes/bottles/balls/watering cans. Objects have distinct dimensions, mass, bounce and spin; placement checks support and clearance along the release path. It does not provide a general rigid-body solver, arbitrary rotated collider hulls, a rideable trolley or a working lift. Keep one authority over character transforms if a broader physics integration is introduced later. An open owned umbrella applies a 3 m/s descent limit before vertical movement; Shift only controls sprinting.

The primitive builder adds colliders only for actual solids. Non-axis-aligned decorative beams and roofs do not silently get inaccurate axis-aligned collision hulls. Door collision derives from the same progression state as visible door leaves. Held objects are omitted from collision snapshots. The legacy `loose_boxes` field contains all carryable object bounds.

Movement, action reach, hearing and audio attenuation use `CollisionWorld.solids`. Neighbor sight uses `CollisionWorld::visible` over that same snapshot, excluding the exact static nursery glazing bounds authored in `HousePlan.sight_transmitting` plus intact front panes. Glazing remains solid for movement, E reach and sound while transmitting sight; opaque mullions, walls, closed gates and loose objects still occlude. Static collision rebuild copies the nursery metadata, and the front-pane overlay preserves it without duplicating solids. Only front panes are breakable. Sight is not inferred from render alpha or collider dimensions. Crowbar strikes require ownership, free hands and an unobstructed 2.6 m ray; fast loose objects can also break eligible panes. See [INTERACTIONS.md](INTERACTIONS.md).

Neighbor weather masking is sampled at its own eye/ear position through `WeatherState::hearing_mask_at`, using current solids and the optional shared roof cache. Outdoors keeps `0.6 × rain + 0.15 × wind`; cover scales this by 0.2. The helper has no player-coordinate, mixer-volume or voice dependency and never assigns a target. See [WEATHER.md](WEATHER.md) for the numerical and shelter boundaries.

Jump buffering and coyote time are consumed by a successful jump; held input cannot queue repeated jumps. Invalid/nonpositive time leaves motion, jump latches and timers unchanged while clearing the transient step-event report; positive controller delta is capped at 0.10 seconds, and invalid movement/look components are ignored. `EyeSmoothing` eases only the rendered camera/flashlight offset, immediately limits the eye inside a shortened crouch body, freezes during pause and snaps for reduced motion or a new attempt. Interaction and AI sight continue using authoritative `Player::eye()`.

## Save and settings lifecycle

`save.rs` implements a single local `save.json` checkpoint and separate `preferences.json`, both with schema version **1**. The checkpoint stores owned tools/keys, umbrella/lighter flags, household active/dial states, broken pane IDs, weather mode/phase/strengths, house gates/machines, underground circuits/service key/map knowledge, optional secret state, flashlight, world clock and the last safe grounded player pose. It excludes ECS entity IDs, carried entities, loose-object poses, animation timers, shards, lightning flashes/queued thunder and cinematic state. Fixtures and panes use authored piece indices; loaders reject duplicate/unknown indices and invalid values before mutation. New optional fields have compatible defaults for earlier version 1 documents. Loading resets the Neighbor and loose objects, rebuilds collision with saved glass, restores fixtures/equipment and rebinds them plus weather/underground/secret state to the new attempt, then sets `SceneRequests.suppress_intro`.

Owned-item, house, underground and secret progress changes, plus a twenty-second interval, make automatic saves eligible during active exploration. Fixture/equipment/glass/weather changes are captured by the next interval or explicit save rather than the progress fingerprint. Pause offers Save Game; returning Home or quitting requests a save for a started exploring run. Scenes and terminal outcomes block checkpoint writes. Checkpoints use static footing and clear returning loose-object homes plus the Neighbor's spawn; an airborne or unsafe position retains the preceding safe pose. Settings persist independently: music/ambience/effects volumes, mouse sensitivity, inverted look and reduced motion. Explicit CLI settings take precedence at startup. Continue resumes the current paused run; Load Game reads the validated disk checkpoint and is disabled when no valid save is available.

Documents use a temporary-write/flush/rename path. Readers bound file size and reject damaged JSON, unsupported versions, inconsistent progress and unsafe checkpoints. Version 1 has no earlier-format migration. Data-directory selection, compatibility limits and failure behavior are documented in [SAVES.md](SAVES.md). Windows source tests cover restart/load and persistence; Linux/Flatpak behavior for the current revision still requires platform validation. Diagnostic screenshot/inspection/overview/frame/profile/menu-preview runs bypass player save/preferences I/O, and self-test exits before initialization.

## Verification

**Verified on December 3, 2026, Windows GNU host:** formatting, Clippy (`--all-targets -- -D warnings`), all **258 tests in 7.05 seconds**, the locked build and self-test passed. The corrected tower route is included; self-test reports **4,960 pieces, 974 colliders and 43 room volumes**. All **25 fresh normal-preset PNG captures at 1280×720**, a **low-preset storm capture**, and **120-frame quiet native smoke runs in both presets** exited successfully on Intel UHD Vulkan, driver **101.7040**. The 25 normal capture logs contain no WARN/ERROR entries. The gameplay image shows hands; Equipment inspection shows staged ownership/storage but no hand/tool geometry, a known presentation issue rather than an equipment visual pass. Subjective audio/motion review, a complete manual playthrough, current performance measurements and Linux/Flatpak validation remain unchecked. See [BUILDING_WINDOWS.md](BUILDING_WINDOWS.md), [POLISH_CHECKS.md](POLISH_CHECKS.md) and the [capture gallery](screenshots/README.md). The commands below describe the acceptance workflow.

```sh
cd app
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
./target/debug/hello-neighbor --self-test
./target/debug/hello-neighbor --frames 120 --quiet
./target/debug/hello-neighbor --overview --time 9 --screenshot shot-morning.png --quiet
./target/debug/hello-neighbor --overview --time 14 --screenshot shot-afternoon.png --quiet
./target/debug/hello-neighbor --overview --time 17.7 --screenshot shot-evening.png --quiet
./target/debug/hello-neighbor --overview --time 23 --screenshot shot-night.png --quiet
```

`--screenshot` always renders to a 1280×720 image target, including low graphics. It waits at least 50 Update frames and for render-thread readiness: a nonempty pipeline cache, no waiting pipelines, successful compilation and four settled render frames with an unchanged pipeline count. Missing shaders/imports keep waiting; a compilation failure exits with an error. It exits successfully only after the asynchronous image save, and times out after 120 real seconds. `--frames` is a separate smoke-run limit and never interrupts an outstanding screenshot. `--time` accepts finite hours in [0, 24); `--day-length` requires at least 24 seconds.

Diagnostic keyboard state is centrally reset before controls/interactions; movement/look and menu input are gated, scenes and player persistence are bypassed, and default dynamic weather remains clear. Authored profile input is injected after the reset. These controls improve repeatability but do not establish identical frames: `--time` initializes an advancing clock, explicit weather modes and ordinary animations still advance. Pipeline warmup can therefore affect capture time. An overview/inspection fixes the camera, not the full simulation state. Encounter replay also waits for pipeline readiness before its timed warmup.

Record subsequent checks against the final combined revision. Successful captures and source tests do not establish subjective audio/motion quality, a complete manual playthrough, measured performance or current package behavior.

## Presentation boundaries

Household targets are selected from authored pieces by name in one central mapping. Mesh children move about unscaled pivots. The HUD shows acquired storage/tool/key indicators and hides empty slots; its cells do not implement item selection or swapping. Reachable targets supply contextual prompts, a carried object's label and valid place/throw/drop actions appear as needed, and H toggles objective/control help plus room/equipment state. Menus preserve the caller's Home or pause context on return from Settings. Gameplay UI hides during scenes. The underground entrance board unlocks a Tab map with the player position, circuits, key vault and exit; it hides during pause or outside the underground area.

The first-person avatar is an arms/hands rig, not a full-body player model. It uses shared original procedural geometry/paints and adds no collision or camera motion. Gait requires measured displacement as well as velocity; grounded/crouch state constrains motion, the cached E edge drives a finite reach pulse, and carrying changes the grip. Each mesh disables shadow casting/receiving and frustum culling. The rig hides outside Gameplay, in general overview/room inspection, during scenes and on terminal outcomes; a first-person screenshot retains it. Dedicated Equipment inspection is the exception: it permits the real hand/tool hierarchy and retains the gameplay **75° FOV**, while other overview/room captures use 60°. The regression parses the real CLI and uses this shared camera-FOV selection. Pause freezes local joint transforms, retry resets poses on the next active frame, and reduced motion removes locomotion sway/bob while retaining action poses.

The scene sequencer supplies original New Game, basement-gate, escape and safe storm-arrival vignettes. It sets `in_scene`/`paused`, overrides only the presentation camera and shows reusable captions. Escape/Space/Enter/Numpad Enter skip after a release/grace guard. Natural completion and skip share the handoff; Home/Settings, retry and save restore cancel or suppress stale cues. Loading also consumes the storm-arrival cue. Reduced motion keeps one still camera per vignette. See [SCENES.md](SCENES.md) for the exact trigger and timing contract.

The material/art pass adds original wood grain, wallpaper, painted finishes, roof courses, domestic framing and room dressing. Environmental PBR maps are 128×128; albedo is sRGB, normals and packed occlusion/roughness/metallic are linear, and AO shares the packed map. Character fabrics remain 32×32. Sculpt swaps eligible render meshes once: structural junctions/broad sheets remain planar, bevels stay within the source bounds, and colliders do not change. Finish supplies tangents before the render-only mesh data is released.

The normal preset adds depth/normal prepasses, Gaussian shadow filtering and contact shadows; medium SSAO requires at least five storage textures per shader stage. Low graphics skips these additions. Bathroom and garage practicals follow their fixture switches, with point shadows only in the normal preset. Exposure responds to shelter/day/weather/underground location. Rain swaps shared dry/damp/wet handles on eligible exposed root meshes, with slower drying and no per-frame material creation; covered or mixed indoor/outdoor meshes remain dry. Wetness is presentation, not puddles, fluid physics or a serialized checkpoint field. Sky updates continue switching precomputed handles. Fresh normal-preset captures are available in the [gallery](screenshots/README.md); measured rendering cost and subjective motion comfort remain unchecked. See [art-pass notes](research/ART_DIRECTION_PASS.md).

Cupboards and drawers retain their furniture body's collision. Their opening is a storage/clue interaction, not a hiding mechanic. Door gate collision still derives from puzzle state, while visible leaves ease open. Windmill/trolley presentation coasts down; progression state changes at the switch press. The trolley route uses a consistent 113.2 m perimeter and smooth orientation around its rectangular corners.

Water/steam use persistent bounded effect pools. Shower spray, droplets and splashes respond to gradual pressure, with a draining tail after the valve closes; sound/hearing follow actual flow. The lighter uses a persistent flame and warm light. Impact dust emits six short-lived particles per cue and caps concurrent particles at 128. Leaf and character motion stop during pause. Household controls, door poses, equipment, train position/speed and rotor pose reset on a new attempt; checkpoint load restores the saved controls instead. Gameplay has no forced camera bob; scene camera movement is a separate, skippable presentation layer.

World sounds use mono synthesized sources with application-controlled distance and wall attenuation; positioned effects, appliances and weather also use Bevy spatial playback. They do not simulate full room acoustics or HRTF. Environmental mix responds to the continuous clock and room/roof/underground shelter. Generator/windmill/train loops respond to puzzle state; appliances follow their controls/flow. Eight reusable weather voices cover bright/muffled rain, wind and funnel sound. One-shots are capped at 24 voices and eight new voices per frame, with priority and lifetime cleanup even without an audio device. Managed sinks pause with the game. --quiet suppresses playback, synthesis and audio-device initialization.

Music is a separate non-spatial stereo category, with sixteen original themes and two precomputed 24-second arrangements per theme. Weather themes sit below threat/outcome, underground, active machinery and indoor disabled power in priority. Two decks crossfade; outgoing entities despawn after the transition, and retry replaces the previous attempt's decks. Routine state selection has a dwell and minimum hold; urgent states shorten an ongoing fade before starting their own transition. The director's transport freezes with pause/scenes. All volume options are validated independently; live volume changes use sinks, not PlaybackSettings. M changes only score mute and keeps that choice across retries.

--showcase is only accepted with --view and --screenshot and enables household props for inspection. It does not bypass the puzzle in normal play.

## Underground and encounter boundaries

The maze is a deterministic 11 × 11 graph. One cell is reserved for the entrance staircase; twelve two-by-two chambers and additional loops break up the corridors. Authored static geometry and matching navigation share the same graph. Test fixtures walk underground graph edges in both directions using the real player controller. Neighbor route replanning preserves forward progress in long corridors and requires body clearance before a direct shortcut.

Opening the house basement gate leaves the run Exploring and can trigger a short camera vignette. Only the underground service-exit interaction completes the run, followed by the escape vignette in interactive play. Basement progress and map knowledge reset with a fresh attempt and can be restored from a checkpoint. Ordinary presentation freezes during pause/results; active scenes deliberately advance their presentation on real time. Distant underground geometry and practical lights are hidden when irrelevant to the camera, while collision remains present. These lamps use approximate unshadowed light pools.

Ventilation chamber `ROOMS[8]` contains an authored shallow niche and the optional quiet-shift pressure trim. Three indexed wheels matching **1 / 2 / 0** lift the existing panel and reveal a readable collectible record. Solving the trim changes neither the required circuits/service-key/escape chain nor collision/navigation. It adds no extra chamber. The larger **Bellows Archive** crawl-through/gallery/fan route and fear-room challenges remain research proposals; see [SECRETS.md](SECRETS.md) and [hidden-room research](research/HIDDEN_ROOMS_PUZZLES.md).

Collision snapshot reset is atomic: retry rebuilds solids, the static boundary and loose-box entries together. This prevents a render-frame interaction from slicing a stale boundary before the next fixed tick. The regression test retries repeatedly without a physics system installed.

Simulation catch-up is capped at 100 ms of virtual time per render frame (at most six 60 Hz ticks), preventing a long rendering stall from triggering a large burst of physics work. Real-time replay measurement still uses `Instant`. Detailed GPU render diagnostics require `NEIGHBOR_PROFILE_GPU=1`; ordinary replay captures main-schedule/frame intervals without timestamp query/readback overhead.
