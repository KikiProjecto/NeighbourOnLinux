# Underground maintenance labyrinth

**Source review: December 3, 2026.** Windows GNU formatting, Clippy, all 258 tests, the locked build, self-test, normal/low captures and both 120-frame quiet native smoke runs have passed. See [POLISH_CHECKS.md](POLISH_CHECKS.md) and the [capture gallery](screenshots/README.md) for dated evidence and the known Equipment inspection issue. Subjective audio/motion review, a complete manual playthrough, current performance and Linux/Flatpak validation remain unchecked.

The basement now continues beyond the house's crowbar/keycard door. Real stairs descend 4.2 m into a 48.4 × 48.4 m labyrinth: an 11 × 11 layout, with one cell reserved for the staircase and twelve larger 8.8 × 8.8 m chambers. The remaining corridors branch, loop and reconnect. The layout is deterministic, so its signs, map and cable routes agree on every attempt.

## Play sequence

1. Complete the existing colored-key → tower windmill → generator → freezer keycard progression and remove the basement boards with the crowbar.
2. Open the basement door and walk down the stairs. The game continues exploring.
3. Aim at the maintenance board near the foot of the stairs and press **E**. **Tab** then opens/closes a map showing the corridors, your location, breaker positions, key vault and exit. North is at the top.
4. Follow **orange** cable to the boiler room, **teal** to the generator vault, and **purple** to ventilation. Press **E** at each breaker. Any order works. Restored circuits change their indicators, handle poses and chamber lights; ventilation starts the fan.
5. Find the evidence vault. All three circuits release its hinged key-case lid. Press **E** to collect the service key.
6. Take the key to the service exit and press **E** to escape. Interactive play can show the original escape camera vignette before its result menu. **R** retries after escape or capture.

The map is optional. Reading its board also toggles it open; it remains an overlay and does not pause the world. Room numbers and English signs identify landmarks; colored cables provide continuous routes from the entrance to the breakers. **H** shows the current objective and controls. Run with **Shift**, crouch with **Ctrl/C**, interact with **E**, throw a carried object with **G**, drop it with **Q**, place it with **V**, and use **F** for the flashlight.

## Room register

| Number | Chamber | Details and purpose |
| --- | --- | --- |
| 01 | Old boiler room | Pressure vessels, gauges, pipework, maintenance log, orange circuit |
| 02 | Maintenance workshop | Workbench, tools and spare-part shelving |
| 03 | Pump station | Pressure tanks and a shallow decorative basin |
| 04 | Generator vault | Transformers, cooling fins, overhead cable and teal circuit |
| 05 | Abandoned cistern | Tanks and still-water dressing |
| 06 | Cold storage | Tall cabinets, latches and wall vent |
| 07 | Records archive | File shelves, desk and readable progression records |
| 08 | Observation room | Monitor, recording indicators and desk |
| 09 | Ventilation chamber | Ducts, purple circuit, responsive fan and optional quiet-shift pressure-trim niche |
| 10 | Improvised laboratory | Flask bench, spare parts and three-color circuit diagram |
| 11 | Evidence vault | Lockers and powered service-key case |
| 12 | Service exit | Reinforced terminal escape door, handle and emergency lamp |

## Integrated behavior and boundaries

The authored stairs provide a walking route down and back up without a required jump. Floors, soil and ceiling have a matching stair opening. Collision and navigation derive from the authored layout; the neighbor can follow the entrance and navigate underground after hearing or seeing the player. Existing carrying, throwing and flashlight mechanics remain connected. The movement controller now includes a 0.12-second jump buffer, 0.10-second coyote allowance, bounded/finite input handling and render-only crouch eye easing; see [MOVEMENT.md](MOVEMENT.md).

Underground exploration has a separate adaptive score and a drips/ventilation ambience layer. Threat and result music retain priority. Exterior wind and insects attenuate below ground. Room lights respond to circuits; dark distance fog limits distant views. Gameplay simulation, ordinary animation and world time honor pause. Circuit/key/map state resets on retry; checkpoint loading can restore circuits, service key and map knowledge, with the map initially closed.

Opening the basement gate and escaping can trigger short, original skippable camera scenes. They set `Session.in_scene` and pause gameplay while their real-time presentation advances. Reduced motion uses a still camera; diagnostics bypass the scenes. See [SCENES.md](SCENES.md). The first-person player presentation is procedural arms/hands with restrained locomotion and reach/carry poses, not a full-body avatar. It hides during scenes, overview/inspection and terminal outcomes; a first-person screenshot can retain it. It adds no collision.

The UI provides an optional H guide and contextual prompts, owned storage indicators, pause Save Game and validated Load Game. Version **1** checkpoints include underground progression, optional secret state and safe grounded player position; version **1** preferences separately store audio volumes, sensitivity, inverted look and reduced motion. Loose boxes and carried entities are not saved. See [SAVES.md](SAVES.md).

The pressure tanks, pumps, stored water, observation monitor and flasks are environmental dressing. They are not fluid simulations, surveillance systems or additional puzzle controls. The final service-door interaction ends this prototype's run; there is no further playable district behind it. Geometry and props remain original procedural models.

The shared material pass supplies painted 128×128 environmental albedo, normal and packed occlusion/roughness/metallic maps while retaining 32×32 character fabrics. Sculpted render meshes, tangent preparation, exposure and the normal preset's contact shadows/device-guarded SSAO improve presentation without changing authored collision or the three-circuit progression. Underground practical lamps remain approximate unshadowed pools; the extra shadowed practicals are in the bathroom and garage. Original game assets are not bundled. No commercial basement layout, rideable trolley, working lift or full-game completion is claimed.

Basement E controls run after core pickups/gates/machines/ladder and before household/secret targets. A previously reserved prompt prevents a second target from handling the same press, even if the first action is refused. Movement/action/hearing use physical solids; Neighbor sight shares that snapshot but transmits through explicitly registered intact front-window glass. See [INTERACTIONS.md](INTERACTIONS.md) and [ARCHITECTURE.md](ARCHITECTURE.md).

## Optional ventilation niche

The ventilation chamber (`ROOMS[8]`) has a shallow service niche behind the fan housing, with scuffs and an offset grille suggesting its entrance. The existing geometry/navigation leads into this small recess; it is not an additional chamber or a timed fan crossing.

`secrets.rs` adds the original **quiet-shift pressure trim**. E cycles each of three wheels through 0, 1 and 2; raised count marks, an empty ring for zero and a nearby readable card show the target **1 / 2 / 0**. A reset catch clears an unsolved combination. Matching the card lifts the existing hidden service panel; E then reads/collects M. Vale's maintenance record, and its carbon copy remains readable. There is no timer or penalty.

The secret grants no core item or power, does not change the fan, and does not unlock the service exit. It can be ignored throughout the required progression. Its stable dial/discovery/open/collected fields are saved, reset on a fresh attempt and rebound on load; animation/input freeze during pause, scenes and terminal states. See [SECRETS.md](SECRETS.md) for its exact interaction and reset contract.

The **Bellows Archive** described in [hidden-room research](research/HIDDEN_ROOMS_PUZZLES.md#safe-original-mystery-route-proposal-the-bellows-archive) remains a larger proposal: a crawl-through, stairs/ladder/gallery, fan crossing, optional reward and return loop. Those spaces and mechanics are not implemented by this niche. Fear-room/minigame content and commercial-game secrets likewise remain reference/proposed scope.

## Inspection and validation

The Windows GNU suite passed all 258 tests, including authored route and progression fixtures. The commands below describe inspection views; their presence alone does not establish capture review or package behavior. See [POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results.

```sh
./app/target/debug/hello-neighbor --view basement --showcase --screenshot boiler.png --quiet
./app/target/debug/hello-neighbor --view basement-lab --showcase --screenshot lab.png --quiet
./app/target/debug/hello-neighbor --view basement-vault --showcase --screenshot vault.png --quiet
./app/target/debug/hello-neighbor --view basement --showcase --controls --screenshot map.png --quiet
```

Fixtures cover deterministic connectivity and reciprocal passages, underground navigation edges in both directions with the real player controller, standing approaches, descent/ascent, neighbor routes and E/Tab progression with authored collision, pause and retry. Niche clearance, wheel/clue/reset/panel/record behavior, save/load rebinding, E priority and required house/basement progression with the optional secret ignored or collected are also covered. These automated checks do not establish a complete rendered playthrough, visual comfort, performance or current package behavior.
