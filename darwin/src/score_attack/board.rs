//! Deterministic scoring, movement, and state snapshots.
use serde::Serialize;

use super::{
    coop,
    navigation::{dash_target, distances_from, jump_target, preferred_step, projected_player},
    Cell, Direction, FlatCircuit, PelletBits, Position, Rules, TICK_MS, V3,
};

const PELLET_POINTS: u32 = 10;
const POWER_PELLET_POINTS: u32 = 40;
const CATCH_POINTS: u32 = 150;
const POWER_TICKS: u16 = 28;
const WINDUP_TICKS: u16 = 2;
const RESPAWN_TICKS: u16 = 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Caught,
    Cleared,
    Expired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostKind {
    Dash,
    Jump,
    Intercept,
}

impl GhostKind {
    pub(super) fn release(self) -> u16 {
        match self {
            Self::Dash => 8,
            Self::Jump => 12,
            Self::Intercept => 20,
        }
    }

    fn pace(self) -> u16 {
        match self {
            Self::Dash => 3,
            Self::Jump => 4,
            Self::Intercept => 5,
        }
    }

    fn cooldown(self) -> u16 {
        match self {
            Self::Dash => 22,
            Self::Jump | Self::Intercept => 26,
        }
    }
}

pub(super) fn movement_pace(rules: Rules, kind: GhostKind) -> u16 {
    if rules.version != V3.version && kind == GhostKind::Dash {
        4
    } else {
        kind.pace()
    }
}

pub(super) enum Policy {
    Axis([bool; 2]),
    Cooperative(FlatCircuit<'static>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostPhase {
    Dormant,
    Chase,
    Windup,
    Respawning,
}

#[derive(Debug, Serialize)]
pub struct GhostState {
    pub kind: GhostKind,
    pub phase: GhostPhase,
    pub target: Option<Position>,
    pub ticks_remaining: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(super) enum Action {
    Dormant,
    Chase,
    Windup {
        direction: Direction,
        target: Cell,
        ticks: u16,
    },
    Respawning {
        ticks: u16,
    },
}

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(test, derive(PartialEq))]
pub(super) struct Ghost {
    pub(super) cell: Cell,
    pub(super) action: Action,
    ready_at: u16,
}

impl Ghost {
    fn frame(self, kind: GhostKind, rules: Rules) -> GhostState {
        let (phase, target, ticks_remaining) = match self.action {
            Action::Dormant => (GhostPhase::Dormant, None, 0),
            Action::Chase => (GhostPhase::Chase, None, 0),
            Action::Windup { target, ticks, .. } => {
                (GhostPhase::Windup, Some(rules.position(target)), ticks)
            }
            Action::Respawning { ticks } => (GhostPhase::Respawning, None, ticks),
        };
        GhostState {
            kind,
            phase,
            target,
            ticks_remaining,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(PartialEq))]
pub(super) enum Ghosts {
    V3([Ghost; 2]),
    V4([Ghost; 4]),
}

impl std::ops::Deref for Ghosts {
    type Target = [Ghost];

    fn deref(&self) -> &[Ghost] {
        match self {
            Self::V3(ghosts) => ghosts,
            Self::V4(ghosts) => ghosts,
        }
    }
}

impl std::ops::DerefMut for Ghosts {
    fn deref_mut(&mut self) -> &mut [Ghost] {
        match self {
            Self::V3(ghosts) => ghosts,
            Self::V4(ghosts) => ghosts,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(test, derive(PartialEq))]
pub(super) struct State {
    pub(super) tick: u16,
    pub(super) player: Cell,
    pub(super) ghosts: Ghosts,
    pub(super) heading: Option<Direction>,
    pub(super) buffered: Option<Direction>,
    remaining: PelletBits,
    pub(super) score: u16,
    collected_points: u32,
    pub(super) power_ticks: u16,
    ghosts_eaten: u16,
    pub(super) status: Status,
    // Display-only, reconstructed from the replay and excluded from the state digest.
    #[serde(skip)]
    ghost_captures: [Option<Cell>; 4],
}

impl State {
    pub(super) fn initial(rules: Rules) -> Self {
        let ghost = |index| {
            let (cell, kind, _) = rules.ghost(index);
            Ghost {
                cell,
                action: if rules.version == V3.version {
                    Action::Chase
                } else {
                    Action::Dormant
                },
                ready_at: kind.release() + 12,
            }
        };
        Self {
            tick: 0,
            player: rules.player_start,
            ghosts: if rules.version == V3.version {
                Ghosts::V3(std::array::from_fn(ghost))
            } else {
                Ghosts::V4(std::array::from_fn(ghost))
            },
            heading: None,
            buffered: None,
            remaining: rules.pellets,
            score: 0,
            collected_points: 0,
            power_ticks: 0,
            ghosts_eaten: 0,
            status: Status::Running,
            ghost_captures: [None; 4],
        }
    }

    pub(super) fn points(self, rules: Rules, elapsed_ticks: u16) -> u32 {
        let finish = if self.status == Status::Cleared {
            rules.clear_bonus
        } else {
            0
        };
        let penalty =
            u32::from(elapsed_ticks) * u32::from(TICK_MS) * rules.points_per_second / 1000;
        (self.collected_points + finish).saturating_sub(penalty)
    }

    fn collect(&mut self, points: u32) {
        let cell = usize::from(self.player);
        let mask = 1 << (cell % 64);
        let word = &mut self.remaining[cell / 64];
        if *word & mask == 0 {
            return;
        }
        *word &= !mask;
        self.score += 1;
        self.collected_points += points;
        if points == POWER_PELLET_POINTS {
            self.power_ticks = POWER_TICKS;
        }
    }

    fn hits_ghost(&mut self, index: usize, cell: Cell) -> bool {
        if self.player != cell
            || matches!(
                self.ghosts[index].action,
                Action::Dormant | Action::Respawning { .. }
            )
        {
            return false;
        }
        if self.power_ticks > 0 {
            self.ghosts[index].action = Action::Respawning {
                ticks: RESPAWN_TICKS,
            };
            self.collected_points += CATCH_POINTS;
            self.ghosts_eaten += 1;
            self.ghost_captures[index] = Some(cell);
        } else {
            self.status = Status::Caught;
        }
        true
    }

    pub(super) fn advance(mut self, rules: Rules, policy: &Policy) -> Self {
        self.tick += 1;
        self.ghost_captures = [None; 4];
        self.power_ticks = self.power_ticks.saturating_sub(1);
        for direction in [self.buffered, self.heading].into_iter().flatten() {
            if let Some(next) = rules.step(self.player, direction) {
                self.player = next;
                self.heading = Some(direction);
                break;
            }
        }

        // A power pellet protects the player on the same tick they reach it.
        if rules.symbol(self.player) == b'o' {
            self.collect(POWER_PELLET_POINTS);
        }
        let mut contacted = [false; 4];
        let contacted = &mut contacted[..self.ghosts.len()];
        for (index, contact) in contacted.iter_mut().enumerate() {
            *contact = self.hits_ghost(index, self.ghosts[index].cell);
            if self.status == Status::Caught {
                return self;
            }
        }
        let (movements, vertical_first) = match policy {
            Policy::Axis(vertical_first) => ([None; 4], *vertical_first),
            Policy::Cooperative(circuit) => (
                coop::movements(rules, &self, contacted, circuit),
                [true, false],
            ),
        };
        for (index, &contact) in contacted.iter().enumerate() {
            // A pursuer eaten at the start of this tick begins its full respawn countdown.
            if !contact {
                self.advance_ghost(rules, index, vertical_first, movements[index]);
            }
            if self.status == Status::Caught {
                return self;
            }
        }
        if rules.symbol(self.player) == b'.' {
            self.collect(PELLET_POINTS);
        }
        if self.score == rules.total {
            self.status = Status::Cleared;
        }
        self
    }

    fn advance_ghost(
        &mut self,
        rules: Rules,
        index: usize,
        vertical_first: [bool; 2],
        movement: Option<coop::Movement>,
    ) {
        let (spawn, kind, unlock_score) = rules.ghost(index);
        let ghost = &mut self.ghosts[index];
        match ghost.action {
            Action::Dormant => {
                if self.tick >= kind.release() && self.score >= unlock_score && self.player != spawn
                {
                    ghost.action = Action::Chase;
                    ghost.ready_at = self.tick + kind.cooldown();
                }
                return;
            }
            Action::Respawning { ticks: 1 } => {
                if rules.version != V3.version && self.player == spawn {
                    return;
                }
                ghost.cell = spawn;
                ghost.action = Action::Chase;
                ghost.ready_at = self.tick + kind.cooldown();
                self.hits_ghost(index, spawn);
                return;
            }
            Action::Respawning { ticks } => {
                ghost.action = Action::Respawning { ticks: ticks - 1 };
                return;
            }
            Action::Windup { .. } if self.power_ticks > 0 => {
                ghost.action = Action::Chase;
            }
            Action::Windup {
                direction,
                target,
                ticks: 1,
            } => {
                ghost.action = Action::Chase;
                ghost.ready_at = self.tick + kind.cooldown();
                self.execute_attack(rules, index, kind, direction, target);
                return;
            }
            Action::Windup {
                direction,
                target,
                ticks,
            } => {
                ghost.action = Action::Windup {
                    direction,
                    target,
                    ticks: ticks - 1,
                };
                return;
            }
            Action::Chase => {}
        }
        let pace = movement_pace(rules, kind);
        if self.tick < kind.release() || !(self.tick - kind.release()).is_multiple_of(pace) {
            return;
        }

        let target = if kind == GhostKind::Intercept && self.power_ticks == 0 {
            projected_player(rules, self.player, self.heading)
        } else {
            self.player
        };
        let attack_ready = self.power_ticks == 0
            && self.tick >= ghost.ready_at
            && !movement.is_some_and(|chosen| chosen.cutoff);
        let distances = (movement.is_none() || (attack_ready && kind == GhostKind::Dash))
            .then(|| distances_from(rules, target));
        let direction = movement.map_or_else(
            || {
                let different_column =
                    rules.position(ghost.cell).x != rules.position(self.player).x;
                preferred_step(
                    rules,
                    ghost.cell,
                    index,
                    distances.as_ref().expect("axis policy uses distances"),
                    vertical_first[usize::from(different_column)],
                    self.power_ticks > 0,
                )
            },
            |chosen| chosen.direction,
        );
        if attack_ready {
            let attack = match kind {
                GhostKind::Dash => dash_target(
                    rules,
                    ghost.cell,
                    direction,
                    distances.as_ref().expect("dash uses distances"),
                ),
                GhostKind::Jump => jump_target(rules, ghost.cell, self.player, self.heading),
                GhostKind::Intercept => None,
            };
            if let Some((direction, target)) = attack {
                ghost.action = Action::Windup {
                    direction,
                    target,
                    ticks: WINDUP_TICKS,
                };
                return;
            }
        }

        if let Some(next) = rules.step(ghost.cell, direction) {
            ghost.cell = next;
            self.hits_ghost(index, next);
        }
    }

    fn execute_attack(
        &mut self,
        rules: Rules,
        index: usize,
        kind: GhostKind,
        direction: Direction,
        target: Cell,
    ) {
        if kind == GhostKind::Dash {
            // A dash collides along the advertised corridor as well as at its endpoint.
            while self.ghosts[index].cell != target && self.status == Status::Running {
                let next = rules
                    .step(self.ghosts[index].cell, direction)
                    .expect("a dash follows a clear corridor");
                self.ghosts[index].cell = next;
                self.hits_ghost(index, next);
            }
        } else {
            // A jump crosses the intervening cells and collides only on landing.
            self.ghosts[index].cell = target;
            self.hits_ghost(index, target);
        }
    }

    pub(super) fn frame(self, rules: Rules, elapsed_ticks: u16) -> Frame {
        let mut pellets = Vec::new();
        let mut power_pellets = Vec::new();
        for (word_index, mut word) in self.remaining.into_iter().enumerate() {
            while word != 0 {
                let cell = (word_index * 64 + word.trailing_zeros() as usize) as Cell;
                word &= word - 1;
                if rules.symbol(cell) == b'o' {
                    power_pellets.push(rules.position(cell));
                } else {
                    pellets.push(rules.position(cell));
                }
            }
        }

        Frame {
            tick: self.tick,
            elapsed_ticks,
            player: rules.position(self.player),
            ghosts: self
                .ghosts
                .iter()
                .map(|ghost| rules.position(ghost.cell))
                .collect(),
            heading: self.heading,
            pellets,
            score: self.score,
            total: rules.total,
            status: self.status,
            points: self.points(rules, elapsed_ticks),
            power_pellets,
            power_ticks: self.power_ticks,
            ghosts_eaten: self.ghosts_eaten,
            ghost_states: self
                .ghosts
                .iter()
                .enumerate()
                .map(|(index, ghost)| ghost.frame(rules.ghost(index).1, rules))
                .collect(),
            ghost_captures: self
                .ghost_captures
                .into_iter()
                .enumerate()
                .filter_map(|(ghost_index, cell)| {
                    Some(GhostCapture {
                        ghost_index,
                        position: rules.position(cell?),
                        points: CATCH_POINTS,
                    })
                })
                .collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Frame {
    pub tick: u16,
    pub elapsed_ticks: u16,
    pub player: Position,
    pub ghosts: Vec<Position>,
    pub heading: Option<Direction>,
    pub pellets: Vec<Position>,
    pub score: u16,
    pub total: u16,
    pub status: Status,
    pub points: u32,
    pub power_pellets: Vec<Position>,
    pub power_ticks: u16,
    pub ghosts_eaten: u16,
    pub ghost_states: Vec<GhostState>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ghost_captures: Vec<GhostCapture>,
}

#[derive(Debug, Serialize)]
pub struct GhostCapture {
    pub ghost_index: usize,
    #[serde(flatten)]
    pub position: Position,
    pub points: u32,
}

#[cfg(test)]
mod tests;
