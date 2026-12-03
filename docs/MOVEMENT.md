# Movement and first-person eye height

`Player::step` uses an AABB body with 0.35 m half-width, 1.8 m standing height,
1.1 m crouched height and a 0.45 m step allowance. Walking, sprinting and
crouching target 4.5, 7 and 2 m/s respectively. Ground/air acceleration is
40/10 m/s², gravity is 20 m/s² and the jump impulse is 7.2 m/s. Per-axis
collision uses bounded substeps rather than a general rigid-body solver. A rising
jump input queues one jump for 0.12 seconds. Ground support grants 0.10 seconds of
coyote time; jumping consumes both allowances. A queued press can launch on the
tick that lands. Holding jump cannot queue another jump, including after landing.
`Player::new` resets all jump state and grants no airborne jump.

Nonfinite, negative, and zero delta time leave motion, input latches and jump
timers unchanged; the transient per-step event report is cleared. Positive delta
time is capped at 0.10 seconds; excess time is discarded. Ordinary fixed ticks
keep their existing acceleration and travel.
Nonfinite movement/look input components are ignored, and nonfinite translations
are rejected before computing collision substeps.

## Camera integration

`NeighborhoodPlugin` initializes `motion::EyeSmoothing`. `game::sync_views`
calls it once per rendered frame after computing the interpolated body position:

```rust
let eye_height = eye_smoothing.offset(
    p.eye().y - p.pos.y,
    time.delta_secs(),
    session.attempts,
    session.paused || session.in_scene,
    options.reduced_motion,
);
let eye = rendered_pos + Vec3::Y * eye_height;
```

That eye position drives the first-person camera and flashlight. Interaction and
sight tests still use authoritative `Player::eye()`; collision height changes
immediately. `MotionHistory` records positions before each 60 Hz simulation tick,
interpolates ordinary movement with the fixed overstep fraction and snaps when
the displacement exceeds 1 m. Paused/scene/result camera rendering uses the
authoritative body position. Home and Settings pause the session.

The helper snaps on its first call and whenever the attempt number changes,
including while frozen. Otherwise freeze preserves its last offset. Reduced
motion snaps to the target on active frames. Normal frames use exponential easing
with bounded delta time and no bob or sway. Crouching caps the eye at least 1 cm
inside the new collision top immediately, then eases the remaining distance; a
full standing-height descent would put the eye through low ceilings after the
body shrinks. No collider query is required by the helper.

WASD moves, Shift sprints, Ctrl/C crouches and Space jumps. Opening an owned
umbrella with U, while carrying nothing, limits descent to 3 m/s before vertical
movement; it does not depend on Shift. Exposed wind adds bounded drift through
the same controller and collision. Input is sampled after Bevy input in
PreUpdate, mouse look is applied once per rendered frame, and jump edges are
latched for FixedUpdate. Menus, scenes and diagnostic launches suppress that
movement/look input. Virtual catch-up is capped at 100 ms per rendered frame,
limiting simulation to at most six 60 Hz ticks after a stall.

## Focused checks

The tests in `player.rs` cover buffered landing and expiry, coyote expiry and
single use, held-input suppression, crouch headroom, stacked diagonal step
corners in both collider orders, standing/crouched step clearance, thin walls,
floors and ceilings, and finite/bounded time and input. The tests in `motion.rs`
cover frame-rate-independent eye easing, immediate crouch clearance, pause,
attempt changes, reduced motion, numerical finiteness, and the existing body
interpolation/teleport behavior.

These fixtures, the corrected tower route and authored underground movement
checks are included in the verified Windows GNU suite. See
[POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results and
[BUILDING_WINDOWS.md](BUILDING_WINDOWS.md) for the GNU environment. Source tests
do not establish subjective camera comfort or measured frame pacing.
