//! Opt-in, local-only encounter replay and CPU/GPU timing capture. No work in normal play.
use crate::{
    LaunchOptions,
    ai::{AlertState, Neighbor},
    game::{GameSet, Outcome, Session},
    player::Player,
    world::{FLOOR_Y, PLAYER_SPAWN},
};
use bevy::{diagnostic::DiagnosticsStore, prelude::*, render::diagnostic::RenderDiagnosticsPlugin};
use std::{collections::BTreeMap, fmt::Write, time::Instant};

const WARMUP_SECONDS: f32 = 4.;
const CAPTURE_SECONDS: f32 = 28.;
const PACING_REPORT_SECONDS: u64 = 10;
const PACING_SAMPLE_LIMIT: usize = 2048;

/// Low-overhead live timings for investigating hitches in ordinary gameplay.
/// Enable with `NEIGHBOR_FRAME_PACING=1`; unlike the authored encounter replay,
/// this includes interactive systems such as checkpoint persistence.
pub struct FramePacingDiagnosticsPlugin;
impl Plugin for FramePacingDiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LivePacing>()
            .add_systems(First, begin_live_frame)
            .add_systems(Last, finish_live_frame);
    }
}

#[derive(Resource)]
struct LivePacing {
    primed: bool,
    previous: Instant,
    frame_start: Instant,
    previous_main_ms: Option<f64>,
    window_started: Instant,
    frame_intervals: Vec<f64>,
    main_schedule: Vec<f64>,
    outside_schedule: Vec<f64>,
}
impl Default for LivePacing {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            primed: false,
            previous: now,
            frame_start: now,
            previous_main_ms: None,
            window_started: now,
            frame_intervals: Vec::with_capacity(PACING_SAMPLE_LIMIT),
            main_schedule: Vec::with_capacity(PACING_SAMPLE_LIMIT),
            outside_schedule: Vec::with_capacity(PACING_SAMPLE_LIMIT),
        }
    }
}

fn begin_live_frame(mut pacing: ResMut<LivePacing>) {
    let now = Instant::now();
    if !pacing.primed {
        pacing.primed = true;
        pacing.previous = now;
        pacing.frame_start = now;
        pacing.window_started = now;
        return;
    }
    let frame_ms = now.duration_since(pacing.previous).as_secs_f64() * 1000.;
    if let Some(main_ms) = pacing.previous_main_ms {
        pacing.frame_intervals.push(frame_ms);
        pacing.main_schedule.push(main_ms);
        pacing.outside_schedule.push((frame_ms - main_ms).max(0.));
    }
    pacing.frame_start = now;
    pacing.previous = now;
}

fn finish_live_frame(mut pacing: ResMut<LivePacing>) {
    let main_ms = pacing.frame_start.elapsed().as_secs_f64() * 1000.;
    pacing.previous_main_ms = Some(main_ms);

    let report_due = pacing.frame_intervals.len() >= PACING_SAMPLE_LIMIT
        || pacing.window_started.elapsed().as_secs() >= PACING_REPORT_SECONDS;
    if pacing.frame_intervals.is_empty() || !report_due {
        return;
    }

    let elapsed = pacing.window_started.elapsed().as_secs_f64();
    {
        let LivePacing {
            frame_intervals,
            main_schedule,
            outside_schedule,
            ..
        } = &mut *pacing;
        report_pacing_window(elapsed, frame_intervals, main_schedule, outside_schedule);
    }
    pacing.window_started = Instant::now();
}

fn report_pacing_window(
    elapsed: f64,
    frame_intervals: &mut Vec<f64>,
    main_schedule: &mut Vec<f64>,
    outside_schedule: &mut Vec<f64>,
) {
    if frame_intervals.is_empty() {
        return;
    }
    frame_intervals.sort_by(f64::total_cmp);
    main_schedule.sort_by(f64::total_cmp);
    outside_schedule.sort_by(f64::total_cmp);
    info!(
        "Frame pacing: {} frames/{elapsed:.1}s · frame p50/p95/p99/max {:.2}/{:.2}/{:.2}/{:.2} ms · main schedule {:.2}/{:.2}/{:.2}/{:.2} ms · outside schedule {:.2}/{:.2}/{:.2}/{:.2} ms",
        frame_intervals.len(),
        percentile(frame_intervals, 0.50),
        percentile(frame_intervals, 0.95),
        percentile(frame_intervals, 0.99),
        frame_intervals.last().unwrap(),
        percentile(main_schedule, 0.50),
        percentile(main_schedule, 0.95),
        percentile(main_schedule, 0.99),
        main_schedule.last().unwrap(),
        percentile(outside_schedule, 0.50),
        percentile(outside_schedule, 0.95),
        percentile(outside_schedule, 0.99),
        outside_schedule.last().unwrap(),
    );
    frame_intervals.clear();
    main_schedule.clear();
    outside_schedule.clear();
}

pub struct EncounterProfilePlugin;
impl Plugin for EncounterProfilePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Capture>()
            .init_resource::<DiagnosticsStore>()
            .add_systems(First, begin_frame)
            .add_systems(
                PreUpdate,
                replay
                    .after(bevy::input::InputSystems)
                    .after(GameSet::InputIsolation)
                    .before(GameSet::Controls),
            )
            .add_systems(Last, finish_frame);
        // Timestamp/readback instrumentation can perturb integrated GPUs badly.
        // Keep ordinary replay timings representative; opt into pass-level data.
        if std::env::var("NEIGHBOR_PROFILE_GPU").is_ok_and(|value| value == "1") {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
    }
}
#[derive(Resource)]
struct Capture {
    started: Option<Instant>,
    readiness_wait_started: Instant,
    previous: Instant,
    frame_start: Instant,
    fixed_elapsed: std::time::Duration,
    frame_ms: f64,
    elapsed: f32,
    cycle: Option<u32>,
    encounter: Option<u32>,
    done: bool,
    samples: BTreeMap<(&'static str, String), Vec<f64>>,
}
impl Default for Capture {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            started: None,
            readiness_wait_started: now,
            previous: now,
            frame_start: now,
            fixed_elapsed: std::time::Duration::ZERO,
            frame_ms: 0.,
            elapsed: 0.,
            cycle: None,
            encounter: None,
            done: false,
            samples: default(),
        }
    }
}
fn begin_frame(
    mut capture: ResMut<Capture>,
    readiness: Res<crate::capture::RenderReadiness>,
    fixed_time: Res<Time<Fixed>>,
) {
    let now = Instant::now();
    // Start timing once the initial pipelines settle. Later pipeline work stays
    // in the sample stream instead of restarting the replay and mixing runs.
    if capture.started.is_none() && readiness.is_ready() {
        capture.started = Some(now);
        capture.previous = now;
    }
    capture.elapsed = capture
        .started
        .map_or(0., |started| now.duration_since(started).as_secs_f32());
    capture.frame_ms = if capture.started.is_some() {
        now.duration_since(capture.previous).as_secs_f64() * 1000.
    } else {
        0.
    };
    capture.frame_start = now;
    capture.previous = now;
    capture.fixed_elapsed = fixed_time.elapsed();
}
fn replay(
    mut capture: ResMut<Capture>,
    readiness: Res<crate::capture::RenderReadiness>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut players: Query<&mut Player>,
    mut neighbors: Query<&mut Neighbor>,
) {
    if !readiness.is_ready() {
        return;
    }
    let (Ok(mut player), Ok(mut neighbor)) = (players.single_mut(), neighbors.single_mut()) else {
        return;
    };
    session.paused = false;
    let cycle = (capture.elapsed / 6.) as u32;
    let phase = capture.elapsed.rem_euclid(6.);
    keys.release(KeyCode::KeyR);
    if capture.cycle != Some(cycle) {
        keys.press(KeyCode::KeyR); // The actual retry handler resets the attempt.
        capture.cycle = Some(cycle);
    }
    if phase < 2. {
        player.pos = PLAYER_SPAWN;
        player.vel = Vec3::ZERO;
        player.yaw = 0.;
        player.pitch = 0.;
    } else if capture.encounter != Some(cycle) {
        *player = Player::new(Vec3::new(0., FLOOR_Y, 12.));
        neighbor.reset(None);
        neighbor.body.pos = Vec3::new(0., FLOOR_Y, 7.);
        neighbor.facing = Vec3::Z;
        neighbor.awareness = 0.9;
        capture.encounter = Some(cycle);
    }
}
fn finish_frame(
    mut capture: ResMut<Capture>,
    options: Res<LaunchOptions>,
    session: Res<Session>,
    neighbors: Query<&Neighbor>,
    diagnostics: Res<DiagnosticsStore>,
    readiness: Res<crate::capture::RenderReadiness>,
    fixed_time: Res<Time<Fixed>>,
    mut exit: MessageWriter<AppExit>,
) {
    if capture.done {
        return;
    }
    if readiness.has_failed() {
        capture.done = true;
        error!("Encounter profile stopped because a GPU pipeline failed");
        exit.write(AppExit::error());
        return;
    }
    if capture.started.is_none() {
        if capture.readiness_wait_started.elapsed() >= std::time::Duration::from_secs(120) {
            capture.done = true;
            error!("Encounter profile timed out waiting for GPU pipelines");
            exit.write(AppExit::error());
        }
        return;
    }
    if capture.elapsed < WARMUP_SECONDS {
        return;
    }
    let phase = if session.outcome == Outcome::Caught {
        "caught"
    } else if neighbors
        .single()
        .is_ok_and(|n| n.state == AlertState::Chase)
    {
        "chase"
    } else {
        "patrol"
    };
    let frame_ms = capture.frame_ms;
    let main_ms = capture.frame_start.elapsed().as_secs_f64() * 1000.;
    capture
        .samples
        .entry((phase, "frame_interval".into()))
        .or_default()
        .push(frame_ms);
    capture
        .samples
        .entry((phase, "main_schedule".into()))
        .or_default()
        .push(main_ms);
    let fixed_delta = fixed_time.elapsed().saturating_sub(capture.fixed_elapsed);
    let fixed_steps = fixed_delta.as_secs_f64() / fixed_time.timestep().as_secs_f64();
    capture
        .samples
        .entry((phase, "fixed_steps".into()))
        .or_default()
        .push(fixed_steps.round());
    for diagnostic in diagnostics.iter() {
        let path = diagnostic.path().as_str();
        if (path.ends_with("elapsed_gpu") || path.ends_with("elapsed_cpu"))
            && let Some(value) = diagnostic.value()
            && value.is_finite()
        {
            capture
                .samples
                .entry((phase, path.into()))
                .or_default()
                .push(value);
        }
    }
    if capture.elapsed < CAPTURE_SECONDS {
        return;
    }
    capture.done = true;
    let mut csv = String::from("phase,metric,unit,samples,mean,p50,p95,p99,max\n");
    for ((phase, metric), values) in &mut capture.samples {
        values.sort_by(f64::total_cmp);
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let unit = if metric == "fixed_steps" { "count" } else { "ms" };
        let _ = writeln!(
            csv,
            "{phase},{metric},{unit},{},{mean:.4},{:.4},{:.4},{:.4},{:.4}",
            values.len(),
            percentile(values, 0.5),
            percentile(values, 0.95),
            percentile(values, 0.99),
            values.last().unwrap()
        );
    }
    match std::fs::write(options.profile_encounter.as_ref().unwrap(), csv) {
        Ok(()) => {
            info!("Encounter profile saved after {:.1}s", capture.elapsed);
            exit.write(AppExit::Success);
        }
        Err(error) => {
            error!("Cannot save encounter profile: {error}");
            exit.write(AppExit::error());
        }
    }
}
fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * fraction).round() as usize]
}
