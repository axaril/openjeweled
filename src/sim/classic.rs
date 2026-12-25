//! The rules that only classic has: the game is over once there is no move left.

use super::{Event, Sim, TICK_HZ};

/// How long the board is shown after that before the game is over, in ticks.
const OUTRO: u32 = (2.0 * TICK_HZ) as u32;

/// What a game of classic keeps track of besides the board.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Classic {
    /// Ticks since the board came to rest without a move.
    stuck: u32,
}

impl Classic {
    pub(super) fn is_stuck(&self) -> bool {
        self.stuck > 0
    }
}

impl Sim {
    /// `classic` is put back in `self.rules` afterwards, so change that and not the original.
    pub(super) fn step_classic(&mut self, classic: &mut Classic, events: &mut Vec<Event>) {
        if classic.is_stuck() {
            if classic.stuck < OUTRO {
                classic.stuck += 1;
                if classic.stuck == OUTRO {
                    events.push(Event::GameOver);
                }
            }
        } else if self.is_idle() && self.lacks_moves() {
            classic.stuck = 1;
            events.push(Event::NoMoves);
        }
    }
}
