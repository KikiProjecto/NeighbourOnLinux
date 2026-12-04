# Weather and environmental sound

The original procedural weather in `app/src/weather.rs` changes clouds, rain,
wind, a distant funnel and occasional lightning together. It shares the game
clock's pause/scene/result policy; the weather cycle itself is independent of
the two-minute day. This is prototype weather, without structural destruction,
flooding or a tornado damage system. Its geometry, sounds and compositions are
original procedural content; original game assets are not bundled.

The default cycle lasts 300 seconds of simulation time. Strengths ease between
these authored stages, then return to clear:

| Cycle time | Conditions |
| --- | --- |
| 0–30 seconds | Clear |
| 30–66 seconds | Clouds gather and wind rises |
| 66–104 seconds | Rain develops |
| 104–140 seconds | Rain becomes a storm |
| 140–176 seconds | The distant funnel forms |
| 176–208 seconds | Strongest weather |
| 208–228 seconds | Funnel dissipates while rain and wind ease |
| 228–262 seconds | Rain fades out |
| 262–288 seconds | Clouds clear |
| 288–300 seconds | Clear |

Cloud cover reduces the sky/key-light contribution. Shelter uses current solid
bounds plus the actual rotated decorative roof boxes, including the porch.
Rain columns start above the highest exposed support and hide beneath a roof;
an indoor floor is never treated as an exposed rain surface. Wind consumers
use a vertical ray through physical solids before applying bounded drift to the
player and loose objects; that check does not include decorative rotated roofs.
The open umbrella retains its collision-aware descent limit. The day defaults to
**120 seconds** (`WorldClock`); changing `--day-length` does not rescale the
**300-second** weather cycle (`WEATHER_CYCLE_SECONDS`).

`finish.rs` prepares shared dry/damp/wet variants for eligible environmental
paints. Exposed static root meshes switch handles as rain builds, then dry more
slowly; all sky probes must be clear, so sheltered and mixed indoor/outdoor
meshes stay dry. Character/equipment and fixture children are excluded. This
surface response does not add puddles, slippery collision or per-frame assets,
and wetness itself is not serialized in checkpoints.

Lightning uses a short isolated pulse and branching geometry, with one pending
thunder event delayed by distance at 343 m/s. A stalled frame cannot queue missed
strikes. Reduced motion suppresses the light pulse and keeps rain/funnel motion
restrained. Loading clears the transient flash and pending thunder rather than
replaying them. The optional storm arrival scene follows the safe-trigger and
skip rules in [SCENES.md](SCENES.md).

Weather audio has eight reusable voices covering bright/muffled rain, wind and
funnel layers. Room, basement, roof and canopy context affects their mix.
Thunder uses ambience volume once; footsteps, jumping/landing, glass breaking,
umbrella folding, lighter ignition and object placement use effects volume.
Wood, grass and stone footsteps each reuse four variants. One-shot playback is
bounded to 24 voices and eight new voices per frame, with priority and expiry
even when no output device is available. These are synthesized sounds and
spatial emitters, not a full room-acoustics or HRTF simulation.

Weather masks ordinary noises at the **Neighbor's ear position**. The outdoor
mask is `0.6 × rain + 0.15 × wind`, bounded to 0–0.75. Current solid ceilings and
the shared decorative/sloped roof cache reduce that mask to 20% under cover;
standing above a roof remains exposed. Standalone systems without the roof
cache use the solid-ceiling check. These are original gameplay tuning values,
not an acoustic simulation or values copied from a reference game.

The mask receives no player coordinates, mixer volumes or voice-playback state,
and supplies no investigation target. Only valid sight/noise events do that.
A salient glass break can still prompt investigation, walls still attenuate
sound, and a fresh loud distraction retains priority over a quiet continuous
tap. Music adds overcast, rain and storm themes below threat, outcome,
underground and machinery priorities. See [MUSIC.md](MUSIC.md).

All weather meshes, materials and effect entities are allocated at startup:
four shared meshes, eleven materials, and 471 pooled parts at normal settings
or 207 at low settings. Repeated storms and retries reuse these assets. These
are source/test budgets, not measured frame-rate guarantees.

For repeatable diagnostics, default dynamic weather stays clear and its weather
phase does not advance. Explicit modes start at their authored strengths and
still animate; they are not frozen capture snapshots. World time also advances
from `--time` during an ordinary world capture. Select a stage to inspect it
without waiting through the cycle:

```powershell
.\app\target\debug\hello-neighbor.exe --view weather --weather tornado --time 15 --screenshot docs/screenshots/weather.png --quiet
.\app\target\debug\hello-neighbor.exe --view garage --weather rain --time 9 --screenshot docs/screenshots/garage-rain.png --quiet
.\app\target\debug\hello-neighbor.exe --frames 180 --weather storm --low-graphics --quiet
```

`--weather` accepts `dynamic`, `clear`, `rain`, `storm` and `tornado`. Diagnostics
do not read or write player saves. Checkpoints preserve validated weather phase
and strengths, with clear defaults for older version 1 saves. New attempts reset
the cycle. The final combined verification record belongs in
[POLISH_CHECKS.md](POLISH_CHECKS.md); older screenshots/build logs are not evidence
for the current candidate. Render readiness and the remaining capture timing
limits are described in [ARCHITECTURE.md](ARCHITECTURE.md#verification).
