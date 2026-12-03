# Quiet-shift pressure trim

An original optional maintenance puzzle occupies the existing shallow service
alcove in ventilation chamber `ROOMS[8]`. Follow the existing scuff and displaced
grille from local `(0, 0, 2.2)` into `(0, 0, 3.15)`. This is a small authored
recess in this project's maze, with no additional route or room.

Three separate handwheels sit below the existing hidden panel. Their identities
are one, two, and three raised strokes, from left to right. Each wheel has three
fixed indexed positions: an empty square ring for zero, one stroke, and two
strokes. The pale pointer indicates the selected position. The card above repeats
the wheel identities and the target counts **1 / 2 / 0**. Color is not required.
Aim at a wheel and press E to advance one position; aim at the card and press E
for a readable explanation. The small reset catch below returns all wheels to
zero. There is no timer, penalty, or limit on retries.

Matching the card latches the trim open. The actual `Hidden service panel` and
its existing latch lift smoothly around the panel's top edge. A paper maintenance
record becomes available once the panel clears it. E reads and collects the
record; its carbon copy can be read again. M. Vale's original quiet-shift entry
mentions a kettle, the next shift's cup, and the three corridor breakers feeding
the vault case. It grants no item, power, door access, or escape requirement.
Solving this trim never changes the fan, core progression, collision, or navigation.

## Runtime integration

`main.rs` declares `secrets` and installs `SecretsPlugin` alongside the gameplay
plugins. The existing scene state and version 1 checkpoint loader are integrated.

`SecretProgress` is a resource with `Clone`, `Debug`, `PartialEq`, and `Eq`:

```rust
pub struct SecretProgress {
    pub dials: [u8; 3],
    pub discovered: bool,
    pub opened: bool,
    pub collected: bool,
    pub attempt: u32,
}
```

Defaults are `[0; 3]`, all flags false, and attempt **1**. `save.rs` persists the
dials and three flags, validates dials as `0..=2` and restores them together with
the session. It calls `progress.bind_attempt(session.attempts)` before the next
update. Binding changes only the attempt and preserves saved fields. Entities,
animation amounts and focus are transient. A changed session attempt resets
the resource and poses before pause/result/scene early returns. A restored open
panel snaps to its saved pose when attached to a new attempt.

The module reads `Session.in_scene`, `paused`, `outcome` and `attempts`.
Input and animation freeze during pause, terminal outcomes, and scenes. Attempt
rebinding/reset remains active in those states.

Startup runs after `GameSet::Setup`, reads `HousePlan`, and marks the already
spawned panel/latch by name. The plugin uses the existing `Art` meshes/materials,
`SoundCue` message registration,
`Player`, `CollisionWorld`, and `can_interact`; it adds no dependencies.

Secret input runs in **`InteractionSet::Secrets` inside `GameSet::Interact`**,
after Begin → Core → Basement → Props. The shared interaction plugin installs
this order independently of plugin registration order. Begin clears the prompt;
each earlier target reserves it even when a control refuses use. The secret
handler supplies a prompt only when it is empty, and `take_use_input` consumes
one E edge for one action. The core reach/occlusion check uses physical solids,
plus a tighter 0.97 facing threshold and individual reticle radii to distinguish
wheels and empty gaps. `SecretsSet::Update` contains animation only and runs
inside `GameSet::Presentation` after all interactions. HUD/audio/save observers
follow presentation. See [INTERACTIONS.md](INTERACTIONS.md).

New geometry inherits underground culling through one parent. The collected page
has its own visibility beneath that parent, so culling cannot resurrect it.

## Headless verification

To run the focused fixtures in a configured build environment:

```text
cargo test secrets::tests
```

These fixtures are included in the verified Windows GNU suite; see
[POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results. They install the real
neighborhood, basement, household, and secret plugins with
`MinimalPlugins` and in-memory assets. They use the actual E handlers and authored
collision. Only fixed movement/AI is disabled to keep test approaches stationary.
Fixtures cover the physical clue/index marks, dial wrap/reset, one action per
E, smooth panel/latch motion, collection and rereading, prompt disappearance,
standing reach from inside the niche, pause/results/scenes, reset while paused,
restored attempts, the actual R retry handler, empty gaps, wrong facing, distance,
walls, invalid targets, core pickups beside basement controls, gate priority over
nearby fixtures regardless of plugin order, refused controls, and simultaneous
release/E input. The full house-key/machine/basement-escape sequence runs with
the secret ignored and again with its record
collected.
