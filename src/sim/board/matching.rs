//! Finds matches and possible moves on a board of colours. Knows nothing of gems in motion.

use crate::sim::{Earned, Pos, SIZE, SpecialKind, Swap, positions};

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

/// Whether the gem at `p` is part of a line of four or more, or of two lines that cross at it.
fn makes_special(colors: &Colors, p: Pos) -> bool {
    let across = reach(colors, p, 0, -1) + reach(colors, p, 0, 1);
    let down = reach(colors, p, -1, 0) + reach(colors, p, 1, 0);
    across >= 3 || down >= 3 || (across >= 2 && down >= 2)
}

/// Whether there is a line of three or more already.
pub fn has_match(colors: &Colors) -> bool {
    board_lines(colors).next().is_some()
}

/// The swaps that would make a match.
pub fn moves_in(colors: &Colors) -> Vec<Swap> {
    find_moves(colors, makes_match).collect()
}

/// Whether there is any such swap. Stops at the first.
pub fn has_move(colors: &Colors) -> bool {
    find_moves(colors, makes_match).next().is_some()
}

/// Whether there is a swap that would make a match of four or more in a line, or an L, T or +.
pub fn has_special_move(colors: &Colors) -> bool {
    find_moves(colors, makes_special).next().is_some()
}

/// The swaps after which `is_wanted` holds for one of the two gems.
fn find_moves(colors: &Colors, is_wanted: fn(&Colors, Pos) -> bool) -> impl Iterator<Item = Swap> {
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
            let swap = if is_wanted(&colors, b) {
                Some(Swap { from: a, to: b })
            } else if is_wanted(&colors, a) {
                Some(Swap { from: b, to: a })
            } else {
                None
            };
            colors[a.row][a.col] = ca;
            colors[b.row][b.col] = cb;
            swap
        })
}

/// A maximal run, stored without allocating a list of its cells.
#[derive(Clone, Copy)]
pub(in crate::sim) struct Line {
    color: usize,
    pub start: Pos,
    pub horizontal: bool,
    len: usize,
}

impl Line {
    fn at(self, i: usize) -> Pos {
        let Pos { row, col } = self.start;
        if self.horizontal {
            Pos::new(row, col + i)
        } else {
            Pos::new(row + i, col)
        }
    }
}

/// Check the first three cells before measuring longer runs.
fn line_from(colors: &Colors, start: Pos, horizontal: bool) -> Option<Line> {
    let Pos { row, col } = start;
    let color = colors[row][col]?;
    let index = if horizontal { col } else { row };
    let same = |i: usize| {
        if horizontal {
            colors[row][i] == Some(color)
        } else {
            colors[i][col] == Some(color)
        }
    };
    if index + 2 >= SIZE || !same(index + 1) || !same(index + 2) || (index > 0 && same(index - 1)) {
        return None;
    }
    let mut len = 3;
    while index + len < SIZE && same(index + len) {
        len += 1;
    }
    Some(Line {
        color,
        start,
        horizontal,
        len,
    })
}

// Keep row-major start order in both passes. It determines the order of match events.
fn board_lines(colors: &Colors) -> impl Iterator<Item = Line> {
    [true, false].into_iter().flat_map(move |horizontal| {
        positions().filter_map(move |start| line_from(colors, start, horizontal))
    })
}

/// Lines of three or more, merged into one group wherever they share a gem.
pub fn match_groups(colors: &Colors) -> Vec<(usize, Vec<Pos>)> {
    let mut groups: Vec<(usize, Vec<Pos>)> = Vec::new();
    for line in board_lines(colors) {
        let mut merged: Vec<_> = (0..line.len).map(|i| line.at(i)).collect();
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
        groups.push((line.color, merged));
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
    let lines: Vec<Line> = lines(cells).collect();
    let mut earned = Vec::new();
    if lines.len() > 1 {
        earned.push(Earned {
            kind: SpecialKind::Lightning,
            at: origin,
        });
    }
    for line in lines {
        let kind = match line.len {
            0..=3 => continue,
            4 => SpecialKind::Flame,
            5 => SpecialKind::Hypercube,
            _ => SpecialKind::Supernova,
        };
        let is_free = |p: &Pos| earned.iter().all(|e| e.at != *p);
        let at = if is_free(&origin) {
            Some(origin)
        } else {
            // As near to the middle of the line as possible.
            let middle = line.len / 2;
            (0..line.len)
                .filter(|&i| is_free(&line.at(i)))
                .min_by_key(|i| i.abs_diff(middle))
                .map(|i| line.at(i))
        };
        earned.extend(at.map(|at| Earned { kind, at }));
    }
    earned
}

/// The rows, then the columns, of three or more that a match is made of.
pub(in crate::sim) fn lines(cells: &[Pos]) -> impl Iterator<Item = Line> {
    let mask = mask(cells);
    [true, false]
        .into_iter()
        .flat_map(move |horizontal| cells.iter().map(move |&start| (start, horizontal)))
        .filter_map(move |(start, horizontal)| line_from(&mask, start, horizontal))
}
