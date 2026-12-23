//! A hypercube going off, drawn by `chain.wesl`: lightning that leaps from it to a gem that it
//! destroys, and on from gem to gem, in random order, until it has reached them all. It goes in waves: it
//! strikes at once, holds while the gems charge, and then leaps on from all of them together. Each
//! holds for a little less time than the one before, so that it speeds up evenly.

use super::{GemHit, motion::Fading};
use crate::{layout::CELL, material::premultiplied_material, sim::LAST_IN_ORDER};
use bevy::{
    asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup,
    sprite_render::Material2dPlugin,
};

/// How much deeper the lightning is in colour than the gem: 1 is the same.
const DEEPEN: f32 = 1.6;

/// When the first wave strikes, and when the last would, as parts of the whole. The last is before
/// any gem breaks.
const FIRST: f32 = 0.02;
const LAST: f32 = 0.57;
/// How many waves there are at most, if the hypercube destroys one colour.
const WAVES: u32 = 6;

/// How the waves follow each other.
#[derive(Clone, Copy)]
pub struct Pace {
    /// How many there are, no more than 64, see [`seed`].
    waves: u32,
    /// How much they speed up. At 1 they keep a steady pace. At 2 each holds for less time than the
    /// one before by the same amount, like something that falls. The larger, the more sudden the end.
    ease: f32,
    /// How much the bolts that are already there flare up with each new wave.
    echo: f32,
}

/// For [`leaps`].
pub const LEAPS: Pace = Pace {
    waves: WAVES,
    ease: 1.5,
    echo: 1.0,
};
/// For [`sweep`]. The waves come so fast that with an echo, all would flicker.
pub const SWEEP: Pace = Pace {
    waves: LAST_IN_ORDER as u32 + 1,
    ease: 1.5,
    echo: 0.0,
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "chain.wesl");
    app.add_plugins(Material2dPlugin::<ChainMaterial>::default());
}

/// The bolts to gems of one colour share one. What differs between them is in the tag, see [`seed`],
/// and in the length, which is the scale.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ChainMaterial {
    /// The colour of the lightning, linear, see [`DEEPEN`], and how bright it is.
    #[uniform(0)]
    tint: Vec4,
    /// How long the flash at the gem lasts, as a part of the whole, and [`Pace::echo`]. The rest is
    /// unused.
    #[uniform(1)]
    timing: Vec4,
    /// [`FIRST`], [`LAST`], [`Pace::ease`], and the number of the last wave.
    #[uniform(2)]
    pace: Vec4,
}

impl ChainMaterial {
    /// `flash` is a part of the time that the bolt is drawn.
    pub fn new(color: Color, brightness: f32, flash: f32, pace: Pace) -> Self {
        Self {
            tint: color.to_linear().to_vec3().powf(DEEPEN).extend(brightness),
            timing: Vec4::new(flash, pace.echo, 0.0, 0.0),
            pace: Vec4::new(FIRST, LAST, pace.ease, (pace.waves - 1) as f32),
        }
    }
}

/// On a bolt that has yet to strike: at which progress it does. The first has none, as it strikes when
/// the hypercube goes off, which has a sound of its own.
#[derive(Component)]
pub struct Striking(f32);

impl Striking {
    pub fn new(leap: &Leap, pace: Pace) -> Option<Self> {
        (leap.wave > 0).then(|| Self(strikes_at(leap.wave, pace)))
    }
}

/// The progress at which a wave strikes. Must match `strikes_at` in `chain.wesl`.
fn strikes_at(wave: u32, pace: Pace) -> f32 {
    let to_go = 1.0 - wave as f32 / (pace.waves - 1) as f32;
    FIRST + (LAST - FIRST) * (1.0 - to_go.max(0.0).powf(pace.ease))
}

/// Report each bolt as it strikes.
pub fn strike(
    mut commands: Commands,
    bolts: Query<(Entity, &Fading, &Striking)>,
    mut hits: MessageWriter<GemHit>,
) {
    for (bolt, fading, striking) in &bolts {
        if fading.progress() >= striking.0 {
            hits.write(GemHit);
            commands.entity(bolt).remove::<Striking>();
        }
    }
}

premultiplied_material!(ChainMaterial, vertex + fragment "effects/chain.wesl");

/// What a bolt is drawn on. The shader makes it as long as needed.
pub fn quad() -> Mesh {
    Rectangle::new(1.0, 1.0).into()
}

/// One leap of the lightning.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leap {
    /// The gem it comes from, or the hypercube.
    pub from: Option<usize>,
    /// The wave that it is part of, from 0.
    pub wave: u32,
    /// Whether the lightning goes on from the gem that it strikes.
    pub branches: bool,
}

/// How the lightning gets to each of `count` gems. It starts with `first`, if any. All else is random:
/// which gems each wave strikes, and from which of those struck before.
pub fn leaps(count: usize, first: Option<usize>, seed: u32) -> Vec<Leap> {
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&gem| (Some(gem) != first, scramble(seed, gem as u32)));
    let mut leaps = vec![
        Leap {
            from: None,
            wave: 0,
            branches: false,
        };
        count
    ];
    let mut struck = 0;
    for wave in 0..WAVES {
        let until = struck_by(wave, count);
        for i in struck..until {
            leaps[order[i]].wave = wave;
            if struck > 0 {
                let from = order[scramble(!seed, i as u32) as usize % struck];
                leaps[order[i]].from = Some(from);
                leaps[from].branches = true;
            }
        }
        struck = until;
    }
    leaps
}

/// The same for the whole board, in a single chain: from the hypercube that was picked up to the first
/// gem, then row by row, from the end of each back to the beginning of the next. The wave that strikes each gem is given, one for each.
pub fn sweep(waves: &[u32]) -> Vec<Leap> {
    let mut leaps: Vec<Leap> = waves
        .iter()
        .map(|&wave| Leap {
            from: None,
            wave,
            branches: false,
        })
        .collect();
    for to in 0..waves.len() {
        let from = (0..waves.len())
            .filter(|&from| waves[from] < waves[to])
            .max_by_key(|&from| waves[from]);
        leaps[to].from = from;
        if let Some(from) = from {
            leaps[from].branches = true;
        }
    }
    leaps
}

/// How many of `count` gems have been struck once this wave has. Each strikes twice as many as the one
/// before, and at least one while there are any.
fn struck_by(wave: u32, count: usize) -> usize {
    let part = (2.0_f32.powi(wave as i32 + 1) - 1.0) / (2.0_f32.powi(WAVES as i32) - 1.0);
    let share = (part * count as f32).round() as usize;
    share.max(wave as usize + 1).min(count)
}

/// A random number for each pair of numbers.
fn scramble(seed: u32, n: u32) -> u32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ n.wrapping_mul(0x85eb_ca6b);
    for _ in 0..2 {
        x = (x ^ x >> 16).wrapping_mul(0x45d9_f3b5);
    }
    x ^ x >> 16
}

/// What the shader needs to know of one bolt: its wave, whether it branches, the progress at which
/// the gem is destroyed, and `n`, which makes bolts differ. `chain.wesl` unpacks it.
pub fn seed(leap: &Leap, hit: f32, n: u32) -> u16 {
    let hit = (((hit - 0.4) / 0.6).clamp(0.0, 1.0) * 63.0).round() as u16;
    leap.wave as u16 | u16::from(leap.branches) << 6 | hit << 7 | ((n % 8) as u16) << 13
}

/// The place of a bolt from `from`, already in the world, along `way`.
pub fn place(from: Transform, way: Vec2) -> Transform {
    from.with_rotation(Quat::from_rotation_z(way.to_angle()))
        .with_scale(Vec3::new(way.length().max(1.0), CELL, 1.0))
}

#[cfg(test)]
mod tests {
    use super::{super::CHAIN_LIFE, *};
    use crate::sim::{CUBE_DELAY, TICK_HZ};

    #[test]
    fn lightning_reaches_every_gem_from_one_that_it_has_reached_before() {
        for count in 0..64 {
            let leaps = leaps(count, None, 5);
            assert_eq!(leaps.len(), count);
            for leap in &leaps {
                assert!(leap.wave < WAVES);
                assert_eq!(leap.from.is_none(), leap.wave == 0);
                if let Some(from) = leap.from {
                    assert!(leaps[from].branches);
                    assert!(leaps[from].wave < leap.wave);
                }
            }
        }
    }

    #[test]
    fn each_wave_strikes_more_gems_and_each_time_others() {
        let sizes = |leaps: &[Leap]| {
            let size = |wave| leaps.iter().filter(|leap| leap.wave == wave).count();
            (0..WAVES).map(size).collect::<Vec<_>>()
        };
        assert_eq!(sizes(&leaps(63, None, 1)), [1, 2, 4, 8, 16, 32]);
        assert_eq!(sizes(&leaps(6, None, 1)), [1; 6]);
        assert_eq!(sizes(&leaps(2, None, 1)), [1, 1, 0, 0, 0, 0]);
        assert_ne!(leaps(8, None, 1), leaps(8, None, 2));
    }

    #[test]
    fn lightning_starts_with_the_gem_that_the_hypercube_was_swapped_with() {
        for first in 0..12 {
            for (gem, leap) in leaps(12, Some(first), 3).iter().enumerate() {
                assert_eq!(leap.wave == 0, gem == first);
            }
        }
    }

    #[test]
    fn a_sweep_is_a_single_chain() {
        // One is missing, as the hypercube that goes off is. The board is not in this order.
        let waves: Vec<u32> = (0..64).rev().filter(|wave| *wave != 27).collect();
        for (to, leap) in sweep(&waves).iter().enumerate() {
            let from = leap.from.map(|from| waves[from]);
            let expected = match waves[to] {
                0 => None,
                28 => Some(26),
                wave => Some(wave - 1),
            };
            assert_eq!(from, expected);
        }
    }

    #[test]
    fn waves_strike_ever_faster() {
        for pace in [LEAPS, SWEEP] {
            let times: Vec<f32> = (0..pace.waves).map(|wave| strikes_at(wave, pace)).collect();
            assert_eq!((times[0], times[times.len() - 1]), (FIRST, LAST));
            assert!(times.windows(3).all(|t| t[1] - t[0] > t[2] - t[1]));
        }
    }

    #[test]
    fn the_last_wave_strikes_before_any_gem_breaks() {
        assert!(LAST * CHAIN_LIFE < CUBE_DELAY as f32 / TICK_HZ as f32);
    }

    #[test]
    fn the_seed_keeps_its_parts_apart() {
        let leap = |wave, branches| Leap {
            from: None,
            wave,
            branches,
        };
        assert_eq!(seed(&leap(3, false), 0.0, 0), 0x0003);
        assert_eq!(seed(&leap(0, true), 0.0, 0), 0x0040);
        assert_eq!(seed(&leap(0, false), 1.0, 0), 0x1f80);
        assert_eq!(seed(&leap(0, false), 0.4, 255), 0xe000);
    }
}
