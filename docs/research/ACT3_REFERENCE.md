# Hello Neighbor — retail Act 3 reference

**Checked: December 3, 2026.** Implementation-oriented reference for the **2017 retail Act 3**, not an authoritative measured floor plan. Act 3 walkthroughs support room routes and puzzle behavior; Steam/tinyBuild provide product/build context; fan-wiki claims remain tentative.

## Evidence key and scope

- **Official/product** — publisher/developer product or build statements. High confidence for broad product/build identity, not a level blueprint.
- **Retail walkthrough observation** — route or interaction described for the released game. Useful but may vary by route, patch, controls, or interpretation.
- **Community claim** — fan-maintained room/build history or terminology; verify against the named retail build.
- **Prototype implication** — design recommendation, not a claim about the original implementation.

Steam identifies the retail game as a stealth-horror sandbox about entering the Neighbor's house to discover what is in the basement; its product copy highlights AI that reacts to player habits and environmental interaction. Steam lists release as **December 8, 2017**. tinyBuild's **May 4, 2017** Alpha 4 announcement calls that development build's house and AI “close-to-final”; it does not establish Alpha 4 as the same map or puzzle state as retail Act 3. [Steam][steam] · [tinyBuild Alpha 4 announcement][alpha4]

## 1. Visual and environmental grammar

### Domestic normality versus impossible construction

**Retail walkthrough observation:** Act 3 combines familiar house rooms (entry halls, stairs, couch/living area, child's room, bathroom, kitchen/freezer, television room) with implausible vertical circulation. GameSkinny calls it a “Dr. Seuss/Willy Wonka-style” roller-coaster house; its route passes ladder runs, stairs, ramps, elevated track, roof trees, pipes and a suspended small structure. This is a guide author's visual shorthand, not an official art-direction statement or measured silhouette. Gamepressure independently records track traversal, umbrella jumps, room puzzles, a grocery challenge and a basement-card route. [GameSkinny, retail Act 3, Dec. 20, 2017][gs-act3] · [Gamepressure, retail Act 3, updated May 7, 2020][gp-act3] · [Gamepressure, basement card, updated May 7, 2020][gp-card]

**Practical read:** recognizable domestic landmarks (doorways, stairs, couch, child-room dresser, shower, freezer) anchor navigation, while holes, ladders, track, pipes and improbable jumps make the circulation surprising. This supports domestic rooms as orientation anchors connected by unsettling vertical/mechanical links; it does **not** establish exact room adjacency or floor count.

### Colors, surfaces, and light — documented limits

The 2017 guide names local colors/shapes usable as wayfinding cues: red switches/stairs and red-hot crowbar, candy-cane-striped “No Guns” entrance, green room/key route, blue child's room, yellow key/lever, and silver pipe. It also identifies wooden railing, metal bars/fences, breaker boxes, cardboard boxes, paintings, household furniture and nailed boards. These are guide-described details, not proof of a comprehensive palette or universal color-key system. [GameSkinny Act 3][gs-act3] · [Gamepressure Act 3][gp-act3]

**Lighting is not documented sufficiently in the text sources to prescribe a palette.** Exact room colors, finishes, light temperature, fog, exposure, shadows, or retail day/night behavior are unverified. Do not transfer Alpha 4's reported day/night feature into retail Act 3. For blockout, use contrasting domestic/industrial shapes and a few high-salience control colors; verify color grading, materials and lighting against retail footage/screenshots before matching them. [tinyBuild Alpha 4 announcement][alpha4] · [GameSkinny Act 3][gs-act3]

## 2. Traversal graph concepts

Model the level as **landmark nodes with typed edges**, not a floor-by-floor schematic. The retail guide describes exterior access to a throw-operated grate switch; an interior door leading to ladder runs and a landing; stairs/ramps and gated upper halls; openings through floor/wall into a track-control room; a trolley on elevated rail; and roof/tree/pipe jumps toward a suspended shack. Gamepressure independently describes a ladder to a high floor, track access, a hole into the control room and starting the train with lever/button. [GameSkinny Act 3][gs-act3] · [Gamepressure Act 3][gp-act3]

| Edge | Documented use | Prototype distinction |
| --- | --- | --- |
| **Stairs / ramps** | Red stairs descend from track approach; interior stairs and a painting-revealed ramp reach upper areas. | Predictable walkable connectors; use landings as orientation points. |
| **Ladders / shaft** | Long ladder sequences provide high access. The fan wiki calls the retail “elevator” a ladder shaft and says Act 3 has three shorter ladders versus one long Alpha 4 ladder. | Implement as climbing, not a lift, unless footage verifies otherwise. Count/shaft attribution remains community-sourced. |
| **Jumps / holes / umbrella** | Floor/wall openings drop or launch the player between spaces; umbrella slows descent and helps long jumps. | Special traversal links with a visible landing/recovery affordance, not ordinary doors. |
| **Trolley / rail** | Control-room lever and button start the trolley; it moves on elevated track. A route waits for, boards and stops it; guide warns about timing/collision and reports glitches. | A **moving hazard/rideable rail vehicle**, not a lift or ladder. Use predictable states, approach cues, safe waiting points, boarding and stopping interactions; do not reproduce reported glitches. |
| **Doors / gates / bars** | Ordinary and locked doors, switch-opened gate, metal fencing and card reader constrain routes; some barriers can be jumped around. | Distinguish progression locks from optional shortcuts and parkour barriers. |

The trolley is distinct from the shaft. Guides use “roller coaster,” “train,” “tram,” and “trolley” loosely; reserve *trolley* for the rail vehicle and *shaft ladder* for vertical climbing. The community wiki says the retail shaft has no car, but footage should confirm this fan-maintained claim. [GameSkinny Act 3][gs-act3] · [Gamepressure Act 3][gp-act3] · [Hello Neighbor Wiki, Elevator][wiki-elevator]

### Dependency graph (not a floor plan)

```text
throwable through exterior grate → ladder/track access → track control → trolley/roof route → roof machinery + suspended-shack challenge
bars + thrown shoe → red key → tiny-scale/toaster challenge
child-room object arrangement → device guarding green key disabled → green key → green-keyed fear challenge
couch-side lever → additional fear challenge ─┐
fear challenges and/or freezer power-off (guides differ) → basement card ─┤
cooled crowbar → remove basement boards ────────────────────────────────┤
keycard → electronic basement reader → basement route / transition onward
```

This summarizes **reported dependencies**, not a single order or shared power system. See the table and uncertainty log. [GameSkinny Act 3][gs-act3] · [Gamepressure card guide][gp-card]

## 3. Gates and puzzle dependencies

“Required” means required by the cited route/gate, not proof no alternate route exists.

| Gate / interaction | Prerequisite and action | Result | Status / confidence |
| --- | --- | --- | --- |
| Exterior grate | Stack boxes; throw a small object through opening at visible switch. | Opens interior door to ladder route. | **Required in GameSkinny route**; only entrance not established. Medium. [GS][gs-act3] |
| Track start | Reach control room through track/floor opening; operate lever and red button. | Starts trolley on elevated rail. | **Required for trolley route** in both guides; global necessity unproven. Medium. [GS][gs-act3] · [GP][gp-act3] |
| Upper hall gate | Jump via railing/lamp around barrier, or use wall switch from far side. | Switch opens gate for reuse; guide notes Neighbor can patrol there too. | Switch **optional** for first crossing; jump bypass documented. Medium. [GS][gs-act3] |
| Painting/ramp | Reach high apple painting with boxes and rotate it. | Opens/reveals a ramp behind gate toward higher rooms. | Route-enabling; universal requirement unproven. Medium. [GS][gs-act3] |
| Red-key case | Throw shoe or other small item through bars to hold lever open; retrieve key. | Red key opens suspended structure door into tiny-scale challenge. | Part of guide completion route; shoe is a particular solution. Medium. [GS][gs-act3] |
| Tiny-scale challenge | Enter red-keyed room; climb shelves, use cups/boards as ramps, reach toaster. | Toaster launches player out/up. | Guide-route challenge; no proof it is the only completion path. Medium. [GS][gs-act3] |
| Optional side key | Open fence in magnet area; take key from box if desired. | Opens another exploration area. | Explicitly **not required to complete act** per guide. Medium. [GS][gs-act3] |
| Green-key device | Gather guitar, flashlight, hat, pillow, skateboard; match pictured child-room arrangement; follow cable to generator/button. | A device blocking green key is disabled; another route reaches green key. | Required for documented green-key route. Relationship to card-freezer generator unresolved. Medium for sequence, low for system identity. [GS][gs-act3] |
| Green-key challenge | Use green key on its door and complete fear segment. | Returns player to house route. | Required in GameSkinny's stated route; exact objective not detailed. Medium. [GS][gs-act3] |
| Couch-side challenge | Pull red lever behind blue couch; enter opened door and complete fear segment. | Adds challenge before GameSkinny's freezer-card step. | Required in that route; universal dependency unproven. Medium. [GS][gs-act3] |
| Freezer card / power | GameSkinny: card available after fear rooms. Gamepressure: room arrangement opens generator cage; switch generator off; wait for card to thaw. | Basement keycard recovered. | Guides differ; do not merge into one universal state machine without footage. Medium per source, low for universal rule. [GS][gs-act3] · [GP][gp-card] |
| Hot crowbar | GameSkinny: free hot crowbar, retrieve with magnet, cool under shower. Gamepressure: it cools after a while. | Usable crowbar. | Crowbar required for boards; **magnet/shower not established as universal**. Medium. [GS][gs-act3] · [GP][gp-act3] |
| Boards + card reader | Use cooled crowbar to remove nails/boards, then keycard on electronic lock. | Opens separate basement entrance. | **Two distinct barriers; both required** in guides. Medium-high agreement. [GS][gs-act3] · [GP][gp-card] |
| Basement onward | Guide describes Act-1-like passage, pipe/fence traversal, Exit corridor and white door. | Transition to next/final location. | Walkthrough observation; do not merge Finale arena into Act 3 house. Medium. [GP][gp-card] · [GP Finale][gp-finale] |

## 4. Space catalogue and environmental storytelling

These are **room/landmark categories**, not an adjacency chart. Interpretation is limited to visible props and actions reported in the guides.

| Space | Documented features | Implementation value / environmental read |
| --- | --- | --- |
| **Backyard/exterior access** | Open grate, barely visible red switch; boxes used to reach and throw through it. | Demonstrates looking through gaps and repurposing clutter without a tutorial wall. [GS][gs-act3] |
| **Entry/circulation halls** | Cluttered hallway, doors, stairs, ladder entrance, wood railing, upper gate, paintings and high ramp. | Local domestic navigation is readable; vertical links reveal impossible scale. Give landings clear sightlines. [GS][gs-act3] |
| **Upper warning/barrier rooms** | Candy-cane-striped “No Guns” entrance; shelves, bars, boxed lever, shoe and red-key case. | Staged threshold with a readable sign and everyday-object throw puzzle. [GS][gs-act3] |
| **Couch / broken-wall / magnet room** | Lower room has umbrella; square hole beside couch drops to strange room, half-open wall, magnet on bookcase; couch-side red lever opens challenge. | Furniture and wall discontinuity serve as route landmarks; hidden tool rewards inspection. [GS][gs-act3] |
| **Crowbar / breaker room** | Chair blocks door; breaker exposes red-hot crowbar that falls when grabbed. | Heat/glow and failed pickup communicate tool state. [GS][gs-act3] |
| **Bathroom** | Shower cools glowing crowbar in GameSkinny route. | Household fixture doubles as tool-processing station; method is route-dependent. [GS][gs-act3] |
| **TV-monitor / large-chair room** | Large chair, screens, drawer below TVs; drawer click; floor door drops to ground level. | Small audio confirmation pairs with vertical shortcut; screen contents need footage verification. [GS][gs-act3] |
| **Child's room / set-dressing puzzle** | Blue room; match guitar, flashlight, hat, pillow and skateboard to wall picture; cable leads toward window/exterior generator button. | Before/after room arrangement is both clue and task. [GS][gs-act3] |
| **Kitchen/freezer** | Freezer holds crowbar/card in guide-specific routes; card may be frozen/thawing. | Household appliance becomes progression container; verify actual frost/thaw presentation before copying. [GS][gs-act3] · [GP][gp-card] |
| **Track control / rail** | Lever/red button start trolley; route has holes, track sections, side room for boarding, stop lever and exposed pipe. | Mechanical infrastructure is threaded through the house; repeated passes build anticipation. [GS][gs-act3] · [GP][gp-act3] |
| **Roof route** | Trees grow on roof; breaker-like hatch exposes gears that can be jammed with an object; pipe leads toward suspended structure. | Unexpected roof obstacle course/mechanical overlook; don't generalize this one interaction beyond the guide. [GS][gs-act3] |
| **Suspended shack / tiny-scale room** | Small building hangs by boards; umbrella landing and access hole; red-keyed interior shrinks player; shelves/cups/boards form climb route to toaster. | Distance landmark → top entry → scale change → prop-built traversal → launch exit. [GS][gs-act3] |
| **Grocery challenge** | Gamepressure describes cart with five requested products, shelves alongside track, dummy interference, crouching to avoid attention, Exit sign. | Objective minigame interrupts house navigation. Here “trolley” means shopping cart, not rail vehicle. [GP][gp-act3] |
| **Generator cage / freezer-card route** | Gamepressure: generator behind cage; umbrella jump into nearby room; match objects to “before” painting to open cage; power off so card thaws. | Links a domestic arrangement puzzle to industrial power. Connection to green-key device remains unclear. [GP][gp-card] |
| **Basement threshold/corridor** | Separate boards and card reader; after entry guide describes Act-1-like corridor, pipe, fence, Exit door and white door onward. | Shift to enclosed corridor language; source does not establish full basement floor plan. [GS][gs-act3] · [GP][gp-card] |

Do **not** treat “School,” “Darkness,” a fixed total of fear rooms, room adjacency, out-of-bounds chambers, easter eggs, or lore readings as confirmed here based only on a wiki or file name. Community catalogs are footage leads, not canonical design data. [Community Act 3 index][wiki-act3] · [Community rooms index][wiki-rooms]

## 5. Animation, staging, and audio moments

Walkthroughs are not animation/audio breakdowns. These are **reported staging beats**; exact timing, character rigs, sound design and camera moves need footage:

1. **Small-object chain:** throw through grate/bars → lever/switch changes → door/gate/key case responds. A short switch movement plus visible consequence will make causality readable. [GS][gs-act3]
2. **Track activation/hazard:** operate lever/button → trolley starts → vehicle crosses repeatedly → player waits/dodges/boards → stop lever near track transition. GameSkinny reports glitches in this specific ride route; emulate intended staging, not physics launches. [GS][gs-act3] · [GP][gp-act3]
3. **Umbrella descent:** open umbrella in fall to slow and steer toward roof/pipe/shack landing. The movement itself can carry suspense without a cutscene. [GS][gs-act3]
4. **Thermal tool change:** crowbar glows hot and drops; shower cooling or elapsed time later permits pickup. Exact cooling implementation is disputed between guides. [GS][gs-act3] · [GP][gp-act3]
5. **Room-dressing confirmation:** place props to match picture; GameSkinny reports an audio confirmation followed by a route to generator control. Use a subtle cue plus a visible downstream state change. [GS][gs-act3]
6. **Small audio cues:** TV-room drawer produces a click; correct child-room arrangement produces a sound. These are particular guide-reported cues, not a complete soundscape. [GS][gs-act3]
7. **Scale-change challenge:** player shrinks, climbs shelves, makes ramps from cups/boards, then toaster launches them out. Stage reveal → traversal escalation → unmistakable exit impulse. [GS][gs-act3]
8. **Adaptive pursuit:** Steam product copy says Neighbor AI learns player habits and counters them. This is whole-game framing, not an Act 3-specific scripted animation. Don't let patrol reactions silently alter puzzle dependencies. [Steam][steam]

Sources do **not** provide reliable footstep/material mapping, light transitions, music cues, Neighbor voice lines, facial/body animation details, exact trolley audio, or cutscene-camera choreography. Verify those in retail footage before a fidelity pass.

## 6. Uncertainty and version-confusion log

| Question / trap | Evidence and safe handling |
| --- | --- |
| **Alpha 4 vs retail Act 3** | Alpha 4 is pre-release, not “Act Four.” tinyBuild describes its house/AI as close-to-final. GameSkinny compares retail's roller coaster house to Alpha, but shared motifs do not prove identical keys, layout or behavior. Keep build labels attached. [tinyBuild][alpha4] · [GS retail][gs-act3] · [GS Alpha 4][gs-alpha4] |
| **Elevator vs shaft** | Community wiki says Alpha 4 through retail had no car and describes ladder access; it claims three shorter retail ladders vs one long Alpha 4 ladder. Retail guides observe ladder sequences but do not independently measure shaft. Treat “elevator” as a label, not proof of working lift; verify entrance/count/AI climbing in footage. [Wiki elevator][wiki-elevator] · [GS Act 3][gs-act3] |
| **Crowbar cooling** | GameSkinny (Dec. 2017): magnet then shower. Gamepressure (May 2020): wait for it to cool. Usable crowbar is the shared gate requirement; retrieval/cooling route is not. [GS][gs-act3] · [GP][gp-act3] |
| **Card prerequisite / generator identity** | GameSkinny: fear rooms before card appears. Gamepressure: open caged generator, switch it off, wait for card to thaw. GameSkinny also describes a child-room generator/device for green-key access. Don't assume same system or universal chain. [GS][gs-act3] · [GP][gp-card] |
| **Optional vs mandatory** | Guide explicitly permits jumping around one gate and says a side key isn't required. A walkthrough shows one route, not every viable route. Treat key/crowbar/card barriers as progression; parkour/side key remains optional absent footage. [GS][gs-act3] |
| **Trolley terminology** | Rail vehicle is called train/tram/trolley/roller coaster; grocery challenge has a shopping cart. Use distinct classes and names. [GS][gs-act3] · [GP][gp-act3] |
| **Basement vs Finale** | Gamepressure has separate basement-card and Finale guide chapters. Don't merge finale arena into house map. [GP card][gp-card] · [GP Finale][gp-finale] |
| **Colors/light/secrets/full plan** | Text sources name selected colors/objects, not complete palette, lighting or measured graph. Wiki can mix builds/cut material. Verify visual claims in footage from target retail version/platform. [GS][gs-act3] · [Wiki Act 3][wiki-act3] · [Wiki rooms][wiki-rooms] |

### Facts requiring footage verification before fidelity claims

- Exterior silhouette, floor count/dimensions, window/roof placement, and room-to-room adjacency.
- Retail “elevator” shaft entrance, ladder count/segments and Neighbor climbing behavior.
- Track loop topology, trolley speed/path, boarding/stopping timing, collision rules and control persistence.
- Whether one generator serves green-key access and freezer-card thaw; exact card availability condition.
- Whether magnet/shower are optional, and accepted crowbar cooling method in the chosen build.
- Exact colors/materials/lighting, day/night, UI prompts, camera choreography, character animation, music/SFX and dummy behavior.
- All hidden rooms, easter eggs, out-of-bounds discoveries and lore meanings; none are asserted as requirements here.

## 7. Source matrix

Confidence applies to the listed claim, not the source generally.

| Source | Author/date | Build coverage | Confidence / use |
| --- | --- | --- | --- |
| [Hello Neighbor on Steam][steam] | Steam product listing; checked Dec. 3, 2026; release date listed Dec. 8, 2017. | Retail identity and broad feature framing. | **High** for publisher/developer, date, premise and product copy; **not** room details. |
| [Hello Neighbor Alpha 4 Out Today][alpha4] | tinyBuild / Alex Nichiporchik, May 4, 2017. | Alpha 4 pre-release. | **High** for date/build framing and publisher's close-to-final statement; **low** for retail-map inference. |
| [Act 3 Complete Walkthrough][gs-act3] | Ty Arthur, GameSkinny, Dec. 20, 2017. | Contemporary retail Act 3. | **Medium** for described route, props and mechanics; not canonical map; notes glitchy behavior. |
| [Act 3][gp-act3] / [basement access card][gp-card] | Gamepressure guide; last update May 7, 2020; individual author not shown on retrieved pages. | Retail Act 3, supermarket, train controls, card/basement. | **Medium** for guide's steps; useful independent comparison, does not resolve conflict with S3. |
| [Finale walkthrough][gp-finale] | Gamepressure guide; last update May 7, 2020; author not shown. | Separate Finale chapter. | **Medium** to maintain scope boundary; not an Act 3 blueprint. |
| [Wiki: Elevator][wiki-elevator], [Act 3][wiki-act3], [Rooms][wiki-rooms] | Community-maintained; Elevator reports last edit Apr. 6, 2024; other page dates not verified; accessed Dec. 3, 2026. | Mixed build history and room cataloguing. | **Low/tentative** for shaft history, labels, adjacency, secrets or cut content; use as footage checklist. |
| [Complete Alpha 4 Guide][gs-alpha4] | Ty Arthur, GameSkinny, May 10, 2017. | Alpha 4 development build. | **Medium** for that route; **not transferable** to retail Act 3 without corroboration. |

## Prioritized adaptation checklist

1. Build a **typed traversal graph**, not a room-for-room copy: domestic anchors, stairs/ladders, jump/fall links, gates, track control, trolley, roof and basement threshold.
2. Make **puzzle causality visible**: throw → switch → lock/door response; picture match → confirmation → downstream state; keep boards separate from card reader.
3. Prototype a **deterministic trolley hazard/ride** with approach cues, safe wait points, board/stop states and no physics-launch bugs.
4. Keep **disputed dependencies configurable**—card availability and crowbar cooling—until footage resolves them; preserve side-key/parkour optionality.
5. Use domestic props as affordances (boxes, pictures, couch, shower, dresser objects, freezer) and mechanical intrusions (bars, breaker, cable, rail, gear hatch), without asserting exact original room positions.
6. Add animation/audio only for verified beats: switch, drawer click, placement success, trolley, hot/cool tool and scale-change/toaster launch. The guides confirm a few cues, not full soundscape or body motion.
7. Conduct a **footage pass before fidelity work**; record build/platform and timestamps for silhouette, palette, shaft, trolley, room adjacency, AI behavior and secrets.

## Sources

[steam]: https://store.steampowered.com/app/521890/Hello_Neighbor/
[alpha4]: https://www.tinybuild.com/single-post/2017/05/04/Hello-Neighbor-Alpha-4-Out-Today
[gs-act3]: https://www.gameskinny.com/tips/hello-neighbor-act-3-complete-walkthrough/
[gs-alpha4]: https://www.gameskinny.com/tips/hello-neighbor-complete-alpha-4-guide/
[gp-act3]: https://www.gamepressure.com/hello-neighbor/act-3/zea742
[gp-card]: https://www.gamepressure.com/hello-neighbor/act-3-how-to-get-the-basement-access-card/z1a745
[gp-finale]: https://www.gamepressure.com/hello-neighbor/finale/z2a746
[wiki-elevator]: https://helloneighbor.wiki.gg/wiki/Elevator
[wiki-act3]: https://helloneighbor.wiki.gg/wiki/Act_3_%28Hello_Neighbor%29
[wiki-rooms]: https://helloneighbor.wiki.gg/wiki/Rooms
