//! Path selection and special movement for Tapeman ghosts.
use super::{Cell, Direction, Rules, CELLS, DIRECTIONS};

pub(super) fn preferred_step(
    rules: Rules,
    cell: Cell,
    index: usize,
    distances: &[u16; CELLS],
    vertical_first: bool,
    frightened: bool,
) -> Direction {
    (0..4)
        .map(|offset| DIRECTIONS[(offset + 2 * index) % 4])
        .filter_map(|direction| {
            let next = rules.step(cell, direction)?;
            let distance = distances[usize::from(next)];
            let distance = if frightened {
                u16::MAX - distance
            } else {
                distance
            };
            let secondary_axis =
                matches!(direction, Direction::Left | Direction::Right) == vertical_first;
            Some(((distance, secondary_axis), direction))
        })
        .min_by_key(|(key, _)| *key)
        .expect("every corridor has an exit")
        .1
}

pub(super) fn dash_target(
    rules: Rules,
    origin: Cell,
    direction: Direction,
    distances: &[u16; CELLS],
) -> Option<(Direction, Cell)> {
    let mut target = origin;
    let mut closest = u16::MAX;
    for _ in 0..3 {
        let Some(next) = rules
            .offset(target, direction, 1)
            .filter(|&cell| rules.symbol(cell) != b'#')
        else {
            break;
        };
        target = next;
        closest = closest.min(distances[usize::from(target)]);
    }
    (closest <= 2 && distances[usize::from(target)] + 1 < distances[usize::from(origin)])
        .then_some((direction, target))
}

pub(super) fn jump_target(
    rules: Rules,
    origin: Cell,
    player: Cell,
    heading: Option<Direction>,
) -> Option<(Direction, Cell)> {
    let distances = distances_from(rules, projected_player(rules, player, heading));
    let mut best = None;
    let mut best_distance = 6.min(distances[usize::from(origin)].saturating_sub(1));
    for direction in DIRECTIONS {
        let mut crossed_wall = false;
        for length in 1..=4 {
            let Some(next) = rules.offset(origin, direction, length) else {
                break;
            };
            if rules.symbol(next) == b'#' {
                crossed_wall = true;
            } else if crossed_wall && distances[usize::from(next)] < best_distance {
                best_distance = distances[usize::from(next)];
                best = Some((direction, next));
            }
        }
    }
    best
}

pub(super) fn projected_player(rules: Rules, mut cell: Cell, heading: Option<Direction>) -> Cell {
    if let Some(heading) = heading {
        for _ in 0..2 {
            cell = rules.step(cell, heading).unwrap_or(cell);
        }
    }
    cell
}

pub(super) fn distances_from(rules: Rules, origin: Cell) -> [u16; CELLS] {
    let mut distances = [u16::MAX; CELLS];
    let mut queue = [0; CELLS];
    let mut read = 0;
    let mut write = 1;
    distances[usize::from(origin)] = 0;
    queue[0] = origin;
    while read < write {
        let cell = queue[read];
        let distance = distances[usize::from(cell)] + 1;
        read += 1;
        for direction in DIRECTIONS {
            if let Some(next) = rules.step(cell, direction) {
                if distances[usize::from(next)] == u16::MAX {
                    distances[usize::from(next)] = distance;
                    queue[write] = next;
                    write += 1;
                }
            }
        }
    }
    distances
}
