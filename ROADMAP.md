# Roadmap

**Updated December 4, 2026.** Neighbour on Linux is an original procedural Rust/Bevy stealth-mystery prototype. Keep the existing house, service grounds and maintenance labyrinth as the playable scope. Use original assets and retain their licenses, including the bundled non-monospace Fira Sans font and OFL notice. December 4 changes below are **candidates awaiting final results**; the last fully passing suite remains **258 tests on December 3, 2026**.

## Delivered in source

- Six house levels, stairs and tower ladder; service garden, courtyard, greenhouse and garage/roof routes; colored keys, crowbar and windmill/generator/freezer progression; a 12-chamber underground escape with three circuits and a service key.
- Keyboard/pointer menus, settings, pause and results; a minimal gameplay HUD with contextual prompts, expiring notices, acquired storage and optional H field notes.
- First-person hands, articulated Neighbor animation, folding umbrella, pocket lighter, movable objects, animated household fixtures and four original skippable scenes, including storm arrival. Reduced motion is available.
- Shared sculpted meshes, 128×128 painted PBR surface maps, 32×32 character fabrics, contact shadows, capability-guarded ambient occlusion and exposed-surface wetness. Dynamic weather, shelter-aware effects/audio, breakable front glazing, optical sight rules and clearance-filtered AI navigation are present.
- Persistent version 1 checkpoints and separate preferences. Checkpoints restore progression, equipment switches, fixture commands, glass and weather; loose objects return home and the Neighbor resets. The optional ventilation pressure puzzle and record remain independent of escape.

## Verification evidence

| Check | Historical December 3, 2026 result |
| --- | --- |
| Unit/ECS suite | **258 passed**, 7.05 seconds, using `cargo +stable-x86_64-pc-windows-gnu test --locked`. The final tower navigation correction passed. |
| Formatting, Clippy and build | All passed, including locked all-target Clippy with warnings denied and the native development build. |
| Self-test | Passed: 4,960 authored pieces, 974 colliders and 43 named room volumes. |
| Renderer and screenshots | 26 captured 1280×720 PNGs, rebuilt 14-frame GIF, normal/low capture and 120-frame quiet smoke checks passed on Windows, Intel UHD/Vulkan. See the [gallery](docs/screenshots/README.md). |
| Release package and performance | No new validation recorded; November 21 Linux/Flatpak evidence applies to its earlier candidate. |

The December 3 test result supersedes the earlier 257/258 report; it does not validate the December 4 changes. The reported December 4 run has **262 passed / 1 failed, 263 total**: the Equipment regression exposed an offscreen canopy at 60° FOV. The shared-FOV correction below awaits rerun; no final acceptance or new capture result is recorded. Record renderer, ordinary-play, save/relaunch and package evidence separately in the [development roadmap](docs/DEVELOPMENT_ROADMAP.md).

## December 4 candidate patches

| Candidate implementation; acceptance pending | Change and remaining evidence |
| --- | --- |
| Equipment inspection | Dedicated `--view equipment` permits the hand/tool hierarchy despite its overview flag. Shared `game::camera_fov` keeps Equipment at gameplay **75°**, while general overview/room captures use **60°**. The real-CLI regression uses that function and asserts 75°. Await a passing rerun and fresh capture showing hands/tools and canopy in frame. |
| Diagnostic keyboard isolation | A central keyboard reset runs before controls/interactions; scripted profile replay runs after the reset. Await validation that desktop input cannot operate objects/retry while authored showcase/profile behavior still works. |
| Listener-local weather hearing | `WeatherState::hearing_mask_at(listener ear, solids, optional WeatherShelter)` replaces the global mask. Outdoor strength remains `0.6 × rain + 0.15 × wind`, maximum **0.75**; covered listeners receive **0.2×**, maximum **0.15**, using current solids and shared sloped roofs when available. Regression source is present, awaiting build/results. Masking has no player-coordinate or audio-volume input and supplies no target knowledge; boundary/listening acceptance remains open. |
| Nursery optical transmission | The baseline research concern remains historical evidence. Candidate remediation is underway: authored `HousePlan::sight_transmitting` metadata for nursery glass walls/roof, copied on collision rebuild and preserved by the front-glass overlay without duplicate solids. Nursery panes remain nonbreakable and solid for movement/reach/sound; mullions remain opaque. Tests and acceptance are pending. |

## Priorities

1. **Validate the December 4 candidates and ordinary play.** Keep December 3 checks/gallery historical and the December 4 partial run distinct until final results arrive. Verify Equipment framing at 75°, general captures at 60°, diagnostic keyboard/profile ordering, listener-local shelter masking and nursery optical metadata/obstruction, then full action sequences, ordinary menus/settings, checkpoint restart and a fresh escape. See the [acceptance record](docs/DEVELOPMENT_ROADMAP.md#verification-record) and [historical capture limits](docs/POLISH_CHECKS.md#visual-review-and-current-limits).
2. **Stabilize content identity.** Replace fixture/window piece-index save IDs with authored IDs and an explicit compatibility policy before reordering the map. Retain single-action E handling, physical reach, optical glass rules and tested navigation clearance.
3. **Review shape and accessible feedback in the selected pilot.** Refine original silhouettes, painted materials and animated contact on the existing garage route. Preserve Fira Sans and the sparse HUD; prioritize sound-cue alternatives, remapping and text/HUD scaling alongside reduced motion.
4. **Complete one garage scouting/feedback pilot.** Frame one repair-bay destination from the existing roof/service bridge, compare two existing approaches and a return, and polish one workbench drawer's handle, contextual prompt and committed motion. [Dishonored 2 affordance guidance and Gloomwood patch reports](docs/research/REFERENCE_GUIDE.md) motivate this original adaptation; they do not prove its routes or stealth behavior. Preserve required locks and saved content identity. Fuller snapshots and a larger Bellows challenge remain deferred proposals; the optional ventilation record is already delivered.
5. **Measure and package the candidate.** Profile normal and low presets with weather, glass, fixtures and audio; complete a fresh escape and checkpoint restart; validate clean Windows and Linux/Flatpak delivery with license notices.

Retail **Act 3**, pre-release **Alpha 4**, and the **Finale** remain separate reference versions. The [December 4 reference guide](docs/research/REFERENCE_GUIDE.md) adds five comparisons with source owners, dates, retrieval limits and acceptance criteria; retail Finale details remain unverified by primary sources in that pass. The [research overview](docs/HELLO_NEIGHBOR_RESEARCH.md) retains older evidence labels. The selected pilot uses existing spaces; larger map/minigame expansion is not a next-work commitment. Rideable transport, a general lift, a full player body and commercial fear-room/Finale reconstruction remain deferred.

See the [detailed roadmap](docs/DEVELOPMENT_ROADMAP.md) for acceptance checks and the [project plan](docs/PROJECT_PLAN.md) for dependencies and release targets.
