# Finale and Fear Rooms: research notes

**Research checked: December 3, 2026.** This document is an evidence-separated design reference for a Hello Neighbor-inspired prototype. It is not an official level map, script, or claim that every listed interaction exists in every release/build.

## How to read the evidence

- **Walkthrough observation** — a route or interaction directly described by a release-build guide. It is useful for player verbs and puzzle dependencies, but it is not a publisher blueprint.
- **Community claim** — a fan wiki catalog, room name, secret, or build-history claim. It can mix retail, Alpha/Beta, cut, inaccessible, and speculative material.
- **Interpretation** — a cautious reading of pacing, symbolism, staging, or likely design intent. It is not confirmed narrative fact.
- **Prototype adaptation** — an original, safe design recommendation for this repository. It must not copy commercial assets, dialogue, exact room geometry, or a one-to-one puzzle sequence.

Mechanic confidence labels used below:

- **High** — the cited walkthrough directly describes the mechanic in the named version/context.
- **Medium** — repeated guide/community evidence supports the mechanic, but version or terminology differs.
- **Low** — a fan claim, inferred animation beat, or interpretation that needs direct retail/build footage before implementation.

## Version and scope caveats

The commercial **Finale** is a separate ending sequence after the basement route; it is not simply another Act 3 room. **Alpha 4** is a pre-release development build, not a fourth retail act. Fear-room names such as **School**, **Supermarket**, and **Darkness** are commonly used by community documentation; retail guides may describe the same challenges without using those labels. A guide may also abbreviate a sequence or omit optional objects, so a plausible route is not proof of the only route.

The walkthroughs reviewed here disagree on some Act 3 dependencies, especially the hot crowbar (magnet plus shower/freezer versus waiting for it to cool) and the precise generator/freezer-card setup. Those disagreements are retained rather than presented as a universal solution. Alpha 4 also has build-specific physics, jumps, and object placement that should not be silently transferred into retail Act 3.

## Fear-room challenge 1 — School

### Direct walkthrough evidence

Release Act 3 guides describe a fear-story challenge reached after the house's key-and-mechanism progression. The route is presented as a compact, hostile school-like scenario rather than an ordinary furnished room: the player must move through a constrained environment while a threatening pursuer or obstruction creates pressure, then complete the room's interaction before returning to the house progression. The reviewed release guides provide stronger evidence for the existence of a fear challenge than for a stable, frame-by-frame script or a complete official room inventory. [GameSkinny Act 3][gameskinny] [Gamepressure Act 3][gp-act3]

Community documentation names this space **Fear School** and associates it with classroom/corridor imagery, lockers, a bell/teacher-like threat, and an ability reward used elsewhere. These labels and individual prop relationships are community-documented, not publisher-confirmed. Treat the specific “school rules” as medium-to-low confidence unless verified in a retail recording of the target patch. [Act 3 community page][wiki-act3]

### Player verbs, gates, and reward

- **Movement verbs (medium):** walk/run through narrow corridors; turn quickly around obstacles; crouch or use cover where the particular route allows; interact with a conspicuous school prop or exit condition. The exact crouch/cover requirement is not established by the cited retail guides.
- **Threat verbs (medium):** evade, break line of sight, and react to a sudden pursuer/obstacle. Do not assume the retail Neighbor AI is fully simulated inside the fear vignette; it may be a scripted challenge.
- **Gate (high at the broad level):** the fear-room completion is part of the route toward the later key/card/basement dependency. The exact key/reward assignment is version- and guide-dependent.
- **Reward (medium/low):** community accounts connect fear challenges with a new traversal/interaction capability or progress token. Verify the target release before making a specific ability mandatory.

### Animation, camera, scale, and tension notes

**Walkthrough-supported:** the challenge is a deliberate mode change from domestic stealth to a short fear-story vignette. That supports a camera reset/teleport into a self-contained space and a sharp reduction in navigation certainty, but the guides do not provide authoritative animation timings. **Interpretation:** the school can feel more intense when the camera starts at ordinary first-person height, briefly compresses into corridor scale, then reveals the threat through a doorway/window rather than a long explanatory cutscene.

Recommended observation checklist for footage: whether the player hand/held item is hidden on entry; whether the pursuer uses a full-body run, head snap, or only a camera-facing scare; whether a bell/light/sound cue precedes the threat; whether the exit is unlocked by a visible interaction or appears after the chase. These are research questions, not confirmed commercial facts.

### Audio and pacing

**Interpretation:** use a short quiet approach, one legible warning sound, a burst of pursuit, and a low-volume release after success. Avoid constant loud music: silence and room tone make the chase readable. Any specific bell, voice, or music cue should be treated as a new prototype sound, not copied from the game.

### Hidden-route and Easter-egg leads

Community room indexes and secrets pages associate fear rooms with build-specific shortcuts, unusual object placements, and off-route discoveries, but they do not establish a single canonical School secret. Record any such lead as optional and patch-specific. Do not make an out-of-bounds exploit a required solution. [Rooms index][wiki-rooms] [Secrets index][wiki-easter-eggs]

### Safe original-prototype adaptation

Build a small original **Archive Drill**: three connected corridors, one observation window, a movable rolling shelf, and a timed exit latch. The player learns one traversal verb, receives a non-commercial “focus” token, and returns to the house through a clearly signposted door. Use original school-adjacent props, new audio, and a simple authored pursuer animation. Keep the challenge skippable after discovery so the main game cannot soft-lock from an optional vignette.

## Fear-room challenge 2 — Supermarket

### Direct walkthrough evidence

Gamepressure's release Act 3 walkthrough describes a grocery-cart challenge in which the player pushes a cart and collects five requested products while mannequin-like interference makes the route harder. The guide notes that crouching can reduce the dummies' interest and running is a fallback. This is the clearest direct evidence for a concrete minigame: shopping-list objectives, cart movement, item collection, and an interference rule. [Gamepressure Act 3][gp-act3]

Other release guides describe the fear-story progression more broadly but do not establish every product, mannequin animation, or failure state. Do not turn a guide's five-item example into a universal canonical shopping list for all patches. [GameSkinny Act 3][gameskinny]

### Player verbs, gates, and reward

- **Movement verbs (high):** push/steer a cart, pick up or collect target products, crouch to reduce attention, and run when the low-profile approach fails. [Gamepressure Act 3][gp-act3]
- **Threat verbs (medium):** mannequins or dummy shoppers obstruct, notice, or redirect the player. The guide supports interference, but not a full AI specification.
- **Gate (high at the challenge level):** finish the requested collection before the room route can continue.
- **Reward (medium):** successful completion contributes to the broader fear-room/basement progression; the exact reward object or ability is not stable across the cited summaries.

### Animation, camera, scale, and tension notes

**Walkthrough-supported:** a cart changes the player's movement profile and creates a physical-object objective rather than a key hunt. **Interpretation:** the strongest visual beat is a wide aisle reveal followed by a return to close, blocked sightlines as dummies move into the lane. The cart should visibly pivot, rattle, and slow at shelf corners; the player should use both hands or an obvious push pose rather than merely carrying an invisible state.

The commercial guides do not specify a cinematic camera cut or exact mannequin animation. For a prototype, prefer diegetic escalation: shelf lights flicker, one dummy rotates its head, a second blocks the shortest lane, and the cart wheel squeaks louder when the player is exposed. Keep the camera first-person and reserve any shake for impacts so the objective remains readable.

### Audio and pacing

**Interpretation:** begin with a low, repetitive store ambience; use a soft item-confirmation tick; then remove or distort the ambience when a dummy notices the player. Cart rattle should communicate speed and collision. A brief clean chime after the fifth item gives relief and points toward the exit. These are adaptation ideas, not extracted sounds.

### Hidden-route and Easter-egg leads

A community room/secret index may mention alternate aisle routes, unusual collectible placements, or challenge-room remnants from other builds. These are leads only. The safe research action is to compare a named build recording with the retail guide before adding any shortcut or secret reward. [Rooms index][wiki-rooms] [Secrets index][wiki-easter-eggs]

### Safe original-prototype adaptation

Create an original **Night Market** vignette with four parcels instead of five products, a pushable basket, two safe aisle routes, and one optional locked cold-room alcove. The player can crouch behind shelving, but the pursuers use authored patrol animations rather than copied mannequin behavior. Completion grants a house clue, not a copied ability or achievement. Add a reset-friendly fail state: the basket returns to its last checkpoint and the room remains solvable.

## Fear-room challenge 3 — Darkness

### Direct walkthrough evidence

The release guides identify a separate fear-story progression but provide less consistent detail about the challenge's internal name and complete route than the shopping-cart section. The community commonly labels a darkness-themed challenge and associates it with a limited-visibility traversal problem. The existence of the named room is therefore **medium confidence** from combined guide/community evidence; exact jump chains, object positions, and reward semantics are lower confidence. [GameSkinny Act 3][gameskinny] [Gamepressure Act 3][gp-act3] [Act 3 community page][wiki-act3]

### Player verbs, gates, and reward

- **Movement verbs (medium/low):** navigate with restricted visibility, search for safe footholds, jump or climb across discontinuous platforms, and use a light/visible landmark. Any exact “double jump” or platform sequence should be verified against target-version footage before implementation.
- **Threat verbs (low/medium):** the fear may come from darkness, falling, unseen space, or a pursuer rather than from a continuously visible Neighbor. The community label alone does not prove a specific AI behavior.
- **Gate (medium):** completion belongs to the fear-room progression leading toward the basement access sequence, but a direct source for a unique Darkness key is not established here.
- **Reward (low/medium):** community descriptions connect fear-room completion with progression or a new capability; do not hard-code a named ability without version confirmation.

### Animation, camera, scale, and tension notes

**Walkthrough-supported:** a darkness vignette is a distinct challenge space in the common Act 3 documentation. **Interpretation:** darkness should alter the player's information budget rather than merely lower brightness. Start with a visible silhouette and one stable landmark, then remove peripheral certainty as the player leaves the entry platform. Reveal the safe route through a moving light, a swinging object, or a brief environmental flash.

A player body is not visible in the commercial first-person guides, so any claim about exact hand, foot, fall, or landing animation is **low confidence**. For original implementation, make the held light/hand silhouette react to movement, add a readable fall recovery, and avoid motion blur that makes the route unfair. Keep camera height stable except for authored stumble/landing beats.

### Audio and pacing

**Interpretation:** use long quiet gaps, a directional creak or distant impact, and a short pulse of sound when the safe platform is found. Do not use continuous horror stingers. A successful crossing should restore a wider sound field and a clear exit tone. This supports tension while retaining accessibility for players who cannot rely on high-volume audio.

### Hidden-route and Easter-egg leads

Community pages may list hidden platforms, paper/object routes, or off-map darkness discoveries. Treat them as optional build-specific leads, not canonical mechanics. An inaccessible route can be documented as an Easter egg without making it necessary for the main progression. [Act 3 community page][wiki-act3] [Secrets index][wiki-easter-eggs]

### Safe original-prototype adaptation

Make a **Power-Outage Gallery** with three lit anchors, one temporary lantern, and a clearly recoverable fall route. The player can choose a fast exposed path or a longer quiet path. Add a hidden alcove containing a harmless sketch/collectible and a separate exit switch. This preserves uncertainty and scale contrast without reproducing the commercial room layout or challenge name.

## Fear-room system: shared design lessons

**Directly supported:** fear challenges interrupt the large Act 3 house with compact, themed tasks; the supermarket guide supports an explicit objective/minigame, while the broader guides support a multi-challenge progression toward the basement route. **Interpretation:** the rooms work best as punctuation: teach a rule quickly, intensify it once, then release the player back into the house. They should not become three indistinguishable chase arenas.

For this prototype, give each challenge a distinct verb and visual contract:

| Challenge role | Primary verb | Visual contract | Success beat |
| --- | --- | --- | --- |
| Archive Drill | evade/observe | warm paper, narrow corridors, framed sightlines | latch snaps open; focus token appears |
| Night Market | push/collect | aisle rhythm, cart silhouette, occluding shelves | basket brakes; lights stabilize |
| Power-Outage Gallery | route/remember | darkness with three trusted anchors | lantern brightens; exit tone returns |

Use body animation selectively: hand reaches for latch, shoulders lean while pushing, feet/torso dip on crouch, head/camera turns toward a threat, and a brief authored stumble on failure. Keep player actions readable and avoid constant full-screen camera effects.

## Basement-to-Finale transition

### Direct walkthrough evidence

The Act 3 access sequence is separate from the Finale. Release guides describe the player resolving the house's key/card/board dependencies, entering the basement portion, and then continuing into a distinct ending chapter. Gamepressure labels the ending **Finale** and gives it a separate sequence with construction/toaster launching, a powered moving platform, umbrella-assisted travel, a damaged lodge, candles/fireworks and projectile set pieces, then the giant Neighbor's back/house and the final green door. [Gamepressure keycard route][gp-keycard] [Gamepressure Finale][gp-finale]

The sources reviewed do not establish a single universal cinematic cut between the last basement interaction and the first Finale platforming beat. A guide's “continue” can compress a transition, and different patches/videos may hide loading, teleport, or cutscene behavior. Therefore the exact door, camera cut, fade length, and first player control frame are **medium/low confidence** unless checked in a recorded target build.

### Staging and motion beats

**Walkthrough-supported beats:**

1. A basement/house route is completed before the ending chapter.
2. The Finale changes from domestic puzzle navigation to large, staged traversal.
3. Construction/toaster launch and a powered moving platform introduce vertical motion.
4. An umbrella supports travel across a dangerous gap or set piece.
5. A damaged lodge and candle/firework/projectile moments create a sequence of set-piece pauses.
6. The player reaches the giant Neighbor's back/house area and the final green-door endpoint. [Gamepressure Finale][gp-finale]

**Interpretation:** treat the transition as a release of accumulated spatial pressure. The safest dramatic structure is: basement mechanical hum and tight framing; a brief pause at the exit; a sudden scale reveal; then one controlled launch that teaches the Finale's movement rule before the larger traversal chain. Do not cut directly from a puzzle solve to a long uninterruptible movie if the prototype's goal is playable exploration.

### Player and Neighbor animation beats

The guide supports movement through launch platforms, an umbrella-assisted traversal, and giant-scale staging, but it does **not** provide an official animation sheet. The following are adaptation observations, not claims about the commercial rig:

- **Player:** hands grip/activate the launch object; body leans during propulsion; feet/hips absorb platform landings; umbrella opens with a clear one-shot pose; camera returns to neutral after landing.
- **Neighbor/giant figure:** reveal scale through silhouette, partial occlusion, shadow, or distant motion before a full body view. Use slow, heavy idle movement and one readable turn/gesture rather than a constantly animated boss.
- **Camera:** use a short authored pullback for the scale reveal, then return control at a stable landing. Avoid copying any exact shot composition or timing.

Confidence for these exact animation beats is **low** because they are design recommendations inferred from the described set pieces, not direct source measurements.

### Sounds and tension pacing

**Interpretation:** basement machinery should not continue at full intensity after the transition. Let it narrow to a low rumble, insert a short silence, then introduce the Finale's launch/air movement sound. Umbrella fabric, platform motors, falling debris, candle ignition, and fireworks can each have a distinct sonic layer. Use three tension bands—quiet approach, high-motion traversal, quiet final-door pause—rather than an uninterrupted music wall.

### Safe original-prototype adaptation

Keep the repository's original maintenance labyrinth and service exit. On success, open a **service lift-like vertical platform** only as an original set piece; it must not be presented as the commercial Finale's actual elevator. The platform can rise through a dark shaft, stop at a broken glasshouse, and reveal an oversized shadow behind the roofline. Add an authored glider/umbrella-equivalent only if it is a new prop and mechanic. End at an original illuminated door with a short playable approach and optional look-back trigger. Do not copy the retail green door, giant Neighbor model, lodge, fireworks choreography, or cutscene/audio assets.

## Finale minigames, hidden routes, and Easter-egg leads

### Walkthrough-supported

The Finale walkthrough describes object-and-traversal set pieces rather than a conventional inventory minigame: launch/propulsion, powered moving-platform timing, umbrella travel, candles/fireworks, projectiles, and the final approach. These are the strongest basis for prototype pacing, but they should be implemented as new interactions with new assets. [Gamepressure Finale][gp-finale]

### Community claims and interpretation

Fan pages catalogue secret objects, alternate access paths, room names, and lore connections around Act 3 and the Finale. Community pages also document the Golden Apple as a version-specific secret/collectible lead: the Alpha 4 association and the retail achievement/collectible treatment must not be conflated. The broad research conclusion is safe: keep collectible secrets optional, version-tagged, and non-critical. [Golden Apple page][wiki-golden-apple] [Secrets index][wiki-easter-eggs] [Act 3 page][wiki-act3]

Interpretive theories about the Neighbor, the giant figure, the house imagery, and the meaning of the final door may be useful for mood boards, but they are not mechanics or confirmed plot. Label them as interpretation in design discussions and never use them to justify an unverified gate.

### Safe original-prototype adaptation

Add one optional hidden route in the prototype Finale: a service hatch visible only when the player looks back after the first platform landing. It leads to a short observation room with a nonessential postcard/diagram and returns to the main route. Add one harmless collectible tied to the prototype's own house history. The route must have an explicit return path and no required physics exploit.

## Source matrix

| Source | Version/context | Directly supports | Does not prove | Reliability for prototype decisions |
| --- | --- | --- | --- | --- |
| GameSkinny, Act 3 walkthrough | Release Act 3 guide, December 2017 | Broad fear-room progression, key/card/basement route, house traversal context | Exact room scripts, animation timing, official map, one universal crowbar route | Medium-high for route observations; medium for omissions |
| Gamepressure, Act 3 | Release Act 3 guide | Act 3 room/puzzle route and fear-challenge context | Publisher canon, complete room inventory, exact AI | Medium-high for described interactions |
| Gamepressure, Act 3 access card | Release Act 3 guide | Generator/freezer-card/crowbar/board/card dependencies as described by that guide | Agreement with every patch or other walkthrough | High for that guide's route; medium for universal claims |
| Gamepressure, Finale | Release ending walkthrough | Separate Finale chapter; launch, powered platform, umbrella, lodge, candles/fireworks, giant-house endpoint | Exact cutscene timing, animation rig, lore meaning | High for set-piece ordering at guide level |
| Hello Neighbor community Act 3 page | Fan-maintained retail/build index | Fear-room names and community room terminology | Publisher confirmation, stable patch behavior, official floor plan | Medium for leads; low for canon |
| Community Rooms/Secrets pages | Fan-maintained catalogs | Optional room/secret/Easter-egg leads and version labels | Required route, exact retail availability, intended meaning | Low-medium; verify before implementation |
| Community Golden Apple page | Fan-maintained version comparison | Version-specific collectible/secret lead | Same reward or cutscene in every build | Low; optional only |
| tinyBuild/official Alpha 4 notes | Pre-release Alpha 4 | Alpha 4 build identity and broad development context | Retail Act 3/Finale mechanics or exact fear-room scripts | High for build identity; low for retail transfer |

## Build/version caveat checklist

1. Label every captured mechanic with **retail Act 3**, **Finale**, **Alpha 4**, or **community/unknown**.
2. Do not merge Alpha 4 key colors, ladder routes, physics, or secret triggers into retail Act 3 without footage from the target version.
3. Treat fear-room labels as community terminology unless the source explicitly names them.
4. Keep the shopping-cart five-item task as a guide observation, not a universal content contract.
5. Keep the basement-to-Finale handoff as a chapter boundary; exact cinematic continuity remains unverified here.
6. Record all prototype inventions in design docs as adaptations, not research facts.

## Link-check notes

The URLs below were selected on December 3, 2026. Publisher and walkthrough links are kept as direct references; fan-wiki links are explicitly marked community sources. A link being reachable does not make its claims canonical. If a site changes its URL or blocks automated access, preserve the source title/date and re-check it in a normal browser before relying on a mechanic.

## Sources

### Walkthroughs and product/build references

- [GameSkinny — Hello Neighbor Act 3 Complete Walkthrough][gameskinny]
- [Gamepressure — Act 3][gp-act3]
- [Gamepressure — Act 3: How to get the basement access card?][gp-keycard]
- [Gamepressure — Finale][gp-finale]
- [Steam — Hello Neighbor product page][steam]
- [tinyBuild — Hello Neighbor Alpha 4 Out Today][alpha4-launch]
- [Steam news — Hello Neighbor Alpha 4 notes][alpha4-notes]

### Community references

- [Hello Neighbor Wiki — Act 3][wiki-act3]
- [Hello Neighbor Wiki — Rooms][wiki-rooms]
- [Hello Neighbor Wiki — Secrets][wiki-easter-eggs]
- [Hello Neighbor Wiki — Golden Apple][wiki-golden-apple]

[gameskinny]: https://www.gameskinny.com/tips/hello-neighbor-act-3-complete-walkthrough/
[gp-act3]: https://www.gamepressure.com/hello-neighbor/act-3/zea742
[gp-keycard]: https://www.gamepressure.com/hello-neighbor/act-3-how-to-get-the-basement-access-card/z1a745
[gp-finale]: https://www.gamepressure.com/hello-neighbor/finale/z2a746
[steam]: https://store.steampowered.com/app/521890/Hello_Neighbor/
[alpha4-launch]: https://www.tinybuild.com/single-post/2017/05/04/Hello-Neighbor-Alpha-4-Out-Today
[alpha4-notes]: https://store.steampowered.com/news/posts/?appids=521890&enddate=1508866580
[wiki-act3]: https://helloneighbor.wiki.gg/wiki/Act_3_%28Hello_Neighbor%29
[wiki-rooms]: https://helloneighbor.wiki.gg/wiki/Rooms
[wiki-easter-eggs]: https://helloneighbor.wiki.gg/wiki/Secrets
[wiki-golden-apple]: https://helloneighbor.wiki.gg/wiki/Golden_Apple
