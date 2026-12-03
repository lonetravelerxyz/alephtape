//! Deterministic Tapeman arcade rules shared by the browser and the zkVM.
// The escaped digest prefixes preserve the bytes used by previously shared replays.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    replay::Position,
    tapeout::{codec::decode_netlist, FlatCircuit},
    Error,
};

mod board;
pub mod league;

use board::{
    advance_state, open, pellet_cells, position, step_cell, CELLS, DIRECTIONS, DISTANCES,
    GHOST_STARTS, HEIGHT, MAP, PLAYER_START, WIDTH,
};

pub const MAP_ID: &str = "switchyard-v2";
pub const TICK_MS: u16 = 150;
const MAX_TICKS: u16 = 3600;
const MAX_EVENTS: usize = 720;
const JSON_LIMIT: usize = 64 * 1024;
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

impl Direction {
    pub fn from_index(index: u8) -> Result<Self, Error> {
        DIRECTIONS
            .get(usize::from(index))
            .copied()
            .ok_or_else(|| Error("invalid direction".into()))
    }

    fn horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Running,
    Caught,
    Cleared,
    Expired,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct State {
    tick: u32,
    player: u8,
    ghosts: [u8; 2],
    heading: Option<Direction>,
    buffered: Option<Direction>,
    remaining: u32,
    status: Status,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    Turn { at: u16, direction: Direction },
    Rewind { at: u16, to_tick: u16 },
}

impl Event {
    fn at(self) -> u16 {
        match self {
            Self::Turn { at, .. } | Self::Rewind { at, .. } => at,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    version: u8,
    map: String,
    seed: u32,
    circuit: String,
    elapsed_ticks: u16,
    events: Vec<Event>,
}

#[derive(Serialize)]
pub struct Frame {
    tick: u32,
    elapsed_ticks: u32,
    player: Position,
    ghosts: [Position; 2],
    heading: Option<Direction>,
    pellets: Vec<Position>,
    score: u8,
    total: u8,
    status: Status,
}

#[derive(Debug, Serialize)]
pub struct ResultSummary {
    pub(crate) replay_digest: String,
    state_digest: String,
    pub(crate) circuit_id: String,
    pub(crate) score: u8,
    tick: u32,
    elapsed_ticks: u16,
    pub(crate) status: Status,
}

#[derive(Serialize)]
pub struct Layout {
    rows: [&'static str; HEIGHT],
    tick_ms: u16,
    default_circuit: String,
    total: u8,
}

pub struct Session {
    run: Run,
    netlist: Vec<u8>,
    circuit_id: String,
    pellets: Vec<u8>,
    checkpoints: Vec<State>,
}

impl Session {
    pub fn new(seed: u32, circuit: &str) -> Result<Self, Error> {
        let netlist = decode_netlist(circuit)?;
        let circuit_id = hex::encode(FlatCircuit::new(&netlist, 1)?.id());
        let pellets = pellet_cells();
        let initial = State {
            tick: 0,
            player: PLAYER_START,
            ghosts: GHOST_STARTS,
            heading: None,
            buffered: None,
            remaining: (1 << pellets.len()) - 1,
            status: Status::Running,
        };
        Ok(Self {
            run: Run {
                version: 2,
                map: MAP_ID.into(),
                seed,
                circuit: hex::encode(&netlist),
                elapsed_ticks: 0,
                events: Vec::new(),
            },
            netlist,
            circuit_id,
            pellets,
            checkpoints: vec![initial],
        })
    }

    pub fn from_json(input: &str) -> Result<Self, Error> {
        if input.len() > JSON_LIMIT {
            return Err(Error("arcade replay exceeds 64 KiB".into()));
        }
        let run: Run = serde_json::from_str(input).map_err(|error| Error(error.to_string()))?;
        if run.version != 2 || run.map != MAP_ID {
            return Err(Error("unsupported arcade rules or map".into()));
        }
        if run.elapsed_ticks > MAX_TICKS || run.events.len() > MAX_EVENTS {
            return Err(Error(
                "arcade replay exceeds the tick or event limit".into(),
            ));
        }
        let mut session = Self::new(run.seed, &run.circuit)?;
        for event in run.events {
            session.advance_to(event.at(), run.elapsed_ticks)?;
            match event {
                Event::Turn { direction, .. } => {
                    if event.at() == run.elapsed_ticks
                        || session.current().buffered == Some(direction)
                    {
                        return Err(Error(
                            "turn must advance one tick and change the input".into(),
                        ));
                    }
                    session.advance(Some(direction))?;
                }
                Event::Rewind { to_tick, .. } => {
                    session.rewind(to_tick)?;
                }
            }
        }
        session.advance_to(run.elapsed_ticks, run.elapsed_ticks)?;
        Ok(session)
    }

    pub fn frame(&self) -> Frame {
        self.frame_for(self.current())
    }

    pub fn preview(&self, tick: u16) -> Result<Frame, Error> {
        let state = self
            .checkpoints
            .get(usize::from(tick))
            .ok_or_else(|| Error("checkpoint does not exist".into()))?;
        Ok(self.frame_for(*state))
    }

    pub fn step(&mut self, direction: Option<Direction>) -> Result<Frame, Error> {
        self.advance(direction)?;
        Ok(self.frame())
    }

    pub fn rewind(&mut self, to_tick: u16) -> Result<Frame, Error> {
        let current = self.current();
        if current.status != Status::Caught
            || u32::from(to_tick) >= current.tick
            || self.run.elapsed_ticks >= MAX_TICKS
        {
            return Err(Error("rewind requires a checkpoint before capture".into()));
        }
        self.record(Event::Rewind {
            at: self.run.elapsed_ticks,
            to_tick,
        })?;
        self.checkpoints.truncate(usize::from(to_tick) + 1);
        Ok(self.frame())
    }

    pub fn run(&self) -> &Run {
        &self.run
    }

    pub fn summary(&self) -> Result<ResultSummary, Error> {
        let current = self.current();
        Ok(ResultSummary {
            replay_digest: digest(
                b"darwin/\x69\x6e\x66\x69\x70\x61\x63-replay/v2\0",
                &self.run,
            )?,
            state_digest: digest(b"darwin/\x69\x6e\x66\x69\x70\x61\x63-state/v2\0", &current)?,
            circuit_id: self.circuit_id.clone(),
            score: self.score(current),
            tick: current.tick,
            elapsed_ticks: self.run.elapsed_ticks,
            status: current.status,
        })
    }

    fn current(&self) -> State {
        self.checkpoints[self.checkpoints.len() - 1]
    }

    fn advance_to(&mut self, at: u16, end: u16) -> Result<(), Error> {
        if !(self.run.elapsed_ticks..=end).contains(&at) {
            return Err(Error("arcade replay events are out of order".into()));
        }
        while self.run.elapsed_ticks < at {
            self.advance(None)?;
        }
        Ok(())
    }

    fn advance(&mut self, direction: Option<Direction>) -> Result<(), Error> {
        let mut state = self.current();
        if state.status != Status::Running {
            return Err(Error(
                "cannot step after capture, clear, or time limit".into(),
            ));
        }
        if self.run.elapsed_ticks >= MAX_TICKS {
            return Err(Error("arcade replay reached its tick limit".into()));
        }
        if let Some(direction) = direction.filter(|value| Some(*value) != state.buffered) {
            self.record(Event::Turn {
                at: self.run.elapsed_ticks,
                direction,
            })?;
            state.buffered = Some(direction);
        }
        self.run.elapsed_ticks += 1;
        let circuit = FlatCircuit::new(&self.netlist, 1)?;
        state = advance_state(state, self.run.seed, &circuit, &self.pellets)?;
        if state.status == Status::Running && self.run.elapsed_ticks == MAX_TICKS {
            state.status = Status::Expired;
        }
        self.checkpoints.push(state);
        Ok(())
    }

    fn frame_for(&self, state: State) -> Frame {
        frame_at(state, &self.pellets, u32::from(self.run.elapsed_ticks))
    }

    fn score(&self, state: State) -> u8 {
        score(state, &self.pellets)
    }

    fn record(&mut self, event: Event) -> Result<(), Error> {
        if self.run.events.len() == MAX_EVENTS {
            return Err(Error("arcade replay reached its event limit".into()));
        }
        self.run.events.push(event);
        Ok(())
    }
}

fn frame_at(state: State, pellets: &[u8], elapsed_ticks: u32) -> Frame {
    Frame {
        tick: state.tick,
        elapsed_ticks,
        player: position(state.player),
        ghosts: state.ghosts.map(position),
        heading: state.heading,
        pellets: pellets
            .iter()
            .enumerate()
            .filter(|(index, _)| state.remaining & (1 << index) != 0)
            .map(|(_, cell)| position(*cell))
            .collect(),
        score: score(state, pellets),
        total: pellets.len() as u8,
        status: state.status,
    }
}

fn score(state: State, pellets: &[u8]) -> u8 {
    pellets.len() as u8 - state.remaining.count_ones() as u8
}

pub fn layout() -> Layout {
    Layout {
        rows: MAP,
        tick_ms: TICK_MS,
        default_circuit: hex::encode(crate::replay::INCUMBENT),
        total: pellet_cells().len() as u8,
    }
}

#[cfg(not(any(target_os = "zkvm", target_arch = "wasm32")))]
pub(crate) fn rewind_checkpoints(input: &str) -> Result<(String, Vec<State>), Error> {
    let session = Session::from_json(input)?;
    let run = session.run();
    let mut states = Vec::new();
    for (index, event) in run.events.iter().enumerate() {
        if let Event::Rewind { at, .. } = event {
            let prefix = Run {
                version: run.version,
                map: run.map.clone(),
                seed: run.seed,
                circuit: run.circuit.clone(),
                elapsed_ticks: *at,
                events: run.events[..=index].to_vec(),
            };
            let json = serde_json::to_string(&prefix).map_err(|error| Error(error.to_string()))?;
            states.push(Session::from_json(&json)?.current());
        }
    }
    if states.is_empty() {
        return Err(Error(
            "arcade training needs a replay with a legal rewind".into(),
        ));
    }
    Ok((run.circuit.clone(), states))
}

/// The evaluator uses the arcade rules with seeded starts and a scripted opponent.
pub(crate) fn capture_trial(circuit: &FlatCircuit<'_>, random: [u8; 32]) -> Result<bool, Error> {
    let player = (0..CELLS)
        .map(|offset| (usize::from(random[0]) + offset) % CELLS)
        .find(|cell| open(*cell))
        .expect("the map has open cells") as u8;
    let distance = &DISTANCES[usize::from(player)];
    let ghosts = [random[1], random[2]].map(|start| {
        (0..CELLS)
            .map(|offset| (usize::from(start) + offset) % CELLS)
            .find(|cell| (4..=10).contains(&distance[*cell]))
            .expect("every start has distant open cells") as u8
    });
    let pellets = pellet_cells();
    let state = State {
        tick: 0,
        player,
        ghosts,
        heading: None,
        buffered: None,
        remaining: (1 << pellets.len()) - 1,
        status: Status::Running,
    };
    play_trial(circuit, state, random, &pellets)
}

#[cfg(not(any(target_os = "zkvm", target_arch = "wasm32")))]
pub(crate) fn branch_trial(
    circuit: &FlatCircuit<'_>,
    state: State,
    random: [u8; 32],
) -> Result<bool, Error> {
    play_trial(circuit, state, random, &pellet_cells())
}

fn play_trial(
    circuit: &FlatCircuit<'_>,
    mut state: State,
    random: [u8; 32],
    pellets: &[u8],
) -> Result<bool, Error> {
    let seed = u32::from_be_bytes([random[3], random[4], random[5], random[6]]);
    for tick in 0..48 {
        let choice = random[7 + tick % 25];
        state.buffered = DIRECTIONS
            .into_iter()
            .enumerate()
            .filter_map(|(index, direction)| {
                let next = step_cell(state.player, direction)?;
                let safety = state
                    .ghosts
                    .map(|ghost| DISTANCES[usize::from(ghost)][usize::from(next)]);
                let risk = safety[0].min(safety[1]);
                let signal = pellets
                    .iter()
                    .enumerate()
                    .any(|(index, cell)| *cell == next && state.remaining & (1 << index) != 0);
                let priority =
                    2 * risk + 2 * u8::from(signal) + u8::from(state.heading == Some(direction));
                let rotation = (index + usize::from(choice)) % 4;
                Some(((risk > 0, priority, rotation), direction))
            })
            .max_by_key(|(key, _)| *key)
            .map(|(_, direction)| direction);
        state = advance_state(state, seed, circuit, pellets)?;
        if state.status != Status::Running {
            break;
        }
    }
    Ok(state.status == Status::Caught)
}

fn digest(domain: &[u8], value: &impl Serialize) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    serde_json::to_writer(&mut hasher, value).map_err(|error| Error(error.to_string()))?;
    Ok(hex::encode(hasher.finalize()))
}
