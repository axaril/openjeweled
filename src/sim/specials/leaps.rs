//! How the lightning of a hypercube leaps from gem to gem: when it strikes each, and from where. Each
//! gem that is struck charges for a while, then breaks. The more of them are charging, the sooner the next is struck.

use crate::sim::rng::Rng;

/// How long a gem charges once it is struck, until it breaks, and the same for a hypercube, both one
/// that is struck and the one that goes off.
pub const GEM_CHARGE: u32 = 80;
pub const CUBE_CHARGE: u32 = 120;
/// For so long the lightning prefers to leap on from a gem that it has just struck.
const FRESH: u32 = 3;
/// It never waits for longer than this many times the average.
const PATIENCE: u32 = 3;

/// One leap of the lightning.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::sim) struct Strike {
    /// In ticks after the hypercube has gone off.
    pub(in crate::sim) at: u32,
    /// Which of the gems struck before it comes from. None if from the hypercube.
    pub(in crate::sim) from: Option<usize>,
}

/// When and from where to strike each of a number of gems, in that order. `charges` says how long each
/// takes. `is_all` if they are the whole board, which goes faster. After a swap, the first has to wait
/// as well.
pub(in crate::sim) fn plan(
    charges: &[u32],
    is_all: bool,
    is_swapped: bool,
    rng: &mut Rng,
) -> Vec<Strike> {
    let mut strikes: Vec<Strike> = Vec::with_capacity(charges.len());
    let (mut tick, mut waited) = (0, 0);
    while strikes.len() < charges.len() {
        let struck = strikes.iter().zip(charges).enumerate();
        let charging: Vec<(Option<usize>, u32)> = std::iter::once((None, tick, CUBE_CHARGE))
            .chain(struck.map(|(i, (strike, charge))| (Some(i), tick - strike.at, *charge)))
            .filter(|(_, age, charge)| age < charge)
            .map(|(from, age, _)| (from, age))
            .collect();
        // The average wait. Five sixths of a tick are a hundredth of a second, which it is meant in.
        let mut wait = 20 / (charging.len() as u32 + 1) + 5;
        if is_all {
            wait /= 2;
        }
        let is_first = strikes.is_empty() && !is_swapped;
        let is_time = rng.next() as u32 % (6 * wait) < 5 || 5 * waited >= 6 * wait * PATIENCE;
        if is_first || is_time {
            let fresh = charging.iter().filter(|(_, age)| *age <= FRESH).count();
            let pool = if fresh > 0 { fresh } else { charging.len() };
            let pick = rng.next() as usize % pool.max(1);
            let from = charging
                .iter()
                .filter(|(_, age)| fresh == 0 || *age <= FRESH)
                .nth(pick)
                .and_then(|(from, _)| *from);
            strikes.push(Strike { at: tick, from });
            waited = 0;
        } else {
            waited += 1;
        }
        tick += 1;
    }
    strikes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The average time of the first and last strike, in seconds.
    fn averages(count: usize, is_all: bool) -> (f32, f32) {
        let mut rng = Rng::new(3);
        let (mut first, mut last) = (0, 0);
        for _ in 0..1000 {
            let strikes = plan(&vec![GEM_CHARGE; count], is_all, true, &mut rng);
            first += strikes[0].at;
            last += strikes[count - 1].at;
        }
        (first as f32 / 120_000.0, last as f32 / 120_000.0)
    }

    #[test]
    fn it_takes_about_as_long_as_it_is_meant_to() {
        for (count, is_all, first, last) in [(10, false, 0.15, 0.87), (63, true, 0.07, 1.57)] {
            let (a, b) = averages(count, is_all);
            assert!((a - first).abs() < 0.02, "first at {a}");
            assert!((b - last).abs() < 0.15, "last at {b}");
        }
    }

    #[test]
    fn it_only_leaps_on_from_a_gem_that_is_charging() {
        let mut rng = Rng::new(8);
        for round in 0..500 {
            let charges = vec![GEM_CHARGE; round % 64];
            let strikes = plan(&charges, round % 2 == 0, round % 3 == 0, &mut rng);
            assert_eq!(strikes.len(), charges.len());
            assert!(strikes.windows(2).all(|pair| pair[0].at < pair[1].at));
            for (i, strike) in strikes.iter().enumerate() {
                if let Some(from) = strike.from {
                    assert!(from < i && strike.at - strikes[from].at < GEM_CHARGE);
                } else {
                    assert!(strike.at < CUBE_CHARGE);
                }
            }
        }
    }

    #[test]
    fn without_a_swap_it_strikes_at_once() {
        let strikes = plan(&[GEM_CHARGE; 3], false, false, &mut Rng::new(1));
        assert_eq!(strikes[0], Strike { at: 0, from: None });
    }
}
