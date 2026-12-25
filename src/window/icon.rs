//! The icon of the window on desktop, which Bevy has no setting for. `graphics/gem/icon.rs` draws it.
//!
//! macOS and Wayland show no icon of a window, only that of an installed program.

use bevy::{ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow, winit::WINIT_WINDOWS};
use winit::window::{Icon, Window as WinitWindow};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, set_icon);
}

/// The marker keeps this on the main thread, the only one that knows the windows.
fn set_icon(window: Single<Entity, With<PrimaryWindow>>, _: NonSendMarker) {
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(*window) else {
            warn!("no window to give an icon");
            return;
        };
        if let Err(error) = give_icon(window) {
            warn!("could not set the icon: {error}");
        }
    });
}

/// Uses the icon in the program, which has a drawing for each size.
#[cfg(target_os = "windows")]
fn give_icon(window: &WinitWindow) -> Result {
    use winit::{
        dpi::LogicalSize,
        platform::windows::{IconExtWindows, WindowExtWindows},
    };
    /// Must match `build.rs`.
    const RESOURCE: u16 = 1;
    let icon = |size: u32| {
        let size = LogicalSize::new(size, size).to_physical(window.scale_factor());
        Icon::from_resource(RESOURCE, Some(size))
    };
    window.set_window_icon(Some(icon(16)?));
    window.set_taskbar_icon(Some(icon(32)?));
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn give_icon(window: &WinitWindow) -> Result {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, ImageSampler, ImageType},
    };
    let image = Image::from_buffer(
        include_bytes!("../../assets/web/icons/icon-192.png"),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    )?;
    let (width, height) = (image.width(), image.height());
    let pixels = image.data.unwrap_or_default();
    window.set_window_icon(Some(Icon::from_rgba(pixels, width, height)?));
    Ok(())
}
