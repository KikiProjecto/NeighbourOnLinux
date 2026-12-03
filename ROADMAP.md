# Roadmap

**Updated December 3, 2026.** Neighbour on Linux is an original procedural Rust/Bevy stealth-mystery prototype. Keep the existing house, service grounds and maintenance labyrinth as the playable scope. Use original assets and retain their licenses, including the bundled non-monospace Fira Sans font and OFL notice.

## Delivered in source

- Six house levels, stairs and tower ladder; service garden, courtyard, greenhouse and garage/roof routes; colored keys, crowbar and windmill/generator/freezer progression; a 12-chamber underground escape with three circuits and a service key.
- Keyboard/pointer menus, settings, pause and results; a minimal gameplay HUD with contextual prompts, expiring notices, acquired storage and optional H field notes.
- First-person hands, articulated Neighbor animation, folding umbrella, pocket lighter, movable objects, animated household fixtures and four original skippable scenes, including storm arrival. Reduced motion is available.
- Shared sculpted meshes, 128×128 painted PBR surface maps, 32×32 character fabrics, contact shadows, capability-guarded ambient occlusion and exposed-surface wetness. Dynamic weather, shelter-aware effects/audio, breakable front glazing, optical sight rules and clearance-filtered AI navigation are present.
- Persistent version 1 checkpoints and separate preferences. Checkpoints restore progression, equipment switches, fixture commands, glass and weather; loose objects return home and the Neighbor resets. The optional ventilation pressure puzzle and record remain independent of escape.

## Verification evidence

| Check | December 3, 2026 status |
| --- | --- |
| Unit/ECS suite | **258 passed**, 7.05 seconds, using `cargo +stable-x86_64-pc-windows-gnu test --locked`. The final tower navigation correction passes. |
| Formatting, Clippy and build | All pass, including locked all-target Clippy with warnings denied and the native development build. |
| Self-test | Pass: 4,960 authored pieces, 974 colliders and 43 named room volumes. |
| Renderer and fresh screenshots | 26 new 1280×720 PNGs, rebuilt 14-frame GIF, normal/low capture and 120-frame quiet smoke checks pass on Windows, Intel UHD/Vulkan. See the [gallery](docs/screenshots/README.md). |
| Current release package and performance | No new validation recorded; November 21 Linux/Flatpak evidence applies to its earlier candidate. |

The test result supersedes the earlier 257/258 report. Record renderer, ordinary-play, save/relaunch and package evidence separately in the [development roadmap](docs/DEVELOPMENT_ROADMAP.md).

## Priorities

1. **Finish presentation and ordinary-play acceptance.** Automated checks and the refreshed README/GIF/gallery are delivered. Correct the equipment inspection's hidden hand/tool meshes, finish diagnostic object-input isolation, then verify full action sequences, ordinary menus/settings, checkpoint restart and a fresh escape. See the [known capture limits](docs/POLISH_CHECKS.md#visual-review-and-current-limits).
2. **Stabilize content identity.** Replace fixture/window piece-index save IDs with authored IDs and an explicit compatibility policy before reordering the map. Retain single-action E handling, physical reach, optical glass rules and tested navigation clearance.
3. **Finish visual quality and accessibility.** Review a porch/kitchen/bathroom slice in motion, then extend its shape/material/shadow kit. Preserve Fira Sans and the sparse HUD; prioritize sound-cue alternatives, remapping and text/HUD scaling alongside reduced motion.
4. **Improve choices within the existing route.** Make quiet, elevated and noisy approaches readable without bypassing required locks. Stable IDs and route validation precede any fuller world snapshot or one original optional Bellows challenge; the existing ventilation niche is already delivered.
5. **Measure and package the candidate.** Profile normal and low presets with weather, glass, fixtures and audio; complete a fresh escape and checkpoint restart; validate clean Windows and Linux/Flatpak delivery with license notices.

Retail **Act 3**, pre-release **Alpha 4**, and the **Finale** remain separate reference versions. The [research overview](docs/HELLO_NEIGHBOR_RESEARCH.md) records their boundaries. Rideable transport, a general lift, a full player body and commercial fear-room/Finale reconstruction are outside the current delivered scope.

See the [detailed roadmap](docs/DEVELOPMENT_ROADMAP.md) for acceptance checks and the [project plan](docs/PROJECT_PLAN.md) for dependencies and release targets.
