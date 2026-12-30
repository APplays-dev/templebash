//! Box drawing, resampled as a graph of joined cells.

use super::{Grid, Scale, Votes};

/// Up, right, down and left of a box drawing character: 0 none, 1 light, 2 heavy, 3 double,
/// 4 light and rounded.
const BOXES: &[(char, [u8; 4])] = &[
    ('─', [0, 1, 0, 1]),
    ('│', [1, 0, 1, 0]),
    ('┌', [0, 1, 1, 0]),
    ('┐', [0, 0, 1, 1]),
    ('└', [1, 1, 0, 0]),
    ('┘', [1, 0, 0, 1]),
    ('├', [1, 1, 1, 0]),
    ('┤', [1, 0, 1, 1]),
    ('┬', [0, 1, 1, 1]),
    ('┴', [1, 1, 0, 1]),
    ('┼', [1, 1, 1, 1]),
    ('╭', [0, 4, 4, 0]),
    ('╮', [0, 0, 4, 4]),
    ('╰', [4, 4, 0, 0]),
    ('╯', [4, 0, 0, 4]),
    ('━', [0, 2, 0, 2]),
    ('┃', [2, 0, 2, 0]),
    ('┏', [0, 2, 2, 0]),
    ('┓', [0, 0, 2, 2]),
    ('┗', [2, 2, 0, 0]),
    ('┛', [2, 0, 0, 2]),
    ('┣', [2, 2, 2, 0]),
    ('┫', [2, 0, 2, 2]),
    ('┳', [0, 2, 2, 2]),
    ('┻', [2, 2, 0, 2]),
    ('╋', [2, 2, 2, 2]),
    ('═', [0, 3, 0, 3]),
    ('║', [3, 0, 3, 0]),
    ('╔', [0, 3, 3, 0]),
    ('╗', [0, 0, 3, 3]),
    ('╚', [3, 3, 0, 0]),
    ('╝', [3, 0, 0, 3]),
    ('╠', [3, 3, 3, 0]),
    ('╣', [3, 0, 3, 3]),
    ('╦', [0, 3, 3, 3]),
    ('╩', [3, 3, 0, 3]),
    ('╬', [3, 3, 3, 3]),
    ('╒', [0, 3, 1, 0]),
    ('╓', [0, 1, 3, 0]),
    ('╕', [0, 0, 1, 3]),
    ('╖', [0, 0, 3, 1]),
    ('╘', [1, 3, 0, 0]),
    ('╙', [3, 1, 0, 0]),
    ('╛', [1, 0, 0, 3]),
    ('╜', [3, 0, 0, 1]),
    ('╞', [1, 3, 1, 0]),
    ('╟', [3, 1, 3, 0]),
    ('╡', [1, 0, 1, 3]),
    ('╢', [3, 0, 3, 1]),
    ('╤', [0, 3, 1, 3]),
    ('╥', [0, 1, 3, 1]),
    ('╧', [1, 3, 0, 3]),
    ('╨', [3, 1, 0, 1]),
    ('╪', [1, 3, 1, 3]),
    ('╫', [3, 1, 3, 1]),
    ('┄', [0, 1, 0, 1]),
    ('┈', [0, 1, 0, 1]),
    ('╌', [0, 1, 0, 1]),
    ('┆', [1, 0, 1, 0]),
    ('┊', [1, 0, 1, 0]),
    ('╎', [1, 0, 1, 0]),
];

const UP: usize = 0;
pub(super) const RIGHT: usize = 1;
const DOWN: usize = 2;
pub(super) const LEFT: usize = 3;

pub(super) fn arms(ch: char) -> Option<[u8; 4]> {
    if !('─'..='╿').contains(&ch) {
        return None;
    }
    BOXES.iter().find(|b| b.0 == ch).map(|b| b.1)
}

/// The box character with these arms. `like` is the straight character met most there, so that a
/// dashed line stays dashed.
pub(super) fn box_char(mut arms: [u8; 4], like: Option<char>) -> Option<char> {
    let present = arms.map(|a| a > 0);
    if present == [false; 4] {
        return None;
    }
    // One arm alone is drawn as the whole straight line.
    if !present[UP] && !present[DOWN] {
        let weight = arms[RIGHT].max(arms[LEFT]);
        (arms[RIGHT], arms[LEFT]) = (weight, weight);
    } else if !present[RIGHT] && !present[LEFT] {
        let weight = arms[UP].max(arms[DOWN]);
        (arms[UP], arms[DOWN]) = (weight, weight);
    }
    let corner = arms.iter().filter(|&&a| a > 0).count() == 2 && (arms[UP] > 0) != (arms[DOWN] > 0);
    if !corner {
        arms = arms.map(|a| if a == 4 { 1 } else { a });
    }
    let straight = like.filter(|&c| self::arms(c) == Some(arms));
    let find = |wanted: [u8; 4]| BOXES.iter().find(|b| b.1 == wanted).map(|b| b.0);
    straight
        .or_else(|| find(arms))
        .or_else(|| find(arms.map(|a| u8::from(a > 0))))
}

/// The box drawing, as joined cells: each moves to where its middle falls, and each join becomes a
/// run of cells from one to the other, so that no line comes apart at any size.
pub(super) fn join(out: &mut Grid, to: &Scale, source: &Grid) {
    let mut grid = vec![[0u8; 4]; to.columns * to.rows];
    let mut roles: Vec<Votes> = (0..grid.len()).map(|_| Votes::default()).collect();
    let mut straight: Vec<Votes> = (0..grid.len()).map(|_| Votes::default()).collect();
    let mut seen = vec![false; grid.len()];
    let at = |x: usize, y: usize| source.get(y).and_then(|r| r.get(x)).and_then(|c| arms(c.0));
    let edge = |v: usize, by: f32, most: usize| {
        ((v as f32 / by).round() as usize).min(most.saturating_sub(1))
    };
    for (y, row) in source.iter().enumerate() {
        for (x, &(ch, code)) in row.iter().enumerate() {
            let Some(own) = arms(ch) else {
                continue;
            };
            let (col, line) = to.middle(x, y);
            let mut mark = |i: usize, side: usize, weight: u8| {
                grid[i][side] = grid[i][side].max(weight);
                roles[i].add(code, 1.0);
                if own[RIGHT] == own[LEFT] && own[UP] == own[DOWN] {
                    straight[i].add(ch, 1.0);
                }
                seen[i] = true;
            };
            let here = line * to.columns + col;
            for (side, weight) in own.into_iter().enumerate() {
                if weight == 0 {
                    continue;
                }
                // An arm that joins nothing shows where it is. One that joins shows only as far as
                // the run between the two cells goes: none where both fell into one.
                let beside = match side {
                    UP => at(x, y.wrapping_sub(1)),
                    RIGHT => at(x + 1, y),
                    DOWN => at(x, y + 1),
                    _ => at(x.wrapping_sub(1), y),
                };
                if beside.is_none_or(|a| a[(side + 2) % 4] == 0) {
                    mark(here, side, weight);
                }
                // To the neighbour it joins, or to the edge of this cell where it has none.
                match side {
                    RIGHT => {
                        let next = at(x + 1, y).is_some_and(|a| a[LEFT] > 0);
                        let end = if next {
                            to.middle(x + 1, y).0
                        } else {
                            edge(x + 1, to.across, to.columns + 1)
                                .saturating_sub(1)
                                .max(col)
                        };
                        for c in col + 1..=end {
                            mark(line * to.columns + c - 1, RIGHT, weight);
                            mark(line * to.columns + c, LEFT, weight);
                        }
                    }
                    DOWN => {
                        let next = at(x, y + 1).is_some_and(|a| a[UP] > 0);
                        let end = if next {
                            to.middle(x, y + 1).1
                        } else {
                            edge(y + 1, to.down, to.rows + 1)
                                .saturating_sub(1)
                                .max(line)
                        };
                        for r in line + 1..=end {
                            mark((r - 1) * to.columns + col, DOWN, weight);
                            mark(r * to.columns + col, UP, weight);
                        }
                    }
                    LEFT if !at(x.wrapping_sub(1), y).is_some_and(|a| a[RIGHT] > 0) => {
                        for c in edge(x, to.across, to.columns).min(col)..col {
                            mark(line * to.columns + c, RIGHT, weight);
                            mark(line * to.columns + c + 1, LEFT, weight);
                        }
                    }
                    UP if !at(x, y.wrapping_sub(1)).is_some_and(|a| a[DOWN] > 0) => {
                        for r in edge(y, to.down, to.rows).min(line)..line {
                            mark(r * to.columns + col, DOWN, weight);
                            mark((r + 1) * to.columns + col, UP, weight);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for i in 0..grid.len() {
        if !seen[i] {
            continue;
        }
        let like = straight[i].most().map(|v| v.0);
        let (Some(ch), Some((code, _))) = (box_char(grid[i], like), roles[i].most()) else {
            continue;
        };
        out[i / to.columns][i % to.columns] = (ch, code);
    }
}
