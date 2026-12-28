//! The rules that all ways to play share, and what the tests of the others are built from. Those of a single way to
//! play are in its own file in `modes`, and `modes/tests.rs` puts all of them to the same tests.

use super::{
    board::{
        gem::{self, CLEAR_TICKS, Cell, SWAP_TICKS},
        generation::Batch,
        matching::{
            Colors, crossing, earned_specials, has_match, has_move, has_special_move, match_groups,
            moves_in,
        },
    },
    modes::{timed::Timed, variant::Rules},
    *,
};

/// Build a settled board from rows of colour digits.
pub(super) fn board(rows: [&str; SIZE]) -> Sim {
    let mut sim = Sim::new(1, Variant::Classic);
    for p in positions() {
        let color = rows[p.row].as_bytes()[p.col] - b'0';
        let gem = sim.gem_mut(p).unwrap();
        gem.color = color as usize;
        gem.y = p.row as f32;
    }
    sim
}

pub(super) fn timed(sim: &mut Sim) -> &mut Timed {
    let timed = sim.rules.mode_mut().timed_mut();
    timed.expect("it is a game against the clock")
}

/// Make it a game against the clock that has just started. The board must be at rest.
pub(super) fn start(sim: &mut Sim, variant: Variant) {
    sim.rules = Rules::new(variant);
    timed(sim).skip_wait();
    assert_eq!(sim.step(), [Event::Started]);
}

/// No matches; swapping (7,2) with (6,2) makes 0 0 0 along the bottom.
pub(super) const PLAIN: [&str; SIZE] = [
    "12345612", "34561234", "56123456", "12345612", "34561234", "56123456", "12045612", "00561234",
];

pub(super) fn settle(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..20_000 {
        events.extend(sim.step());
        if sim.is_settled() && sim.active.is_empty() {
            return events;
        }
    }
    panic!("board never settled");
}

pub(super) fn matches(events: &[Event]) -> Vec<&Match> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Matched(m) => Some(m),
            _ => None,
        })
        .collect()
}

pub(super) fn swap(a: (usize, usize), b: (usize, usize)) -> Swap {
    Swap {
        from: Pos::new(a.0, a.1),
        to: Pos::new(b.0, b.1),
    }
}

#[test]
fn new_boards_settle_without_matching() {
    for seed in 0..50 {
        let mut sim = Sim::new(seed, Variant::Classic);
        let events = settle(&mut sim);
        assert!(!events.is_empty() && events.iter().all(|e| *e == Event::Landed));
        assert_eq!(sim.score, 0);
        assert!(!sim.available_moves().is_empty());
    }
}

/// The colours of the whole board, whether it has landed or not.
pub(super) fn colors(sim: &Sim) -> Colors {
    sim.colors_where(|_| true)
}

/// A move that earns a special gem is held out for, but not at all costs.
#[test]
fn new_boards_mostly_offer_a_special_gem() {
    let boards = || (0..200).map(|seed| colors(&Sim::new(seed, Variant::Classic)));
    assert!(boards().all(|board| !has_match(&board) && has_move(&board)));
    let special = boards().filter(has_special_move).count();
    assert!((100..200).contains(&special), "{special} of 200");
}

#[test]
fn special_moves_are_four_in_a_line_or_crossing_lines() {
    // The rest of the board is empty.
    let with = |cells: &[(usize, usize)], other: (usize, usize)| {
        let mut colors: Colors = [[None; SIZE]; SIZE];
        for &(row, col) in cells {
            colors[row][col] = Some(0);
        }
        colors[other.0][other.1] = Some(1);
        colors
    };
    let three = with(&[(4, 0), (4, 1), (3, 2)], (4, 2));
    assert!(has_move(&three) && !has_special_move(&three));
    assert!(has_special_move(&with(
        &[(4, 0), (4, 1), (3, 2), (4, 3)],
        (4, 2)
    )));
    assert!(has_special_move(&with(
        &[(4, 0), (4, 1), (3, 2), (5, 2), (6, 2)],
        (4, 2)
    )));
}

#[test]
fn a_refill_that_cannot_leave_a_move_is_taken_as_it_is() {
    let mut sim = Sim::new(1, Variant::Blitz);
    sim.cells = [[Cell::Empty(None); SIZE]; SIZE];
    let gem = sim.new_gem(0.0, None);
    sim.cells[0][0] = Cell::Gem(gem);
    sim.draw_colors(
        &[Pos::new(0, 0)],
        Batch::Refill {
            leaves_a_move: true,
        },
    );
    assert!(sim.gem(Pos::new(0, 0)).unwrap().color < COLORS);
}

#[test]
fn matching_swap_clears_and_refills() {
    let mut sim = board(PLAIN);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    let events = settle(&mut sim);
    let first = matches(&events)[0];
    assert_eq!(
        first.cells,
        [(7, 0), (7, 1), (7, 2)].map(|(r, c)| Pos::new(r, c))
    );
    assert_eq!(first.origin, Pos::new(7, 2));
    assert_eq!((first.points, first.specials.len()), (50, 0));
    assert_eq!(sim.gems().count(), SIZE * SIZE);
}

#[test]
fn landing_is_reported_when_gems_come_to_rest() {
    let mut sim = board(PLAIN);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    let mut landings = 0;
    for _ in 0..1000 {
        let falling = |sim: &Sim| -> Vec<u32> {
            sim.gems()
                .filter(|(p, gem)| gem.y < p.row as f32)
                .map(|(_, gem)| gem.id)
                .collect()
        };
        let before = falling(&sim);
        let has_landed = sim.step().contains(&Event::Landed);
        let after = falling(&sim);
        if before.iter().any(|id| !after.contains(id)) {
            assert!(has_landed);
        }
        landings += u32::from(has_landed);
    }
    assert!(landings > 0);
}

#[test]
fn swap_without_a_match_goes_back() {
    let mut sim = board(PLAIN);
    let before = sim.colors_where(|_| true);
    assert!(sim.swap(swap((0, 0), (0, 1))));
    let events = settle(&mut sim);
    assert!(events.contains(&Event::SwapRejected { was_spoiled: false }));
    assert_eq!(sim.colors_where(|_| true), before);
    assert_eq!(sim.score, 0);
}

#[test]
fn a_swap_is_spoiled_if_its_match_goes_away_meanwhile() {
    let mut sim = board(PLAIN);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    // One of the gems that it would match changes.
    sim.step();
    sim.gem_mut(Pos::new(7, 0)).unwrap().color = 6;
    let events = settle(&mut sim);
    assert!(events.contains(&Event::SwapRejected { was_spoiled: true }));
}

#[test]
fn rejects_distant_and_moving_gems() {
    let mut sim = board(PLAIN);
    assert!(!sim.swap(swap((0, 0), (0, 2))));
    assert!(!sim.swap(swap((0, 0), (1, 1))));
    assert!(sim.swap(swap((0, 0), (0, 1))));
    assert!(!sim.swap(swap((0, 1), (0, 2))), "already swapping");
}

#[test]
fn can_swap_while_other_gems_fall() {
    let mut sim = board(PLAIN);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    while sim.gem(Pos::new(0, 0)).is_some_and(|gem| gem.y >= 0.0) {
        sim.step();
    }
    assert!(!sim.is_settled());
    assert!(!sim.can_swap(swap((0, 0), (0, 1))), "these are falling");
    assert!(sim.swap(swap((0, 6), (0, 7))), "these are not");
}

/// Swapping (5,2) with (6,2) makes a row of four 0s.
const FOUR: [&str; SIZE] = [
    "12345612", "34561234", "56123456", "12345612", "34561234", "56023456", "00405612", "34561234",
];

pub(super) fn explosions(events: &[Event]) -> Vec<&Explosion> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Exploded(e) => Some(e),
            _ => None,
        })
        .collect()
}

pub(super) fn make_flame(sim: &mut Sim, row: usize, col: usize) {
    make_special(sim, row, col, SpecialKind::Flame);
}

pub(super) fn make_special(sim: &mut Sim, row: usize, col: usize, kind: SpecialKind) {
    sim.gem_mut(Pos::new(row, col)).unwrap().special = Some(kind);
}

/// Step until something explodes.
fn step_to_explosion(sim: &mut Sim) -> Vec<Event> {
    for _ in 0..200 {
        let events = sim.step();
        if !explosions(&events).is_empty() {
            return events;
        }
    }
    panic!("nothing exploded");
}

fn is_clearing(sim: &Sim, row: usize, col: usize) -> bool {
    sim.gem(Pos::new(row, col))
        .is_some_and(|gem| matches!(gem.state, GemState::Clearing { .. }))
}

#[test]
fn four_in_a_row_leaves_a_flame_gem_where_the_swap_was() {
    let mut sim = board(FOUR);
    let id = sim.gem(Pos::new(5, 2)).unwrap().id;
    assert!(sim.swap(swap((5, 2), (6, 2))));
    for _ in 0..SWAP_TICKS + CLEAR_TICKS / 2 {
        sim.step();
    }
    let flame = sim.gem(Pos::new(6, 2)).unwrap();
    assert_eq!((flame.id, flame.color), (id, 0));
    assert!(flame.is_flame() && sim.is_at_rest(Pos::new(6, 2)));
    assert!([0, 1, 3].iter().all(|&col| is_clearing(&sim, 6, col)));
    assert_eq!(sim.gems().filter(|(_, gem)| gem.is_flame()).count(), 1);
    assert_eq!(sim.score, 100);
}

#[test]
fn matched_gems_join_the_nearest_special_gem_they_earn() {
    let ending = |sim: &Sim, p: Pos| match sim.gem(p).unwrap().state {
        GemState::Clearing { ending, .. } => Some(ending),
        _ => None,
    };
    let cause = Cause {
        move_id: 0,
        depth: 0,
    };
    // An L, with a line of four along the bottom.
    let cells = [(7, 0), (7, 1), (7, 2), (7, 3), (6, 0), (5, 0)].map(|(r, c)| Pos::new(r, c));
    let mut sim = board(PLAIN);
    let matched = sim.clear_match(0, cells.to_vec(), cause);
    let at: Vec<Pos> = matched.specials.iter().map(|earned| earned.at).collect();
    assert_eq!(at, [Pos::new(7, 0), Pos::new(7, 2)]);
    let joins = |sim: &Sim, i: usize| Some(Ending::Joins(sim.gem(at[i]).unwrap().id));
    for (row, col, i) in [(6, 0, 0), (5, 0, 0), (7, 3, 1)] {
        assert_eq!(ending(&sim, Pos::new(row, col)), joins(&sim, i));
    }
    // Three in a line earn none.
    let mut sim = board(PLAIN);
    sim.clear_match(0, cells[..3].to_vec(), cause);
    assert_eq!(ending(&sim, cells[0]), Some(Ending::Shrinks));
}

#[test]
fn a_matched_flame_gem_destroys_the_3x3_around_it() {
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 6, 2);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    let events = step_to_explosion(&mut sim);
    let blast = explosions(&events)[0];
    assert_eq!((blast.y, blast.col), (7.0, 2));
    for p in positions() {
        let near = p.row >= 6 && (1..=3).contains(&p.col);
        let matched = p.row == 7 && p.col <= 2;
        assert_eq!(is_clearing(&sim, p.row, p.col), near || matched, "{p:?}");
    }
    // (7,1) went with the match, which leaves four.
    assert_eq!((blast.gems.len(), blast.points), (4, 20 + 80));
    assert_eq!(sim.score, 50 + 100);
    settle(&mut sim);
}

#[test]
fn an_explosion_sets_off_other_flame_gems_after_a_moment() {
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 6, 2);
    make_flame(&mut sim, 6, 3);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    step_to_explosion(&mut sim);
    assert!(!is_clearing(&sim, 6, 3) && !is_clearing(&sim, 5, 4));
    let events = step_to_explosion(&mut sim);
    assert_eq!(
        (explosions(&events)[0].y, explosions(&events)[0].col),
        (6.0, 3)
    );
    assert!(is_clearing(&sim, 6, 3) && is_clearing(&sim, 5, 4));
    settle(&mut sim);
}

#[test]
fn a_special_gem_that_is_hit_scores_only_by_going_off() {
    use SpecialKind::{Flame, Hypercube, Lightning};
    // What the first earns, with one ordinary gem less than it would hit otherwise.
    for (first, points) in [(Flame, 20 + 3 * 20), (Lightning, 11 * 50)] {
        for second in [Flame, Lightning, Hypercube] {
            let mut sim = board(PLAIN);
            make_special(&mut sim, 6, 2, first);
            make_special(&mut sim, 7, 3, second);
            assert!(sim.swap(swap((6, 2), (7, 2))));
            let events = step_to_explosion(&mut sim);
            assert_eq!(explosions(&events)[0].points, points, "{second:?}");
        }
    }
}

#[test]
fn what_a_flame_gem_destroys_stays_until_the_fire_covers_it() {
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 6, 2);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    step_to_explosion(&mut sim);
    // 0.2 s.
    for _ in 1..gem::BURN_TICKS {
        sim.step();
        assert!((1..=3).all(|col| is_clearing(&sim, 7, col)));
    }
    sim.step();
    for col in 1..=3 {
        assert!(sim.gem(Pos::new(7, col)).unwrap().vy > 0.0, "column {col}");
    }
    // Only matched, and outside the explosion.
    assert!(is_clearing(&sim, 7, 0));
}

#[test]
fn nothing_falls_until_a_flame_gem_set_off_by_another_has_exploded() {
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 6, 2);
    make_flame(&mut sim, 6, 3);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    step_to_explosion(&mut sim);
    let is_falling = |sim: &Sim| sim.gems().any(|(p, gem)| gem.y < p.row as f32);
    // 0.15 s.
    for tick in 1..=18 {
        let events = sim.step();
        assert_eq!(explosions(&events).len(), usize::from(tick == 18));
        assert!(!is_falling(&sim));
    }
    // What the first has destroyed goes first.
    for _ in 18..gem::BURN_TICKS {
        assert!(!is_falling(&sim));
        sim.step();
    }
    assert!(is_falling(&sim));
}

#[test]
fn a_new_special_gem_is_safe_from_flame_gems_for_a_while() {
    let mut sim = board(FOUR);
    assert!(sim.swap(swap((5, 2), (6, 2))));
    while !sim.gem(Pos::new(6, 2)).unwrap().is_flame() {
        sim.step();
    }
    // 0.25 s.
    let until = sim.gem(Pos::new(6, 2)).unwrap().protected_until;
    assert_eq!(until - sim.tick, 30);

    // The explosion comes when the swap ends.
    let explodes = u64::from(SWAP_TICKS);
    for (until, is_safe) in [(explodes + 1, true), (explodes, false)] {
        let mut sim = board(PLAIN);
        make_flame(&mut sim, 6, 2);
        make_flame(&mut sim, 6, 3);
        sim.gem_mut(Pos::new(6, 3)).unwrap().protected_until = until;
        assert!(sim.swap(swap((6, 2), (7, 2))));
        step_to_explosion(&mut sim);
        assert_eq!(sim.tick, explodes);
        assert_eq!(sim.gem(Pos::new(6, 3)).unwrap().fuse.is_none(), is_safe);
    }
}

#[test]
fn a_third_lightning_gem_waits_for_the_second() {
    // Supernova gems count as well.
    for kind in [SpecialKind::Lightning, SpecialKind::Supernova] {
        let mut sim = board(PLAIN);
        make_special(&mut sim, 6, 2, kind);
        // The first strikes both of these at the same moment.
        make_special(&mut sim, 7, 4, kind);
        make_special(&mut sim, 5, 2, kind);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        step_to_explosion(&mut sim);
        let mut started = Vec::new();
        for tick in 1..=300 {
            let went_off = explosions(&sim.step()).len();
            started.extend(std::iter::repeat_n(tick, went_off));
        }
        // 0.9 s, and 0.25 s later.
        assert_eq!(started, [108, 138], "{kind:?}");
    }
}

#[test]
fn a_flame_gem_in_a_match_of_four_explodes_and_leaves_a_new_one() {
    // The flame gem is either the one swapped in, or another in the row.
    for flame in [(5, 2), (6, 1)] {
        let mut sim = board(FOUR);
        make_flame(&mut sim, flame.0, flame.1);
        assert!(sim.swap(swap((5, 2), (6, 2))));
        let events = step_to_explosion(&mut sim);
        assert_eq!(explosions(&events).len(), 1);
        let gem = sim.gem(Pos::new(6, 2)).unwrap();
        assert!(gem.is_flame() && gem.state == GemState::Free);
        assert!(is_clearing(&sim, 7, 1) && is_clearing(&sim, 5, 2));
    }
}

/// Swapping (4,2) with (5,2) makes a T of 0s: three across, and two more below the middle.
const TEE: [&str; SIZE] = [
    "12345612", "34561234", "56123456", "12345612", "34061234", "50103456", "12045612", "34061234",
];

#[test]
fn a_t_leaves_a_lightning_gem_where_the_lines_cross() {
    let mut sim = board(TEE);
    let id = sim.gem(Pos::new(4, 2)).unwrap().id;
    assert!(sim.swap(swap((4, 2), (5, 2))));
    for _ in 0..SWAP_TICKS + CLEAR_TICKS / 2 {
        sim.step();
    }
    let gem = sim.gem(Pos::new(5, 2)).unwrap();
    assert_eq!((gem.id, gem.color), (id, 0));
    assert!(gem.is_lightning() && gem.state == GemState::Free);
    assert!(
        [(5, 1), (5, 3), (6, 2), (7, 2)]
            .iter()
            .all(|&(row, col)| is_clearing(&sim, row, col))
    );
    assert_eq!(sim.score, 500);
    settle(&mut sim);
}

#[test]
fn a_matched_lightning_gem_destroys_its_row_and_column() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 6, 2, SpecialKind::Lightning);
    let struck_color = sim.gem(Pos { row: 6, col: 2 }).unwrap().color;
    assert!(sim.swap(swap((6, 2), (7, 2))));
    let events = step_to_explosion(&mut sim);
    let strike = explosions(&events)[0];
    assert_eq!(
        (strike.kind, strike.y, strike.col),
        (SpecialKind::Lightning, 7.0, 2)
    );
    assert_eq!(strike.color, struck_color);
    // The match took three of the fifteen. Nothing is destroyed yet, not even those.
    assert_eq!((strike.gems.len(), strike.points), (0, 600));
    assert!(positions().all(|p| !is_clearing(&sim, p.row, p.col)));
    assert_eq!(sim.score, 50 + 600);
    let mut struck = Vec::new();
    let places: Vec<_> = sim.gems().map(|(p, gem)| (gem.id, p, gem.y)).collect();
    let strike_ticks = 224;
    for tick in 1..=strike_ticks + CLEAR_TICKS + 1 {
        for event in sim.step() {
            if let Event::Struck(gem) = event {
                struck.push((tick, gem.y, gem.col));
            }
        }
        if tick <= strike_ticks {
            for (p, gem) in sim.gems() {
                assert!(places.contains(&(gem.id, p, gem.y)), "{p:?} fell at {tick}");
            }
        } else if tick == strike_ticks + 1 {
            for col in 0..SIZE {
                let top = sim.gem(Pos::new(0, col)).unwrap();
                assert!(
                    top.y < 0.0 && top.vy > 0.0,
                    "column {col} falls with the rest"
                );
            }
        }
    }
    let fallen = |(p, gem): (Pos, &Gem)| !places.contains(&(gem.id, p, gem.y));
    assert!(sim.gems().any(fallen), "now they fall");
    // The lightning gem first, then one cell after another.
    let mut expected: Vec<_> = (0..7)
        .map(|row| (row as f32, 2))
        .chain((0..SIZE).map(|col| (7.0, col)))
        .map(|(y, col): (f32, usize)| {
            let away = (7.0 - y) + col.abs_diff(2) as f32;
            // In hundredths of a second.
            let time = 11.0 * away + 68.0;
            ((time * 1.2_f32).round() as u32, y, col)
        })
        .collect();
    let order = |a: &(u32, f32, usize), b: &(u32, f32, usize)| a.partial_cmp(b).unwrap();
    expected.sort_by(order);
    struck.sort_by(order);
    assert_eq!(struck, expected);
    settle(&mut sim);
    assert_eq!(sim.gems().count(), SIZE * SIZE);
}

#[test]
fn a_matched_supernova_gem_destroys_three_rows_and_columns() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 6, 2, SpecialKind::Supernova);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    let events = step_to_explosion(&mut sim);
    let nova = explosions(&events)[0];
    assert_eq!(
        (nova.kind, nova.y, nova.col),
        (SpecialKind::Supernova, 7.0, 2)
    );
    // Two rows, as there is none below, and what three columns have above those. The match took three.
    let hit = 2 * SIZE + 3 * (SIZE - 2);
    // Beside it are four that the match did not take, which count as burnt, like those of a flame gem.
    assert_eq!(nova.points as usize, 50 * (hit - 3 - 4) + 20 + 20 * 4);
    assert!(sim.is_detonating());
    let mut struck = Vec::new();
    for tick in 1..=300 {
        for event in sim.step() {
            if let Event::Struck(gem) = event {
                struck.push((tick, gem.y as usize, gem.col));
            }
        }
        if struck.len() < hit {
            assert!(sim.gems().all(|(p, gem)| gem.y == p.row as f32));
        }
    }
    let mut expected: Vec<_> = positions()
        .filter(|p| p.row >= 6 || p.col.abs_diff(2) <= 1)
        .map(|p| {
            let away = (7 - p.row).max(p.col.abs_diff(2)) as f32;
            // In hundredths of a second.
            let time = 11.0 * away + 68.0;
            ((time * 1.2_f32).round() as i32, p.row, p.col)
        })
        .collect();
    expected.sort_unstable();
    struck.sort_unstable();
    assert_eq!(struck, expected);
    settle(&mut sim);
    assert_eq!(sim.gems().count(), SIZE * SIZE);
}

#[test]
fn nothing_falls_until_all_that_lightning_sets_off_is_gone() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 6, 2, SpecialKind::Lightning);
    // The lightning reaches the first last of all, and the first sets off the second.
    make_special(&mut sim, 7, 7, SpecialKind::Flame);
    make_special(&mut sim, 6, 6, SpecialKind::Flame);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    step_to_explosion(&mut sim);
    let mut went_off = 0;
    for _ in 0..500 {
        went_off += explosions(&sim.step()).len();
        if sim.gems().any(|(p, gem)| gem.y < p.row as f32) {
            assert_eq!(went_off, 2);
            assert!(positions().all(|p| !is_clearing(&sim, p.row, p.col)));
            return;
        }
    }
    panic!("nothing fell");
}

#[test]
fn special_gems_of_different_kinds_set_each_other_off() {
    use SpecialKind::{Flame, Lightning};
    // The second is within reach of the first either way.
    for (first, second) in [(Lightning, Flame), (Flame, Lightning)] {
        let mut sim = board(PLAIN);
        make_special(&mut sim, 6, 2, first);
        make_special(&mut sim, 7, 3, second);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        let events = step_to_explosion(&mut sim);
        assert_eq!(explosions(&events)[0].kind, first);
        assert!(!is_clearing(&sim, 7, 3));
        let events = step_to_explosion(&mut sim);
        assert_eq!(explosions(&events)[0].kind, second);
        assert_eq!(explosions(&events)[0].col, 3);
        // A lightning gem waits for its own lightning.
        assert_eq!(is_clearing(&sim, 7, 3), second == Flame);
        settle(&mut sim);
    }
}

#[test]
fn a_lightning_gem_in_a_match_of_four_goes_off_as_itself_and_becomes_a_flame_gem() {
    let mut sim = board(FOUR);
    make_special(&mut sim, 5, 2, SpecialKind::Lightning);
    assert!(sim.swap(swap((5, 2), (6, 2))));
    let events = step_to_explosion(&mut sim);
    assert_eq!(explosions(&events)[0].kind, SpecialKind::Lightning);
    assert!(sim.gem(Pos::new(6, 2)).unwrap().is_flame());
    let struck = settle(&mut sim)
        .iter()
        .filter(|e| matches!(e, Event::Struck(_)))
        .count();
    // Its row and column, but for the gem that was made anew.
    assert_eq!(struck, 14);
}

/// Where the gems of a colour are, without the hypercubes.
fn places_of(sim: &Sim, color: usize) -> Vec<u32> {
    sim.gems()
        .filter(|(_, gem)| gem.color == color && !gem.is_hypercube())
        .map(|(_, gem)| gem.id)
        .collect()
}

#[test]
fn a_hypercube_matches_nothing_but_can_always_be_swapped() {
    let mut sim = board(PLAIN);
    let moves = sim.available_moves().len();
    // The last 0 of a row.
    sim.gem_mut(Pos::new(6, 2)).unwrap().special = Some(SpecialKind::Hypercube);
    let cube_moves = |sim: &Sim| {
        sim.available_moves()
            .iter()
            .filter(|swap| swap.from == Pos::new(6, 2))
            .count()
    };
    assert_eq!(cube_moves(&sim), 4);
    assert!(sim.available_moves().len() >= moves);
    assert!(!moves_in(&sim.colors_at_rest()).contains(&swap((6, 2), (7, 2))));
}

/// Step until all that is being destroyed is gone, and gems fall again. Returns the events and the tick of each.
fn step_through_strikes(sim: &mut Sim) -> Vec<(u32, Event)> {
    let mut events = Vec::new();
    for tick in 1.. {
        let is_last = sim.hold == 0;
        events.extend(sim.step().into_iter().map(|event| (tick, event)));
        if is_last {
            break;
        }
        assert!(tick < 2000, "it never ends");
    }
    events
}

#[test]
fn a_hypercube_destroys_the_colour_it_is_swapped_with() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 3, 3, SpecialKind::Hypercube);
    // One of its targets is special, and goes off in its turn.
    let color = sim.gem(Pos::new(3, 4)).unwrap().color;
    let doomed = places_of(&sim, color);
    let before: Vec<u32> = sim.gems().map(|(_, gem)| gem.id).collect();
    let cube = sim.gem(Pos::new(3, 3)).unwrap().id;
    // Whichever of the two is picked up.
    for pair in [swap((3, 3), (3, 4)), swap((3, 4), (3, 3))] {
        let mut sim = sim.clone();
        assert!(sim.swap(pair));
        let events = step_to_explosion(&mut sim);
        let blast = explosions(&events)[0].clone();
        assert_eq!((blast.kind, blast.color), (SpecialKind::Hypercube, color));
        // Neither of the two has moved.
        assert_eq!((blast.y, blast.col), (3.0, 3));
        assert_eq!(sim.gem(Pos::new(3, 3)).unwrap().id, cube);
        assert!(!sim.can_swap(pair));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::SwapRejected { .. }))
        );
        assert_eq!(blast.targets.len(), doomed.len());
        let swapped = blast.swapped.unwrap();
        assert_eq!((swapped.y, swapped.col), (3.0, 4));
        assert_eq!(blast.points, 50 * doomed.len() as u32);
        assert!(sim.gem(Pos::new(3, 3)).unwrap().is_spent());
        let mut leapt = Vec::new();
        let mut struck = Vec::new();
        for (tick, event) in step_through_strikes(&mut sim) {
            match event {
                Event::Leapt(leap) => leapt.push((tick, leap.to)),
                Event::Struck(gem) if gem.color == EVERY_COLOR => {
                    assert_eq!(tick, CUBE_CHARGE + 1);
                }
                Event::Struck(gem) => struck.push((tick - GEM_CHARGE, gem)),
                _ => {}
            }
        }
        // Each is struck once, in order, and breaks once it has charged.
        assert_eq!(leapt, struck);
        assert!(leapt.iter().map(|(_, gem)| gem).eq(&blast.targets));
        let place = |gem: &Blasted| (gem.y as usize, gem.col);
        assert!(
            blast
                .targets
                .windows(2)
                .all(|w| place(&w[0]) > place(&w[1]))
        );
        // All others are still there, and new gems are falling in.
        let left: Vec<u32> = sim.gems().map(|(_, gem)| gem.id).collect();
        for id in &before {
            let is_gone = *id == cube || doomed.contains(id);
            assert_eq!(left.contains(id), !is_gone);
        }
        settle(&mut sim);
        assert_eq!(sim.gems().count(), SIZE * SIZE);
    }
}

#[test]
fn two_hypercubes_destroy_the_whole_board() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 3, 3, SpecialKind::Hypercube);
    make_special(&mut sim, 3, 4, SpecialKind::Hypercube);
    let before: Vec<u32> = sim.gems().map(|(_, gem)| gem.id).collect();
    assert!(sim.swap(swap((3, 3), (3, 4))));
    let events = step_to_explosion(&mut sim);
    let blast = explosions(&events)[0];
    assert_eq!((blast.color, blast.targets.len()), (EVERY_COLOR, 63));
    let events = step_through_strikes(&mut sim);
    let count = |is: fn(&Event) -> bool| events.iter().filter(|(_, event)| is(event)).count();
    assert_eq!(
        count(|e| matches!(e, Event::Leapt(leap) if leap.is_all)),
        63
    );
    assert_eq!(count(|e| matches!(e, Event::Struck(_))), 64);
    let went_off = count(|e| matches!(e, Event::Exploded(_)));
    assert_eq!(went_off, 0, "the second has nothing left to do");
    assert!(sim.gems().all(|(_, gem)| !before.contains(&gem.id)));
    settle(&mut sim);
}

#[test]
fn a_hypercube_that_is_hit_destroys_the_colour_of_what_hit_it() {
    for kind in [SpecialKind::Flame, SpecialKind::Lightning] {
        let mut sim = board(PLAIN);
        make_special(&mut sim, 6, 2, kind);
        make_special(&mut sim, 7, 3, SpecialKind::Hypercube);
        assert!(sim.swap(swap((6, 2), (7, 2))));
        assert_eq!(explosions(&step_to_explosion(&mut sim))[0].kind, kind);
        let events = step_to_explosion(&mut sim);
        let blast = explosions(&events)[0];
        assert_eq!((blast.kind, blast.color), (SpecialKind::Hypercube, 0));
        assert_eq!(blast.swapped, None);
        settle(&mut sim);
    }
}

#[test]
fn a_hypercube_sets_off_the_special_gems_it_hits() {
    let mut sim = board(PLAIN);
    make_special(&mut sim, 3, 3, SpecialKind::Hypercube);
    let color = sim.gem(Pos::new(3, 4)).unwrap().color;
    let (hit, _) = sim
        .gems()
        .find(|(p, gem)| gem.color == color && p.row > 4)
        .unwrap();
    make_flame(&mut sim, hit.row, hit.col);
    assert!(sim.swap(swap((3, 3), (3, 4))));
    step_to_explosion(&mut sim);
    let events = step_to_explosion(&mut sim);
    let blast = explosions(&events)[0];
    assert_eq!((blast.kind, blast.col), (SpecialKind::Flame, hit.col));
    settle(&mut sim);
}

#[test]
fn prepared_setups_take_one_swap_to_use() {
    for seed in 0..30 {
        let mut sim = Sim::new(seed, Variant::Classic);
        assert_eq!(sim.prepare(Setup::Line(4)), None, "still falling");
        settle(&mut sim);
        let setups = [
            Setup::Special(SpecialKind::Flame),
            Setup::Special(SpecialKind::Lightning),
            Setup::Line(5),
            Setup::Multi(4),
            Setup::Special(SpecialKind::Hypercube),
        ];
        let swaps = setups.map(|setup| sim.prepare(setup).unwrap());
        assert!(sim.is_settled());
        assert!(match_groups(&sim.colors_at_rest()).is_empty());
        // None has spoilt another.
        for (setup, swap) in setups.into_iter().zip(swaps) {
            let mut sim = sim.clone();
            assert!(sim.swap(swap));
            let mut events = Vec::new();
            for _ in 0..SWAP_TICKS {
                events.extend(sim.step());
            }
            // The gem that went the other way may have made a match too.
            let matched = matches(&events)
                .into_iter()
                .find(|m| m.cells.contains(&swap.to));
            let kinds: Vec<_> = explosions(&events).iter().map(|e| e.kind).collect();
            match setup {
                Setup::Special(kind) => assert_eq!(kinds, [kind]),
                Setup::Line(_) => assert!(matched.unwrap().earns(SpecialKind::Hypercube)),
                Setup::Multi(_) => {
                    let kinds: Vec<_> = matched.unwrap().specials.iter().map(|e| e.kind).collect();
                    assert_eq!(kinds, [SpecialKind::Lightning, SpecialKind::Flame]);
                }
                Setup::Waiting(_) | Setup::Stuck => unreachable!("has its own test"),
            }
            settle(&mut sim);
        }
    }
}

#[test]
fn matches_of_every_length_can_be_prepared() {
    use SpecialKind::*;
    let setups = || {
        let lines = Setup::LINES.map(Setup::Line);
        lines.chain(Setup::MULTIS.map(Setup::Multi))
    };
    for (seed, setup) in (0..20).flat_map(|seed| setups().map(move |setup| (seed, setup))) {
        let mut sim = Sim::new(seed, Variant::Classic);
        settle(&mut sim);
        let swap = sim.prepare(setup).unwrap();
        // Even if part of it matches already, it stays until the swap.
        for _ in 0..200 {
            assert_eq!(sim.step(), [], "{setup:?}");
        }
        assert!(sim.swap(swap));
        let events: Vec<Event> = (0..SWAP_TICKS).flat_map(|_| sim.step()).collect();
        let matched = matches(&events);
        assert_eq!(matched.len(), 1, "{setup:?}");
        let kinds: Vec<_> = matched[0].specials.iter().map(|e| e.kind).collect();
        let (gems, expected) = match setup {
            Setup::Line(4) => (4, vec![Flame]),
            Setup::Line(5) => (5, vec![Hypercube]),
            Setup::Line(length) => (length, vec![Supernova]),
            Setup::Multi(3) => (5, vec![Lightning]),
            Setup::Multi(4) => (6, vec![Lightning, Flame]),
            Setup::Multi(5) => (7, vec![Lightning, Hypercube]),
            Setup::Multi(length) => (length + 2, vec![Lightning, Supernova]),
            _ => unreachable!(),
        };
        assert_eq!(
            (matched[0].cells.len(), kinds),
            (gems, expected),
            "{setup:?}"
        );
        settle(&mut sim);
    }
}

#[test]
fn a_long_match_is_not_spoilt_by_what_is_prepared_after_it() {
    for seed in 0..20 {
        let mut sim = Sim::new(seed, Variant::Classic);
        settle(&mut sim);
        let swap = sim.prepare(Setup::Line(8)).unwrap();
        sim.prepare(Setup::Special(SpecialKind::Flame)).unwrap();
        sim.prepare(Setup::Line(4)).unwrap();
        assert!(sim.swap(swap));
        let events: Vec<Event> = (0..SWAP_TICKS).flat_map(|_| sim.step()).collect();
        assert!(matches(&events).iter().any(|m| m.cells.len() == 8));
    }
}

/// Swapping (6,2) with (7,2) makes 0 0 0 along the bottom, and (7,3) will be a fourth 0.
fn fourth_falling(y: f32) -> Sim {
    let mut sim = board(PLAIN);
    // The whole column is on its way down.
    for row in 0..SIZE {
        let gem = sim.gem_mut(Pos::new(row, 3)).unwrap();
        gem.y = y - (7 - row) as f32;
    }
    sim.gem_mut(Pos::new(7, 3)).unwrap().color = 0;
    assert!(sim.swap(swap((6, 2), (7, 2))));
    sim
}

/// Step until the first match.
fn step_to_match(sim: &mut Sim) -> Match {
    for _ in 0..400 {
        if let Some(&m) = matches(&sim.step()).first() {
            return m.clone();
        }
    }
    panic!("nothing matched");
}

#[test]
fn a_swapped_match_waits_for_a_falling_gem_that_makes_it_better() {
    let mut sim = fourth_falling(0.0);
    for _ in 0..SWAP_TICKS {
        assert!(matches(&sim.step()).is_empty());
    }
    // It has matched, so it can no longer be swapped away.
    assert!(sim.is_at_rest(Pos::new(7, 1)) && !sim.can_swap(swap((7, 1), (6, 1))));
    let m = step_to_match(&mut sim);
    assert_eq!(m.cells.len(), 4);
    assert_eq!((m.origin, m.cause.move_id), (Pos::new(7, 2), 0));
    assert!(sim.gem(Pos::new(7, 2)).unwrap().is_flame());
    let events = settle(&mut sim);
    let finished = |e: &&Event| matches!(e, Event::MoveFinished { points, .. } if *points >= 100);
    assert_eq!(events.iter().filter(finished).count(), 1);
}

#[test]
fn a_swapped_match_does_not_wait_in_vain() {
    let at_once = |sim: &mut Sim| {
        for _ in 0..SWAP_TICKS - 1 {
            assert!(matches(&sim.step()).is_empty());
        }
        assert_eq!(matches(&sim.step())[0].cells.len(), 3);
    };
    // Another colour is falling.
    let mut sim = fourth_falling(0.0);
    sim.gem_mut(Pos::new(7, 3)).unwrap().color = 5;
    at_once(&mut sim);
    // The gem is still out of sight.
    at_once(&mut fourth_falling(-12.0));
    // While it waits, the falling gem is destroyed.
    let mut sim = fourth_falling(0.0);
    for _ in 0..SWAP_TICKS {
        sim.step();
    }
    let cause = Cause {
        move_id: 0,
        depth: 0,
    };
    sim.gem_mut(Pos::new(7, 3)).unwrap().state = GemState::clearing(cause);
    assert_eq!(matches(&sim.step())[0].cells.len(), 3);
}

#[test]
fn a_match_of_four_waits_for_a_fifth_and_becomes_a_hypercube() {
    let mut sim = board(FOUR);
    let gem = sim.gem_mut(Pos::new(6, 4)).unwrap();
    gem.color = 0;
    for row in 0..=6 {
        sim.gem_mut(Pos::new(row, 4)).unwrap().y -= 6.0;
    }
    assert!(sim.swap(swap((5, 2), (6, 2))));
    assert_eq!(step_to_match(&mut sim).cells.len(), 5);
    assert!(sim.gem(Pos::new(6, 2)).unwrap().is_hypercube());
}

#[test]
fn the_waiting_setup_makes_a_match_wait() {
    for (seed, length) in (0..100).flat_map(|seed| Setup::WAITS.map(move |n| (seed, n))) {
        let mut sim = Sim::new(seed, Variant::Classic);
        settle(&mut sim);
        let swap = sim.prepare(Setup::Waiting(length)).unwrap();
        assert!(sim.swap(swap));
        let mut waited = 0;
        let matched = loop {
            let events = sim.step();
            if let Some(&m) = matches(&events).first() {
                break m.clone();
            }
            waited += u32::from(!sim.waiting.is_empty());
            assert!(waited < 200);
        };
        // Long enough to see.
        assert!(waited > 24, "waited {waited}");
        assert_eq!((matched.cells.len(), matched.origin), (length, swap.to));
        assert!(matched.earns(match length {
            4 => SpecialKind::Flame,
            5 => SpecialKind::Hypercube,
            _ => SpecialKind::Supernova,
        }));
        settle(&mut sim);
    }
}

#[test]
fn finds_where_the_lines_of_a_match_cross() {
    let at = |list: &[(usize, usize)]| {
        let list: Vec<Pos> = list.iter().map(|&(r, c)| Pos::new(r, c)).collect();
        crossing(&list).map(|p| (p.row, p.col))
    };
    // An L, a T and a +.
    let l = [(0, 0), (1, 0), (2, 0), (2, 1), (2, 2)];
    let t = [(0, 0), (0, 1), (0, 2), (1, 1), (2, 1)];
    let plus = [(0, 1), (1, 0), (1, 1), (1, 2), (2, 1)];
    assert_eq!(at(&l), Some((2, 0)));
    assert_eq!(at(&t), Some((0, 1)));
    assert_eq!(at(&plus), Some((1, 1)));
    assert_eq!(at(&[(0, 0), (0, 1), (0, 2)]), None);
}

#[test]
fn a_gem_hit_in_mid_swap_is_destroyed_when_the_swap_ends() {
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 6, 2);
    assert!(sim.swap(swap((6, 2), (7, 2))));
    for _ in 0..SWAP_TICKS / 2 {
        sim.step();
    }
    // Makes no match. Only (6,3) is within reach.
    assert!(sim.swap(swap((6, 3), (6, 4))));
    let hit = sim.gem(Pos::new(6, 3)).unwrap().id;
    step_to_explosion(&mut sim);
    assert!(!is_clearing(&sim, 6, 3));
    for _ in 0..SWAP_TICKS / 2 {
        sim.step();
    }
    assert!(is_clearing(&sim, 6, 4) && !is_clearing(&sim, 6, 3));
    assert_eq!(sim.gem(Pos::new(6, 4)).unwrap().id, hit);
    settle(&mut sim);
}

#[test]
fn matches_earn_special_gems_by_their_shape() {
    use SpecialKind::{Flame, Hypercube, Lightning, Supernova};
    let earned = |origin: (usize, usize), list: &[(usize, usize)]| -> Vec<_> {
        let list: Vec<Pos> = list.iter().map(|&(r, c)| Pos::new(r, c)).collect();
        earned_specials(&list, Pos::new(origin.0, origin.1))
            .iter()
            .map(|e| (e.kind, (e.at.row, e.at.col)))
            .collect()
    };
    let row = |len| (0..len).map(|col| (0, col)).collect::<Vec<_>>();
    // A row, and a column down from its first gem.
    let ell = |across, down| [row(across), (1..down).map(|r| (r, 0)).collect()].concat();
    assert_eq!(earned((0, 1), &row(3)), []);
    assert_eq!(earned((0, 1), &row(4)), [(Flame, (0, 1))]);
    assert_eq!(earned((0, 1), &row(5)), [(Hypercube, (0, 1))]);
    for length in 6..=SIZE {
        assert_eq!(earned((0, 1), &row(length)), [(Supernova, (0, 1))]);
    }
    let origin = (0, 0);
    let lightning = (Lightning, origin);
    assert_eq!(earned(origin, &ell(3, 3)), [lightning]);
    assert_eq!(earned(origin, &ell(4, 3)), [lightning, (Flame, (0, 2))]);
    assert_eq!(earned(origin, &ell(3, 4)), [lightning, (Flame, (2, 0))]);
    assert_eq!(
        earned(origin, &ell(4, 4)),
        [lightning, (Flame, (0, 2)), (Flame, (2, 0))]
    );
    assert_eq!(earned(origin, &ell(5, 3)), [lightning, (Hypercube, (0, 2))]);
    assert_eq!(earned(origin, &ell(6, 3)), [lightning, (Supernova, (0, 3))]);
    // A T whose lines cross at the middle of the longer one.
    let tee = [row(4), vec![(1, 2), (2, 2)]].concat();
    assert_eq!(earned((0, 2), &tee), [(Lightning, (0, 2)), (Flame, (0, 1))]);
}

#[test]
fn a_t_with_a_line_of_four_leaves_a_flame_gem_too() {
    // Whether or not the gem that becomes the flame gem was special before.
    for before in [None, Some(SpecialKind::Flame), Some(SpecialKind::Lightning)] {
        let mut sim = board(TEE);
        // Makes the row of 0s four long.
        sim.gem_mut(Pos::new(5, 4)).unwrap().color = 0;
        sim.gem_mut(Pos::new(5, 3)).unwrap().special = before;
        assert!(sim.swap(swap((4, 2), (5, 2))));
        let mut events = Vec::new();
        for _ in 0..SWAP_TICKS {
            events.extend(sim.step());
        }
        assert_eq!(matches(&events)[0].cells.len(), 6);
        let went_off: Vec<_> = explosions(&events).iter().map(|e| e.kind).collect();
        assert_eq!(went_off, Vec::from_iter(before));
        let (lightning, flame) = (Pos::new(5, 2), Pos::new(5, 3));
        assert!(sim.gem(lightning).unwrap().is_lightning() && sim.is_at_rest(lightning));
        assert!(sim.gem(flame).unwrap().is_flame() && sim.is_at_rest(flame));
        assert_eq!(sim.gems().filter(|(_, g)| g.special.is_some()).count(), 2);
        settle(&mut sim);
    }
}

#[test]
fn crossing_lines_are_one_match() {
    let mut colors: Colors = [[None; SIZE]; SIZE];
    for (r, c) in [(2, 0), (2, 1), (2, 2), (0, 1), (1, 1)] {
        colors[r][c] = Some(3);
    }
    let groups = match_groups(&colors);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].1.len(), 5);
}

#[test]
fn match_order_is_horizontal_then_vertical_by_start_cell() {
    let mut colors: Colors = [[None; SIZE]; SIZE];
    colors[7][4..].fill(Some(1));
    for row in &mut colors[..3] {
        row[7] = Some(2);
    }
    for row in &mut colors[2..] {
        row[0] = Some(3);
    }
    let groups = match_groups(&colors);
    let runs: Vec<_> = groups
        .iter()
        .map(|(color, cells)| (*color, cells.len()))
        .collect();
    assert_eq!(runs, [(1, 4), (2, 3), (3, 6)]);
}

/// Swap constantly, including mid-cascade, and check the board stays coherent.
#[test]
fn frantic_play_keeps_the_board_intact() {
    let (mut exploded, mut struck, mut cubes) = (0, 0, 0);
    let (mut all_started, mut mid_fall, mut levels) = (0, 0, 0);
    for seed in 0..40 {
        let mut sim = Sim::new(seed, Variant::Classic);
        let mut rng = Rng::new(seed);
        let (mut started, mut finished) = (0, 0);
        let mut points = 0;
        for tick in 0..20_000 {
            if sim.is_level_over() {
                assert!(sim.next_level());
                levels += 1;
            }
            if !sim.accepts_moves() && sim.stage() != Stage::Interlude {
                // The game has ended without a move left.
                break;
            }
            if tick % 17 == 0 {
                let moves = sim.available_moves();
                if !moves.is_empty() {
                    let settled = sim.is_settled();
                    let m = moves[rng.next() as usize % moves.len()];
                    assert!(sim.swap(m));
                    started += 1;
                    mid_fall += u32::from(!settled);
                }
            }
            for event in sim.step() {
                if let Event::Exploded(e) = &event {
                    exploded += u32::from(e.kind == SpecialKind::Flame);
                    struck += u32::from(e.kind == SpecialKind::Lightning);
                    cubes += u32::from(e.kind == SpecialKind::Hypercube);
                }
                if let Event::MoveFinished { points: p, .. } = event {
                    finished += 1;
                    points += p;
                }
            }
            for col in 0..SIZE {
                let mut last = f32::MIN;
                for row in 0..SIZE {
                    if let Some(gem) = sim.gem(Pos::new(row, col)) {
                        assert!(gem.y <= row as f32);
                        assert!(gem.y - last > 0.999, "gems overlap");
                        last = gem.y;
                    }
                }
            }
        }
        for event in settle(&mut sim) {
            if let Event::MoveFinished { points: p, .. } = event {
                finished += 1;
                points += p;
            }
        }
        all_started += started;
        assert!(finished == started && sim.active.is_empty());
        assert_eq!(points, sim.score, "every point belongs to a move");
    }
    assert!(all_started > 1000 && mid_fall > 1000 && levels > 40);
    assert!(exploded > 100 && struck > 10 && cubes > 0);
}

/// A game of blitz with this board, during blazing speed or not.
pub(super) fn blitz_board(is_ablaze: bool) -> Sim {
    let mut sim = board(PLAIN);
    start(&mut sim, Variant::Blitz);
    if is_ablaze {
        sim.set_ablaze();
    }
    sim
}

/// What the only move under way has done, once its first match or explosion has come.
fn tally_at_first(sim: &mut Sim) -> compliments::Tally {
    for _ in 0..400 {
        let events = sim.step();
        if !matches(&events).is_empty() || !explosions(&events).is_empty() {
            assert_eq!(sim.active.len(), 1);
            return sim.active[0].tally;
        }
    }
    panic!("nothing happened");
}

#[test]
fn moves_keep_a_tally_of_what_they_do() {
    let none = compliments::Tally::default();
    // Every gem of a match counts, whether or not it becomes a special gem.
    let mut sim = board(FOUR);
    assert!(sim.swap(swap((5, 2), (6, 2))));
    let four = compliments::Tally {
        waves: 1,
        new_flames: 1,
        largest: 4,
        gems: 4,
        ..none
    };
    assert_eq!(tally_at_first(&mut sim), four);

    // A flame gem that is matched is not counted twice.
    let mut sim = board(PLAIN);
    make_flame(&mut sim, 7, 1);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    let tally = tally_at_first(&mut sim);
    // Of the 3 x 3 around it, only the row above and its own row are on the board.
    let flame = compliments::Tally {
        waves: 1,
        flames: 1,
        largest: 3,
        gems: 6,
        ..none
    };
    assert_eq!(tally, flame);

    // Two hypercubes clear the whole board, themselves included. Only one of them goes off.
    let mut sim = board(PLAIN);
    make_special(&mut sim, 4, 4, SpecialKind::Hypercube);
    make_special(&mut sim, 4, 5, SpecialKind::Hypercube);
    assert!(sim.swap(swap((4, 4), (4, 5))));
    let all = compliments::Tally {
        hypercubes: 1,
        gems: 64,
        ..none
    };
    assert_eq!(tally_at_first(&mut sim), all);
}

#[test]
fn stats_count_what_has_gone_off() {
    for kind in [
        SpecialKind::Flame,
        SpecialKind::Lightning,
        SpecialKind::Hypercube,
        SpecialKind::Supernova,
    ] {
        let mut sim = Sim::new(7, Variant::Classic);
        while !sim.is_settled() {
            sim.step();
        }
        let swap = sim.prepare(Setup::Special(kind)).unwrap();
        assert!(sim.swap(swap));
        assert_eq!(sim.stats().detonated(kind), 0);
        step_to_explosion(&mut sim);
        assert_eq!(sim.stats().detonated(kind), 1, "{kind:?}");
    }
    // Only one of two goes off, but both are used up.
    let mut sim = board(PLAIN);
    make_special(&mut sim, 3, 3, SpecialKind::Hypercube);
    make_special(&mut sim, 3, 4, SpecialKind::Hypercube);
    assert!(sim.swap(swap((3, 3), (3, 4))));
    step_to_explosion(&mut sim);
    assert_eq!(sim.stats().detonated(SpecialKind::Hypercube), 2);
}

/// The best move is one of the player's, and nothing is lost in a saved game.
#[test]
fn stats_agree_with_the_events_of_a_game() {
    let mut blazes = 0;
    for (seed, variant) in (0..4).flat_map(|seed| Variant::ALL.map(|variant| (seed, variant))) {
        let mut sim = Sim::new(seed, variant);
        let (mut best, mut flames, mut blasts) = (0, 0, 0);
        for _ in 0..12_000 {
            if let Some(swap) = sim.suggest_move() {
                sim.swap(swap);
            }
            let is_blazing = sim.is_blazing();
            for event in sim.step() {
                match event {
                    Event::MoveFinished { move_id, points } if move_id != Sim::HURRAH_ID => {
                        best = best.max(points);
                    }
                    Event::Exploded(e) if e.kind == SpecialKind::Flame => {
                        flames += 1;
                        blasts += u32::from(is_blazing);
                    }
                    _ => {}
                }
            }
        }
        let running = sim.active.iter().filter(|m| m.id != Sim::HURRAH_ID);
        best = running.map(|m| m.points).fold(best, u32::max);
        assert_eq!(best > 0, variant != Variant::Poker);
        assert_eq!(sim.stats().best_move, best);
        let counted = sim.stats().detonated(SpecialKind::Flame);
        assert!((flames - blasts..=flames).contains(&counted));
        blazes += flames - counted;
        let saved = sim.save().unwrap();
        assert!(saved.score >= sim.score);
        assert_eq!(Sim::restore(&saved).save(), Some(saved));
    }
    assert!(blazes > 0, "matches that explode are no flame gems");
}
