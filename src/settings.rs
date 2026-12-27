//! What the player can choose about the graphics, in the dialog of `ui/settings.rs`. It takes effect at once, and
//! is kept from one session to the next.

use crate::{
    Frame,
    game::{Action, Perform},
    store::Store,
};
use bevy::{
    prelude::*,
    render::{
        RenderApp,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
    },
    window::PresentMode,
    winit::{UpdateMode, WinitSettings},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// What it is stored as.
const NAME: &str = "settings";
/// The frame rate while another window is used, if there is no lower limit.
const BEHIND: f32 = 60.0;

/// Any that are missing in what is stored are as they are by default.
#[derive(Resource, ExtractResource, Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
#[extract_app(RenderApp)]
pub struct Settings {
    pub frame_limit: FrameLimit,
    /// Whether edges are smoothed, which takes long on slow graphics hardware.
    pub smoothing: bool,
    pub resolution: Resolution,
    /// Whether explosions bend the picture.
    pub distortion: bool,
    pub vsync: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            frame_limit: FrameLimit::Off,
            smoothing: true,
            resolution: Resolution::Full,
            distortion: true,
            vsync: true,
        }
    }
}

/// The most frames per second.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum FrameLimit {
    Off,
    Fps120,
    Fps60,
    Fps30,
}

impl FrameLimit {
    fn rate(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Fps120 => Some(120.0),
            Self::Fps60 => Some(60.0),
            Self::Fps30 => Some(30.0),
        }
    }
}

/// How finely the picture is drawn, before it is enlarged to fill the window.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Resolution {
    Full,
    Percent90,
    Percent80,
    Percent75,
}

impl Resolution {
    /// Compared with the window, in width and in height.
    pub fn part(self) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::Percent90 => 0.9,
            Self::Percent80 => 0.8,
            Self::Percent75 => 0.75,
        }
    }
}

/// One of the settings, for a button to change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    FrameLimit,
    Smoothing,
    Resolution,
    Distortion,
    // The browser decides about that.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Vsync,
}

impl Settings {
    /// Go on to the next choice, and after the last to the first.
    fn change(&mut self, setting: Setting) {
        match setting {
            Setting::FrameLimit => {
                self.frame_limit = match self.frame_limit {
                    FrameLimit::Off => FrameLimit::Fps120,
                    FrameLimit::Fps120 => FrameLimit::Fps60,
                    FrameLimit::Fps60 => FrameLimit::Fps30,
                    FrameLimit::Fps30 => FrameLimit::Off,
                }
            }
            Setting::Smoothing => self.smoothing = !self.smoothing,
            Setting::Resolution => {
                self.resolution = match self.resolution {
                    Resolution::Full => Resolution::Percent90,
                    Resolution::Percent90 => Resolution::Percent80,
                    Resolution::Percent80 => Resolution::Percent75,
                    Resolution::Percent75 => Resolution::Full,
                }
            }
            Setting::Distortion => self.distortion = !self.distortion,
            Setting::Vsync => self.vsync = !self.vsync,
        }
    }

    /// The present choice, in words.
    pub fn describe(&self, setting: Setting) -> String {
        let on_or_off = |is_on| if is_on { "On" } else { "Off" }.to_string();
        match setting {
            Setting::FrameLimit => match self.frame_limit.rate() {
                Some(rate) => format!("{rate} fps"),
                None => on_or_off(false),
            },
            Setting::Smoothing => on_or_off(self.smoothing),
            Setting::Resolution => format!("{:.0}%", 100.0 * self.resolution.part()),
            Setting::Distortion => on_or_off(self.distortion),
            Setting::Vsync => on_or_off(self.vsync),
        }
    }

    /// When Bevy is to draw a frame.
    fn pace(&self) -> WinitSettings {
        let limit = self.frame_limit.rate();
        let wait = |rate: f32| Duration::from_secs_f32(1.0 / rate);
        WinitSettings {
            focused_mode: limit.map_or(UpdateMode::Continuous, |rate| UpdateMode::Reactive {
                wait: wait(rate),
                // Or each movement of the mouse would add a frame.
                react_to_device_events: false,
                react_to_user_events: false,
                react_to_window_events: false,
            }),
            unfocused_mode: UpdateMode::reactive_low_power(wait(
                limit.map_or(BEHIND, |rate| rate.min(BEHIND)),
            )),
        }
    }
}

/// Where the settings are kept. Without a place, they are only remembered until the program ends.
#[derive(Resource)]
pub struct Kept(pub Option<Store>);

impl Kept {
    /// Forget the stored settings. Those in use stay as they are.
    pub fn erase(&self) -> Result<(), String> {
        self.0.as_ref().map_or(Ok(()), Store::clear)
    }
}

pub fn plugin(app: &mut App) {
    let store = Store::open(NAME);
    let settings = store.as_ref().and_then(Store::read).and_then(|text| {
        ron::from_str(&text)
            .inspect_err(|error| warn!("the settings cannot be used: {error}"))
            .ok()
    });
    app.insert_resource::<Settings>(settings.unwrap_or_default())
        .insert_resource(Kept(store))
        .add_plugins(ExtractResourcePlugin::<Settings>::default())
        .add_systems(
            Update,
            (change, apply.run_if(resource_changed::<Settings>))
                .chain()
                .after(Frame::Act)
                .before(Frame::Draw),
        );
}

/// Have the settings stay as they are, and forget them when the program ends. For the demo.
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub fn start_afresh(app: &mut App) {
    app.insert_resource(Settings::default())
        .insert_resource(Kept(None));
}

fn change(mut settings: ResMut<Settings>, kept: Res<Kept>, mut actions: MessageReader<Perform>) {
    for Perform(action) in actions.read() {
        let &Action::Change(setting) = action else {
            continue;
        };
        settings.change(setting);
        let text = ron::to_string(&*settings).map_err(|error| error.to_string());
        if let Some(store) = &kept.0
            && let Err(error) = text.and_then(|text| store.write(&text))
        {
            warn!("the settings could not be saved: {error}");
        }
    }
}

/// Pass on when to draw. The rest is up to `resolution`, `smoothing` and `effects/screen/warp` in `graphics`.
fn apply(
    settings: Res<Settings>,
    mut pace: ResMut<WinitSettings>,
    mut windows: Query<&mut Window>,
) {
    *pace = settings.pace();
    let present_mode = if settings.vsync {
        PresentMode::Fifo
    } else {
        PresentMode::AutoNoVsync
    };
    for mut window in &mut windows {
        // The window is set up again for any change.
        if window.present_mode != present_mode {
            window.present_mode = present_mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Setting; 5] = [
        Setting::FrameLimit,
        Setting::Smoothing,
        Setting::Resolution,
        Setting::Distortion,
        Setting::Vsync,
    ];

    #[test]
    fn every_choice_is_reached_and_kept_and_the_first_comes_back() {
        for (setting, choices) in ALL.into_iter().zip([4, 2, 4, 2, 2]) {
            let mut settings = Settings::default();
            let mut seen = Vec::new();
            for _ in 0..choices {
                let text = ron::to_string(&settings).unwrap();
                assert_eq!(ron::from_str(&text), Ok(settings));
                let words = settings.describe(setting);
                assert!(!seen.contains(&words), "{words}");
                seen.push(words);
                settings.change(setting);
            }
            assert_eq!(settings, Settings::default(), "{setting:?}");
        }
    }

    #[test]
    fn what_is_missing_is_as_by_default() {
        let settings: Settings = ron::from_str("(vsync: false)").unwrap();
        let expected = Settings {
            vsync: false,
            ..default()
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn a_limit_also_holds_while_another_window_is_used() {
        let wait = |mode| match mode {
            UpdateMode::Continuous => None,
            UpdateMode::Reactive { wait, .. } => Some((1.0 / wait.as_secs_f32()).round()),
        };
        let mut settings = Settings::default();
        for (focused, unfocused) in [
            (None, 60.0),
            (Some(120.0), 60.0),
            (Some(60.0), 60.0),
            (Some(30.0), 30.0),
        ] {
            let pace = settings.pace();
            assert_eq!(wait(pace.focused_mode), focused);
            assert_eq!(wait(pace.unfocused_mode), Some(unfocused));
            settings.change(Setting::FrameLimit);
        }
    }
}
