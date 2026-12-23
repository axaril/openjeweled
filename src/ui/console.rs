//! The hint button, the menu button and what they are set in, drawn by `console.wesl`.

use super::{Button, HINT, HINT_RADIUS, MENU, MENU_RADIUS};
use crate::{
    Frame,
    game::{Action, Game},
    layout::{at, z},
    material::blend_premultiplied,
};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

const SIZE: Vec2 = Vec2::new(290.0, 440.0);
const MIDDLE: Vec2 = Vec2::new(HINT.x, 904.0);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "console.wesl");
    app.add_plugins(Material2dPlugin::<ConsoleMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, update.in_set(Frame::Draw));
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct ConsoleMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Console` in `console.wesl`, which explains it.
#[derive(Clone, Copy, PartialEq, ShaderType)]
struct Look {
    middle: Vec2,
    charge: f32,
    padding: f32,
    hint: Vec4,
    menu: Vec4,
}

impl Look {
    fn new(charge: f32, over_hint: bool, over_menu: bool) -> Self {
        let ball = |center: Vec2, radius: f32, over: bool| {
            Vec4::new(MIDDLE.y - center.y, radius, f32::from(over), 0.0)
        };
        Self {
            middle: at(MIDDLE.x, MIDDLE.y, 0.0).translation.xy(),
            charge,
            padding: 0.0,
            hint: ball(HINT, HINT_RADIUS, over_hint),
            menu: ball(MENU, MENU_RADIUS, over_menu),
        }
    }
}

impl Material2d for ConsoleMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://jewels/ui/console.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        blend_premultiplied(descriptor);
        Ok(())
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ConsoleMaterial>>,
) {
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::from_size(SIZE))),
        MeshMaterial2d(materials.add(ConsoleMaterial {
            look: Look::new(1.0, false, false),
        })),
        at(MIDDLE.x, MIDDLE.y, z::HUD),
    ));
}

/// Shows how far the hint has recharged and which button the pointer is over.
fn update(
    game: Res<Game>,
    buttons: Query<&Button>,
    console: Single<&MeshMaterial2d<ConsoleMaterial>>,
    mut materials: ResMut<Assets<ConsoleMaterial>>,
) {
    let over = |action| buttons.iter().any(|b| b.over && b.action == action);
    let look = Look::new(
        game.hint_charge(),
        over(Action::Hint),
        over(Action::OpenMenu),
    );
    // Changing a material uploads it again, so only when needed.
    if materials.get(&console.0).is_some_and(|m| m.look != look)
        && let Some(mut material) = materials.get_mut(&console.0)
    {
        material.look = look;
    }
}
