//! The framed panels that everything else is on, drawn by `panel.wesl`.

use super::{DEBUG_PANEL, Places, When};
use crate::{
    layout::{BOARD, BOARD_SIZE, FOOTER, HEADER, Orientation, SIDEBAR, at, z},
    material::premultiplied_material,
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    sprite_render::Material2dPlugin,
};

/// Room around a panel for its brackets and its shadow.
const MARGIN: f32 = 20.0;
/// In landscape. It is larger in portrait, by [`Places::scale`].
pub const DIALOG_SIZE: Vec2 = Vec2::new(460.0, 390.0);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "panel.wesl");
    app.add_plugins(Material2dPlugin::<PanelMaterial>::default())
        .add_systems(Startup, setup);
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PanelMaterial {
    #[uniform(0)]
    look: Look,
}

/// Must match `Look` in `panel.wesl`, which explains it.
#[derive(Clone, Copy, ShaderType)]
struct Look {
    middle: Vec2,
    half_size: Vec2,
    sidebar: f32,
    opacity: f32,
    // WebGL wants the size to be a multiple of 16 bytes, which it is with these.
    header: f32,
    footer: f32,
}

/// The parts of a panel that are tinted.
#[derive(Clone, Copy, Default)]
struct Tinted {
    sidebar: f32,
    header: f32,
    footer: f32,
}

premultiplied_material!(PanelMaterial, fragment "ui/panel.wesl");

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PanelMaterial>>,
) {
    let mut panel = |area: Rect, tinted: Tinted, opacity: f32, z: f32| {
        let size = area.size();
        let place = at(area.center(), z);
        let look = Look {
            middle: place.translation.xy(),
            half_size: size / 2.0,
            sidebar: tinted.sidebar,
            opacity,
            header: tinted.header,
            footer: tinted.footer,
        };
        (
            Mesh2d(meshes.add(Rectangle::from_size(size + 2.0 * MARGIN))),
            MeshMaterial2d(materials.add(PanelMaterial { look })),
            place,
        )
    };
    for on in Orientation::ALL {
        // The board shares one with what is beside it, or above and below it.
        let tinted = match on {
            Orientation::Landscape => Tinted {
                sidebar: SIDEBAR,
                ..default()
            },
            Orientation::Portrait => Tinted {
                header: HEADER,
                footer: FOOTER,
                ..default()
            },
        };
        let area = Rect::from_corners(
            BOARD - Vec2::new(tinted.sidebar, tinted.header),
            BOARD + BOARD_SIZE + Vec2::Y * tinted.footer,
        );
        commands.spawn((When::InGame.on(on), panel(area, tinted, 0.78, z::PANEL)));
        let places = Places::of(on);
        let dialog = Rect::from_center_size(places.middle, DIALOG_SIZE * places.scale);
        commands.spawn((
            When::Menu.on(on),
            panel(dialog, Tinted::default(), 1.0, z::DIALOG + 1.0),
        ));
    }
    // In landscape these buttons are on the sidebar.
    let tinted = Tinted {
        header: DEBUG_PANEL.height(),
        ..default()
    };
    commands.spawn((
        When::Debug.on(Orientation::Portrait),
        panel(DEBUG_PANEL, tinted, 0.78, z::PANEL),
    ));
}
