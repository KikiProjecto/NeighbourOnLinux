# Player presentation reference: first-person HUD, menus, motion, and intensity

**Research date: December 3, 2026**

**Scope:** Release Act 3 and its Finale, compared separately with pre-release Alpha 4; practical presentation patterns for this repository's original Bevy prototype. This is a presentation study, not a map reconstruction or an asset-recreation brief.

## Evidence key and method

- **Official/product** means publisher material, the official product listing, or footage published by tinyBuild. It is strongest for build identity, product description, and what is visibly in the cited footage; a trailer is edited evidence, not a complete feature specification. [1–4]
- **Walkthrough observation** means a named-build route or interaction described by a gameplay guide. Guides are useful for what a player sees and does, but are not developer-authored design documents and may simplify, disagree, or omit optional routes. [5–9]
- **Observed** describes what is directly visible/audible in the cited source. **Inference / recommendation** is a design conclusion for this prototype, not a claim about Hello Neighbor's internal implementation.
- I reviewed the official Alpha 4 gameplay trailer and launch trailer as edited footage, and cross-checked Act 3/Finale and Alpha 4 context against publisher/product material and named walkthroughs. The trailers show particular shots, not every screen or the full play experience. [2–7]

## Keep the versions distinct

**Official/product:** Alpha 4 is a pre-release development build; it is not “Act 4.” tinyBuild's Alpha 4 announcement and subsequent official notes discuss an evolving house, day/night, AI, and early fear-story material. The retail product's story chapters, including Act 3 and the Finale, are a different reference target. Do not combine Alpha 4 routes/secrets and retail finale staging into one canonical layout. [1–3]

**Walkthrough observation:** Act 3 walkthroughs describe a first-person route through an unusually vertical, domestic-but-impossible house, with key gates, ladders/stairs, machinery, object interactions, and optional challenge spaces; the card/generator route and exact crowbar preparation differ between guides. The Finale guide treats the ending as a distinct sequence with larger-scale platforming and set pieces. These guide details support the *kind* of progression and pacing to study, not an exact room plan. [5–9]

**Official-footage observation:** In the sampled Alpha 4 trailer frame near **00:36**, hands/object silhouettes sit at the lower edge against a broad exterior view. In the sampled launch-trailer frame near **00:30**, a small center aiming mark and held object occupy little screen area while the Neighbor advances down a dim hall. These are individual edited shots, not a full HUD specification. They support a low-clutter first-person baseline and a contrast between open exploration and threat; they do not establish that every retail HUD state is identical or that the original has no other inventory/menu screens. [3–4]

## Presentation principles to borrow—without claiming they are source-game rules

### First-person HUD: storage first, guidance only when useful

**Recommendation:** Keep gameplay view to three layers, in order of importance:

1. **Small storage strip:** show only carried/acquired items, with a clear selected/usable state; do not list empty slots, every key state, a permanent objective paragraph, and control instructions together. If a key is progression state rather than a selectable carried object, present it only in the inventory/storage view or a brief pickup confirmation.
2. **Context prompt:** show one short verb/action only while a valid target is in reach and aim; remove it immediately when the target is lost. When carrying something, append only the relevant drop/throw controls.
3. **Transient guidance:** show a compact first-time or changed-state hint near the relevant object/interaction; let it fade, and keep a separate pause/menu field-notes page for the full controls and current objective.

This is an inference from the footage's environmental emphasis and the guides' object-and-route-driven play, not a claim that the original uses this exact HUD structure. [3–9]

**Repo comparison:** `app/src/ui.rs` implements a content-only storage strip: five slots cover acquired gear and the carried prop, empty slots are hidden, and collected keys/service key share the strip. The strip hides when there is no stored content. A contextual prompt and timed notice provide action feedback; `H` opens Field Notes for location, objective, equipment state and controls. These are storage indicators rather than a selectable inventory. Actual clipping, scale and visual hierarchy still need capture/play review. [R1]

**Actionable UI target:** preserve the content-only strip and hidden empty slots; review acquired-item labels, carry/release hints and Field Notes together at the target resolutions. Keep objective/control prose contextual or in the guide, and retain the actionable prompt while a valid target requires it.

### Home, pause, settings, and load flow

**Product/footage boundary:** official product information and edited trailers establish the game/product and first-person presentation, but they are not a reliable exhaustive reference for exact menu labels, save behavior, keyboard focus, or settings contents. Treat the requested familiar launch flow as a prototype usability requirement, not as a documented one-to-one recreation of the source menu. [1–4]

**Recommendation:** cold launch → Home; Home offers **New Game**, **Continue/Load** only when a real save exists (otherwise a clearly disabled/empty state), **Settings**, and **Quit**. Pause must freeze simulation/audio and expose **Continue**, **Settings**, **Main Menu**, and **Quit**. Settings should have a dependable Back path and preserve the return screen. Require a deliberate confirmation before destructive actions such as replacing a save. Support mouse and keyboard/controller focus; show the initial focus and keep focus order aligned with the visual order.

**Repo comparison:** `ui.rs` selects Home for normal launches; diagnostic/capture modes bypass it. Home provides New Game, Load Game, Settings and Quit; pause also exposes Continue, Save Game and Main Menu. `save.rs` supplies versioned local checkpoints and independent preferences; Load is disabled with an explicit no-save label when no valid save exists. Settings include independent music/ambience/effects levels in 25% increments, mouse sensitivity, invert Y and reduced motion. Arrow/Enter navigation, visible focus, settings return and menu scrolling are implemented. Controller navigation and end-to-end usability still need work/review. The menu camera supplies the orbital backdrop. [R1, R3, R11]

### Type, legibility, and accessibility

**Repo comparison:** UI text is assigned a bundled Fira Sans Medium font, a proportional sans-serif rather than a monospaced face. Responsive layout and scrollable menus/Field Notes are implemented; small storage and guide text still need legibility checks at actual display scaling. A user text-scale setting is not present. [R1]

**Recommendation:** retain the non-monospace family, use a more distinctive display face only for large titles, and keep a highly legible proportional body face for controls/prompts. Validate the existing look sensitivity, independent volumes and reduced motion; add user-scalable text and captions or a visual sound-cue channel for essential threat/gameplay sounds. Scene text already exists but is not a general sound-caption system. Maintain text/background contrast and do not encode state only by color. Use WCAG contrast and target-size criteria as a measurable baseline for UI text/buttons, while testing the actual game UI at common window sizes and scaling settings. WCAG is a web-content standard used here as a design benchmark, not a claim of game certification. [10–12, R1, R10]

**Acceptance checks:** at 1280×720 and 960×540, no control/prompt is clipped; text scaling does not overlap menu controls; keyboard/controller users can see and move focus; all interactive targets have a visible focus/hover/pressed state; color-only information has text/icon shape support; reduced-motion disables nonessential camera/overlay animation without hiding a cue.

### Character motion: readable intent across the full silhouette

**Official-footage observation:** selected Alpha 4/launch shots show a first-person player hand/object against a moving world and the Neighbor as a readable threat in the scene. The trailers are edited and do not provide a full animation breakdown or guarantee particular eye/head rigs. [3–4]

**Walkthrough observation:** guides repeatedly rely on noticing the Neighbor, hearing/avoiding him, and completing object-driven routes under threat; the footage and guide context make the Neighbor's approach/attention a gameplay-readable event, not merely decorative movement. [4–9]

**Repo comparison:** `app/src/character.rs` builds an articulated procedural Neighbor with head, torso, arms, legs, eyelids and fixed eye geometry. Animation includes idle breathing, head/torso look and investigation lead, listening scan, movement-distance gait, chase lean/arm swing, periodic eyelid blink and a caught pose. The eyes themselves do not independently track; the head/torso do. It freezes during pause/results and resets on retry. `avatar.rs` supplies camera-parented sleeves and articulated hands, while `equipment.rs` attaches and animates the original lighter/umbrella. Their presence and automated coverage do not establish convincing grip, reach or silhouette in motion. [R2, R8, R9]

**Actionable animation target:** preserve the existing state poses and hand/equipment rigs; refine foot contact, stop/listen readability, grip and reach before adding motion. Small independent gaze shifts remain an optional extension if the eye geometry supports them. Avoid high-frequency idle noise that undermines stealth readability. Keep investigation vs chase distinguishable through head lead, torso lean, stride and arm tension; make captured/result pose intentional and stable.

**Verification:** compare normalized joint transforms and a few fixed-camera images for idle, patrol, listen, investigate, chase, catch, pause, and retry; assert all values remain finite; confirm pause/result freezes transforms and retry returns to a neutral pose. Include an eye-gaze test only after a separate eye joint/control is added.

### Camera, cutscene beats, and audio

**Footage observation:** the official launch trailer's edits contrast held-object first-person exploration with an advancing Neighbor; this is an observable *editing/pacing* choice, not evidence of how the full game camera is scripted. [4]

**Inference / recommendation:** create intensity from clear, short beats rather than a constant camera shake: (a) quiet establishing view, (b) one readable alert cue, (c) a brief camera/visual emphasis as the threat becomes relevant, (d) player retains control during pursuit, and (e) a short capture/escape/result beat. Keep camera motion optional/reduced and never obscure aim, route or interaction. Review the existing authored vignettes as an explicitly skippable layer alongside restrained lighting/audio emphasis.

**Repo comparison:** `app/src/game.rs` supplies the menu and first-person camera foundations. `scenes.rs` adds original skippable intro, basement, escape and storm vignettes with scene text, reduced-motion behavior and control handoff; these do not reproduce the commercial Finale. `effects.rs` adds a reusable short edge overlay on alert/caught/win cues and clears it on pause/retry. `audio.rs` supplies synthesized interaction cues, distance/occlusion-aware Neighbor steps, environmental loops and independent effects/ambience levels; `music.rs` supplies state-dependent themes. Their timing, listening balance and resumed control still require human review. [R3–R6, R10]

**Acceptance checks:** alert/capture/escape beats each trigger once from the matching event; no repeated flash/strobe; effect is absent during pause and reliably resets on retry; cue remains perceivable when music is muted; subtitle/visual indicator communicates essential cue meaning when sound is unavailable; camera can be disabled/reduced; all beats retain player orientation/controls unless a clearly signaled, skippable result transition begins.

## Presentation acceptance and remaining backlog

**Verification snapshot, December 3, 2026:** the combined Windows GNU Rust format/Clippy/build checks, **258/258 tests (7.05 s)** and self-test pass. The fresh 25 normal-quality 1280×720 captures and 120-frame quiet smoke pass with exit 0 on Intel UHD / Vulkan, driver 101.7040; low-preset storm capture and 120-frame quiet smoke also passed. These automated results leave human visual/motion review, listening, current performance and Linux/Flatpak verification open. Retain final evidence in [POLISH_CHECKS.md](../POLISH_CHECKS.md) and capture provenance in the [screenshot gallery and manifest](../screenshots/README.md).

| Phase | Work | Test / exit criteria |
|---|---|---|
| **P0 — review the live HUD** | Validate the implemented content-only strip, hidden empty slots, contextual carry/release prompt, timed notices and H Field Notes. Keep the bundled proportional Fira Sans face. | Retain automated storage/prompt/notice/guide coverage. Human review at 1280×720 and 960×540 still needs to establish that the world remains dominant and no text clips. |
| **P1 — complete menu/accessibility behavior** | Validate implemented Home/pause/settings/save/load, empty-save feedback, keyboard focus, saved preferences, reduced motion and look sensitivity. Controller navigation, text scaling and semantic sound captions remain additions. | Retain screen-transition/input coverage; review normal launch, diagnostic bypass, New Game, pause/resume, settings return, empty Load, save/relaunch, Home, results and retry. Input-only navigation reaches every action; accessibility options affect rendering/behavior. |
| **P2 — character readability pass** | Refine existing Neighbor poses and first-person hand/equipment contact. Independent eye tracking remains a separate scoped extension. | Deterministic poses and human motion review distinguish patrol/listen/investigate/chase/caught; verify finite transforms, pause freeze, retry reset and hand contact without changing gameplay state. |
| **P3 — authored intensity/audio pass** | Review existing SoundCue-driven overlay/audio/music and skippable scene vignettes together. Add captions or visual alternatives for critical cues. | Manual playthrough and event tests verify cue ordering, no duplicate beats, pause/retry cleanup, muted-music intelligibility, reduced-motion behavior and skippable/non-blocking results. |

**Integration rule:** preserve the implemented HUD/menu state rules while refining camera, character and equipment presentation. Keep display-only state separate from AI/puzzle state; all overlays must clean up on pause, retry, load and screen transitions.

## Sources

### Official/product and footage

1. [Hello Neighbor — Steam product page](https://store.steampowered.com/app/521890/Hello_Neighbor/)
2. [Hello Neighbor Alpha 4 Out Today — tinyBuild, May 4, 2017](https://www.tinybuild.com/single-post/2017/05/04/Hello-Neighbor-Alpha-4-Out-Today)
3. [Hello Neighbor Alpha 4 Gameplay Trailer 4K — tinyBuild Games, sampled near 00:36](https://www.youtube.com/watch?v=NTVmSLbcVxM&t=36s)
4. [Hello Neighbor Launch Trailer — tinyBuild Games, sampled near 00:30](https://www.youtube.com/watch?v=uXq6_0wUxi0&t=29s)
5. [Hello Neighbor official Steam news / Alpha 4 development notes](https://store.steampowered.com/news/posts/?appids=521890&enddate=1508866580)

### Gameplay guides (walkthrough evidence, not official blueprints)

6. [Hello Neighbor Act 3 Complete Walkthrough — GameSkinny, December 2017](https://www.gameskinny.com/tips/hello-neighbor-act-3-complete-walkthrough/)
7. [Hello Neighbor: Complete Alpha 4 Guide — GameSkinny, May 9, 2017](https://www.gameskinny.com/tips/hello-neighbor-complete-alpha-4-guide/)
8. [Act 3 walkthrough — Gamepressure](https://www.gamepressure.com/hello-neighbor/act-3/zea742)
9. [Act 3: How to get the basement access card? — Gamepressure](https://www.gamepressure.com/hello-neighbor/act-3-how-to-get-the-basement-access-card/z1a745); [Finale walkthrough — Gamepressure](https://www.gamepressure.com/hello-neighbor/finale/z2a746)

### Accessibility design benchmarks

10. [W3C WCAG 2.2: Contrast (Minimum)](https://www.w3.org/TR/WCAG22/#contrast-minimum)
11. [W3C WCAG 2.2: Target Size (Minimum)](https://www.w3.org/TR/WCAG22/#target-size-minimum)
12. [W3C WCAG 2.2: Animation from Interactions](https://www.w3.org/TR/WCAG22/#animation-from-interactions)

### Repository comparison (primary implementation evidence)

- R1 · [HUD, menu flow, fonts, and interaction prompts](../../app/src/ui.rs)
- R2 · [Procedural Neighbor rig and animation](../../app/src/character.rs)
- R3 · [Player camera and session presentation state](../../app/src/game.rs)
- R4 · [Suspense overlay and visual beat cleanup](../../app/src/effects.rs)
- R5 · [Sound cues, ambience, and effects-volume mixing](../../app/src/audio.rs)
- R6 · [State-driven adaptive music](../../app/src/music.rs)
- R7 · [Current product scope and controls](../../README.md)
- R8 · [First-person sleeves and articulated hands](../../app/src/avatar.rs)
- R9 · [Held equipment and hand attachments](../../app/src/equipment.rs)
- R10 · [Skippable scenes and control handoff](../../app/src/scenes.rs)
- R11 · [Versioned checkpoints and independent preferences](../../app/src/save.rs)

## Link and scope audit

- Research reviewed and dated **December 3, 2026**.
- 12 numbered external source entries are defined; the keycard and Finale pages share one entry, for 13 external URLs total. Eleven local implementation/scope references are listed above, with separate polish and screenshot-evidence links.
- Local implementation links resolve. The recorded HTTP HEAD audit returned 200 for 11 external URLs; the two GameSkinny guide URLs returned 403 to automated requests, although their pages are indexed and their source metadata/content were available in search. They are retained as contemporaneous walkthrough references, not treated as official documentation. The implementation-status refresh adds no external research.
- External sources are categorized by provenance; publisher/product material is not used to certify exact walkthrough routes, and walkthroughs are not presented as official maps.
- Remaining backlog entries are recommendations and exit criteria; implemented foundations and passing automated checks are identified separately from human acceptance.
