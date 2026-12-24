//! Finds matches and possible moves on a board of colours. Knows nothing of gems in motion.

use super::{Earned, Pos, SIZE, SpecialKind, Swap, positions};

/// The colours that can take part in a match. `None` where there is no such gem.
pub type Colors = [[Option<usize>; SIZE]; SIZE];

/// How far the same colour extends from `p` in a direction, not counting `p`.
fn reach(colors: &Colors, p: Pos, row: i32, col: i32) -> usize {
    let color = colors[p.row][p.col];
    let mut n = 0;
    let mut at = p;
    while let Some(next) = at.offset(row, col)
        && color.is_some()
        && colors[next.row][next.col] == color
    {
        at = next;
        n += 1;
    }
    n
}

/// Whether the gem at `p` is part of a line of three or more.
pub fn makes_match(colors: &Colors, p: Pos) -> bool {
    reach(colors, p, 0, -1) + reach(colors, p, 0, 1) >= 2
        || reach(colors, p, -1, 0) + reach(colors, p, 1, 0) >= 2
}

/// The swaps that would make a match.
pub fn moves_in(colors: &Colors) -> Vec<Swap> {
    find_moves(colors).collect()
}

/// Whether there is any such swap. Stops at the first.
pub fn has_move(colors: &Colors) -> bool {
    find_moves(colors).next().is_some()
}

fn find_moves(colors: &Colors) -> impl Iterator<Item = Swap> {
    let mut colors = *colors;
    positions()
        .flat_map(|a| [(a, a.offset(0, 1)), (a, a.offset(1, 0))])
        .filter_map(move |(a, b)| {
            let b = b?;
            let (ca, cb) = (colors[a.row][a.col], colors[b.row][b.col]);
            if ca.is_none() || cb.is_none() || ca == cb {
                return None;
            }
            colors[a.row][a.col] = cb;
            colors[b.row][b.col] = ca;
            // `from` is the gem that completes the match.
            let swap = if makes_match(&colors, b) {
                Some(Swap { from: a, to: b })
            } else if makes_match(&colors, a) {
                Some(Swap { from: b, to: a })
            } else {
                None
            };
            colors[a.row][a.col] = ca;
            colors[b.row][b.col] = cb;
            swap
        })
}

/// The line of three or more that starts at `start` and goes in this direction, if there is one.
fn line_from(colors: &Colors, start: Pos, row: i32, col: i32) -> Option<Vec<Pos>> {
    let is_start = reach(colors, start, -row, -col) == 0;
    let len = 1 + reach(colors, start, row, col) as i32;
    (is_start && len >= 3).then(|| {
        (0..len)
            .filter_map(|i| start.offset(row * i, col * i))
            .collect()
    })
}

/// Lines of three or more, merged into one group wherever they share a gem.
pub fn match_groups(colors: &Colors) -> Vec<(usize, Vec<Pos>)> {
    let mut groups: Vec<(usize, Vec<Pos>)> = Vec::new();
    for (row, col) in [(0, 1), (1, 0)] {
        for start in positions() {
            let Some(color) = colors[start.row][start.col] else {
                continue;
            };
            let Some(mut merged) = line_from(colors, start, row, col) else {
                continue;
            };
            groups.retain(|(_, cells)| {
                let touches = cells.iter().any(|p| merged.contains(p));
                if touches {
                    for &p in cells {
                        if !merged.contains(&p) {
                            merged.push(p);
                        }
                    }
                }
                !touches
            });
            merged.sort_by_key(|p| (p.row, p.col));
            groups.push((color, merged));
        }
    }
    groups
}

/// The gem that is part of both a row and a column of three or more, in an L, T or +.
pub fn crossing(cells: &[Pos]) -> Option<Pos> {
    let mask = mask(cells);
    let through = |p, row, col| 1 + reach(&mask, p, row, col) + reach(&mask, p, -row, -col);
    cells
        .iter()
        .copied()
        .find(|&p| through(p, 0, 1) >= 3 && through(p, 1, 0) >= 3)
}

/// A board with only these cells, all of one colour.
fn mask(cells: &[Pos]) -> Colors {
    let mut mask: Colors = [[None; SIZE]; SIZE];
    for p in cells {
        mask[p.row][p.col] = Some(0);
    }
    mask
}

/// The special gems that a match of this shape earns. The first is at `origin`: for an L, T or +
/// it is a lightning gem, and each of its lines of four or more earns another, on that line.
pub fn earned_specials(cells: &[Pos], origin: Pos) -> Vec<Earned> {
    let lines = lines(cells);
    let mut earned = Vec::new();
    if lines.len() > 1 {
        earned.push(Earned {
            kind: SpecialKind::Lightning,
            at: origin,
        });
    }
    for line in lines {
        let kind = match line.len() {
            0..=3 => continue,
            4 => SpecialKind::Flame,
            _ => SpecialKind::Hypercube,
        };
        let is_free = |p: &Pos| earned.iter().all(|e| e.at != *p);
        let at = if is_free(&origin) {
            Some(origin)
        } else {
            // As near to the middle of the line as possible.
            let middle = line.len() / 2;
            (0..line.len())
                .filter(|&i| is_free(&line[i]))
                .min_by_key(|i| i.abs_diff(middle))
                .map(|i| line[i])
        };
        earned.extend(at.map(|at| Earned { kind, at }));
    }
    earned
}

/// The rows, then the columns, of three or more that a match is made of.
fn lines(cells: &[Pos]) -> Vec<Vec<Pos>> {
    let mask = mask(cells);
    let mut lines = Vec::new();
    for (row, col) in [(0, 1), (1, 0)] {
        lines.extend(
            cells
                .iter()
                .filter_map(|&start| line_from(&mask, start, row, col)),
        );
    }
    lines
}
