//! Finds matches and possible moves on a board of colours. Knows nothing of gems in motion.

use super::{Pos, SIZE, SpecialKind, Swap, positions};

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

/// Lines of three or more, merged into one group wherever they share a gem.
pub fn match_groups(colors: &Colors) -> Vec<(usize, Vec<Pos>)> {
    let mut groups: Vec<(usize, Vec<Pos>)> = Vec::new();
    for (row, col) in [(0, 1), (1, 0)] {
        for start in positions() {
            let Some(color) = colors[start.row][start.col] else {
                continue;
            };
            let len = 1 + reach(colors, start, row, col);
            if reach(colors, start, -row, -col) > 0 || len < 3 {
                continue;
            }
            let mut merged: Vec<Pos> = (0..len as i32)
                .filter_map(|i| start.offset(row * i, col * i))
                .collect();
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

/// The special gem that a match of this shape earns.
pub fn classify(cells: &[Pos]) -> Option<SpecialKind> {
    let mask = mask(cells);
    let longest = |row, col| {
        cells
            .iter()
            .map(|&p| 1 + reach(&mask, p, row, col))
            .max()
            .unwrap_or(0)
    };
    let (across, down) = (longest(0, 1), longest(1, 0));
    if across.max(down) >= 5 {
        Some(SpecialKind::Hypercube)
    } else if across.min(down) >= 3 {
        Some(SpecialKind::Lightning)
    } else if across.max(down) == 4 {
        Some(SpecialKind::Flame)
    } else {
        None
    }
}
