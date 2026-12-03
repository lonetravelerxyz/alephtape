//! Switchyard board geometry and deterministic movement.
use super::{Direction, FlatCircuit, Position, State, Status};
use crate::Error;

pub(super) const WIDTH: usize = 15;
pub(super) const HEIGHT: usize = 13;
pub(super) const CELLS: usize = WIDTH * HEIGHT;
pub(super) const PLAYER_START: u8 = cell(1, 11);
pub(super) const GHOST_STARTS: [u8; 2] = [cell(13, 1), cell(7, 5)];
pub(super) const MAP: [&str; HEIGHT] = [
    "###############",
    "#....*....*..G#",
    "#*#.###.#.###.#",
    "#.#..*#.#..*#.#",
    "#.###.#*###.#.#",
    "#..*#..G#...#*#",
    "###.#.#.#*#.#.#",
    "#...#*#...#...#",
    "#.#.#.###.###.#",
    "#*#..*..#..*..#",
    "#.###.#.#.#.#.#",
    "#P..*.#..*#..*#",
    "###############",
];

pub(super) const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Right,
    Direction::Down,
    Direction::Left,
];
pub(super) static DISTANCES: [[u8; CELLS]; CELLS] = distances();

pub(super) fn advance_state(
    mut state: State,
    seed: u32,
    circuit: &FlatCircuit<'_>,
    pellets: &[u8],
) -> Result<State, Error> {
    state.tick += 1;
    for direction in [state.buffered, state.heading].into_iter().flatten() {
        if let Some(next) = step_cell(state.player, direction) {
            state.player = next;
            state.heading = Some(direction);
            break;
        }
    }
    if !state.ghosts.contains(&state.player) {
        for index in 0..state.ghosts.len() {
            let period = [3, 4][index];
            let release = [6, 9][index];
            if state.tick >= release && (state.tick - release).is_multiple_of(period) {
                state.ghosts[index] = ghost_move(state, seed, index, circuit)?;
                if state.ghosts[index] == state.player {
                    break;
                }
            }
        }
    }
    if state.ghosts.contains(&state.player) {
        state.status = Status::Caught;
    } else if let Some(index) = pellets.iter().position(|cell| *cell == state.player) {
        state.remaining &= !(1 << index);
        if state.remaining == 0 {
            state.status = Status::Cleared;
        }
    }
    Ok(state)
}

fn ghost_move(
    state: State,
    seed: u32,
    index: usize,
    circuit: &FlatCircuit<'_>,
) -> Result<u8, Error> {
    let ghost = state.ghosts[index];
    let mut target = state.player;
    if index == 1 {
        if let Some(heading) = state.heading {
            for _ in 0..2 {
                target = step_cell(target, heading).unwrap_or(target);
            }
        }
    }
    let vertical_first = circuit.evaluate(&[position(target).x != position(ghost).x])?;
    let rotation = ((seed % 4) as usize + index) % 4;
    Ok((0..4)
        .map(|offset| DIRECTIONS[(offset + rotation) % 4])
        .filter_map(|direction| {
            let next = step_cell(ghost, direction)?;
            let distance = DISTANCES[usize::from(target)][usize::from(next)];
            let secondary_axis = direction.horizontal() == vertical_first;
            Some(((distance, secondary_axis), next))
        })
        .min_by_key(|(key, _)| *key)
        .map_or(ghost, |(_, next)| next))
}

pub(super) fn pellet_cells() -> Vec<u8> {
    MAP.iter()
        .flat_map(|row| row.bytes())
        .enumerate()
        .filter(|(_, symbol)| *symbol == b'*')
        .map(|(index, _)| index as u8)
        .collect()
}

const fn cell(x: usize, y: usize) -> u8 {
    (y * WIDTH + x) as u8
}

pub(super) fn position(cell: u8) -> Position {
    Position {
        x: (usize::from(cell) % WIDTH) as i8,
        y: (usize::from(cell) / WIDTH) as i8,
    }
}

pub(super) const fn open(cell: usize) -> bool {
    MAP[cell / WIDTH].as_bytes()[cell % WIDTH] != b'#'
}

pub(super) const fn step_cell(cell: u8, direction: Direction) -> Option<u8> {
    // All walkable cells are enclosed by a one-cell wall.
    let cell = cell as usize;
    let next = match direction {
        Direction::Up => cell - WIDTH,
        Direction::Right => cell + 1,
        Direction::Down => cell + WIDTH,
        Direction::Left => cell - 1,
    };
    if open(next) {
        Some(next as u8)
    } else {
        None
    }
}

const fn distances() -> [[u8; CELLS]; CELLS] {
    let mut matrix = [[u8::MAX; CELLS]; CELLS];
    let mut start = 0;
    while start < CELLS {
        if open(start) {
            let mut queue = [0; CELLS];
            queue[0] = start as u8;
            matrix[start][start] = 0;
            let mut head = 0;
            let mut tail = 1;
            while head < tail {
                let from = queue[head];
                let mut index = 0;
                while index < DIRECTIONS.len() {
                    if let Some(next) = step_cell(from, DIRECTIONS[index]) {
                        if matrix[start][next as usize] == u8::MAX {
                            matrix[start][next as usize] = matrix[start][from as usize] + 1;
                            queue[tail] = next;
                            tail += 1;
                        }
                    }
                    index += 1;
                }
                head += 1;
            }
        }
        start += 1;
    }
    matrix
}
