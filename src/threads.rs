//! Has the game do the work of a frame on few threads. Bevy would share it among all the cores, but there is
//! so little of it that waking them takes more computing, and so more power, than the work itself.

use bevy::{
    app::{TaskPoolOptions, TaskPoolPlugin},
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::RenderApp,
};

/// Has a system go through its entities by itself. Drawing, and compiling shaders, still have threads of
/// their own.
pub fn pools() -> TaskPoolPlugin {
    let mut options = TaskPoolOptions::default();
    options.compute.max_threads = 1;
    TaskPoolPlugin {
        task_pool_options: options,
    }
}

/// Has systems run one after the other. To be added after all other plugins, as it changes the schedules
/// that there are.
pub fn plugin(app: &mut App) {
    run_in_turn(app.main_mut());
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        run_in_turn(render_app);
    }
}

fn run_in_turn(app: &mut SubApp) {
    let mut schedules = app.world_mut().resource_mut::<Schedules>();
    for (_, schedule) in schedules.iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}
