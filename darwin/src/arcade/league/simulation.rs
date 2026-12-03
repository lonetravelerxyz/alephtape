//! Seeded Switchyard openings, Pac decisions, and bounded bot simulations.
use std::cmp::{Ordering, Reverse};

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::super::{
    advance_state, open, score, step_cell, Direction, FlatCircuit, State, Status, CELLS,
    DIRECTIONS, DISTANCES, MAP, WIDTH,
};
use crate::Error;

pub(super) const SIMULATION_TICK_LIMIT: u32 = 128;
pub(super) const BEANS: usize = 16;

fn distance(from: u8, to: u8) -> u8 {
    DISTANCES[usize::from(from)][usize::from(to)]
}

fn ghost_distance(ghosts: [u8; 2], to: u8) -> u8 {
    distance(ghosts[0], to).min(distance(ghosts[1], to))
}

#[derive(Clone, Copy)]
struct Goal {
    mask: u32,
    distance: u8,
}

static GOALS: [[Goal; BEANS]; CELLS] = ordered_goals();

const fn ordered_goals() -> [[Goal; BEANS]; CELLS] {
    let mut cells = [0; BEANS];
    let mut index = 0;
    let mut count = 0;
    while index < CELLS {
        if MAP[index / WIDTH].as_bytes()[index % WIDTH] == b'*' {
            cells[count] = index;
            count += 1;
        }
        index += 1;
    }
    assert!(count == BEANS);
    let empty = Goal {
        mask: 0,
        distance: u8::MAX,
    };
    let mut goals = [[empty; BEANS]; CELLS];
    let mut cell = 0;
    while cell < CELLS {
        let mut i = 0;
        while i < BEANS {
            let goal = Goal {
                mask: 1 << i,
                distance: DISTANCES[cell][cells[i]],
            };
            let mut insert = i;
            while insert > 0 && goal.distance < goals[cell][insert - 1].distance {
                goals[cell][insert] = goals[cell][insert - 1];
                insert -= 1;
            }
            goals[cell][insert] = goal;
            i += 1;
        }
        cell += 1;
    }
    goals
}

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) normal: Direction,
    pub(super) safer: Direction,
    pub(super) row: usize,
}

impl Choice {
    pub(super) fn direction(self, table: u8) -> Direction {
        if table & (1 << self.row) == 0 {
            self.normal
        } else {
            self.safer
        }
    }
}

pub(super) fn choice(state: State) -> Choice {
    let mut normal = Direction::Up;
    let mut safer = Direction::Up;
    let mut normal_key = (true, u8::MAX, true, Reverse(0));
    let mut safer_key = (Reverse(0), u8::MAX, true);
    let mut exits = 0;
    for direction in DIRECTIONS {
        let Some(next) = step_cell(state.player, direction) else {
            continue;
        };
        let goal = GOALS[usize::from(next)]
            .iter()
            .find(|goal| state.remaining & goal.mask != 0)
            .map_or(0, |goal| goal.distance);
        let safety = ghost_distance(state.ghosts, next);
        let turn = state.heading != Some(direction);
        let collect = (safety == 0, goal, turn, Reverse(safety));
        let avoid = (Reverse(safety.min(3)), goal, turn);
        if collect < normal_key {
            normal = direction;
            normal_key = collect;
        }
        if avoid < safer_key {
            safer = direction;
            safer_key = avoid;
        }
        exits += 1;
    }
    let nearest = ghost_distance(state.ghosts, state.player);
    let (_, _, _, Reverse(normal_safety)) = normal_key;
    let row = usize::from(nearest <= 5)
        | (usize::from(normal_safety < nearest) << 1)
        | (usize::from(exits > 2) << 2);
    Choice { normal, safer, row }
}

pub(super) fn seed_for(domain: &[u8], seed: u32, index: u32) -> u32 {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update(seed.to_be_bytes());
    hash.update(index.to_be_bytes());
    let value = hash.finalize();
    u32::from_be_bytes(value[..4].try_into().expect("u32 is four bytes"))
}

pub(super) fn opening(seed: u32, pellets: &[u8]) -> State {
    let pick = |value: u32, accept: &dyn Fn(u8) -> bool| {
        (0..CELLS)
            .map(|i| ((value as usize % CELLS + i) % CELLS) as u8)
            .find(|&cell| open(cell as usize) && accept(cell))
            .expect("Switchyard has eligible floor cells")
    };
    let player = pick(seed_for(b"pac/start/player", seed, 0), &|cell| {
        !pellets.contains(&cell)
    });
    let first = pick(seed_for(b"pac/start/ghost", seed, 0), &|cell| {
        (4..=12).contains(&distance(player, cell))
    });
    let second = pick(seed_for(b"pac/start/ghost", seed, 1), &|cell| {
        cell != first && (4..=12).contains(&distance(player, cell))
    });
    State {
        tick: 0,
        player,
        ghosts: [first, second],
        heading: None,
        buffered: None,
        remaining: (1 << pellets.len()) - 1,
        status: Status::Running,
    }
}

pub(super) fn step(
    mut state: State,
    direction: Option<Direction>,
    seed: u32,
    ghost: &FlatCircuit<'_>,
    pellets: &[u8],
) -> Result<State, Error> {
    if let Some(direction) = direction {
        state.buffered = Some(direction);
    }
    advance_state(state, seed, ghost, pellets)
}

pub(super) fn simulate(
    start: State,
    seed: u32,
    table: u8,
    ghost: &FlatCircuit<'_>,
    pellets: &[u8],
) -> Result<Vec<State>, Error> {
    let mut history = vec![start];
    simulate_until_end(start, seed, table, ghost, pellets, |state| {
        history.push(state)
    })?;
    Ok(history)
}

pub(super) fn simulate_until_end(
    start: State,
    seed: u32,
    table: u8,
    ghost: &FlatCircuit<'_>,
    pellets: &[u8],
    mut visit: impl FnMut(State),
) -> Result<State, Error> {
    let mut state = start;
    while state.status == Status::Running {
        let direction = choice(state).direction(table);
        state = step(state, Some(direction), seed, ghost, pellets)?;
        if state.status == Status::Running && state.tick == SIMULATION_TICK_LIMIT {
            state.status = Status::Expired;
        }
        visit(state);
    }
    Ok(state)
}

pub(super) fn outcome(
    start: State,
    seed: u32,
    table: u8,
    ghost: &FlatCircuit<'_>,
    pellets: &[u8],
) -> Result<Outcome, Error> {
    Ok(Outcome::of(
        simulate_until_end(start, seed, table, ghost, pellets, |_| {})?,
        pellets,
    ))
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Outcome {
    pub(super) status: Status,
    pub(super) score: u8,
    pub(super) ticks: u32,
}

impl Outcome {
    pub(super) fn of(state: State, pellets: &[u8]) -> Self {
        Self {
            status: state.status,
            score: score(state, pellets),
            ticks: state.tick,
        }
    }

    pub(super) fn against(&self, other: &Self) -> Ordering {
        match (
            self.status == Status::Cleared,
            other.status == Status::Cleared,
        ) {
            (true, true) => other.ticks.cmp(&self.ticks),
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.score.cmp(&other.score),
        }
    }
}
