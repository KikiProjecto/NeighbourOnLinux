//! Original painted PBR maps, made once per paint and shared by the whole house.
use crate::world::Paint;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::TAU;

const SURFACE_SIZE: u32 = 128;
const FABRIC_SIZE: u32 = 32;

#[derive(Clone, Copy)]
struct SurfaceSample {
    albedo: [f32; 3],
    height: f32,
    occlusion: f32,
    roughness: f32,
    metallic: f32,
}

fn smoothstep(a: f32, b: f32, value: f32) -> f32 {
    let t = ((value - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn painted_sample(paint: Paint, u: f32, v: f32) -> SurfaceSample {
    // Integer frequencies and periodic warping make every edge tile, including
    // height derivatives. No photographic inputs and no high-contrast speckle.
    let u = u.rem_euclid(1.);
    let v = v.rem_euclid(1.);
    let wash = (TAU * u).sin() * (TAU * v).cos();
    let brush = (TAU * (v * 6. + (TAU * u).sin() * 0.06)).sin();
    let grain = (TAU * (u * 17. + v * 13.)).sin() * (TAU * (u * 11. - v * 19.)).cos();
    let mut sample = SurfaceSample {
        albedo: [0.97; 3],
        height: brush * 0.00035 + grain * 0.00005,
        occlusion: 1.,
        roughness: 0.74,
        metallic: 0.,
    };
    let (shade, tint) = match paint {
        Paint::Wood | Paint::DarkWood | Paint::Trunk => {
            let rings =
                (TAU * (v * 6. + (TAU * u).sin() * 0.13) + (TAU * u * 2.).sin() * 0.45).sin();
            let pore = 1. - smoothstep(0.025, 0.16, rings.abs());
            sample.height = rings * 0.0013 - pore * 0.0009 + grain * 0.00004;
            sample.occlusion = 1. - pore * 0.055;
            sample.roughness = if matches!(paint, Paint::Trunk) {
                0.87 + rings * 0.045
            } else {
                0.65 + rings * 0.07 + pore * 0.035
            };
            (
                0.955 + rings * 0.022 + wash * 0.012 - pore * 0.025,
                [0.012, 0., -0.012],
            )
        }
        Paint::Roof => {
            let row = (v * 4.).floor();
            let course = (v * 4.).fract();
            let joint = (u * 4. + row * 0.5).fract();
            let seam =
                (1. - smoothstep(0.025, 0.10, course)).max(1. - smoothstep(0.018, 0.075, joint));
            sample.height = -seam * 0.003 + course * 0.0005 + brush * 0.0001;
            sample.occlusion = 1. - seam * 0.09;
            sample.roughness = 0.86 + seam * 0.08 + wash * 0.025;
            (
                0.96 - seam * 0.075 - course * 0.015 + wash * 0.012,
                [0.01, 0., -0.008],
            )
        }
        Paint::Wallpaper => {
            let row = (v * 4.).floor();
            let a = (u * 4. + row * 0.5).fract() - 0.5;
            let b = (v * 4.).fract() - 0.5;
            let pod = a.abs() + b.abs() * 0.65;
            let ink = smoothstep(0.16, 0.18, pod) * (1. - smoothstep(0.22, 0.24, pod));
            let stem =
                (1. - smoothstep(0.018, 0.035, a.abs())) * (1. - smoothstep(0.30, 0.34, b.abs()));
            let print = ink.max(stem);
            sample.height = print * 0.00025 + brush * 0.00015;
            sample.roughness = 0.85 - print * 0.035 + wash * 0.02;
            (
                0.975 - print * 0.095 + wash * 0.01,
                [-print * 0.035, -print * 0.012, print * 0.015],
            )
        }
        Paint::Concrete | Paint::Road => {
            let aggregate = (TAU * (u * 7. + v * 5.)).sin() * (TAU * (u * 5. - v * 7.)).cos();
            sample.height = aggregate * 0.00065 + grain * 0.00018;
            sample.occlusion = 0.985 + aggregate * 0.015;
            sample.roughness = if matches!(paint, Paint::Road) {
                0.92
            } else {
                0.85
            } + aggregate * 0.045;
            (
                0.97 + wash * 0.016 + aggregate * 0.012,
                [0.002, 0.003, -0.003],
            )
        }
        Paint::Grass | Paint::Leaf => {
            let veins = (TAU * (u * 3. - v * 2.)).sin();
            sample.height = veins * 0.00065 + brush * 0.0003;
            sample.roughness = if matches!(paint, Paint::Leaf) {
                0.73
            } else {
                0.93
            } + veins * 0.035;
            (0.96 + wash * 0.02 + veins * 0.012, [-0.008, 0.008, -0.012])
        }
        Paint::Metal => {
            sample.height = brush * 0.00018 + grain * 0.000025;
            sample.roughness = 0.42 + brush * 0.055 + wash * 0.035;
            sample.metallic = 0.62 + wash * 0.06;
            (0.98 + brush * 0.008 + wash * 0.012, [-0.003, 0., 0.003])
        }
        _ => {
            // Broad, quiet rubs keep blue/red/key colors readable. Relief and
            // gloss carry most of the detail instead of painted fake shadows.
            let rub = (TAU * (u * 2. + v)).sin().powi(12) * brush.max(0.).powi(4);
            sample.height = brush * 0.00045 - rub * 0.00055 + grain * 0.000035;
            sample.roughness = 0.67 + wash * 0.045 + rub * 0.08;
            (
                0.975 + wash * 0.012 + brush * 0.006 - rub * 0.022,
                [0.004, 0., -0.004],
            )
        }
    };
    sample.albedo = tint.map(|channel| (shade + channel).clamp(0., 1.));
    sample
}

fn byte(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

fn normal_texel(heights: &[f32], x: usize, y: usize) -> [u8; 4] {
    let step = 1. / SURFACE_SIZE as f32;
    let size = SURFACE_SIZE as usize;
    let left = y * size + (x + size - 1) % size;
    let right = y * size + (x + 1) % size;
    let down = ((y + size - 1) % size) * size + x;
    let up = ((y + 1) % size) * size + x;
    let dx = (heights[right] - heights[left]) / (2. * step);
    let dy = (heights[up] - heights[down]) / (2. * step);
    // OpenGL/right-handed tangent normals; never upload these as sRGB.
    let normal = Vec3::new(-dx, -dy, 1.).normalize();
    [
        byte(normal.x * 0.5 + 0.5),
        byte(normal.y * 0.5 + 0.5),
        byte(normal.z * 0.5 + 0.5),
        255,
    ]
}

fn image(bytes: Vec<u8>, size: u32, srgb: bool, images: &mut Assets<Image>) -> Handle<Image> {
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        if srgb {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    images.add(image)
}

fn fabric_texel(x: u32, y: u32) -> [u8; 4] {
    // Preserve the original character weave exactly.
    let hash = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
    let shade = 242. + (hash % 11) as f32 - 5. + if (x + y).is_multiple_of(2) { 4. } else { -5. };
    [
        shade.clamp(0., 255.) as u8,
        shade.clamp(0., 255.) as u8,
        shade.clamp(0., 255.) as u8,
        255,
    ]
}

pub fn surface(paint: Paint, images: &mut Assets<Image>) -> StandardMaterial {
    let mut material = StandardMaterial {
        base_color: paint.color(),
        perceptual_roughness: match paint {
            Paint::Glass => 0.19,
            Paint::Skin => 0.7,
            _ => 0.88,
        },
        reflectance: if matches!(
            paint,
            Paint::Glass | Paint::Skin | Paint::Hair | Paint::Vest | Paint::Pants
        ) {
            0.5
        } else {
            0.42
        },
        emissive: if matches!(paint, Paint::Glow) {
            LinearRgba::rgb(3., 1.5, 0.4)
        } else {
            LinearRgba::BLACK
        },
        ..default()
    };
    if matches!(paint, Paint::Vest | Paint::Pants) {
        let mut bytes = Vec::with_capacity((FABRIC_SIZE * FABRIC_SIZE * 4) as usize);
        for y in 0..FABRIC_SIZE {
            for x in 0..FABRIC_SIZE {
                bytes.extend_from_slice(&fabric_texel(x, y));
            }
        }
        material.base_color_texture = Some(image(bytes, FABRIC_SIZE, true, images));
        return material;
    }
    if matches!(
        paint,
        Paint::Glass | Paint::Skin | Paint::Hair | Paint::Glow
    ) {
        return material;
    }
    let capacity = (SURFACE_SIZE * SURFACE_SIZE * 4) as usize;
    let mut albedo = Vec::with_capacity(capacity);
    let mut orm = Vec::with_capacity(capacity);
    let mut heights = Vec::with_capacity((SURFACE_SIZE * SURFACE_SIZE) as usize);
    for y in 0..SURFACE_SIZE {
        for x in 0..SURFACE_SIZE {
            let u = (x as f32 + 0.5) / SURFACE_SIZE as f32;
            let v = (y as f32 + 0.5) / SURFACE_SIZE as f32;
            let sample = painted_sample(paint, u, v);
            heights.push(sample.height);
            albedo.extend_from_slice(&[
                byte(sample.albedo[0]),
                byte(sample.albedo[1]),
                byte(sample.albedo[2]),
                255,
            ]);
            // Bevy reads AO from R, perceptual roughness from G, metal from B.
            orm.extend_from_slice(&[
                byte(sample.occlusion),
                byte(sample.roughness),
                byte(sample.metallic),
                255,
            ]);
        }
    }
    let mut normals = Vec::with_capacity(capacity);
    for y in 0..SURFACE_SIZE as usize {
        for x in 0..SURFACE_SIZE as usize {
            normals.extend_from_slice(&normal_texel(&heights, x, y));
        }
    }
    material.base_color_texture = Some(image(albedo, SURFACE_SIZE, true, images));
    material.normal_map_texture = Some(image(normals, SURFACE_SIZE, false, images));
    let packed = image(orm, SURFACE_SIZE, false, images);
    material.occlusion_texture = Some(packed.clone());
    material.metallic_roughness_texture = Some(packed);
    // Texture channels contain the actual values; scalar factors must be one.
    material.perceptual_roughness = 1.;
    material.metallic = 1.;
    material.clearcoat = match paint {
        Paint::Wood | Paint::DarkWood => 0.14,
        Paint::Metal => 0.10,
        Paint::Roof
        | Paint::Wallpaper
        | Paint::Trunk
        | Paint::Grass
        | Paint::Road
        | Paint::Concrete => 0.,
        _ => 0.06,
    };
    material.clearcoat_perceptual_roughness = 0.42;
    material
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbr_channels_have_correct_color_space_and_share_one_packed_image() {
        let mut images = Assets::<Image>::default();
        let material = surface(Paint::Wood, &mut images);
        assert_eq!(material.base_color, Paint::Wood.color());
        assert_eq!(images.len(), 3);
        let albedo = images
            .get(material.base_color_texture.as_ref().unwrap())
            .unwrap();
        let normal = images
            .get(material.normal_map_texture.as_ref().unwrap())
            .unwrap();
        let orm = images
            .get(material.metallic_roughness_texture.as_ref().unwrap())
            .unwrap();
        assert_eq!(
            albedo.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        assert_eq!(normal.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert_eq!(orm.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert_eq!(
            material.occlusion_texture,
            material.metallic_roughness_texture
        );
        assert_eq!(normal.texture_descriptor.size.width, 128);
        for texel in normal.data.as_ref().unwrap().as_chunks::<4>().0 {
            let normal =
                Vec3::new(texel[0] as f32, texel[1] as f32, texel[2] as f32) / 127.5 - Vec3::ONE;
            assert!((normal.length() - 1.).abs() < 0.012);
            assert!(normal.z > 0.85);
        }
        for texel in orm.data.as_ref().unwrap().as_chunks::<4>().0 {
            assert!(texel[0] >= 230, "AO must not crush room shadows");
            assert!((130..=245).contains(&texel[1]));
            assert_eq!(texel[2], 0, "varnished wood remains a dielectric");
        }
    }

    #[test]
    fn painted_maps_tile_and_keep_gameplay_colors_and_original_fabric() {
        let mut images = Assets::<Image>::default();
        for paint in Paint::ALL {
            let material = surface(paint, &mut images);
            assert_eq!(material.base_color, paint.color());
            if matches!(paint, Paint::Vest | Paint::Pants) {
                let weave = images
                    .get(material.base_color_texture.as_ref().unwrap())
                    .unwrap();
                assert_eq!(weave.texture_descriptor.size.width, 32);
                assert_eq!(&weave.data.as_ref().unwrap()[..4], &fabric_texel(0, 0));
                assert!(material.normal_map_texture.is_none());
            }
            for (u, v) in [(0.02, 0.13), (0.37, 0.49), (0.83, 0.91)] {
                let a = painted_sample(paint, u, v);
                let b = painted_sample(paint, u + 1., v + 1.);
                assert!((a.height - b.height).abs() < 0.00001);
                assert!((a.roughness - b.roughness).abs() < 0.0001);
            }
        }
    }
}
