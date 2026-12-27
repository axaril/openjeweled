use super::{
    board::{
        gem::{self, CLEAR_TICKS, SWAP_TICKS},
        generation::Batch,
        matching::{
            Colors, crossing, earned_specials, has_match, has_move, has_special_move, match_groups,
            moves_in,
        },
    },
    modes::{
        alchemy, blitz,
        classic::{Classic, progress_needed},
        variant,
    },
    *,
};

/// Build a settled board from rows of colour digits.
fn board(rows: [&str; SIZE]) -> Sim {
    let mut sim = Sim::new(1, Variant::Classic);
    for p in positions() {
        let color = rows[p.row].as_bytes()[p.col] - b'0';
        let gem = sim.gem_mut(p).unwrap();
        gem.color = color as usize;
        gem.y = p.row as f32;
    }
    sim
}

/// Make it a game against the clock that has just started. The board must be at rest.
fn start(sim: &mut Sim, variant: Variant) {
    sim.rules = variant::Rules::new(variant);
    sim.rules.blitz_mut().unwrap().skip_wait();
    assert_eq!(sim.step(), [Event::Started]);
}

/// No matches; swapping (7,2) with (6,2) makes 0 0 0 along the bottom.
const PLAIN: [&str; SIZE] = [
    "12345612", "34561234", "56123456", "12345612", "34561234", "56123456", "12045612", "00561234",
];

fn settle(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..20_000 {
        events.extend(sim.step());
        if sim.is_settled() && sim.active.is_empty() {
            return events;
        }
    }
    panic!("board never settled");
}

fn matches(events: &[Event]) -> Vec<&Match> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Matched(m) => Some(m),
            _ => None,
        })
        .collect()
}

fn swap(a: (usize, usize), b: (usize, usize)) -> Swap {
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
fn colors(sim: &Sim) -> Colors {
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

/// The top two rows are new, and nothing below them can be matched.
#[test]
fn refills_leave_a_move_except_in_the_later_levels_of_classic() {
    let new: Vec<Pos> = positions().filter(|p| p.row < 2).collect();
    let refills = |rules| {
        let mut sim = Sim::new(1, Variant::Classic);
        sim.rules = rules;
        let boards: Vec<Colors> = (0..500)
            .map(|_| {
                for p in positions() {
                    sim.gem_mut(p).unwrap().color = (p.col + 2 * p.row) % COLORS;
                }
                let before = colors(&sim);
                assert!(!has_move(&before));
                sim.draw_colors(&new, Batch::Refill);
                let after = colors(&sim);
                assert_eq!(before[2..], after[2..], "only new gems change");
                after
            })
            .collect();
        assert!(boards.iter().any(has_match), "cascades may go on");
        boards.iter().filter(|board| !has_move(board)).count()
    };
    assert_eq!(refills(variant::Rules::new(Variant::Classic)), 0);
    assert_eq!(refills(variant::Rules::new(Variant::Blitz)), 0);
    assert!(refills(variant::Rules::Classic(Classic::new(2, 0))) > 0);
}

#[test]
fn a_refill_that_cannot_leave_a_move_is_taken_as_it_is() {
    let mut sim = Sim::new(1, Variant::Blitz);
    sim.cells = [[Cell::Empty(None); SIZE]; SIZE];
    let gem = sim.new_gem(0.0, None);
    sim.cells[0][0] = Cell::Gem(gem);
    sim.draw_colors(&[Pos::new(0, 0)], Batch::Refill);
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
    assert!(events.contains(&Event::SwapRejected));
    assert_eq!(sim.colors_where(|_| true), before);
    assert_eq!(sim.score, 0);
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

fn explosions(events: &[Event]) -> Vec<&Explosion> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Exploded(e) => Some(e),
            _ => None,
        })
        .collect()
}

fn make_flame(sim: &mut Sim, row: usize, col: usize) {
    make_special(sim, row, col, SpecialKind::Flame);
}

fn make_special(sim: &mut Sim, row: usize, col: usize, kind: SpecialKind) {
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
        assert!(!events.contains(&Event::SwapRejected));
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

#[test]
fn levels() {
    for (level, needed) in [
        (1, 2_500),
        (2, 3_250),
        (4, 4_750),
        (20, 16_750),
        (100, 76_750),
    ] {
        assert_eq!(progress_needed(level), needed);
    }
}

#[test]
fn a_level_ends_once_its_progress_is_made() {
    // The first match on level 4, which is worth 50, after this much progress. Then all that follows.
    let play = |progress| {
        let mut sim = board(PLAIN);
        sim.rules = variant::Rules::Classic(Classic::new(4, progress));
        assert!(sim.swap(swap((6, 2), (7, 2))));
        loop {
            let events = sim.step();
            if let [first] = matches(&events)[..] {
                assert_eq!((first.points, sim.score), (200, 200), "times the level");
                let is_done = sim.is_level_done();
                assert_ne!(sim.accepts_moves(), is_done);
                return (sim, is_done);
            }
        }
    };
    let state = |sim: &Sim| match sim.rules {
        variant::Rules::Classic(classic) => (classic.level, classic.progress),
        _ => unreachable!(),
    };
    for (before, after) in [(0, 50), (4_699, 4_749)] {
        let (mut sim, is_done) = play(before);
        assert!(!is_done && !sim.next_level());
        assert_eq!(state(&sim), (4, after), "progress is not multiplied");
    }
    for progress in [4_700, 4_740] {
        let (mut sim, is_done) = play(progress);
        assert!(is_done && !sim.next_level(), "the match has yet to clear");
        let later = settle(&mut sim);
        assert!(!sim.is_level_over(), "it is shown for a moment");
        let done = later.iter().filter(|e| **e == Event::LevelDone).count();
        assert!(done == 1 && later.last() == Some(&Event::LevelDone));
        // It waits for as long as it takes.
        let waiting: Vec<Event> = (0..1_000).flat_map(|_| sim.step()).collect();
        assert!(waiting.is_empty() && sim.is_level_over());
        assert!(sim.available_moves().is_empty() && sim.save().unwrap().level() == Some(5));
        let score = sim.score;
        let saved = sim.save();
        assert!(sim.next_level() && !sim.next_level());
        assert_eq!(state(&sim), (5, 0), "nothing is carried over");
        assert_eq!((sim.score, sim.save()), (score, saved));
        assert!(sim.accepts_moves() && sim.has_low_moves());
        assert!((0..1_000).all(|_| sim.step().is_empty()), "nothing matches");
    }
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
            if !sim.accepts_moves() && !sim.is_level_done() {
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

/// Play a game of blitz, making a move whenever there is one, and return all that happened.
fn play_blitz(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while !events.contains(&Event::GameOver) {
        assert!(sim.tick < 200_000, "never over");
        if let Some(swap) = sim.suggest_move() {
            assert!(sim.swap(swap));
        }
        events.extend(sim.step());
    }
    events
}

#[test]
fn blitz_lasts_a_minute_once_the_gems_have_dropped() {
    let mut sim = Sim::new(3, Variant::Blitz);
    let mut settled = None;
    let start = loop {
        assert_eq!(sim.time_left(), Some(blitz::BLITZ_TIME));
        // Not even with gems that have landed already.
        assert!(sim.is_starting() && !sim.accepts_moves());
        assert!(sim.available_moves().is_empty());
        assert!(!sim.swap(swap((7, 0), (7, 1))));
        let has_started = sim.step().contains(&Event::Started);
        if settled.is_none() && sim.is_settled() {
            settled = Some(sim.tick);
        }
        if has_started {
            break sim.tick;
        }
    };
    assert_eq!(start - settled.unwrap(), u64::from(blitz::GO_AFTER));
    assert!(!sim.is_starting() && sim.accepts_moves());
    while !sim.step().contains(&Event::TimeUp) {}
    assert_eq!(sim.tick - start, 60 * 120);
    assert!(!sim.accepts_moves() && sim.available_moves().is_empty());
}

#[test]
fn blitz_counts_what_the_last_moves_set_off() {
    let mut scored_late = false;
    for seed in 0..20 {
        let mut sim = Sim::new(seed, Variant::Blitz);
        let events = play_blitz(&mut sim);
        let time_up = events.iter().position(|e| *e == Event::TimeUp).unwrap();
        let points = |events: &[Event]| -> u32 {
            let finished = events.iter().filter_map(|e| match e {
                Event::MoveFinished { points, .. } | Event::SpeedBonus { points, .. } => {
                    Some(*points)
                }
                _ => None,
            });
            finished.sum()
        };
        assert_eq!(points(&events), sim.score, "every move is finished");
        assert!(events.contains(&Event::BlazingSpeed), "was quick enough");
        assert!(!events[time_up..].contains(&Event::Shuffled));
        scored_late |= points(&events[time_up..]) > 0;
        // It is over only once.
        assert!((0..1_000).all(|_| sim.step().is_empty()));
    }
    assert!(scored_late);
}

#[test]
fn classic_has_no_time_limit() {
    let mut sim = Sim::new(3, Variant::Classic);
    for _ in 0..2 * blitz::BLITZ_TIME {
        let events = sim.step();
        assert!(!events.contains(&Event::TimeUp) && !events.contains(&Event::GameOver));
    }
    assert!(sim.time_left().is_none() && sim.accepts_moves());
}

/// Prepared, as few boards get there by themselves. In blitz new gems take their place.
#[test]
fn classic_is_over_when_there_is_no_move_left() {
    for seed in 0..COLORS as u64 * 3 {
        for variant in [Variant::Classic, Variant::Blitz, Variant::Alchemy] {
            let mut sim = Sim::new(seed, variant);
            settle(&mut sim);
            while !sim.accepts_moves() {
                sim.step();
            }
            assert!(
                sim.prepare(Setup::Special(SpecialKind::Hypercube))
                    .is_some()
            );
            assert!(sim.prepare(Setup::Stuck).is_none());
            assert!(!has_match(&colors(&sim)) && !has_move(&colors(&sim)));
            let first = sim.step();
            if variant != Variant::Classic {
                assert_eq!(first, [Event::Shuffled]);
                assert!(sim.suggest_move().is_some());
                continue;
            }
            assert_eq!(first, [Event::NoMoves]);
            assert!(!sim.accepts_moves() && !sim.swap(swap((0, 0), (0, 1))));
            assert!(sim.prepare(Setup::Line(4)).is_none());
            let later: Vec<Event> = (0..1000).flat_map(|_| sim.step()).collect();
            assert_eq!(later, [Event::GameOver], "once, and nothing after it");
        }
    }
}

/// Moves are made at random, not always the best, until each game ends by itself.
#[test]
fn games_of_classic_end_only_without_a_move() {
    let mut ended = 0;
    for seed in 0..20 {
        let mut sim = Sim::new(seed, Variant::Classic);
        for _ in 0..60_000 {
            sim.next_level();
            if sim.is_settled()
                && let Some(swap) = sim.suggest_move()
            {
                sim.swap(swap);
            }
            let events = sim.step();
            assert!(!events.contains(&Event::Shuffled));
            if events.contains(&Event::NoMoves) {
                assert!(sim.is_idle() && !has_move(&colors(&sim)) && !sim.has_hypercube());
                assert!(
                    sim.level() > Some(1),
                    "the first level always leaves a move"
                );
                ended += 1;
                break;
            }
        }
    }
    assert!(ended > 0);
}

#[test]
fn the_ignition_meter_quickens_clears_but_not_their_shrinking() {
    let ticks_until_gone = |ending: Ending, is_ablaze: bool| {
        let mut sim = blitz_board(is_ablaze);
        let at = Pos::new(0, 0);
        let cause = Cause {
            move_id: 0,
            depth: 0,
        };
        sim.gem_mut(at).unwrap().state = GemState::Clearing {
            ticks: 0.0,
            cause,
            ending,
        };
        let mut ticks = 0;
        while sim.gem(at).is_some() {
            sim.advance_clears();
            ticks += 1;
        }
        ticks
    };
    for (ending, quick) in [
        // Only the swell: 7.5 / 1.65 + 22.5, rounded up.
        (Ending::Shrinks, 28),
        // All of it: 30 / 1.65, rounded up.
        (Ending::Joins(0), 19),
        (Ending::Breaks, CLEAR_TICKS),
        (Ending::Burns, CLEAR_TICKS),
    ] {
        assert_eq!(ticks_until_gone(ending, false), CLEAR_TICKS, "{ending:?}");
        assert_eq!(ticks_until_gone(ending, true), quick, "{ending:?}");
    }
}

#[test]
fn blazing_speed_quickens_swaps_and_has_them_explode() {
    // How long the swap takes, and what the first match brings with it.
    let play = |is_ablaze: bool| {
        let mut sim = board(PLAIN);
        start(&mut sim, Variant::Blitz);
        if is_ablaze {
            sim.set_ablaze();
        }
        assert!(sim.swap(swap((7, 2), (6, 2))));
        let start = sim.tick;
        loop {
            let events = sim.step();
            if !matches(&events).is_empty() {
                return (sim.tick - start, events, sim);
            }
        }
    };
    let explosions = |events: &[Event]| -> Vec<Explosion> {
        let exploded = events.iter().filter_map(|e| match e {
            Event::Exploded(e) => Some(e.clone()),
            _ => None,
        });
        exploded.collect()
    };
    let (usual, events, _) = play(false);
    assert_eq!(usual, u64::from(SWAP_TICKS));
    assert!(explosions(&events).is_empty());

    let (quick, events, mut sim) = play(true);
    assert_eq!(quick, 15, "24 / 1.65, rounded up");
    let [explosion] = &explosions(&events)[..] else {
        panic!("one explosion")
    };
    assert_eq!(explosion.kind, SpecialKind::Flame);
    assert_eq!((explosion.y, explosion.col), (7.0, 2), "at the swapped gem");
    // The three above, and the one to the right. Those to the left are in the match.
    assert_eq!(explosion.gems.len(), 4);
    // Nothing for going off, as it is no flame gem.
    assert_eq!(explosion.points, 4 * 20 * 5);
    // Cascades do not explode by themselves, and it leaves no flame gem.
    assert!(sim.gems().all(|(_, gem)| gem.special.is_none()));
    let later = settle(&mut sim);
    let has_special = matches(&later).iter().any(|m| !m.specials.is_empty());
    assert!(has_special || explosions(&later).is_empty());
}

#[test]
fn classic_has_no_speed_bonus() {
    let mut sim = Sim::new(5, Variant::Classic);
    for _ in 0..20_000 {
        if let Some(swap) = sim.suggest_move() {
            sim.swap(swap);
        }
        let events = sim.step();
        assert!(!events.iter().any(|e| matches!(e, Event::SpeedBonus { .. })));
    }
    assert!(sim.speed_bonus() == 0 && sim.ignition().is_none() && !sim.is_blazing());
}

/// A game of blitz with this board, during blazing speed or not.
fn blitz_board(is_ablaze: bool) -> Sim {
    let mut sim = board(PLAIN);
    start(&mut sim, Variant::Blitz);
    if is_ablaze {
        sim.set_ablaze();
    }
    sim
}

#[test]
fn blitz_stands_still_during_matches_except_for_the_time_during_blazing_speed() {
    let specials = [
        None,
        Some(SpecialKind::Lightning),
        Some(SpecialKind::Hypercube),
    ];
    for (special, is_ablaze) in specials
        .into_iter()
        .flat_map(|special| [(special, false), (special, true)])
    {
        let mut sim = blitz_board(is_ablaze);
        sim.gem_mut(Pos::new(6, 2)).unwrap().special = special;
        assert!(sim.swap(swap((7, 2), (6, 2))));
        let mut frozen = 0;
        while !(sim.is_settled() && sim.active.is_empty()) {
            let (time, meter) = (sim.time_left(), sim.ignition());
            sim.step();
            let is_busy = sim.hold > 0
                || !sim.waiting.is_empty()
                || sim.gems().any(|(_, gem)| gem.is_doomed());
            let what = format!("{special:?}, ablaze: {is_ablaze}, busy: {is_busy}");
            if sim.is_blazing() {
                assert_ne!(sim.time_left(), time, "{what}");
                assert_eq!(sim.ignition() == meter, is_busy, "{what}");
            } else if !is_ablaze {
                assert_eq!(sim.time_left() == time, is_busy, "{what}");
            }
            frozen += u32::from(is_busy);
        }
        // With lightning, for all of it.
        assert!(frozen > if special.is_some() { 120 } else { 1 });
    }
}

#[test]
fn blazing_speed_is_played_out_when_the_time_is_up() {
    for is_ablaze in [false, true] {
        let mut sim = blitz_board(is_ablaze);
        let blitz = sim.rules.blitz_mut().unwrap();
        blitz.set_time_left(120);
        let start = sim.tick;
        while !sim.step().contains(&Event::TimeUp) {
            assert!(sim.accepts_moves());
            if sim.tick - start == 240 {
                assert_eq!(sim.time_left(), Some(0));
                assert!(sim.swap(swap((7, 2), (6, 2))), "still playing");
            }
        }
        // A second, or eight of blazing speed, which stands still during the matches.
        let lasted = sim.tick - start;
        if is_ablaze {
            assert!(lasted > 8 * 120, "{lasted}");
        } else {
            assert_eq!(lasted, 120);
        }
        assert!(!sim.accepts_moves() && !sim.is_blazing());
    }
}

/// A game of blitz with these special gems, whose time is up on the next tick.
fn blitz_ending(specials: &[(usize, usize, SpecialKind)]) -> Sim {
    let mut sim = blitz_board(false);
    for &(row, col, kind) in specials {
        make_special(&mut sim, row, col, kind);
    }
    let blitz = sim.rules.blitz_mut().unwrap();
    blitz.set_time_left(1);
    assert!(sim.step().contains(&Event::TimeUp));
    sim
}

/// What explodes until the game is over, each with the ticks since now.
fn step_to_the_end(sim: &mut Sim) -> Vec<(u64, Explosion)> {
    let start = sim.tick;
    let mut found = Vec::new();
    while sim.tick - start < 50_000 {
        let events = sim.step();
        let at = sim.tick - start;
        found.extend(explosions(&events).into_iter().map(|e| (at, e.clone())));
        if events.contains(&Event::GameOver) {
            return found;
        }
    }
    panic!("never over");
}

#[test]
fn the_final_hurrah_sets_off_special_gems_row_by_row() {
    use SpecialKind::Flame;
    // Far enough apart, and the lower ones are in columns where nothing has moved before.
    let mut sim = blitz_ending(&[(7, 7, Flame), (0, 1, Flame), (0, 4, Flame), (4, 7, Flame)]);
    let found = step_to_the_end(&mut sim);
    let places: Vec<_> = found.iter().take(4).map(|(_, e)| (e.y, e.col)).collect();
    assert_eq!(places, [(0.0, 1), (0.0, 4), (4.0, 7), (7.0, 7)]);
    // 1.25 s, and then 0.25 s for each. A fuse burns out on the next tick.
    let times: Vec<_> = found.iter().take(4).map(|(at, _)| *at).collect();
    assert_eq!(times, [181, 211, 241, 271]);
}

#[test]
fn the_final_hurrah_goes_on_until_no_special_gems_are_left() {
    let mut had_another_pass = false;
    for seed in 0..40 {
        let mut sim = blitz_ending(&[
            (1, 1, SpecialKind::Lightning),
            (3, 5, SpecialKind::Hypercube),
            (6, 2, SpecialKind::Flame),
        ]);
        sim.rng = Rng::new(seed);
        let (next_move, mut passes, mut is_over) = (sim.next_move, 0, false);
        let mut points = 0;
        while !is_over {
            assert!(sim.tick < 50_000, "never over");
            for event in sim.step() {
                match event {
                    Event::MoveFinished { points: more, .. } => {
                        passes += 1;
                        points += more;
                    }
                    Event::GameOver => is_over = true,
                    _ => {}
                }
            }
        }
        assert!(sim.gems().all(|(_, gem)| gem.special.is_none()));
        assert_eq!(points, sim.score, "every point belongs to a pass");
        assert_eq!(sim.next_move, next_move, "none of them is a player's move");
        had_another_pass |= passes > 1;
    }
    assert!(had_another_pass);
}

#[test]
fn a_hypercube_in_the_final_hurrah_goes_off_with_a_gem_beside_it() {
    use SpecialKind::Hypercube;
    let mut colors = std::collections::HashSet::new();
    for seed in 0..20 {
        let mut sim = blitz_ending(&[(0, 0, Hypercube), (0, 1, Hypercube)]);
        sim.rng = Rng::new(seed);
        let below = sim.gem(Pos::new(1, 0)).unwrap().color;
        let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
        assert_eq!((first.col, first.color), (0, below), "not the other one");

        let mut sim = blitz_ending(&[(4, 4, Hypercube)]);
        sim.rng = Rng::new(seed);
        let beside: Vec<_> = Pos::new(4, 4)
            .neighbors()
            .map(|p| sim.gem(p).unwrap().color)
            .collect();
        let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
        assert!(beside.contains(&first.color));
        colors.insert(first.color);
    }
    assert!(colors.len() > 1, "always the same");

    // Only with another if there is nothing else.
    let mut sim = blitz_ending(&[(0, 0, Hypercube), (0, 1, Hypercube), (1, 0, Hypercube)]);
    let (_, first) = step_to_the_end(&mut sim).swap_remove(0);
    assert_eq!((first.col, first.color), (0, EVERY_COLOR));
}

#[test]
fn the_board_protects_the_streak() {
    use modes::speed::Protection;
    let sim = blitz_board(false);
    assert_eq!(sim.protection(), Protection::None);

    // A swap does not, whether it matches or not.
    let mut wasted = sim.clone();
    assert!(wasted.swap(swap((0, 0), (0, 1))));
    while !wasted.is_settled() {
        assert_eq!(wasted.protection(), Protection::None);
        wasted.step();
    }

    // Matching and falling pause it, until all has landed.
    let mut plain = sim.clone();
    assert!(plain.swap(swap((7, 2), (6, 2))));
    while matches(&plain.step()).is_empty() {
        assert_eq!(plain.protection(), Protection::None);
    }
    while !plain.is_settled() {
        assert_eq!(plain.protection(), Protection::Pause);
        plain.step();
    }
    assert_eq!(plain.protection(), Protection::None);

    // Lightning refreshes it for as long as it holds up the board.
    for kind in [SpecialKind::Lightning, SpecialKind::Hypercube] {
        let mut sim = sim.clone();
        sim.gem_mut(Pos::new(6, 2)).unwrap().special = Some(kind);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        let mut refreshed = 0;
        while refreshed == 0 || sim.is_detonating() {
            sim.step();
            refreshed += u32::from(sim.protection() == Protection::Refresh);
            assert_eq!(
                sim.protection() == Protection::Refresh,
                sim.is_detonating(),
                "{kind:?}"
            );
        }
        assert!(refreshed > 120);
        assert_eq!(sim.protection(), Protection::Pause, "now gems fall");
    }
}

#[test]
fn a_swap_that_makes_two_matches_charges_the_meter_twice() {
    let mut double = PLAIN;
    // The same swap also brings a third 5 here.
    double[6] = "55045612";
    let [once, twice] = [PLAIN, double].map(|rows| {
        let mut sim = board(rows);
        start(&mut sim, Variant::Blitz);
        sim.unlock_meter();
        assert!(sim.swap(swap((7, 2), (6, 2))));
        loop {
            let events = sim.step();
            let matched = matches(&events).len();
            if matched > 0 {
                let is_bonus = |e: &&Event| matches!(e, Event::SpeedBonus { .. });
                assert_eq!(events.iter().filter(is_bonus).count(), 1);
                return (matched, sim.ignition().unwrap());
            }
        }
    });
    assert_eq!((once.0, twice.0), (1, 2));
    assert!(once.1 > 0.0);
    assert_eq!(twice.1, 2.0 * once.1);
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

/// A game of alchemy blitz with this board, whose clock has started.
fn alchemy_board() -> Sim {
    let mut sim = board(PLAIN);
    start(&mut sim, Variant::Alchemy);
    sim
}

fn alchemy(sim: &mut Sim) -> &mut alchemy::Alchemy {
    match &mut sim.rules {
        variant::Rules::Timed {
            alchemy: Some(alchemy),
            ..
        } => alchemy,
        _ => panic!("it is alchemy blitz"),
    }
}

/// Step until something has turned tiles, and return the events of that tick.
fn step_to_flip(sim: &mut Sim) -> Vec<Event> {
    for _ in 0..1_000 {
        let events = sim.step();
        if events.iter().any(|e| matches!(e, Event::Flipped { .. })) {
            return events;
        }
    }
    panic!("nothing has turned");
}

fn tiles_of(sim: &Sim, metal: Metal) -> Vec<Pos> {
    positions()
        .filter(|p| sim.metal(*p) == Some(metal))
        .collect()
}

#[test]
fn a_match_flips_the_row_it_is_in_up_to_gold() {
    let mut sim = alchemy_board();
    assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
    // One tile is ahead, and one is done.
    alchemy(&mut sim).tiles[7][5] = Metal::Lead;
    alchemy(&mut sim).tiles[7][6] = Metal::Gold;
    assert!(sim.swap(swap((7, 2), (6, 2))));
    let events = step_to_flip(&mut sim);
    let flipped = events.iter().find_map(|e| match e {
        Event::Flipped {
            tiles, makes_gold, ..
        } => Some((tiles.len(), *makes_gold)),
        _ => None,
    });
    assert_eq!(flipped, Some((7, true)));
    assert_eq!(tiles_of(&sim, Metal::Lead).len(), 6);
    assert!(tiles_of(&sim, Metal::Lead).iter().all(|p| p.row == 7));
    let gold = [Pos::new(7, 5), Pos::new(7, 6)];
    assert_eq!(tiles_of(&sim, Metal::Gold), gold);
}

#[test]
fn crossing_lines_flip_a_row_and_a_column_once() {
    let mut sim = alchemy_board();
    // A T: the row 4 from 2 to 4, and the column 3 from 4 to 6.
    let cells = [(4, 2), (4, 3), (4, 4), (5, 3), (6, 3)].map(|(row, col)| Pos::new(row, col));
    let cause = Cause {
        move_id: 0,
        depth: 0,
    };
    let matched = sim.clear_match(0, cells.to_vec(), cause);
    sim.apply_variant(&mut vec![Event::Matched(matched)]);
    let lead = tiles_of(&sim, Metal::Lead);
    assert_eq!(lead.len(), 15);
    assert!(lead.iter().all(|p| p.row == 4 || p.col == 3));
    assert!(tiles_of(&sim, Metal::Gold).is_empty());
}

#[test]
fn what_special_gems_destroy_flips_its_tile() {
    // The flame gem lands at the end of the bottom row, so the row above it is hit.
    let mut sim = alchemy_board();
    make_flame(&mut sim, 6, 2);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    step_to_flip(&mut sim);
    let above: Vec<Pos> = (1..4).map(|col| Pos::new(6, col)).collect();
    let lead = tiles_of(&sim, Metal::Lead);
    assert_eq!(lead.len(), 7 + 3, "{lead:?}");
    assert!(above.iter().all(|p| lead.contains(p)));
    // The gem beside the match is in its row, and then the flame gem destroys it as well.
    assert_eq!(tiles_of(&sim, Metal::Gold), [Pos::new(7, 3)]);

    // Lightning destroys the row that the match has turned already, and a column.
    let mut sim = alchemy_board();
    make_special(&mut sim, 6, 2, SpecialKind::Lightning);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    step_to_flip(&mut sim);
    while sim.is_detonating() {
        sim.step();
    }
    let gold = tiles_of(&sim, Metal::Gold);
    assert!((0..8).all(|col| gold.contains(&Pos::new(7, col))));
    assert!((0..7).all(|row| sim.metal(Pos::new(row, 2)) == Some(Metal::Lead)));
}

/// The board is gold but for the bottom row, which is lead.
fn gild_all_but_the_bottom(sim: &mut Sim) {
    alchemy(sim).tiles = [[Metal::Gold; SIZE]; SIZE];
    alchemy(sim).tiles[7] = [Metal::Lead; SIZE];
}

#[test]
fn a_board_of_gold_earns_time_and_a_multiplier_and_starts_over() {
    let mut multiplier = 1;
    let mut earned = Vec::new();
    let mut state = alchemy_board().rules;
    for _ in 0..5 {
        let mut sim = alchemy_board();
        sim.rules = state;
        gild_all_but_the_bottom(&mut sim);
        // Far from full, so that all of the reward fits.
        sim.rules.blitz_mut().unwrap().set_time_left(60 * 120);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        // The match itself still scores as before.
        let events = step_to_flip(&mut sim);
        assert_eq!(matches(&events)[0].points, 250 * multiplier);
        let expected = loop {
            let before = sim.time_left().unwrap();
            let events = sim.step();
            let gilded = events.iter().find_map(|e| match e {
                Event::BoardGilded {
                    multiplier, reward, ..
                } => Some((*multiplier, *reward)),
                _ => None,
            });
            if let Some((now, reward)) = gilded {
                multiplier += 1;
                assert_eq!((now, sim.multiplier()), (multiplier, Some(multiplier)));
                earned.push(reward / 120);
                // The clock goes on at once.
                break before + reward - 1;
            }
        };
        assert_eq!(sim.time_left(), Some(expected));
        assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
        state = sim.rules;
    }
    assert_eq!(earned, [105, 60, 30, 25, 20]);
}

#[test]
fn a_board_is_not_complete_until_special_gems_have_gone_off() {
    for kind in [SpecialKind::Flame, SpecialKind::Lightning] {
        let mut sim = alchemy_board();
        gild_all_but_the_bottom(&mut sim);
        make_special(&mut sim, 6, 2, kind);
        assert!(sim.swap(swap((7, 2), (6, 2))));
        step_to_flip(&mut sim);
        let time = sim.time_left();
        let mut held = 0;
        // All gold already, and stays so for as long as the clock stands still.
        while sim.is_matching() {
            assert_eq!(tiles_of(&sim, Metal::Gold).len(), 64);
            assert_eq!((sim.multiplier(), sim.time_left()), (Some(1), time));
            let events = sim.step();
            let is_gilded = events
                .iter()
                .any(|e| matches!(e, Event::BoardGilded { .. }));
            assert_eq!(is_gilded, !sim.is_matching());
            held += 1;
        }
        assert!(held > if kind.strikes() { 120 } else { 10 }, "{held}");
        assert_eq!(sim.multiplier(), Some(2));
        // Nothing of what went off before has turned a tile of the new board.
        assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
    }
}

#[test]
fn two_hypercubes_leave_nothing_turned_on_the_next_board() {
    for (row, col) in [(0, 0), (3, 3), (4, 4), (7, 6)] {
        let mut sim = alchemy_board();
        for p in positions() {
            let is_top = p.row < SIZE / 2;
            alchemy(&mut sim).tiles[p.row][p.col] = if is_top { Metal::Gold } else { Metal::Lead };
        }
        make_special(&mut sim, row, col, SpecialKind::Hypercube);
        make_special(&mut sim, row, col + 1, SpecialKind::Hypercube);
        assert!(sim.swap(swap((row, col), (row, col + 1))));
        let mut last_struck = 0;
        let gilded = loop {
            let events = sim.step();
            if events.iter().any(|e| matches!(e, Event::Struck(_))) {
                last_struck = sim.tick;
            }
            if events
                .iter()
                .any(|e| matches!(e, Event::BoardGilded { .. }))
            {
                break sim.tick;
            }
            assert!(sim.tick < 5_000);
        };
        assert!(gilded > last_struck);
        assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
        for _ in 0..240 {
            let events = sim.step();
            assert!(!events.iter().any(|e| matches!(e, Event::Struck(_))));
            if events.iter().any(|e| matches!(e, Event::Matched(_))) {
                break;
            }
            assert_eq!(tiles_of(&sim, Metal::Base).len(), 64);
        }
    }
}

#[test]
fn the_clock_never_shows_more_than_five_minutes() {
    let mut sim = alchemy_board();
    gild_all_but_the_bottom(&mut sim);
    // The first board earns 1:45, but there is only room for 1:00.
    sim.rules.blitz_mut().unwrap().set_time_left(4 * 60 * 120);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    let reward = loop {
        let before = sim.time_left().unwrap();
        let events = sim.step();
        if let Some(Event::BoardGilded { reward, .. }) = events
            .iter()
            .find(|e| matches!(e, Event::BoardGilded { .. }))
        {
            assert_eq!(before + reward, 5 * 60 * 120);
            break *reward;
        }
    };
    // The clock goes on at once.
    assert_eq!(sim.time_left(), Some(5 * 60 * 120 - 1));
    assert!((60 * 120..62 * 120).contains(&reward), "{reward}");
}

#[test]
fn no_time_is_earned_once_it_is_up() {
    let mut sim = alchemy_board();
    gild_all_but_the_bottom(&mut sim);
    make_flame(&mut sim, 7, 4);
    alchemy(&mut sim).tiles[7] = [Metal::Gold; SIZE];
    alchemy(&mut sim).tiles[7][4] = Metal::Lead;
    sim.rules.blitz_mut().unwrap().set_time_left(1);
    assert!(sim.step().contains(&Event::TimeUp));
    let mut rewards = Vec::new();
    loop {
        let events = sim.step();
        rewards.extend(events.iter().filter_map(|e| match e {
            Event::BoardGilded { reward, .. } => Some(*reward),
            _ => None,
        }));
        if events.contains(&Event::GameOver) {
            break;
        }
    }
    assert_eq!((rewards[0], sim.time_left()), (0, Some(0)));
    assert!(sim.multiplier() >= Some(2) && !sim.accepts_moves());
}

#[test]
fn alchemy_lasts_two_and_a_half_minutes_and_multiplies_all_points() {
    let mut sim = Sim::new(3, Variant::Alchemy);
    assert_eq!(sim.time_left(), Some(150 * 120));
    sim.rules.blitz_mut().unwrap().set_time_left(0);
    assert_eq!(Sim::new(3, Variant::Blitz).metal(Pos::new(0, 0)), None);

    // The speed bonus as well.
    let mut sim = alchemy_board();
    sim.unlock_meter();
    assert_eq!(sim.speed_bonus(), 1_000);
    gild_all_but_the_bottom(&mut sim);
    assert!(sim.swap(swap((7, 2), (6, 2))));
    while sim.multiplier() == Some(1) {
        sim.step();
    }
    while !sim.is_settled() {
        sim.step();
    }
    assert_eq!(sim.multiplier(), Some(2));
    // What is shown stays the same, but twice as much is earned.
    sim.unlock_meter();
    assert_eq!(sim.speed_bonus(), 1_000);
    let next = sim.suggest_move().unwrap();
    assert!(sim.swap(next));
    let earned = (0..400).find_map(|_| {
        sim.step().iter().find_map(|e| match e {
            Event::SpeedBonus { points, .. } => Some(*points),
            _ => None,
        })
    });
    assert_eq!(earned, Some(2_000));
    assert_eq!(sim.speed_bonus(), 1_000);
}

/// Not a check: prints how a bot that makes a move whenever a time has passed does, for tuning.
/// `cargo test gilding -- --ignored --nocapture`
#[test]
#[ignore]
fn gilding() {
    for every in [120, 240, 360] {
        for seed in 0..4 {
            let mut sim = Sim::new(seed, Variant::Alchemy);
            let mut gilded = Vec::new();
            while sim.tick < 30 * 60 * 120 {
                if sim.tick.is_multiple_of(every)
                    && let Some(swap) = sim.suggest_move()
                {
                    sim.swap(swap);
                }
                let events = sim.step();
                if events
                    .iter()
                    .any(|e| matches!(e, Event::BoardGilded { .. }))
                {
                    gilded.push(sim.next_move_id());
                }
                if events.contains(&Event::GameOver) {
                    break;
                }
            }
            let (minutes, score) = (sim.tick / 7_200, sim.score);
            println!("every {every}, {minutes} min, {score}: gold after moves {gilded:?}");
        }
    }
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
