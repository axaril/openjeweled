//! Draws thin lines and small marks in space. A [`Drawing`] collects them, and `linework.wesl` tilts
//! the whole and blurs what is out of focus.

use super::{Backdrop, figures::figure};
use crate::{
    Frame,
    graphics::material::{blend_premultiplied, shader_path},
    window::layout::{MainCamera, Orientation, z},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    math::Affine3A,
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        VertexFormat,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};
use std::f32::consts::TAU;

// Must match the constants in `linework.wesl`.
const LINE: f32 = 0.0;
const DISC: f32 = 1.0;
const SQUARE: f32 = 2.0;

/// Longer lines are divided, as the blur changes along them.
const LONGEST: f32 = 70.0;
/// More than any blur.
const MOST_BLUR: f32 = 1000.0;

const BEFORE: MeshVertexAttribute =
    MeshVertexAttribute::new("Linework_Before", 0x6a65_7701, VertexFormat::Float32x3);
const AFTER: MeshVertexAttribute =
    MeshVertexAttribute::new("Linework_After", 0x6a65_7702, VertexFormat::Float32x3);
const STROKE: MeshVertexAttribute =
    MeshVertexAttribute::new("Linework_Stroke", 0x6a65_7703, VertexFormat::Float32x4);
const PAINT: MeshVertexAttribute =
    MeshVertexAttribute::new("Linework_Paint", 0x6a65_7704, VertexFormat::Float32x4);

/// How something is drawn.
#[derive(Clone, Copy)]
pub struct Ink {
    /// Of a line, in units of the design space.
    pub width: f32,
    pub light: f32,
    /// 0 for the first colour of the [`View`], and 1 for the second.
    pub tint: f32,
    /// How often it goes around the middle in an hour. Must be a whole number, see `linework.wesl`.
    pub spin: i32,
}

/// How a drawing is looked at.
pub struct View {
    /// Turned about the axis towards the player first, then x, then y, in degrees.
    pub roll: f32,
    pub pitch: f32,
    pub yaw: f32,
    /// How much larger it is than drawn.
    pub zoom: f32,
    /// The distance of the eye. Less gives more perspective.
    pub eye: f32,
    /// What is in focus, by how much larger than at the middle it appears.
    pub focus: f32,
    pub blur: f32,
    /// How bright all of it is.
    pub light: f32,
    pub colors: [&'static str; 2],
    /// How much blur there is towards the edges of the window, besides that of the lens.
    pub edge_blur: f32,
    /// Where the middle is, compared with that of the window, with y upwards.
    pub landscape: Vec2,
    pub portrait: Vec2,
}

/// Lines and marks, in a space with the middle at the origin and z out of the paper.
#[derive(Default)]
pub struct Drawing {
    /// Applied to all that is added.
    pub place: Affine3A,
    positions: Vec<Vec3>,
    before: Vec<Vec3>,
    after: Vec<Vec3>,
    strokes: Vec<Vec4>,
    paints: Vec<Vec4>,
    indices: Vec<u32>,
}

/// How far a line can be blurred before it folds over itself: up to about halfway to the middle of its tightest
/// bend, or along the shorter side of a sharp corner. Not all the way, as a tilt makes bends tighter. Each item is a point with those before and after it.
fn room(points: impl Iterator<Item = [Vec3; 3]>) -> f32 {
    /// Bends by more than this are corners, in radians.
    const CORNER: f32 = 0.5;
    points
        .map(|[before, here, after]| {
            let (from, to) = (here - before, after - here);
            let shorter = from.length().min(to.length());
            let bend = from.angle_between(to);
            if bend > CORNER {
                0.6 * shorter
            } else {
                0.45 * shorter / bend.max(1e-3)
            }
        })
        .fold(MOST_BLUR, f32::min)
}

/// The point at an angle in turns, clockwise from the top.
pub fn polar(radius: f32, turn: f32) -> Vec3 {
    let (sin, cos) = (turn * TAU).sin_cos();
    Vec3::new(radius * sin, radius * cos, 0.0)
}

impl Drawing {
    /// Do this `n` times, turned about the middle by an equal part of the circle each time.
    pub fn around(&mut self, n: usize, mut draw: impl FnMut(&mut Self, usize)) {
        let place = self.place;
        for i in 0..n {
            let angle = -TAU * i as f32 / n as f32;
            self.place = place * Affine3A::from_rotation_z(angle);
            draw(self, i);
        }
        self.place = place;
    }

    /// Do this somewhere else.
    pub fn placed(&mut self, at: Affine3A, draw: impl FnOnce(&mut Self)) {
        let place = self.place;
        self.place = place * at;
        draw(self);
        self.place = place;
    }

    /// A line through these points. `light` gives how bright it is compared with the ink, from 0 at its start to 1
    /// at its end.
    pub fn fading(&mut self, ink: Ink, points: &[Vec3], light: impl Fn(f32) -> f32) {
        self.stroke(ink, points, false, light);
    }

    pub fn open(&mut self, ink: Ink, points: &[Vec3]) {
        self.stroke(ink, points, false, |_| 1.0);
    }

    pub fn closed(&mut self, ink: Ink, points: &[Vec3]) {
        self.stroke(ink, points, true, |_| 1.0);
    }

    fn stroke(&mut self, ink: Ink, points: &[Vec3], is_closed: bool, light: impl Fn(f32) -> f32) {
        let corners: Vec<Vec3> = points
            .iter()
            .map(|&p| self.place.transform_point3(p))
            .collect();
        let mut line = Vec::new();
        let next = corners.iter().skip(1).chain(corners.first());
        for (i, (&from, &to)) in corners.iter().zip(next).enumerate() {
            if i + 1 == corners.len() && !is_closed {
                line.push(from);
                break;
            }
            let parts = (from.distance(to) / LONGEST).ceil().max(1.0) as usize;
            line.extend((0..parts).map(|part| from.lerp(to, part as f32 / parts as f32)));
        }
        let n = line.len();
        // One that is closed ends with its first point again.
        let count = n + usize::from(is_closed);
        let around = |i: usize| {
            let here = line[i % n];
            if is_closed {
                return [line[(i + n - 1) % n], here, line[(i + 1) % n]];
            }
            // Before the first point and after the last, it would go straight on.
            let before = if i == 0 {
                here * 2.0 - line[1]
            } else {
                line[i - 1]
            };
            let after = if i + 1 == n {
                here * 2.0 - line[n - 2]
            } else {
                line[i + 1]
            };
            [before, here, after]
        };
        let room = room((0..count).map(around));
        // Each point, with a cap before the first and after the last if it is open.
        let cap = |i: usize, end: f32| (!is_closed).then_some((i, end));
        let rows = (cap(0, -1.0).into_iter())
            .chain((0..count).map(|i| (i, 0.0)))
            .chain(cap(n - 1, 1.0));
        let first = self.positions.len() as u32;
        let mut row = 0;
        for (i, end) in rows {
            let along = i as f32 / (count - 1).max(1) as f32;
            for side in [-1.0, 1.0] {
                let stroke = Vec4::new(end, side, ink.width / 2.0, LINE);
                self.vertex(around(i), stroke, ink, light(along), room);
            }
            if row > 0 {
                let corner = first + 2 * (row - 1);
                self.indices
                    .extend([0, 1, 2, 2, 1, 3].map(|offset| corner + offset));
            }
            row += 1;
        }
    }

    pub fn disc(&mut self, ink: Ink, at: Vec3, radius: f32) {
        self.mark(ink, at, radius, 0.0, DISC);
    }

    /// A square standing on its corner, seen from the middle of the drawing. `radius` is that of its corners.
    pub fn diamond(&mut self, ink: Ink, at: Vec3, radius: f32) {
        self.mark(ink, at, radius / 2.0_f32.sqrt(), TAU / 8.0, SQUARE);
    }

    fn mark(&mut self, ink: Ink, at: Vec3, radius: f32, angle: f32, shape: f32) {
        let outwards = Vec2::new(at.x, at.y).try_normalize().unwrap_or(Vec2::Y);
        let y_axis = Vec2::from_angle(angle).rotate(outwards).extend(0.0);
        let x_axis = Vec3::new(y_axis.y, -y_axis.x, 0.0);
        let [here, x, y] = [at, at + x_axis, at + y_axis].map(|p| self.place.transform_point3(p));
        let first = self.positions.len() as u32;
        for (corner_x, corner_y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let stroke = Vec4::new(corner_x, corner_y, radius, shape);
            self.vertex([y, here, x], stroke, ink, 1.0, MOST_BLUR);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|offset| first + offset));
    }

    fn vertex(
        &mut self,
        [before, here, after]: [Vec3; 3],
        stroke: Vec4,
        ink: Ink,
        light: f32,
        room: f32,
    ) {
        self.positions.push(here);
        self.before.push(before);
        self.after.push(after);
        self.strokes.push(stroke);
        self.paints.push(Vec4::new(
            ink.light * light,
            ink.tint,
            ink.spin as f32,
            room,
        ));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(BEFORE, self.before)
        .with_inserted_attribute(AFTER, self.after)
        .with_inserted_attribute(STROKE, self.strokes)
        .with_inserted_attribute(PAINT, self.paints)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Must match `Look` in `linework.wesl`, which explains the fields.
#[derive(ShaderType, Clone, Copy)]
struct Look {
    turn_x: Vec4,
    turn_y: Vec4,
    turn_z: Vec4,
    lens: Vec4,
    colors: [Vec4; 2],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct LineworkMaterial {
    #[uniform(0)]
    look: Look,
}

impl From<&View> for LineworkMaterial {
    fn from(view: &View) -> Self {
        let turn = Mat3::from_rotation_y(view.yaw.to_radians())
            * Mat3::from_rotation_x(view.pitch.to_radians())
            * Mat3::from_rotation_z(view.roll.to_radians());
        let colors = view.colors.map(|hex| {
            let color = Srgba::hex(hex).expect("the colours are written as hex");
            LinearRgba::from(color).to_vec4() * view.light
        });
        Self {
            look: Look {
                turn_x: turn.x_axis.extend(0.0),
                turn_y: turn.y_axis.extend(0.0),
                turn_z: turn.z_axis.extend(0.0),
                lens: Vec4::new(view.eye, view.focus, view.blur, view.edge_blur),
                colors,
            },
        }
    }
}

impl Material2d for LineworkMaterial {
    fn vertex_shader() -> ShaderRef {
        shader_path!("graphics/background/linework.wesl").into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            BEFORE.at_shader_location(1),
            AFTER.at_shader_location(2),
            STROKE.at_shader_location(3),
            PAINT.at_shader_location(4),
        ])?];
        blend_premultiplied(descriptor);
        Ok(())
    }
}

/// The drawing on show, with its places in landscape and in portrait.
#[derive(Component)]
struct Linework {
    landscape: Vec2,
    portrait: Vec2,
    zoom: f32,
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "linework.wesl");
    app.add_plugins(Material2dPlugin::<LineworkMaterial>::default())
        .add_systems(
            Update,
            (show.run_if(resource_changed::<Backdrop>), follow_window)
                .chain()
                .after(Frame::Draw),
        );
}

/// Only the one on show is kept, and it is quick to make.
fn show(
    mut commands: Commands,
    backdrop: Res<Backdrop>,
    old: Query<Entity, With<Linework>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<LineworkMaterial>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (drawing, view) = figure(*backdrop);
    commands.spawn((
        Linework {
            landscape: view.landscape,
            portrait: view.portrait,
            zoom: view.zoom,
        },
        Mesh2d(meshes.add(drawing.mesh())),
        MeshMaterial2d(materials.add(LineworkMaterial::from(&view))),
        // The shader moves it out of the box that this goes by.
        NoFrustumCulling,
        Transform::default(),
    ));
}

fn follow_window(
    orientation: Res<Orientation>,
    camera: Single<&Transform, (With<MainCamera>, Without<Linework>)>,
    mut lineworks: Query<(&Linework, &mut Transform)>,
) {
    for (linework, mut place) in &mut lineworks {
        let offset = match *orientation {
            Orientation::Landscape => linework.landscape,
            Orientation::Portrait => linework.portrait,
        };
        let middle = camera.translation.truncate() + offset;
        let zoom = Vec3::new(linework.zoom, linework.zoom, 1.0);
        place
            .set_if_neq(Transform::from_translation(middle.extend(z::BACKGROUND)).with_scale(zoom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_sound_and_light() {
        for backdrop in Backdrop::LEVELS.into_iter().chain([Backdrop::Dial]) {
            let (drawing, view) = figure(backdrop);
            let _ = LineworkMaterial::from(&view);
            let count = drawing.positions.len();
            println!("{backdrop:?}: {count} vertices");
            assert!((1000..60_000).contains(&count), "{backdrop:?}: {count}");
            assert!(drawing.indices.iter().all(|&i| (i as usize) < count));
            let all = [&drawing.positions, &drawing.before, &drawing.after];
            assert!(all.into_iter().flatten().all(|p| p.is_finite()));
            assert!(drawing.paints.iter().all(|p| p.y == 0.0 || p.y == 1.0));
            assert!(drawing.paints.iter().all(|p| p.z != 0.0), "all of it turns");
        }
    }
}
