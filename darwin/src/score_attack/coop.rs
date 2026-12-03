use super::{
    board::{movement_pace, Action, State},
    navigation::{distances_from, preferred_step, projected_player},
    Cell, Direction, FlatCircuit, GhostKind, Rules, CELLS, DIRECTIONS,
};

pub(super) const INPUTS: u8 = 20;
pub(super) const OUTPUTS: u8 = 8;
pub(super) const BASELINE: [u8; 280] = FIRST_PUBLISHED;
pub(super) const FIRST_PUBLISHED: [u8; 280] = priority_netlist([0, 1, 2, 3]);

struct Builder {
    code: [u8; 280],
    len: usize,
}

impl Builder {
    const fn nand(&mut self, a: u8, b: u8) -> u8 {
        let out = 2 + INPUTS + (self.len / 7) as u8;
        self.code[self.len + 3] = a;
        self.code[self.len + 6] = b;
        self.len += 7;
        out
    }

    const fn invert(&mut self, a: u8) -> u8 {
        self.nand(a, a)
    }

    const fn both(&mut self, a: u8, b: u8) -> u8 {
        let inverted = self.nand(a, b);
        self.invert(inverted)
    }
}

/// Select the highest-priority eligible interceptor and route it toward the cutoff.
/// Each input group is chase direction, cutoff direction, eligibility. Two-bit
/// directions are least-significant bit first, matching Direction::from_index.
pub(super) const fn priority_netlist(order: [usize; 4]) -> [u8; 280] {
    let mut builder = Builder {
        code: [0; 280],
        len: 0,
    };
    let a = 6 + 5 * order[0] as u8;
    let b = 6 + 5 * order[1] as u8;
    let c = 6 + 5 * order[2] as u8;
    let d = 6 + 5 * order[3] as u8;
    let not_a = builder.invert(a);
    let not_b = builder.invert(b);
    let not_c = builder.invert(c);
    let no_ab = builder.both(not_a, not_b);
    let no_bc = builder.both(not_b, not_c);
    let no_abc = builder.both(not_a, no_bc);
    let mut no_cutoff = [0; 4];
    no_cutoff[order[0]] = not_a;
    no_cutoff[order[1]] = builder.nand(not_a, b);
    no_cutoff[order[2]] = builder.nand(no_ab, c);
    no_cutoff[order[3]] = builder.nand(no_abc, d);
    let mut cutoff = [0; 4];
    let mut ghost = 0;
    while ghost < 4 {
        cutoff[ghost] = builder.invert(no_cutoff[ghost]);
        ghost += 1;
    }

    let mut outputs = [(0, 0); OUTPUTS as usize];
    let mut bit = 0;
    while bit < outputs.len() {
        let ghost = bit / 2;
        let chase = (2 + ghost * 5 + bit % 2) as u8;
        outputs[bit] = (
            builder.nand(chase, no_cutoff[ghost]),
            builder.nand(chase + 2, cutoff[ghost]),
        );
        bit += 1;
    }
    // TAP-10 returns the last eight gate signals, in interceptor order.
    let mut bit = 0;
    while bit < outputs.len() {
        builder.nand(outputs[bit].0, outputs[bit].1);
        bit += 1;
    }
    builder.code
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Movement {
    pub direction: Direction,
    pub cutoff: bool,
}

#[derive(Clone, Copy)]
struct Routes {
    chase: Direction,
    cutoff: Option<Direction>,
}

pub(super) fn movements(
    rules: Rules,
    state: &State,
    contacted: &[bool],
    circuit: &FlatCircuit<'_>,
) -> [Option<Movement>; 4] {
    let due: [bool; 4] = std::array::from_fn(|index| {
        let (_, kind, _) = rules.ghost(index);
        !contacted[index]
            && state.ghosts[index].action == Action::Chase
            && state.tick >= kind.release()
            && (state.tick - kind.release()).is_multiple_of(movement_pace(rules, kind))
    });
    if state.power_ticks > 0 || !due.contains(&true) {
        return [None; 4];
    }

    let toward_player = distances_from(rules, state.player);
    let projected = projected_player(rules, state.player, state.heading);
    let toward_projection = (projected != state.player).then(|| distances_from(rules, projected));
    let toward_exit = state.heading.and_then(|heading| {
        ahead_exit(rules, state.player, heading)
            .map(|(exit, player_eta)| (distances_from(rules, exit), player_eta))
    });
    let player_column = rules.position(state.player).x;
    let routes: [Option<Routes>; 4] = std::array::from_fn(|index| {
        if !due[index] {
            return None;
        }
        let (_, kind, _) = rules.ghost(index);
        let cell = state.ghosts[index].cell;
        let same_column = rules.position(cell).x == player_column;
        let chase_distances = if kind == GhostKind::Intercept {
            toward_projection.as_ref().unwrap_or(&toward_player)
        } else {
            &toward_player
        };
        let chase = preferred_step(rules, cell, index, chase_distances, same_column, false);
        let cutoff = toward_exit.as_ref().and_then(|(distance, player_eta)| {
            let steps = distance[usize::from(cell)];
            // The interceptor can take its first step this tick, while the player
            // has already moved. The next steps are separated by its move period.
            if steps == 0
                || steps == u16::MAX
                || u32::from(steps - 1) * u32::from(movement_pace(rules, kind))
                    >= u32::from(*player_eta)
            {
                return None;
            }
            let direction = preferred_step(rules, cell, index, distance, same_column, false);
            (direction != chase).then_some(direction)
        });
        Some(Routes { chase, cutoff })
    });
    select_movements(routes, circuit)
}

fn select_movements(
    routes: [Option<Routes>; 4],
    circuit: &FlatCircuit<'_>,
) -> [Option<Movement>; 4] {
    let mut inputs = [false; INPUTS as usize];
    for (index, route) in routes.into_iter().enumerate() {
        if let Some(Routes { chase, cutoff }) = route {
            let [chase_low, chase_high] = direction_bits(chase);
            let [cutoff_low, cutoff_high] = direction_bits(cutoff.unwrap_or(chase));
            inputs[index * 5..][..5].copy_from_slice(&[
                chase_low,
                chase_high,
                cutoff_low,
                cutoff_high,
                cutoff.is_some(),
            ]);
        }
    }
    let mut directions = [false; OUTPUTS as usize];
    circuit
        .evaluate_into(&inputs, &mut directions)
        .expect("cooperative policy validates 20 inputs and 8 outputs");

    // Treat custom netlists as a route choice. Engine rules still decide move
    // cadence and reject outputs outside the two legal choices.
    std::array::from_fn(|index| {
        routes[index].map(|route| {
            let direction = DIRECTIONS
                [usize::from(directions[index * 2]) + 2 * usize::from(directions[index * 2 + 1])];
            if route.cutoff == Some(direction) {
                Movement {
                    direction,
                    cutoff: true,
                }
            } else {
                Movement {
                    direction: route.chase,
                    cutoff: false,
                }
            }
        })
    })
}

fn direction_bits(direction: Direction) -> [bool; 2] {
    match direction {
        Direction::Up => [false, false],
        Direction::Right => [true, false],
        Direction::Down => [false, true],
        Direction::Left => [true, true],
    }
}

// Follow the player's current heading along the corridor until they reach a
// choice of forward exits. When there is only one, it can turn at a corner.
fn ahead_exit(rules: Rules, start: Cell, heading: Direction) -> Option<(Cell, u16)> {
    let mut cell = rules.step(start, heading)?;
    let mut previous = start;
    for steps in 1..=CELLS as u16 {
        if cell == start {
            break;
        }
        let mut exits = DIRECTIONS
            .into_iter()
            .filter_map(|direction| rules.step(cell, direction))
            .filter(|next| *next != previous);
        let next = exits.next()?;
        if exits.next().is_some() {
            return Some((cell, steps));
        }
        previous = cell;
        cell = next;
    }
    None
}
