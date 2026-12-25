//! Draws the icons of the web and desktop builds from the blue gem, so that no image is made by hand. Run
//! `cargo test draw_icons -- --ignored` after changing how that gem looks, and commit the result.
//!
//! This follows `shade` in `gem.wesl`, without the fire and lightning, one ray at a time.

use super::{GemUniform, LOOKS, material, solid::EYE, solids};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageFormat,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::{fs, io::Cursor};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const BLUE: usize = 6;
/// Must match the constant in `gem.wesl`.
const SOFTNESS: f32 = 0.03;
/// As in `BACKING` in `mesh.rs`.
const OUTLINE: f32 = 0.028;
/// Rays per pixel, in each direction.
const RAYS: u32 = 6;
/// Behind the gem in the icons that have to be opaque.
const BACKDROP: &str = "#0a1020";

/// Where a ray enters the solid, and through which facet. `growth` moves all facets outwards.
fn enter(gem: &GemUniform, ray: Vec3, growth: f32) -> Option<(Vec3, usize)> {
    let eye = Vec3::Z * EYE;
    let (mut near, mut far, mut entry) = (0.0, f32::MAX, 0);
    for (index, facet) in gem.facets[..gem.facet_count as usize].iter().enumerate() {
        let speed = facet.truncate().dot(ray);
        let distance = (facet.w + growth - facet.truncate().dot(eye)) / speed;
        if speed > 0.0 {
            far = distance.min(far);
        } else if distance > near {
            (near, entry) = (distance, index);
        }
    }
    (near < far).then_some((eye + ray * near, entry))
}

/// The normal where a ray from inside leaves, blended near an edge.
fn exit(gem: &GemUniform, origin: Vec3, ray: Vec3) -> Vec3 {
    let facets = &gem.facets[..gem.facet_count as usize];
    let far = |facet: &Vec4| {
        let speed = facet.truncate().dot(ray);
        if speed < 0.0001 {
            100.0
        } else {
            (facet.w - facet.truncate().dot(origin)).max(0.0) / speed
        }
    };
    let nearest = facets.iter().map(far).fold(100.0, f32::min);
    facets
        .iter()
        .map(|facet| facet.truncate() * (-(far(facet) - nearest) / SOFTNESS).exp())
        .sum::<Vec3>()
        .normalize()
}

fn lit(facing: Vec3, lamps: &[Vec4]) -> f32 {
    lamps
        .iter()
        .map(|lamp| {
            let direction = lamp.truncate();
            lamp.w * (facing.dot(direction) - direction.length()).exp()
        })
        .sum()
}

/// The colour seen at a point of the picture, linear and premultiplied.
fn seen(gem: &GemUniform, at: Vec2) -> Vec4 {
    let ray = (at.extend(0.0) - Vec3::Z * EYE).normalize();
    let Some((p, facet)) = enter(gem, ray, 0.0) else {
        let is_outline = enter(gem, ray, OUTLINE).is_some();
        let edge = (gem.dark.to_vec3() * 0.25).extend(1.0) * 0.85;
        return if is_outline { edge } else { Vec4::ZERO };
    };
    let normal = gem.facets[facet].truncate();
    let near = (normal + gem.bend * p).normalize();
    let far = exit(gem, p, ray.refract(normal, gem.refraction));
    let light = gem.base + lit(far, &gem.behind) + lit(near, &gem.front);
    let color = gem
        .dark
        .to_vec3()
        .lerp(gem.mid.to_vec3(), light.clamp(0.0, 1.0))
        .lerp(gem.pale.to_vec3(), (light - 1.0).clamp(0.0, 1.0));
    let rim = ((gem.rim_start + normal.dot(ray)) / gem.rim_width).clamp(0.0, 1.0);
    let rim = rim * rim * (3.0 - 2.0 * rim);
    color.lerp(gem.rim.to_vec3(), rim).extend(1.0)
}

/// `reach` is how far the picture extends from the middle of the gem, in half cells.
fn draw(size: u32, reach: f32, backdrop: Option<&str>) -> Image {
    let gem = material(&solids()[BLUE], &LOOKS[BLUE], f32::MAX).uniform;
    let backdrop = backdrop.map_or(Vec4::ZERO, |hex| {
        LinearRgba::from(Srgba::hex(hex).unwrap()).to_vec4()
    });
    let rays = size * RAYS;
    let mut data = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let mut sum = Vec4::ZERO;
            for ray in 0..RAYS * RAYS {
                let place = UVec2::new(x * RAYS + ray % RAYS, y * RAYS + ray / RAYS);
                let at = ((place.as_vec2() + 0.5) / rays as f32 * 2.0 - 1.0) * reach;
                let color = seen(&gem, Vec2::new(at.x, -at.y));
                sum += color + backdrop * (1.0 - color.w);
            }
            let alpha = sum.w / (RAYS * RAYS) as f32;
            let color = (sum.truncate() / sum.w.max(0.0001)).extend(alpha);
            data.extend(Srgba::from(LinearRgba::from_vec4(color)).to_u8_array());
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    )
}

fn png(size: u32, reach: f32, backdrop: Option<&str>) -> Vec<u8> {
    let image = draw(size, reach, backdrop).try_into_dynamic().unwrap();
    let mut file = Cursor::new(Vec::new());
    let format = ImageFormat::Png.as_image_crate_format().unwrap();
    image.write_to(&mut file, format).unwrap();
    file.into_inner()
}

/// An icon file for Windows: a list of the pictures, then the pictures.
fn ico(sizes: &[u32], reach: f32) -> Vec<u8> {
    let pictures: Vec<_> = sizes.iter().map(|&size| png(size, reach, None)).collect();
    let mut list = Vec::new();
    list.extend([0, 1, sizes.len() as u16].map(u16::to_le_bytes).concat());
    let mut start = 6 + 16 * sizes.len();
    for (&size, picture) in sizes.iter().zip(&pictures) {
        // 256 is written as 0. Then no palette, one plane, and 32 bits per pixel.
        list.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        list.extend((picture.len() as u32).to_le_bytes());
        list.extend((start as u32).to_le_bytes());
        start += picture.len();
    }
    list.extend(pictures.concat());
    list
}

#[test]
#[ignore = "writes the icons in assets/web/icons and assets/desktop"]
fn draw_icons() {
    for (name, size, reach, backdrop) in [
        ("favicon", 64, 0.92, None),
        ("icon-192", 192, 0.96, None),
        ("icon-512", 512, 0.96, None),
        // Android may cut off all but a circle of 80% of the width.
        ("maskable-512", 512, 1.25, Some(BACKDROP)),
        // iOS paints anything transparent black.
        ("apple-touch-icon", 180, 1.12, Some(BACKDROP)),
    ] {
        let path = format!("{ROOT}/assets/web/icons/{name}.png");
        fs::write(path, png(size, reach, backdrop)).unwrap();
    }
    // The sizes that Windows shows at the usual scales of the screen.
    let icon = ico(&[16, 20, 24, 32, 40, 48, 64, 256], 0.92);
    fs::write(format!("{ROOT}/assets/desktop/icon.ico"), icon).unwrap();
}
