# Objects, equipment, and service grounds

The expanded grounds and interactions are original prototype content. Research references are separated by source/version in [INTERACTIVE_WORLD.md](research/INTERACTIVE_WORLD.md).

| Action | Control and behavior |
| --- | --- |
| Grab | Aim at a reachable loose object and press E. Boxes, bottles, balls and watering cans occupy the hands. |
| Throw | G launches the held object; weight changes its speed and different objects bounce differently. Impacts can attract the Neighbor. |
| Drop | Q releases the object in clear space. A blocked release keeps the object in the hands. |
| Place | Aim down at a nearby floor, tabletop or supported box and press V. The base needs support and a clear path from the hands; a wall, another body or an overhanging edge can prevent placement. |
| Umbrella | Collect the umbrella in the house, then U opens/closes it. The open umbrella limits falling speed to 3 m/s before movement is integrated. Sprint is independent of gliding. |
| Pocket lighter | Collect the lighter near the living-room telephone, then L opens/ignites or closes/extinguishes it. Its flame emits warm light. |
| Front-window glass | With a collected crowbar and free hands, aim at an eligible intact pane within 2.6 m and press B. A closer wall or object blocks the strike. Fast loose-object impacts can also break these panes. |
| Shower | Aim at the upstairs bathroom valve and press E to turn it on/off. Handle motion, spray, droplets, splashes and sound respond to gradual pressure changes. |
| Other fixtures | E operates taps, lamps, TV, phone, drawers, cupboard, books, paintings, kettle, mailbox, bell and signal dial. Moving parts use local hinges or eased translations. |

The umbrella occupies the left hand and the lighter the right. Grabbing a loose object stows both tools and disables gliding. Closed tools remain available when the hands are free. The sparse HUD shows acquired storage and contextual actions; H opens field notes with tool state and the current room/objective.

E uses one ordered interaction pass: core pickups/house gates/machines/ladder, then basement controls, household fixtures and optional secret targets. The pass clears the previous prompt first. A target reserves its prompt while aimed at, including a locked or refused control; later handlers leave it alone. A handled E edge is consumed once, while `UseInput` preserves the original edge for the hand reach animation. Throwing, dropping or placing claims the frame and consumes a simultaneous E press, including a blocked release. B is a separate glass action after this pass.

Intact eligible glass is solid for movement, E reach and sound attenuation, but transmits Neighbor sight through `CollisionWorld::visible`. Only the exact registered pane bounds are omitted from optical occlusion; walls, closed gates and loose objects still block sight. Shattering removes the pane's physical and optical overlay together, emits a loud investigation cue and uses 12 temporary fragments from a fixed 96-shard pool. Shards last 3.5 seconds and have no gameplay collision. Only selected front-window bays are breakable; breaking glass does not remove the surrounding facade, sill or frame, and is optional for progression. This is not a whole-building destruction system or the original game's hot-crowbar puzzle.

The west gate is at approximately **x −19.5, z 8.5**. It leads through the service garden to the potting shed. Continue north to the rear courtyard and nursery greenhouse. The east gate at **x 19.5, z 5** leads to the garage. Its internal stairs reach the roof, and an exterior service stair provides another return route. All these spaces use real collision and navigation connections. Furniture, seed ledgers, wash basins, workbenches, planting aisles and loose props provide landmarks and interactions.

New Game/retry resets tools, objects and fixture controls. Pause and scenes freeze their animation. Reduced motion retains readable control states while reducing secondary movement. [Checkpoint loading](SAVES.md) restores owned tools, their switches and household controls; loose objects return home.

Opening a drawer or cupboard reveals dressing/clues while its furniture body retains collision. The trolley is animated rather than rideable, and the garage/service routes do not provide a working lift. Original procedural models, sounds and score are used; original game assets are not bundled.

Render inspection examples, from the repository root after building:

```powershell
.\app\target\debug\hello-neighbor.exe --view bathroom --showcase --time 9 --screenshot docs/screenshots/bathroom-active.png --quiet
.\app\target\debug\hello-neighbor.exe --view service-garden --time 9 --screenshot docs/screenshots/service-garden.png --quiet
.\app\target\debug\hello-neighbor.exe --view garage --time 9 --screenshot docs/screenshots/garage.png --quiet
.\app\target\debug\hello-neighbor.exe --view courtyard --time 9 --screenshot docs/screenshots/courtyard.png --quiet
.\app\target\debug\hello-neighbor.exe --view glass --time 9 --screenshot docs/screenshots/glass.png --quiet
.\app\target\debug\hello-neighbor.exe --view equipment --showcase --time 21 --screenshot docs/screenshots/equipment.png --quiet
```

Inspection/showcase is diagnostic and never writes player saves. It can stage tools or fixtures for a useful view; normal play still requires collecting equipment and operating controls.

The Equipment preset currently stages ownership/open switches but `--view` also sets overview, whose avatar visibility gate hides the hand/tool rig. The December 3, 2026 capture confirms this known presentation issue: `rendered_hands=0/28` and `rendered_tools=0/66` despite active switches. It demonstrates staged ownership/storage, not a visible-equipment pass; the ordinary gameplay capture does show hands. See the [capture gallery](screenshots/README.md). Capture readiness waits for compiled GPU pipelines, but world time and explicit weather/animations can still advance during warmup; see [ARCHITECTURE.md](ARCHITECTURE.md#verification) for repeatability limits and [POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results.
