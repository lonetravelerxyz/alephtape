use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{tapeout::FlatCircuit, Error};

const WIDTH: i8 = 5;
const HEIGHT: i8 = 4;
const ACTION_LIMIT: usize = 256;
const JSON_LIMIT: usize = 64 * 1024;
const PELLETS: u32 = (1 << 2) | (1 << 5) | (1 << 12);
const MAP: &str = "junction-v1";
pub const INCUMBENT: &[u8] = &[0, 0, 0, 2, 0, 0, 2];
pub const VERTICAL_FIRST: &[u8] = &[0, 0, 0, 0, 0, 0, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Position {
    pub x: i8,
    pub y: i8,
}

impl Position {
    fn open(self) -> bool {
        (0..WIDTH).contains(&self.x)
            && (0..HEIGHT).contains(&self.y)
            && !matches!((self.x, self.y), (1 | 3, 1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Caught,
    Cleared,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct State {
    tick: u16,
    player: Position,
    ghost: Position,
    remaining_pellets: u32,
    status: Status,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReplayResult {
    pub replay_digest: String,
    pub state_digest: String,
    pub circuit_id: String,
    pub tick: u16,
    pub player: Position,
    pub ghost: Position,
    pub score: u32,
    pub remaining_pellets: u32,
    pub status: Status,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Replay {
    version: u8,
    map: String,
    circuit: String,
    actions: Vec<Action>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Move { direction: Direction },
    Rewind { to_tick: u16 },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

pub fn run(input: &str) -> Result<ReplayResult, Error> {
    run_with_rewinds(input, |_| {})
}

fn run_with_rewinds(input: &str, mut on_rewind: impl FnMut(State)) -> Result<ReplayResult, Error> {
    if input.len() > JSON_LIMIT {
        return Err(Error("replay exceeds 64 KiB".into()));
    }
    let replay: Replay = serde_json::from_str(input).map_err(|error| Error(error.to_string()))?;
    if replay.version != 1 || replay.map != MAP {
        return Err(Error("unsupported rule, map or circuit version".into()));
    }
    if replay.actions.len() > ACTION_LIMIT {
        return Err(Error("replay exceeds 256 actions".into()));
    }

    let custom;
    let netlist = match replay.circuit.as_str() {
        "ghost-axis-v1" => INCUMBENT,
        "ghost-axis-v2" => VERTICAL_FIRST,
        value if value.starts_with("tap10:") && value.len() <= 6 + 128 * 14 => {
            custom = hex::decode(&value[6..])
                .map_err(|_| Error("invalid circuit hexadecimal encoding".into()))?;
            &custom
        }
        _ => return Err(Error("unsupported circuit version".into())),
    };
    let circuit = FlatCircuit::new(netlist, 1)?;
    let start = State {
        tick: 0,
        player: Position { x: 0, y: 2 },
        ghost: Position { x: 4, y: 2 },
        remaining_pellets: PELLETS,
        status: Status::Running,
    };
    let mut checkpoints = vec![start];
    for action in &replay.actions {
        let current = checkpoints[checkpoints.len() - 1];
        match action {
            Action::Move { direction } => {
                checkpoints.push(advance(current, direction, &circuit)?);
            }
            Action::Rewind { to_tick } => {
                if current.status != Status::Caught {
                    return Err(Error("rewind is allowed only after capture".into()));
                }
                if *to_tick >= current.tick {
                    return Err(Error("rewind needs an earlier checkpoint".into()));
                }
                checkpoints.truncate(usize::from(*to_tick) + 1);
                on_rewind(checkpoints[usize::from(*to_tick)]);
            }
        }
    }

    let final_state = checkpoints[checkpoints.len() - 1];
    Ok(ReplayResult {
        replay_digest: digest(b"darwin/replay-probe/v1\0", &replay)?,
        state_digest: digest(b"darwin/state-probe/v1\0", &final_state)?,
        circuit_id: hex::encode(circuit.id()),
        tick: final_state.tick,
        player: final_state.player,
        ghost: final_state.ghost,
        score: (PELLETS ^ final_state.remaining_pellets).count_ones(),
        remaining_pellets: final_state.remaining_pellets,
        status: final_state.status,
    })
}

fn advance(
    mut state: State,
    direction: &Direction,
    circuit: &FlatCircuit<'_>,
) -> Result<State, Error> {
    if state.status != Status::Running {
        return Err(Error("cannot move after capture or clear".into()));
    }
    let next = step(state.player, direction);
    if !next.open() {
        return Err(Error("player move crosses a wall or map boundary".into()));
    }
    state.tick += 1;
    state.player = next;

    // Check before the ghost moves so the player cannot pass through its cell.
    if state.player != state.ghost && state.tick.is_multiple_of(2) {
        state.ghost = move_ghost(state.ghost, state.player, circuit)?;
    }
    if state.player == state.ghost {
        state.status = Status::Caught;
    } else {
        let cell = i32::from(state.player.y) * i32::from(WIDTH) + i32::from(state.player.x);
        state.remaining_pellets &= !(1 << cell);
        if state.remaining_pellets == 0 {
            state.status = Status::Cleared;
        }
    }
    Ok(state)
}

fn move_ghost(
    ghost: Position,
    player: Position,
    circuit: &FlatCircuit<'_>,
) -> Result<Position, Error> {
    let horizontal = Position {
        x: ghost.x + (player.x - ghost.x).signum(),
        y: ghost.y,
    };
    let vertical = Position {
        x: ghost.x,
        y: ghost.y + (player.y - ghost.y).signum(),
    };
    let vertical_first = circuit.evaluate(&[player.x != ghost.x])?;
    let options = if vertical_first {
        [vertical, horizontal]
    } else {
        [horizontal, vertical]
    };
    Ok(options
        .into_iter()
        .find(|cell| *cell != ghost && cell.open())
        .unwrap_or(ghost))
}

fn step(position: Position, direction: &Direction) -> Position {
    let (dx, dy) = match direction {
        Direction::Up => (0, -1),
        Direction::Down => (0, 1),
        Direction::Left => (-1, 0),
        Direction::Right => (1, 0),
    };
    Position {
        x: position.x + dx,
        y: position.y + dy,
    }
}

// The eval opponent chooses a legal move farthest from the current Ghost.
// The seed varies starting cells, move tie-break order and the first movement tick.
pub(crate) fn capture_trial(circuit: &FlatCircuit<'_>, random: [u8; 32]) -> Result<bool, Error> {
    let cells: Vec<_> = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| Position { x, y }))
        .filter(|position| position.open())
        .collect();
    let player_index = usize::from(random[0]) % cells.len();
    let ghost_index = (player_index + 1 + usize::from(random[1]) % (cells.len() - 1)) % cells.len();
    let state = State {
        tick: u16::from(random[2] & 1),
        player: cells[player_index],
        ghost: cells[ghost_index],
        remaining_pellets: PELLETS,
        status: Status::Running,
    };
    run_opponent(circuit, state, random, 12)
}

pub(crate) fn rewind_checkpoints(input: &str) -> Result<Vec<State>, Error> {
    let mut checkpoints = Vec::new();
    run_with_rewinds(input, |state| checkpoints.push(state))?;
    if checkpoints.is_empty() {
        return Err(Error(
            "branch training needs an actual rewind checkpoint".into(),
        ));
    }
    Ok(checkpoints)
}

const MOVES: [Direction; 4] = [
    Direction::Up,
    Direction::Left,
    Direction::Down,
    Direction::Right,
];

pub(crate) fn branch_trial(
    circuit: &FlatCircuit<'_>,
    checkpoint: State,
    random: [u8; 32],
) -> Result<bool, Error> {
    let legal: Vec<_> = MOVES
        .iter()
        .filter(|direction| step(checkpoint.player, direction).open())
        .collect();
    let first = legal[usize::from(random[0]) % legal.len()];
    let next = advance(checkpoint, first, circuit)?;
    match next.status {
        Status::Caught => Ok(true),
        Status::Cleared => Ok(false),
        Status::Running => run_opponent(circuit, next, random, 11),
    }
}

fn run_opponent(
    circuit: &FlatCircuit<'_>,
    mut state: State,
    random: [u8; 32],
    ticks: usize,
) -> Result<bool, Error> {
    for round in 0..ticks {
        let offset = usize::from(random[round + 3] & 3);
        let direction = (0..4)
            .map(|index| &MOVES[(index + offset) % 4])
            .filter(|direction| step(state.player, direction).open())
            .max_by_key(|direction| {
                let position = step(state.player, direction);
                position.x.abs_diff(state.ghost.x) + position.y.abs_diff(state.ghost.y)
            })
            .expect("every playable tile has an adjacent tile");
        state = advance(state, direction, circuit)?;
        match state.status {
            Status::Caught => return Ok(true),
            Status::Cleared => return Ok(false),
            Status::Running => (),
        }
    }
    Ok(false)
}

fn digest<T: Serialize>(domain: &[u8], value: &T) -> Result<String, Error> {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update(serde_json::to_vec(value).map_err(|error| Error(error.to_string()))?);
    Ok(hex::encode(hash.finalize()))
}
