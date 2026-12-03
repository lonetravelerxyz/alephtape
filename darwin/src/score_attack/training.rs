//! Offline comparison of interception policies on verified player routes.
use std::{cmp::Reverse, collections::HashSet};

use super::{
    coop::priority_netlist, default_netlist, rules_for, Cell, Direction, Error, Policy, Rules, Run,
    Session, State, Status, INITIAL_POLICY, MAX_EVENTS, V8,
};
use crate::{
    replay::VERTICAL_FIRST,
    tapeout::builtin_policies::{ALWAYS_HORIZONTAL, IDENTITY},
};
use serde::{Deserialize, Serialize};

// With two possible input values, these four netlists exhaust the policy space.
const AXIS_POLICIES: [&[u8]; 4] = [INITIAL_POLICY, VERTICAL_FIRST, ALWAYS_HORIZONTAL, IDENTITY];

// A verified play has at most 720 abandoned routes. The common denominator of
// their per-play rates divides lcm(1..=720), which needs 1037 bits. Even after
// adding usize::MAX plays with u32 points per route, 1152 bits suffice.
const EXACT_LIMBS: usize = 18;
const _: () = assert!(MAX_EVENTS <= 720 && usize::BITS <= 64);

// Big-endian limbs make the derived Ord compare exact nonnegative integers.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct Exact([u64; EXACT_LIMBS]);

impl Exact {
    fn one() -> Self {
        let mut digits = [0; EXACT_LIMBS];
        digits[EXACT_LIMBS - 1] = 1;
        Self(digits)
    }

    fn remainder(&self, divisor: u64) -> u64 {
        self.0.iter().fold(0u128, |remainder, &digit| {
            ((remainder << 64) | u128::from(digit)) % u128::from(divisor)
        }) as u64
    }

    fn multiply(&mut self, factor: u64) {
        let mut carry = 0u128;
        for digit in self.0.iter_mut().rev() {
            let value = u128::from(*digit) * u128::from(factor) + carry;
            *digit = value as u64;
            carry = value >> 64;
        }
        assert_eq!(carry, 0, "exact branch denominator exceeded its bound");
    }

    fn include_denominator(&mut self, count: u64) {
        assert!((1..=MAX_EVENTS as u64).contains(&count));
        let (mut left, mut right) = (self.remainder(count), count);
        while right != 0 {
            (left, right) = (right, left % right);
        }
        self.multiply(count / left);
    }

    fn divided_by(&self, divisor: u64) -> Self {
        let mut digits = [0; EXACT_LIMBS];
        let mut remainder = 0u128;
        for (result, &digit) in digits.iter_mut().zip(&self.0) {
            let value = (remainder << 64) | u128::from(digit);
            *result = (value / u128::from(divisor)) as u64;
            remainder = value % u128::from(divisor);
        }
        assert_eq!(
            remainder, 0,
            "branch denominator must divide the common denominator"
        );
        Self(digits)
    }

    fn add_scaled(&mut self, term: Self, factor: u64) {
        assert!(factor <= MAX_EVENTS as u64 * u64::from(u32::MAX));
        let mut carry = 0u128;
        for (digit, &part) in self.0.iter_mut().rev().zip(term.0.iter().rev()) {
            let value = u128::from(*digit) + u128::from(part) * u128::from(factor) + carry;
            *digit = value as u64;
            carry = value >> 64;
        }
        assert_eq!(carry, 0, "exact branch score exceeded its bound");
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaySets {
    training: Vec<Run>,
    holdout: Vec<Run>,
    candidate: Option<String>,
}

#[derive(Default, Serialize)]
struct Metrics {
    captures: usize,
    player_points: u64,
}

impl Metrics {
    fn record(&mut self, rules: Rules, state: State) {
        self.captures += usize::from(state.status == Status::Caught);
        let points: u32 = state.points(rules, state.tick);
        self.player_points += u64::from(points);
    }

    fn rank(&self) -> (Reverse<usize>, u64) {
        (Reverse(self.captures), self.player_points)
    }
}

#[derive(Default, Serialize)]
struct BranchMetrics {
    capture_rate_bps: u64,
    mean_player_points_milli: u64,
    #[serde(skip)]
    exact_captures: Exact,
    #[serde(skip)]
    exact_player_points: Exact,
}

impl BranchMetrics {
    fn record(&mut self, result: Metrics, count: u64, denominator: Exact) {
        // Keep the published diagnostic fields stable, including their rounding.
        self.capture_rate_bps += result.captures as u64 * 10_000 / count;
        self.mean_player_points_milli += result.player_points * 1000 / count;
        let weight = denominator.divided_by(count);
        self.exact_captures
            .add_scaled(weight, result.captures as u64);
        self.exact_player_points
            .add_scaled(weight, result.player_points);
    }

    fn finish(&mut self, plays: usize) {
        self.capture_rate_bps /= plays as u64;
        self.mean_player_points_milli /= plays as u64;
    }

    fn rank(&self) -> (Reverse<Exact>, Exact) {
        (Reverse(self.exact_captures), self.exact_player_points)
    }
}

#[derive(Serialize)]
struct PolicyEvaluation {
    circuit: String,
    circuit_id: String,
    training: Metrics,
    training_branches: Option<BranchMetrics>,
    holdout: Metrics,
}

#[derive(Serialize)]
pub struct Report {
    training_replays: usize,
    training_branch_replays: usize,
    training_abandoned_routes: usize,
    holdout_replays: usize,
    baseline_circuit_id: String,
    candidate_circuit_id: Option<String>,
    candidate_circuit: Option<String>,
    holdout_improved: bool,
    policies: Vec<PolicyEvaluation>,
}

pub fn evaluate(input: &str) -> Result<Report, Error> {
    let sets: ReplaySets = serde_json::from_str(input).map_err(|error| Error(error.to_string()))?;
    if sets.training.is_empty() || sets.holdout.is_empty() {
        return Err(Error("supply both training and holdout replays".into()));
    }
    let rules = rules_for(sets.training[0].version)?;
    let baseline = Session::with_rules("", rules)?;
    let training = verify_plays(sets.training, rules, &baseline.circuit_id)?;
    let holdout = verify_plays(sets.holdout, rules, &baseline.circuit_id)?;
    check_route_independence(&training, &holdout)?;
    let branches: Vec<_> = training
        .iter()
        .map(VerifiedPlay::distinct_abandoned_routes)
        .filter(|routes| !routes.is_empty())
        .collect();

    let netlists = match sets.candidate {
        Some(candidate) => {
            let candidate = hex::decode(candidate)
                .map_err(|_| Error("invalid candidate netlist hexadecimal encoding".into()))?;
            let incumbent = default_netlist(rules);
            if candidate.is_empty() || candidate == incumbent {
                return Err(Error(
                    "candidate must differ from the baseline netlist".into(),
                ));
            }
            vec![incumbent.to_vec(), candidate]
        }
        None => evaluation_netlists(rules),
    };
    let policies = netlists
        .into_iter()
        .map(|netlist| {
            let circuit = hex::encode(netlist);
            let session = Session::with_rules(&circuit, rules)?;
            Ok(PolicyEvaluation {
                circuit,
                circuit_id: session.circuit_id,
                training: replay_routes(
                    training
                        .iter()
                        .map(|play| play.final_route.inputs.as_slice()),
                    rules,
                    &session.policy,
                ),
                training_branches: replay_branches(&branches, rules, &session.policy),
                holdout: replay_routes(
                    holdout
                        .iter()
                        .map(|play| play.final_route.inputs.as_slice()),
                    rules,
                    &session.policy,
                ),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let incumbent = &policies[0];
    let candidate = best_candidate(&policies);
    Ok(Report {
        training_replays: training.len(),
        training_branch_replays: branches.len(),
        training_abandoned_routes: branches.iter().map(Vec::len).sum(),
        holdout_replays: holdout.len(),
        baseline_circuit_id: baseline.circuit_id,
        candidate_circuit_id: candidate.map(|policy| policy.circuit_id.clone()),
        candidate_circuit: candidate.map(|policy| policy.circuit.clone()),
        holdout_improved: candidate
            .is_some_and(|policy| policy.holdout.rank() < incumbent.holdout.rank()),
        policies,
    })
}

fn best_candidate(policies: &[PolicyEvaluation]) -> Option<&PolicyEvaluation> {
    // Final paths are the primary training signal. Abandoned paths break ties
    // between policies with equal final metrics. The holdout uses final paths only.
    let rank = |policy: &PolicyEvaluation| {
        (
            policy.training.rank(),
            policy.training_branches.as_ref().map(BranchMetrics::rank),
        )
    };
    policies[1..]
        .iter()
        .min_by_key(|policy| rank(policy))
        .filter(|policy| rank(policy) < rank(&policies[0]))
}

fn evaluation_netlists(rules: Rules) -> Vec<Vec<u8>> {
    let baseline = default_netlist(rules);
    let mut netlists = vec![baseline.to_vec()];
    if rules.version == V8.version {
        let mut orders = Vec::with_capacity(24);
        collect_priorities(&mut [0, 1, 2, 3], 0, &mut orders);
        netlists.extend(
            orders
                .into_iter()
                .map(priority_netlist)
                .filter(|netlist| netlist.as_slice() != baseline)
                .map(|netlist| netlist.to_vec()),
        );
    } else {
        netlists.extend(
            AXIS_POLICIES
                .into_iter()
                .filter(|netlist| *netlist != baseline)
                .map(<[u8]>::to_vec),
        );
    }
    netlists
}

fn collect_priorities(order: &mut [usize; 4], slot: usize, orders: &mut Vec<[usize; 4]>) {
    if slot == order.len() {
        orders.push(*order);
        return;
    }
    for index in slot..order.len() {
        order.swap(slot, index);
        collect_priorities(order, slot + 1, orders);
        order.swap(slot, index);
    }
}

struct Route {
    cells: Vec<Cell>,
    inputs: Vec<Option<Direction>>,
}

impl Route {
    fn from_checkpoints(checkpoints: &[State]) -> Self {
        Self {
            cells: checkpoints.iter().map(|state| state.player).collect(),
            inputs: checkpoints
                .iter()
                .skip(1)
                .map(|state| state.buffered)
                .collect(),
        }
    }
}

struct VerifiedPlay {
    final_route: Route,
    abandoned: Vec<Route>,
}

impl VerifiedPlay {
    fn routes(&self) -> impl Iterator<Item = &Route> {
        std::iter::once(&self.final_route).chain(&self.abandoned)
    }

    fn distinct_abandoned_routes(&self) -> Vec<&[Option<Direction>]> {
        let mut routes: Vec<_> = self
            .abandoned
            .iter()
            .filter(|route| !self.final_route.cells.starts_with(&route.cells))
            .collect();
        routes.sort_by(|left, right| left.cells.cmp(&right.cells));
        routes.dedup_by(|right, left| right.cells == left.cells);

        // Lexicographic neighbors suffice to remove routes already covered by a
        // longer attempt. Stable sorting keeps the earliest controls for a repeat.
        routes
            .iter()
            .enumerate()
            .filter(|(index, route)| {
                !routes
                    .get(index + 1)
                    .is_some_and(|next| next.cells.starts_with(&route.cells))
            })
            .map(|(_, route)| route.inputs.as_slice())
            .collect()
    }
}

fn verify_plays(
    runs: Vec<Run>,
    rules: Rules,
    baseline_id: &str,
) -> Result<Vec<VerifiedPlay>, Error> {
    runs.into_iter()
        .map(|run| {
            if run.version != rules.version {
                return Err(Error("training replay rules must match".into()));
            }
            let mut abandoned = Vec::new();
            let mut branch_start = 0;
            let session = Session::verify_run(run, |checkpoints, to_tick| {
                if checkpoints.len() > usize::from(branch_start) + 1 {
                    abandoned.push(Route::from_checkpoints(checkpoints));
                }
                branch_start = to_tick;
            })?;
            if session.circuit_id != baseline_id || session.current().status == Status::Running {
                return Err(Error("training requires terminal baseline replays".into()));
            }
            Ok(VerifiedPlay {
                final_route: Route::from_checkpoints(&session.checkpoints),
                abandoned,
            })
        })
        .collect()
}

fn check_route_independence(
    training: &[VerifiedPlay],
    holdout: &[VerifiedPlay],
) -> Result<(), Error> {
    let duplicate_route = || Error("training and holdout require distinct player routes".into());
    let mut final_routes = HashSet::new();
    for play in training.iter().chain(holdout) {
        if !final_routes.insert(play.final_route.cells.as_slice()) {
            return Err(duplicate_route());
        }
    }

    let training_routes: HashSet<_> = training
        .iter()
        .flat_map(VerifiedPlay::routes)
        .map(|route| route.cells.as_slice())
        .collect();
    if holdout
        .iter()
        .flat_map(VerifiedPlay::routes)
        .any(|route| training_routes.contains(route.cells.as_slice()))
    {
        return Err(duplicate_route());
    }
    Ok(())
}

fn replay_routes<'a>(
    routes: impl IntoIterator<Item = &'a [Option<Direction>]>,
    rules: Rules,
    policy: &Policy,
) -> Metrics {
    let mut metrics = Metrics::default();
    for route in routes {
        // Candidate policies can diverge before a recorded rewind. Simulate each
        // observed path's controls from tick zero, up to its observed endpoint.
        let mut state = State::initial(rules);
        for direction in route {
            state.buffered = *direction;
            state = state.advance(rules, policy);
            if state.status != Status::Running {
                break;
            }
        }
        metrics.record(rules, state);
    }
    metrics
}

fn replay_branches(
    plays: &[Vec<&[Option<Direction>]>],
    rules: Rules,
    policy: &Policy,
) -> Option<BranchMetrics> {
    if plays.is_empty() {
        return None;
    }
    let mut denominator = Exact::one();
    for routes in plays {
        denominator.include_denominator(routes.len() as u64);
    }
    let mut average = BranchMetrics::default();
    for routes in plays {
        let result = replay_routes(routes.iter().copied(), rules, policy);
        // Normalize within each play first so more rewinds do not grant more votes.
        let count = routes.len() as u64;
        average.record(result, count, denominator);
    }
    average.finish(plays.len());
    Some(average)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn finish(game: &mut Session, direction: Direction) {
        game.advance(Some(direction)).unwrap();
        while game.current().status == Status::Running {
            game.advance(None).unwrap();
        }
    }

    fn terminal(direction: Direction) -> Run {
        let mut game = Session::with_version("", 3).unwrap();
        finish(&mut game, direction);
        game.run
    }

    #[test]
    fn reports_all_four_policies_on_distinct_routes() {
        let training = terminal(Direction::Right);
        let holdout = terminal(Direction::Up);
        let input = json!({"training": [training], "holdout": [holdout]});
        let report = evaluate(&input.to_string()).unwrap();
        assert_eq!(report.policies.len(), 4);
        assert_eq!(report.policies[0].training.player_points, 185);
        assert_eq!(report.policies[0].holdout.player_points, 54);
        assert_eq!(report.training_abandoned_routes, 0);
        assert!(report.policies[0].training_branches.is_none());
        let duplicate = json!({"training": input["training"], "holdout": input["training"]});
        assert!(evaluate(&duplicate.to_string()).is_err());
    }

    #[test]
    fn reports_all_twenty_four_cooperative_priorities() {
        let mut training = Session::with_version("", V8.version).unwrap();
        finish(&mut training, Direction::Right);
        let mut holdout = Session::with_version("", V8.version).unwrap();
        finish(&mut holdout, Direction::Up);
        let input = json!({"training": [training.run], "holdout": [holdout.run]});
        let report = evaluate(&input.to_string()).unwrap();
        assert_eq!(report.policies[0].circuit_id, report.baseline_circuit_id);
        let netlists: HashSet<_> = report
            .policies
            .iter()
            .map(|policy| policy.circuit.as_str())
            .collect();
        assert_eq!(report.policies.len(), 24);
        assert_eq!(netlists.len(), 24);
        assert!(netlists.iter().all(|netlist| netlist.len() == 40 * 14));
        let mut custom = input.clone();
        custom["candidate"] = json!(hex::encode(priority_netlist([1, 0, 2, 3])));
        let comparison = evaluate(&custom.to_string()).unwrap();
        assert_eq!(comparison.policies.len(), 2);
        assert_eq!(comparison.policies[1].circuit, custom["candidate"]);
        custom["candidate"] = json!("00000002000002");
        assert!(evaluate(&custom.to_string()).is_err());
        let duplicate = json!({"training": input["training"], "holdout": input["training"]});
        assert!(evaluate(&duplicate.to_string()).is_err());
    }

    #[test]
    fn abandoned_routes_are_verified_and_repeats_only_count_once() {
        let mut game = Session::with_version("", 3).unwrap();
        for _ in 0..2 {
            finish(&mut game, Direction::Right);
            game.rewind(0).unwrap();
        }
        finish(&mut game, Direction::Up);
        let input = json!({"training": [game.run], "holdout": [terminal(Direction::Down)]});
        let report = evaluate(&input.to_string()).unwrap();
        assert_eq!(report.training_branch_replays, 1);
        assert_eq!(report.training_abandoned_routes, 1);
        assert_eq!(report.policies[0].training.player_points, 54);
        let branches = report.policies[0].training_branches.as_ref().unwrap();
        assert_eq!(branches.capture_rate_bps, 10_000);
        assert_eq!(branches.mean_player_points_milli, 185_000);

        let abandoned = json!([terminal(Direction::Right)]);
        for (training, holdout) in [
            (&input["training"], &abandoned),
            (&abandoned, &input["training"]),
        ] {
            let overlap = json!({"training": training, "holdout": holdout});
            assert!(evaluate(&overlap.to_string()).is_err());
        }
        let final_repeat = json!({
            "training": input["training"], "holdout": [terminal(Direction::Up)]
        });
        assert!(evaluate(&final_repeat.to_string()).is_err());
    }

    #[test]
    fn plays_with_more_abandoned_routes_get_the_same_weight() {
        let baseline = Session::with_version("", 3).unwrap();
        let mut game = Session::with_version("", 3).unwrap();
        finish(&mut game, Direction::Right);
        let caught_route = Route::from_checkpoints(&game.checkpoints);
        let branches = [
            vec![caught_route.inputs.as_slice()],
            vec![&[Some(Direction::Right)][..], &[Some(Direction::Up)][..]],
        ];
        let metrics = replay_branches(&branches, baseline.rules, &baseline.policy).unwrap();
        assert_eq!(metrics.capture_rate_bps, 5_000);
        assert_eq!(metrics.mean_player_points_milli, 97_500);
    }

    #[test]
    fn exact_branch_rates_overrule_reversed_rounded_ranks() {
        fn branches(captures: [usize; 3]) -> BranchMetrics {
            let counts = [260, 188, 533];
            let mut denominator = Exact::one();
            for count in counts {
                denominator.include_denominator(count);
            }
            let mut metrics = BranchMetrics::default();
            for (captured, count) in captures.into_iter().zip(counts) {
                metrics.record(
                    Metrics {
                        captures: captured,
                        player_points: 0,
                    },
                    count,
                    denominator,
                );
            }
            metrics.finish(counts.len());
            metrics
        }

        fn policy(circuit: &str, branches: BranchMetrics) -> PolicyEvaluation {
            PolicyEvaluation {
                circuit: circuit.into(),
                circuit_id: circuit.into(),
                training: Metrics::default(),
                training_branches: Some(branches),
                holdout: Metrics::default(),
            }
        }

        // Equal final metrics; the exact sums differ by 28/501020. Rounding
        // each play before averaging reverses the displayed capture rates.
        let better = branches([173, 156, 341]);
        let worse = branches([139, 158, 405]);
        assert_eq!(
            (better.capture_rate_bps, worse.capture_rate_bps),
            (7115, 7116)
        );
        assert!(better.rank() < worse.rank());
        assert_eq!(
            serde_json::to_value(&better).unwrap(),
            json!({"capture_rate_bps": 7115, "mean_player_points_milli": 0}),
        );
        let policies = [policy("baseline", worse), policy("candidate", better)];
        assert_eq!(best_candidate(&policies).unwrap().circuit_id, "candidate");
        let policies = [
            policy("baseline", branches([173, 156, 341])),
            policy("candidate", branches([139, 158, 405])),
        ];
        assert!(best_candidate(&policies).is_none());
    }

    #[test]
    fn exact_branch_denominator_stays_bounded_for_every_valid_route_count() {
        let mut denominator = Exact::one();
        for count in 1..=MAX_EVENTS {
            denominator.include_denominator(count as u64);
        }
        for count in [1, 2, 99, 100, MAX_EVENTS] {
            let mut quotient = denominator.divided_by(count as u64);
            quotient.multiply(count as u64);
            assert_eq!(quotient, denominator);
        }
        let mut maximum_score = denominator;
        maximum_score.multiply(u64::from(u32::MAX));
        maximum_score.multiply(u64::MAX);
        assert!(maximum_score.0[0] < 1 << 45);
        assert_eq!(std::mem::size_of::<Exact>(), 144);
    }
}
