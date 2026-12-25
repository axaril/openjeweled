//! What the materials and their shaders have in common. `common.wesl` is the shader side,
//! `bolt.wesl` draws lightning for several of them, and `fire.wesl` has the fire of some.

use bevy::{
    prelude::*,
    render::render_resource::{BlendState, RenderPipelineDescriptor},
    shader::load_shader_library,
};

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "common.wesl");
    load_shader_library!(app, "bolt.wesl");
    load_shader_library!(app, "fire.wesl");
    #[cfg(windows)]
    app.add_systems(PreUpdate, fix_sprites_on_directx);
}

/// Works around a bug that draws sprites in the wrong places on DirectX 12. The shader compiler adds the
/// number of the first instance wherever a shader reads `instance_index`. Bevy's shader for sprites gives
/// it a name with `let`, and then it is added again wherever that name is used. A `var` is spared this.
/// If a later version of Bevy has another shader, this does nothing.
#[cfg(windows)]
fn fix_sprites_on_directx(
    mut events: MessageReader<AssetEvent<Shader>>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    use bevy::shader::Source;

    const NAMED: &str = "let instance_index = vertex.instance_index;";
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let is_affected = |shader: &Shader| {
            shader.path.ends_with("sprite_mesh/sprite_material.wesl")
                && matches!(&shader.source, Source::Wesl(text) if text.contains(NAMED))
        };
        if shaders.get(*id).is_some_and(is_affected)
            && let Some(mut shader) = shaders.get_mut(*id)
            && let Source::Wesl(text) = &mut shader.source
        {
            *text = text.replace(NAMED, &NAMED.replacen("let", "var", 1)).into();
        }
    }
}

/// Where Bevy finds a shader that is compiled into the program, by its path in `src/`. A file that
/// does not exist is a compile error. The plugin that uses it must also call `embedded_asset!`.
macro_rules! shader_path {
    ($path:literal) => {{
        const _: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/", $path));
        concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", $path)
    }};
}
pub(crate) use shader_path;

/// Implements `Material2d` for a material whose shader gives colours that are premultiplied by
/// their alpha, see [`blend_premultiplied`]. The path is that of the shader in `src/`. It has a
/// fragment shader, and a vertex shader as well if it says so.
///
/// `premultiplied_material!(FlameMaterial, vertex + fragment "graphics/gem/flame.wesl");`
macro_rules! premultiplied_material {
    ($material:ty, fragment $path:literal) => {
        $crate::graphics::material::premultiplied_material!(@impl $material, $path,);
    };
    ($material:ty, vertex + fragment $path:literal) => {
        $crate::graphics::material::premultiplied_material!(@impl $material, $path,
            fn vertex_shader() -> bevy::shader::ShaderRef {
                $crate::graphics::material::shader_path!($path).into()
            }
        );
    };
    (@impl $material:ty, $path:literal, $($vertex_shader:item)?) => {
        impl bevy::sprite_render::Material2d for $material {
            $($vertex_shader)?

            fn fragment_shader() -> bevy::shader::ShaderRef {
                $crate::graphics::material::shader_path!($path).into()
            }

            fn alpha_mode(&self) -> bevy::sprite_render::AlphaMode2d {
                bevy::sprite_render::AlphaMode2d::Blend
            }

            fn specialize(
                _: &bevy::sprite_render::Material2dPipeline,
                descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
                _: &bevy::mesh::MeshVertexBufferLayoutRef,
                _: bevy::sprite_render::Material2dKey<Self>,
            ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
                $crate::graphics::material::blend_premultiplied(descriptor);
                Ok(())
            }
        }
    };
}
pub(crate) use premultiplied_material;

/// Blend colours that are premultiplied by their alpha, which lets one quad both cover what
/// is behind it and add light.
pub fn blend_premultiplied(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(fragment) = &mut descriptor.fragment {
        for target in fragment.targets.iter_mut().flatten() {
            target.blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// Calls `check` with the name and the text of every shader in a folder and those inside it.
    fn for_each_shader(folder: &Path, check: &mut impl FnMut(&str, &str)) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                for_each_shader(&path, check);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "wesl")
            {
                check(
                    &path.display().to_string(),
                    &fs::read_to_string(&path).unwrap(),
                );
            }
        }
    }

    /// Shaders name the crate in their imports. If that is wrong, for example after the crate has
    /// been renamed, the game still runs, but draws nothing.
    #[test]
    fn shaders_import_from_this_crate_or_bevy() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut imports = 0;
        for_each_shader(&source, &mut |name, text| {
            for line in text.lines() {
                let Some(import) = line.trim_start().strip_prefix("import ") else {
                    continue;
                };
                let package = import.split("::").next().unwrap();
                assert!(
                    package == env!("CARGO_CRATE_NAME") || package.starts_with("bevy_"),
                    "{name} imports from `{package}`"
                );
                imports += 1;
            }
        });
        assert!(imports > 0);
    }
}
