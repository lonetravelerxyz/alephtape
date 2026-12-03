//! Tapeman score attack and versioned replay verification.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    arcade::Direction,
    replay::{Position, INCUMBENT as INITIAL_POLICY},
    tapeout::FlatCircuit,
    Error,
};

#[cfg(not(any(target_arch = "wasm32", target_os = "zkvm")))]
pub mod training;

mod board;
mod coop;
#[cfg(not(target_os = "zkvm"))]
pub mod metadata;
mod navigation;
mod rules;
pub use board::{Frame, GhostCapture, GhostKind, GhostPhase, GhostState, Status};
use board::{Policy, State};
use rules::{Rules, V3, V4, V5, V6, V7, V8};
const CURRENT_RULES: Rules = V8;
pub const MAP_ID: &str = CURRENT_RULES.map;
pub const TICK_MS: u16 = 150;
const MAX_TICKS: u16 = 3600;
const MAX_EVENTS: usize = 720;
const JSON_LIMIT: usize = 64 * 1024;

const CELLS: usize = 27 * 21;
type Cell = u16;
type PelletBits = [u64; CELLS.div_ceil(64)];

const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Right,
    Direction::Down,
    Direction::Left,
];

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    Turn {
        at: u16,
        direction: Direction,
    },
    Rewind {
        at: u16,
        to_tick: u16,
    },
    Return {
        at: u16,
        to_tick: u16,
        branch: usize,
    },
}

impl Event {
    fn at(self) -> u16 {
        match self {
            Self::Turn { at, .. } | Self::Rewind { at, .. } | Self::Return { at, .. } => at,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    version: u8,
    map: String,
    circuit: String,
    elapsed_ticks: u16,
    events: Vec<Event>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Summary {
    pub points: u32,
    pub elapsed_ticks: u16,
    pub score: u16,
    pub tick: u16,
    pub circuit_id: String,
    pub replay_digest: String,
    pub state_digest: String,
    pub status: Status,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct TraceBranch {
    pub id: usize,
    pub parent: Option<usize>,
    pub start: u16,
    pub end: u16,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Trace {
    pub rewinds: usize,
    pub branches: Vec<TraceBranch>,
}

/// Verify a raw score attack run and return its branches in chronological order.
/// Start and end are inclusive board ticks. The last branch is the surviving one.
pub fn trace(input: &str) -> Result<Trace, Error> {
    Ok(Session::from_json(input)?.trace())
}

#[derive(Debug, Serialize)]
pub struct Layout {
    pub rows: &'static [&'static str],
    pub version: u8,
    pub map: &'static str,
    pub rewind_ticks: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewind_step_ms: Option<u16>,
    pub tick_ms: u16,
    pub max_ticks: u16,
    pub total: u16,
    pub default_circuit: String,
}

pub fn layout() -> Layout {
    layout_for_rules(CURRENT_RULES)
}

pub fn layout_for(version: u8) -> Result<Layout, Error> {
    Ok(layout_for_rules(rules_for(version)?))
}

fn layout_for_rules(rules: Rules) -> Layout {
    Layout {
        rows: rules.rows,
        version: rules.version,
        map: rules.map,
        rewind_ticks: rules.rewind_ticks,
        rewind_step_ms: rules.rewind_step_ms,
        tick_ms: TICK_MS,
        max_ticks: MAX_TICKS,
        total: rules.total,
        default_circuit: hex::encode(default_netlist(rules)),
    }
}

fn rules_for(version: u8) -> Result<Rules, Error> {
    match version {
        3 => Ok(V3),
        4 => Ok(V4),
        5 => Ok(V5),
        6 => Ok(V6),
        7 => Ok(V7),
        8 => Ok(V8),
        _ => Err(Error("unsupported score attack rules or map".into())),
    }
}

fn default_netlist(rules: Rules) -> &'static [u8] {
    if rules.version == V8.version {
        &coop::BASELINE
    } else {
        INITIAL_POLICY
    }
}

fn parse_run(input: &str) -> Result<Run, Error> {
    if input.len() > JSON_LIMIT {
        return Err(Error("score attack replay exceeds 64 KiB".into()));
    }
    serde_json::from_str(input).map_err(|error| Error(error.to_string()))
}

pub struct Session {
    rules: Rules,
    run: Run,
    circuit_id: String,
    policy: Policy,
    checkpoints: Vec<State>,
    branches: Vec<Branch>,
}

struct Branch {
    parent: Option<usize>,
    start: u16,
    started_at: u16,
    // Only a retired branch stores its own segment. The current path lives in checkpoints.
    states: Vec<State>,
}

impl Session {
    pub fn new(circuit: &str) -> Result<Self, Error> {
        Self::with_rules(circuit, CURRENT_RULES)
    }

    pub fn with_version(circuit: &str, version: u8) -> Result<Self, Error> {
        Self::with_rules(circuit, rules_for(version)?)
    }

    fn with_rules(circuit: &str, rules: Rules) -> Result<Self, Error> {
        if circuit.len() > 128 * 14 {
            return Err(Error("netlist exceeds 128 TAP-10 gates".into()));
        }
        let netlist = if circuit.is_empty() {
            default_netlist(rules).to_vec()
        } else {
            hex::decode(circuit)
                .map_err(|_| Error("invalid netlist hexadecimal encoding".into()))?
        };
        let (circuit_id, policy) = if rules.version == V8.version {
            let circuit = FlatCircuit::with_outputs(&netlist, coop::INPUTS, coop::OUTPUTS)?;
            (circuit.id(), Policy::Cooperative(circuit.into_owned()))
        } else {
            let circuit = FlatCircuit::new(&netlist, 1)?;
            // The one-bit axis circuit reads whether the player is on another column.
            (
                circuit.id(),
                Policy::Axis([circuit.evaluate(&[false])?, circuit.evaluate(&[true])?]),
            )
        };
        Ok(Self {
            rules,
            run: Run {
                version: rules.version,
                map: rules.map.into(),
                circuit: hex::encode(&netlist),
                elapsed_ticks: 0,
                events: Vec::new(),
            },
            circuit_id: hex::encode(circuit_id),
            policy,
            checkpoints: vec![State::initial(rules)],
            branches: vec![Branch {
                parent: None,
                start: 0,
                started_at: 0,
                states: Vec::new(),
            }],
        })
    }

    pub fn from_json(input: &str) -> Result<Self, Error> {
        Self::verify_run(parse_run(input)?, |_, _| {})
    }

    fn verify_run(run: Run, mut on_rewind: impl FnMut(&[State], u16)) -> Result<Self, Error> {
        let rules = rules_for(run.version)?;
        if run.map != rules.map {
            return Err(Error("unsupported score attack rules or map".into()));
        }
        if run.elapsed_ticks > MAX_TICKS || run.events.len() > MAX_EVENTS {
            return Err(Error(
                "score attack replay exceeds the tick or event limit".into(),
            ));
        }
        let mut session = Self::with_rules(&run.circuit, rules)?;
        for event in run.events {
            let at = event.at();
            session.advance_to(at, run.elapsed_ticks)?;
            match event {
                Event::Turn { direction, .. } => {
                    if at == run.elapsed_ticks || session.current().buffered == Some(direction) {
                        return Err(Error(
                            "turn must advance one tick and change the input".into(),
                        ));
                    }
                    session.advance(Some(direction))?;
                }
                Event::Rewind { to_tick, .. } => session.restore(to_tick, &mut on_rewind)?,
                Event::Return {
                    to_tick, branch, ..
                } => {
                    session.restore_branch(to_tick, branch, &mut on_rewind)?;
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

    pub fn preview_branch(&self, tick: u16, branch: usize) -> Result<Frame, Error> {
        let route = self
            .branches
            .get(branch)
            .ok_or_else(|| Error("route does not exist".into()))?;
        let state = self
            .archived_checkpoint(branch, tick)
            .ok_or_else(|| Error("checkpoint does not exist on this route".into()))?;
        Ok(state.frame(self.rules, route.started_at + (tick - route.start)))
    }

    pub fn return_to(&mut self, tick: u16, branch: Option<usize>) -> Result<Frame, Error> {
        self.restore_branch(tick, branch.unwrap_or(self.branches.len() - 1), |_, _| {})?;
        Ok(self.frame())
    }

    pub fn trace(&self) -> Trace {
        Trace {
            rewinds: self.branches.len() - 1,
            branches: self
                .branches
                .iter()
                .enumerate()
                .map(|(id, branch)| TraceBranch {
                    id,
                    parent: branch.parent,
                    start: branch.start,
                    end: branch
                        .states
                        .last()
                        .map_or_else(|| self.current().tick, |state| state.tick),
                })
                .collect(),
        }
    }

    pub fn step(&mut self, direction: Option<Direction>) -> Result<Frame, Error> {
        self.advance(direction)?;
        Ok(self.frame())
    }

    pub fn rewind(&mut self, tick: u16) -> Result<Frame, Error> {
        self.restore(tick, |_, _| {})?;
        Ok(self.frame())
    }

    pub fn run(&self) -> &Run {
        &self.run
    }

    pub fn summary(&self) -> Result<Summary, Error> {
        let state = self.current();
        let elapsed_ticks = self.run.elapsed_ticks;
        let state_preimage = (self.rules.map, &self.circuit_id, elapsed_ticks, state);
        let (replay_domain, state_domain): (&[u8], &[u8]) = match self.rules.version {
            3 => (
                b"darwin/tapeman-score-attack-replay/v3\0",
                b"darwin/tapeman-score-attack-state/v3\0",
            ),
            4 => (
                b"darwin/tapeman-score-attack-replay/v4\0",
                b"darwin/tapeman-score-attack-state/v4\0",
            ),
            5 => (
                b"darwin/tapeman-score-attack-replay/v5\0",
                b"darwin/tapeman-score-attack-state/v5\0",
            ),
            6 => (
                b"darwin/tapeman-score-attack-replay/v6\0",
                b"darwin/tapeman-score-attack-state/v6\0",
            ),
            7 => (
                b"darwin/tapeman-score-attack-replay/v7\0",
                b"darwin/tapeman-score-attack-state/v7\0",
            ),
            8 => (
                b"darwin/tapeman-score-attack-replay/v8\0",
                b"darwin/tapeman-score-attack-state/v8\0",
            ),
            _ => unreachable!("session validates the rules version"),
        };
        Ok(Summary {
            points: state.points(self.rules, elapsed_ticks),
            elapsed_ticks,
            score: state.score,
            tick: state.tick,
            circuit_id: self.circuit_id.clone(),
            replay_digest: digest(replay_domain, &self.run)?,
            state_digest: digest(state_domain, &state_preimage)?,
            status: state.status,
        })
    }

    fn current(&self) -> State {
        *self
            .checkpoints
            .last()
            .expect("a session starts at tick zero")
    }

    fn restore(&mut self, tick: u16, on_rewind: impl FnOnce(&[State], u16)) -> Result<(), Error> {
        let current = self.current();
        let valid = match self.rules.rewind_ticks {
            Some(rewind_ticks) => tick == current.tick.saturating_sub(rewind_ticks),
            None => {
                matches!(current.status, Status::Caught | Status::Cleared)
                    && self.rules.rewind_step_ms.is_none_or(|step_ms| {
                        // Mirror rounding a half-second slot to the nearest board tick.
                        let tick_ms = u32::from(TICK_MS);
                        let step_ms = u32::from(step_ms);
                        let tick = u32::from(tick);
                        let slot = (tick * tick_ms + step_ms / 2) / step_ms;
                        tick == (slot * step_ms + tick_ms / 2) / tick_ms
                    })
            }
        };
        if !valid || tick >= current.tick || self.run.elapsed_ticks >= MAX_TICKS {
            return Err(Error(
                "invalid rewind checkpoint or no time remaining".into(),
            ));
        }
        let branch = self.branches.len() - 1;
        let event = Event::Rewind {
            at: self.run.elapsed_ticks,
            to_tick: tick,
        };
        self.fork(tick, branch, event, on_rewind)
    }

    fn archived_checkpoint(&self, branch: usize, tick: u16) -> Option<State> {
        let route = self.branches.get(branch)?;
        let index = tick.checked_sub(route.start)?;
        route.states.get(usize::from(index)).copied()
    }

    fn restore_branch(
        &mut self,
        tick: u16,
        branch: usize,
        on_rewind: impl FnOnce(&[State], u16),
    ) -> Result<(), Error> {
        let active = self.branches.len() - 1;
        let target = if branch == active {
            self.checkpoints
                .get(usize::from(tick))
                .copied()
                .filter(|state| state.tick < self.current().tick)
        } else {
            self.archived_checkpoint(branch, tick)
        };
        if self.rules.version < V7.version
            || self.run.elapsed_ticks >= MAX_TICKS
            || target.is_none_or(|state| state.status != Status::Running)
        {
            return Err(Error(
                "invalid return checkpoint or no time remaining".into(),
            ));
        }
        let event = Event::Return {
            at: self.run.elapsed_ticks,
            to_tick: tick,
            branch,
        };
        self.fork(tick, branch, event, on_rewind)
    }

    fn fork(
        &mut self,
        tick: u16,
        mut source: usize,
        event: Event,
        on_rewind: impl FnOnce(&[State], u16),
    ) -> Result<(), Error> {
        self.record(event)?;
        on_rewind(&self.checkpoints, tick);
        let active = self.branches.len() - 1;
        let from_active = source == active;
        let branch = &mut self.branches[active];
        branch
            .states
            .extend_from_slice(&self.checkpoints[usize::from(branch.start)..]);
        // A fork inherits its starting frame from the ancestor that originally produced it.
        while let Some(parent) = self.branches[source].parent {
            if tick > self.branches[source].start {
                break;
            }
            source = parent;
        }
        if from_active {
            self.checkpoints.truncate(usize::from(tick) + 1);
        } else {
            self.checkpoints = self.restore_path(source, tick);
        }
        self.branches.push(Branch {
            parent: Some(source),
            start: tick,
            started_at: self.run.elapsed_ticks,
            states: Vec::new(),
        });
        Ok(())
    }

    fn restore_path(&self, mut source: usize, mut tick: u16) -> Vec<State> {
        let mut segments = Vec::new();
        loop {
            let route = &self.branches[source];
            let segment = &route.states[..=usize::from(tick - route.start)];
            if let Some(parent) = route.parent {
                segments.push(&segment[1..]);
                tick = route.start;
                source = parent;
            } else {
                segments.push(segment);
                break;
            }
        }
        segments.into_iter().rev().flatten().copied().collect()
    }

    fn advance_to(&mut self, at: u16, end: u16) -> Result<(), Error> {
        if !(self.run.elapsed_ticks..=end).contains(&at) {
            return Err(Error("score attack replay events are out of order".into()));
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
        if let Some(direction) = direction.filter(|value| Some(*value) != state.buffered) {
            self.record(Event::Turn {
                at: self.run.elapsed_ticks,
                direction,
            })?;
            state.buffered = Some(direction);
        }
        self.run.elapsed_ticks += 1;
        state = state.advance(self.rules, &self.policy);
        if state.status == Status::Running && self.run.elapsed_ticks == MAX_TICKS {
            state.status = Status::Expired;
        }
        self.checkpoints.push(state);
        Ok(())
    }

    fn frame_for(&self, state: State) -> Frame {
        state.frame(self.rules, self.run.elapsed_ticks)
    }

    fn record(&mut self, event: Event) -> Result<(), Error> {
        if self.run.events.len() == MAX_EVENTS {
            return Err(Error("score attack replay reached its event limit".into()));
        }
        self.run.events.push(event);
        Ok(())
    }
}

fn digest(domain: &[u8], value: &impl Serialize) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    serde_json::to_writer(&mut hasher, value).map_err(|error| Error(error.to_string()))?;
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests;
