//! Bends the whole picture out of shape and back while one scene takes the place of another.
//! `portal.wesl` does the bending, and `game/transition.rs` says when.

use super::tape::Tape;
use crate::{
    game::{Style, Transition},
    graphics::material::shader_path,
    window::layout::MainCamera,
};
use bevy::{
    asset::embedded_asset,
    core_pipeline::{
        Core2d, Core2dSystems, FullscreenShader, fullscreen_material::fullscreen_material_system,
        tonemapping::tonemapping,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, FragmentState, Operations,
            PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, ShaderStages, ShaderType, SpecializedRenderPipeline,
            SpecializedRenderPipelines, Texture, TextureDescriptor, TextureDimension,
            TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewDescriptor,
            binding_types::{texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, ViewQuery},
        view::{ExtractedView, ViewTarget},
    },
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "portal.wesl");
    app.add_plugins((
        ExtractComponentPlugin::<Portal>::default(),
        UniformComponentPlugin::<Portal>::default(),
    ));
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .init_resource::<SpecializedRenderPipelines<PortalPipeline>>()
        .init_resource::<OldPicture>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(Render, prepare_pipeline.in_set(RenderSystems::Prepare))
        .add_systems(
            Core2d,
            // It swallows all the others.
            draw.in_set(Core2dSystems::PostProcess)
                .after(fullscreen_material_system::<Tape>)
                .before(tonemapping),
        );
}

/// Goes on the camera, but only during a transition, as it redraws the whole picture.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default, PartialEq)]
#[extract_app(RenderApp)]
pub struct Portal {
    /// The colour of its light, which is linear. The last number is not used.
    light: Vec4,
    /// From 0, for an untouched picture, to 1, when nothing of it is left.
    amount: f32,
    /// 1 while it closes, and -1 while it opens.
    way: f32,
    /// Which way it turns: 1 or -1.
    turn: f32,
    /// 0 for a whirl, 1 for a rush forwards, and 2 for a giant gem.
    kind: u32,
}

impl Portal {
    fn new(transition: &Transition) -> Self {
        let (light, turn, kind) = match transition.style() {
            Style::Gem => (Color::srgb(0.9, 0.9, 0.9), 1.0, 2),
            Style::Whirl => (Color::srgb(0.10, 0.80, 0.86), 1.0, 0),
            Style::Rush => (Color::srgb(1.0, 0.58, 0.18), 1.0, 1),
            Style::Unwind => (Color::srgb(0.48, 0.52, 1.0), -1.0, 0),
        };
        Self {
            light: light.to_linear().to_vec4(),
            amount: transition.amount(),
            way: if transition.is_closing() { 1.0 } else { -1.0 },
            turn,
            kind,
        }
    }
}

/// Bevy's `FullscreenMaterial` has only the picture itself, but this needs the old one as well.
#[derive(Resource)]
struct PortalPipeline {
    layout: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

impl SpecializedRenderPipeline for PortalPipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("portal_pipeline".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

#[derive(Component)]
struct PortalPipelineId(CachedRenderPipelineId);

/// The last picture of the old scene, kept for the gem to show while the new one is drawn.
#[derive(Resource, Default)]
struct OldPicture(Option<(Texture, TextureView)>);

fn init_pipeline(
    mut commands: Commands,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    commands.insert_resource(PortalPipeline {
        layout: BindGroupLayoutDescriptor::new(
            "portal_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (picture(), picture(), uniform_buffer::<Portal>(true)),
            ),
        ),
        fullscreen: fullscreen.clone(),
        shader: assets.load(shader_path!("graphics/effects/screen/portal.wesl")),
    });
}

fn prepare_pipeline(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    pipeline: Res<PortalPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<PortalPipeline>>,
    views: Query<(Entity, &ExtractedView), With<Portal>>,
) {
    for (entity, view) in &views {
        let id = pipelines.specialize(&cache, &pipeline, view.target_format);
        commands.entity(entity).insert(PortalPipelineId(id));
    }
}

fn draw(
    view: ViewQuery<(
        &ViewTarget,
        &Portal,
        &DynamicUniformIndex<Portal>,
        &PortalPipelineId,
    )>,
    cache: Res<PipelineCache>,
    pipeline: Res<PortalPipeline>,
    uniforms: Res<ComponentUniforms<Portal>>,
    mut old: ResMut<OldPicture>,
    mut context: RenderContext,
) {
    let (target, portal, index, id) = view.into_inner();
    let (Some(ready), Some(uniform)) = (
        cache.get_render_pipeline(id.0),
        uniforms.uniforms().binding(),
    ) else {
        return;
    };
    let post = target.post_process_write();
    let source = post.source_texture;
    // The window may have changed its size. If so while it opens, the old scene is lost, and is black.
    let fits = |(texture, _): &(Texture, TextureView)| {
        texture.size() == source.size() && texture.format() == source.format()
    };
    if !old.0.as_ref().is_some_and(fits) {
        let texture = context.render_device().create_texture(&TextureDescriptor {
            label: Some("old_picture"),
            size: source.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: source.format(),
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        old.0 = Some((texture, view));
    }
    let Some((old_texture, old_view)) = &old.0 else {
        return;
    };
    // Which picture is the last is only known once the scene has changed, so keep each.
    if portal.way > 0.0 {
        context.command_encoder().copy_texture_to_texture(
            source.as_image_copy(),
            old_texture.as_image_copy(),
            source.size(),
        );
    }
    let bind_group = context.render_device().create_bind_group(
        "portal_bind_group",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((post.source, old_view, uniform)),
    );
    let mut pass = context
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("portal_pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: post.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    pass.set_pipeline(ready);
    pass.set_bind_group(0, &bind_group, &[index.index()]);
    pass.draw(0..3, 0..1);
}

pub fn show(
    mut commands: Commands,
    time: Res<Time>,
    transition: Res<Transition>,
    camera: Single<(Entity, Option<&mut Portal>), With<MainCamera>>,
) {
    let (camera, old) = camera.into_inner();
    // It also runs for a moment at the start, so that the shader is ready when it is needed.
    if transition.amount() > 0.0 || time.elapsed_secs() <= 1.0 {
        let portal = Portal::new(&transition);
        if let Some(mut old) = old {
            old.set_if_neq(portal);
        } else {
            commands.entity(camera).insert(portal);
        }
    } else if old.is_some() {
        commands.entity(camera).remove::<Portal>();
    }
}
