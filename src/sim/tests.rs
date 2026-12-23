use super::{
    matching::{Colors, classify, match_groups},
    *,
};

/// Build a settled board from rows of colour digits.
fn board(rows: [&str; SIZE]) -> Sim {
    let mut sim = Sim::new(1);
    for p in positions() {
        let color = rows[p.row].as_bytes()[p.col] - b'0';
        let gem = sim.gem_mut(p).unwrap();
        gem.color = color as usize;
        gem.y = p.row as f32;
    }
    sim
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
        let mut sim = Sim::new(seed);
        assert!(settle(&mut sim).is_empty());
        assert_eq!(sim.score, 0);
        assert!(!sim.available_moves().is_empty());
    }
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
    assert_eq!((first.points, first.special), (50, None));
    assert_eq!(sim.gems().count(), SIZE * SIZE);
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
    sim.gem_mut(Pos::new(row, col)).unwrap().special = Some(SpecialKind::Flame);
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
    assert_eq!((blast.gems.len(), blast.points), (4, 80));
    assert_eq!(sim.score, 50 + 80);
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
fn classifies_special_matches() {
    let cells = |list: &[(usize, usize)]| {
        let list: Vec<Pos> = list.iter().map(|&(r, c)| Pos::new(r, c)).collect();
        classify(&list)
    };
    assert_eq!(cells(&[(0, 0), (0, 1), (0, 2)]), None);
    assert_eq!(
        cells(&[(0, 0), (0, 1), (0, 2), (0, 3)]),
        Some(SpecialKind::Flame)
    );
    assert_eq!(
        cells(&[(0, 0), (0, 1), (0, 2), (1, 0), (2, 0)]),
        Some(SpecialKind::Star)
    );
    assert_eq!(
        cells(&[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]),
        Some(SpecialKind::Hypercube)
    );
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
fn levels() {
    assert_eq!(level_for(0), 1);
    assert_eq!(level_for(1_499), 1);
    assert_eq!(level_for(1_500), 2);
    assert_eq!(level_for(22_490), 5);
    assert_eq!(level_for(22_500), 6);
}

/// Swap constantly, including mid-cascade, and check the board stays coherent.
#[test]
fn frantic_play_keeps_the_board_intact() {
    for seed in 0..10 {
        let mut sim = Sim::new(seed);
        let mut rng = Rng::new(seed);
        let (mut started, mut finished, mut mid_fall) = (0, 0, 0);
        let (mut exploded, mut points) = (0, 0);
        for tick in 0..20_000 {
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
                exploded += u32::from(matches!(event, Event::Exploded(_)));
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
        assert!(started > 100 && mid_fall > 100 && exploded > 10);
        assert!(finished == started && sim.active.is_empty());
        assert_eq!(points, sim.score, "every point belongs to a move");
    }
}
