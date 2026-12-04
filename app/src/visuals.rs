//! Warm painted daylight over cool house colors; precomputed skies and shared grading.
use crate::{
    atmosphere::WorldClock,
    game::{GameCamera, GameSet},
};
use bevy::{
    asset::RenderAssetUsages,
    light::Skybox,
    prelude::*,
    render::{
        render_resource::{
            Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
        },
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    },
};
use std::collections::HashMap;

pub struct VisualStylePlugin;
impl Plugin for VisualStylePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            setup
                .after(GameSet::Setup)
                .after(crate::atmosphere::initialize_clock),
        )
        .add_systems(
            Update,
            paint_sky
                .after(GameSet::Presentation)
                .after(crate::weather::WeatherSet::Transition),
        );
    }
}
pub(crate) fn color_grade() -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal {
            exposure: 0.1,
            post_saturation: 1.08,
            ..default()
        },
        shadows: ColorGradingSection {
            contrast: 0.99,
            lift: 0.008,
            ..default()
        },
        midtones: ColorGradingSection {
            contrast: 1.04,
            saturation: 1.02,
            ..default()
        },
        highlights: ColorGradingSection {
            contrast: 1.02,
            ..default()
        },
    }
}
const SKY_SIZE: u32 = 64;
const SKY_STEPS: usize = 96;
#[derive(Resource)]
struct PaintedSky {
    images: Vec<Handle<Image>>,
    index: usize,
}
fn sky_texels() -> Vec<(f32, f32)> {
    let mut texels = Vec::with_capacity((SKY_SIZE * SKY_SIZE * 6) as usize);
    for face in 0..6 {
        for y in 0..SKY_SIZE {
            for x in 0..SKY_SIZE {
                let u = (x as f32 + 0.5) / SKY_SIZE as f32 * 2. - 1.;
                let v = (y as f32 + 0.5) / SKY_SIZE as f32 * 2. - 1.;
                let direction = match face {
                    0 => Vec3::new(1., -v, -u),
                    1 => Vec3::new(-1., -v, u),
                    2 => Vec3::new(u, 1., v),
                    3 => Vec3::new(u, -1., -v),
                    4 => Vec3::new(u, -v, 1.),
                    _ => Vec3::new(-u, -v, -1.),
                }
                .normalize();
                // Small overlapping painted puffs, distributed in horizontal sky bands.
                // Angular shapes remain continuous across cube-face boundaries.
                let azimuth = direction.z.atan2(direction.x);
                let mut cloud = 0_f32;
                for cluster in 0..14 {
                    let heading = cluster as f32 * 2.399_963;
                    let height = 0.16 + ((cluster * 7) % 11) as f32 * 0.035;
                    for puff in 0..3 {
                        let dx = (azimuth - heading - (puff as f32 - 1.) * 0.095
                            + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let dy = direction.y - height - if puff == 1 { 0.027 } else { 0. };
                        let width = 0.1 + (cluster % 3) as f32 * 0.028;
                        let density = (-(dx / width).powi(2) - (dy / 0.052).powi(2)).exp();
                        cloud = cloud.max(density);
                    }
                }
                // A soft brush edge, evaluated once in direction space so cube
                // boundaries cannot introduce seams. No animated cloud noise.
                let brush = (direction.x * 27. + direction.z * 18. + direction.y * 19.).sin();
                texels.push((
                    direction.y.max(0.).sqrt(),
                    cloud * (0.94 + brush * 0.06),
                ));
            }
        }
    }
    texels
}
fn sky_blend(hour: f32) -> (f32, f32) {
    let altitude = ((hour - 6.) / 24. * std::f32::consts::TAU).sin();
    let day = ((altitude + 0.12) / 0.42).clamp(0., 1.);
    let sunset = (1. - (altitude.abs() / 0.45).clamp(0., 1.)) * day;
    (day, sunset)
}
fn sky_bytes(texels: &[(f32, f32)], hour: f32) -> Vec<u8> {
    let (day, sunset) = sky_blend(hour);
    let zenith = Vec3::new(0.012, 0.025, 0.065).lerp(Vec3::new(0.18, 0.42, 0.61), day);
    let horizon = Vec3::new(0.055, 0.075, 0.12)
        .lerp(Vec3::new(0.76, 0.8, 0.75), day)
        .lerp(Vec3::new(0.91, 0.54, 0.3), sunset * 0.7);
    let clouds = Vec3::new(0.06, 0.075, 0.11)
        .lerp(Vec3::new(0.89, 0.88, 0.79), day)
        .lerp(Vec3::new(0.96, 0.7, 0.43), sunset * 0.6);
    texels
        .iter()
        .flat_map(|&(height, cloud)| {
            let color = horizon.lerp(zenith, height).lerp(clouds, cloud * 0.76);
            [
                (color.x * 255.) as u8,
                (color.y * 255.) as u8,
                (color.z * 255.) as u8,
                255,
            ]
        })
        .collect()
}
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    clock: Res<WorldClock>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    let texels = sky_texels();
    let mut palette: HashMap<(u32, u32), Handle<Image>> = HashMap::new();
    // Preload the small palette sequence at startup. Gameplay only switches
    // handles; it never allocates/reuploads a sky texture during an encounter.
    let frames: Vec<_> = (0..SKY_STEPS)
        .map(|step| {
            let hour = step as f32 * 24. / SKY_STEPS as f32;
            let (day, sunset) = sky_blend(hour);
            let key = (day.to_bits(), sunset.to_bits());
            if let Some(handle) = palette.get(&key) {
                return handle.clone();
            }
            let mut image = Image::new(
                Extent3d {
                    width: SKY_SIZE,
                    height: SKY_SIZE,
                    depth_or_array_layers: 6,
                },
                TextureDimension::D2,
                sky_bytes(&texels, hour),
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_view_descriptor = Some(TextureViewDescriptor {
                dimension: Some(TextureViewDimension::Cube),
                ..default()
            });
            let handle = images.add(image);
            palette.insert(key, handle.clone());
            handle
        })
        .collect();
    let index = (clock.hour / 24. * SKY_STEPS as f32) as usize % SKY_STEPS;
    for camera in &cameras {
        commands.entity(camera).insert(Skybox {
            image: Some(frames[index].clone()),
            brightness: 1200.,
            ..default()
        });
    }
    commands.insert_resource(PaintedSky {
        images: frames,
        index,
    });
}
fn paint_sky(
    clock: Res<WorldClock>,
    weather: Option<Res<crate::weather::WeatherState>>,
    mut sky: ResMut<PaintedSky>,
    mut cameras: Query<&mut Skybox, With<GameCamera>>,
) {
    let index = (clock.hour / 24. * SKY_STEPS as f32) as usize % SKY_STEPS;
    let changed = sky.index != index;
    if changed {
        sky.index = index;
    }
    let transmission = weather
        .as_deref()
        .map_or(1., |weather| weather.sky_transmission());
    for mut camera in &mut cameras {
        if changed {
            let image = &sky.images[index];
            if camera.image.as_ref() != Some(image) {
                camera.image = Some(image.clone());
            }
        }
        // The preloaded painted day/night palette remains allocation-free;
        // actual moving cloud layers live in weather.rs above the environment.
        // Apply cover even when the clock has not advanced to another palette.
        let brightness = 1200. * transmission;
        if camera.brightness != brightness {
            camera.brightness = brightness;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloud_cover_updates_sky_brightness_without_advancing_the_day_palette() {
        let mut app = App::new();
        let clock = WorldClock::default();
        let index = (clock.hour / 24. * SKY_STEPS as f32) as usize % SKY_STEPS;
        let mut weather = crate::weather::WeatherState::default();
        weather.cloud_cover = 1.;
        weather.rain = 1.;
        weather.tornado = 1.;
        let expected = weather.sky_transmission() * 1200.;
        app.add_plugins(MinimalPlugins)
            .insert_resource(clock)
            .insert_resource(weather)
            .insert_resource(PaintedSky {
                images: vec![],
                index,
            })
            .add_systems(Update, paint_sky);
        let camera = app.world_mut().spawn((GameCamera, Skybox::default())).id();
        app.update();
        assert_eq!(
            app.world().get::<Skybox>(camera).unwrap().brightness,
            expected
        );
        app.world_mut()
            .resource_mut::<crate::weather::WeatherState>()
            .cloud_cover = 0.;
        app.update();
        assert!(app.world().get::<Skybox>(camera).unwrap().brightness > expected);
        assert_eq!(app.world().resource::<PaintedSky>().index, index);
    }

    #[test]
    fn painted_sky_has_six_faces_and_distinct_day_dusk_night_colors() {
        let texels = sky_texels();
        let day = sky_bytes(&texels, 12.);
        let dusk = sky_bytes(&texels, 18.);
        let night = sky_bytes(&texels, 0.);
        assert_eq!(day.len(), (SKY_SIZE * SKY_SIZE * 6 * 4) as usize);
        assert_ne!(day, dusk);
        assert_ne!(dusk, night);
        assert!(
            day.iter().map(|v| u64::from(*v)).sum::<u64>()
                > night.iter().map(|v| u64::from(*v)).sum::<u64>()
        );
        assert!(day.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
    }
}
