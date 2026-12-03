# Development roadmap

**Source review and verification update: December 3, 2026.** This roadmap covers the current original procedural Rust/Bevy game. “Delivered” describes implemented source; the evidence table identifies executed checks. Preserve the house-to-basement escape, original assets, non-monospace Fira Sans with its OFL notice, minimal gameplay HUD and persistent checkpoints.

## Delivered baseline

| Area | Current source | Boundary / remaining work |
| --- | --- | --- |
| Menus and HUD | `ui.rs`: Home, New Game, paused Continue, validated disk Load, Save, Settings and results; keyboard/pointer focus and scrolling. Fira Sans, contextual prompts, expiring notices, acquired storage and optional H field notes. | Review layout/focus at 1280×720 and 960×540. Remapping, controller support and user text/HUD scale remain extensions. |
| World and progression | `house`, `environment`, `items`, `basement`: six house levels, stairs/tower ladder, service grounds and garage roof; colored keys, crowbar, windmill/generator/freezer chain; 12-chamber maintenance maze, map/signs, three circuits, service key and exit. | Validate discovery, return paths and a fresh full escape in ordinary play. The animated trolley is not rideable; a general lift is absent. |
| Objects and equipment | Ordered `InteractionSet` stages and consumed E presses; grab/place/drop/throw, household controls, water pressure and pooled effects, animated mechanisms, folding umbrella and lighter. | Retain one action per press, reachable prompts, hand contact, pause/reset behavior and safe placement. General rigid-body physics is outside the current controller. |
| Stealth and glass | `ai`, `world`, `glass`: patrol/investigate/chase/search, noise priority and storm masking; body-clearance-filtered graph routes; breakable front panes and bounded shards. Intact panes transmit sight while retaining physical obstruction and sound attenuation. | Tower navigation correction passes the current suite. Continue ordinary-play checks for door changes, detours, stairs and both sides of glass; listener-local weather masking remains future work. |
| Geometry and finish | `sculpt`, `materials`, `finish`: a bounded 70-mesh cache, 128×128 original albedo/normal/packed surface maps, retained 32×32 fabrics, tangents, contact shadows, capability-guarded SSAO, practical lights and dry/damp/wet exposed-surface variants. | Fresh static captures are available; motion review and measured cost remain pending. Shape, pattern scale, contact and lighting need acceptance beyond mesh validity. |
| Weather and sound | `weather`, `audio`, `music`: clouds, rain, wind, distant funnel, lightning/delayed thunder, shelter queries, bounded effects/voices, original adaptive score and weather layers. | Review normal/low presets, shelter boundaries and audible cue priority. Weather is non-destructive; scene captions do not provide gameplay sound captions. |
| Characters and scenes | `avatar`, `character`, `scenes`: first-person hands, articulated Neighbor and four original skippable vignettes for New Game, basement opening, escape and safe storm arrival; reduced-motion still shots and load suppression. | Review framing, skip/cancel handoff and comfort. A full player body and complete climb/push/fall animation library remain future work. |
| Persistence and secrets | `save`, `secrets`: version 1 checkpoint and independent version 1 preferences; progress, safe footing, owned tools/switches, fixture commands, glass, weather, clock and optional ventilation trim/record. Automatic and explicit checkpoint requests exist. | Loose props return home; Neighbor resets; transient ringing, shards and lightning are cleared. Fixture/window IDs depend on plan indices. The larger Bellows route and exact-world persistence remain proposals. |
| Delivery tooling | Locked Cargo configuration, self-test, isolated diagnostic/capture/profile modes, low preset, Windows launcher and Linux/Flatpak build metadata. | Complete the current build/render record and clean-package checks. Historical artifacts do not establish today's package or frame rate. |

Current contracts: [Architecture](ARCHITECTURE.md), [House](HOUSE_DESIGN.md), [Basement](BASEMENT.md), [Interactions](INTERACTIONS.md), [Saves](SAVES.md), [Scenes](SCENES.md), [Weather](WEATHER.md), [Movement](MOVEMENT.md) and [Secrets](SECRETS.md). Use source and the dated evidence below when an older module note describes an earlier candidate.

## Verification record

| Evidence | Status and limit |
| --- | --- |
| December 3, 2026 unit/ECS suite | **All 258 tests passed in 7.05 seconds** with `cargo +stable-x86_64-pc-windows-gnu test --locked`. The final tower navigation correction passes. This supersedes the intermediate 257/258 report. |
| Formatting, warnings-denied Clippy and locked build | All pass on the Windows GNU host. Self-test passes with 4,960 authored pieces, 974 colliders and 43 room volumes. |
| Current renderer and screenshots | 25 normal PNGs and one low-preset storm PNG at 1280×720, plus normal/low 120-frame quiet smoke runs, all pass on Intel UHD/Vulkan driver 101.7040. The README now uses the rebuilt 14-frame GIF and new screenshot grid. See the [gallery/manifest](screenshots/README.md). |
| Ordinary play, listening and checkpoint restart | Final evidence not yet supplied for the current candidate. Record actual checks and limitations rather than inferring them from screenshots. |
| Performance and installed package | [November 21 Linux/Flatpak results](PERFORMANCE.md) remain historical evidence for that candidate. New performance and package results are required for the expanded game. |

The [verification record](POLISH_CHECKS.md) and [capture manifest](screenshots/capture-manifest.json) identify the source/binary snapshot, date, toolchain/platform, commands, counts and artifacts. Keep automated tests, renderer smoke, full playthrough, listening, performance and packaging as separate evidence.

## Prioritized remaining work

### P0 — Finish presentation and ordinary-play acceptance

Formatting, Clippy, tests, build, self-test, normal/low render smoke and the refreshed screenshot/GIF delivery are complete. Check ordinary Home → New Game → pause/settings → Save → close/relaunch → Load → escape, with scene skip and retry. Complete diagnostic object-input isolation: movement/look and menus are gated, but some E/object handlers still accept keys. Player data is already bypassed in diagnostics.

The [26-image gallery](screenshots/README.md) covers Home, first-person hands and a sparse HUD, rooms/fixtures, grounds, weather/glass and underground views. Correct Equipment inspection visibility: its overview gate hides hand/tool meshes despite staged ownership/open switches. Capture actual umbrella/lighter operation and glass breaking after that correction. Continue motion, text, silhouette, shadow-contact and wet/sheltered-boundary review; staged stills alone do not close those gates.

### P1 — Stabilize world and save contracts

Introduce authored fixture/window IDs and a content compatibility policy before geometry reordering. Preserve version 1 checkpoint defaults and validation; explicitly migrate the known mapping or reject incompatible content before mutating a live run. Verify duplicate/unknown IDs, corrupt/oversized/unsupported saves, failed writes, safe footing and loose-object home clearance.

Retain the existing E arbitration and clearance-filtered routing rather than scheduling them as missing features. Extend shared target/action and gate metadata incrementally. Acceptance requires one displayed/committed action per press, legal detours after a gate closes, physical reach through neither walls nor intact panes, and stable save identity after harmless content edits.

### P2 — Accept the visual pilot and accessible feedback

Finish a porch → kitchen/bathroom slice using the current sculpt/material/finish systems, then apply the accepted kit across existing spaces. Review geometry silhouettes, UV/pattern scale, moving highlights, hand/fixture contact, practical lights and contact/AO combinations in clear, rain, dusk, night and underground conditions on both presets. Record cost and resource counts; [visual-plan budgets](research/VISUAL_QUALITY_PLAN.md) are provisional targets.

Preserve Fira Sans, its license and the sparse contextual HUD. Add critical sound-cue alternatives, remapping, hold/toggle options and text/HUD scale; follow with controller support. Check keyboard focus, disabled actions, scrolling, scene input consumption and reduced motion without removing clues. Refine weather/hearing by listener and shelter while keeping presentation volume independent of AI knowledge.

### P3 — Make existing route choices legible

Use service grounds, garage/roof and front glazing for quiet, elevated and noisy approaches to existing objectives. Retain required key/power gates and safe return paths. Demonstrate alternative approaches with the actual controller and permitted Neighbor routes; test fresh-run reachability, capture/retry and optional-edge removal. First-time play should reveal the next local goal through environment and interactions, with H help available.

### P4 — Extend persistence and optional content after stable IDs/routes

A fuller world snapshot is additional work: define supported loose-object poses, fixture/breakage/weather state and pursuer state, introduce a schema/migration policy and retain safe checkpoint fallback. Do not promise restoration of arbitrary world state under the existing checkpoint contract.

The ventilation pressure trim and maintenance record are already implemented. A larger original Bellows challenge may add airflow/relay/fan decisions and a return hatch using existing rules. It needs clear clues, accessible timing, safe failure, single reward restoration and proof that ignoring or failing it cannot block escape. Fear-room minigames, rideable trolley/lift and full-body animation remain deferred scope.

### P5 — Measure and validate release delivery

Profile representative warm runs on named Windows and Linux hardware with audio, storm, glass and active fixtures. Report frame-time distributions/outliers and bounded mesh/material/effect/voice counts for normal and low presets. Keep performance targets distinct from measurements.

Validate lockfile-based clean builds, Windows launch and Linux/Flatpak build/install/launch, sandbox save/preferences paths, offline assets and bundled license notices. Complete a fresh escape and checkpoint restart on the packaged candidate. Publish only the checks actually performed, with remaining limits stated.

## Reference and scope boundaries

- **Retail Act 3:** released-house inspiration; the prototype's layout and puzzle chain are original. See [Act 3 research](research/ACT3_REFERENCE.md).
- **Alpha 4:** a distinct pre-release build; keep its routes, mechanics and key placement separate from retail observations. See [Alpha 4 research](research/ALPHA4_REFERENCE.md).
- **Finale:** a separate ending/set-piece reference, not another ordinary house floor. Fear-room/community claims retain their evidence labels. See [Finale/Fear Rooms](research/FINALE_FEAR_ROOMS.md).

The [research overview](HELLO_NEIGHBOR_RESEARCH.md) distinguishes observed references, uncertain claims and original adaptation. Use original or commissioned geometry, textures, animation and audio with retained attribution. See [PROJECT_PLAN.md](PROJECT_PLAN.md) for dependency order and proposed release goals; a milestone closes only with its stated evidence.
