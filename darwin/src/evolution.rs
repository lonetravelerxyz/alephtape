//! Seeded, deterministic Tapeman Ghost evaluation and the EVM journal.
// The escaped domain preimages retain the bytes used by the deployed registries.
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    replay::{branch_trial, capture_trial, rewind_checkpoints, INCUMBENT, VERTICAL_FIRST},
    tapeout::{
        codec::{self, decode_netlist, word},
        FlatCircuit,
    },
    Error,
};

pub const TRIALS: u8 = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Round {
    chain_id: u64,
    registry: String,
    round_id: u64,
    seed: String,
    incumbent: String,
    candidate: String,
}

fn decode_fixed<const N: usize>(value: &str) -> Result<[u8; N], Error> {
    codec::decode_fixed(value).map_err(|_| Error(format!("expected {N} hexadecimal bytes")))
}

pub fn evaluate(input: &str) -> Result<Vec<u8>, Error> {
    evaluate_with(
        input,
        b"darwin/\x69\x6e\x66\x69\x70\x61\x63-evolution/v1",
        capture_trial,
    )
}

pub fn evaluate_arcade(input: &str) -> Result<Vec<u8>, Error> {
    evaluate_with(
        input,
        b"darwin/\x69\x6e\x66\x69\x70\x61\x63-evolution/v2",
        crate::arcade::capture_trial,
    )
}

fn evaluate_with(
    input: &str,
    domain: &[u8],
    trial: fn(&FlatCircuit<'_>, [u8; 32]) -> Result<bool, Error>,
) -> Result<Vec<u8>, Error> {
    if input.len() > 8192 {
        return Err(Error("upgrade input exceeds 8 KiB".into()));
    }
    let round: Round = serde_json::from_str(input).map_err(|error| Error(error.to_string()))?;
    let registry = decode_fixed::<20>(&round.registry)?;
    let seed = decode_fixed::<32>(&round.seed)?;
    let incumbent_bytes = decode_netlist(&round.incumbent)?;
    let candidate_bytes = decode_netlist(&round.candidate)?;
    let incumbent = FlatCircuit::new(&incumbent_bytes, 1)?;
    let candidate = FlatCircuit::new(&candidate_bytes, 1)?;
    let mut journal = Vec::with_capacity(9 * 32);
    journal.extend(Sha256::digest(domain));
    journal.extend(word(&round.chain_id.to_be_bytes()));
    journal.extend(word(&registry));
    journal.extend(word(&round.round_id.to_be_bytes()));
    journal.extend(incumbent.id());
    journal.extend(candidate.id());
    journal.extend(seed);
    journal.extend(word(&[captures(&incumbent, seed, trial)?]));
    journal.extend(word(&[captures(&candidate, seed, trial)?]));
    Ok(journal)
}

pub fn train(seed: &str) -> Result<(String, String, u8, u8), Error> {
    let seed = decode_fixed::<32>(seed)?;
    let incumbent = FlatCircuit::new(INCUMBENT, 1)?;
    let vertical = FlatCircuit::new(VERTICAL_FIRST, 1)?;
    let incumbent_score = captures(&incumbent, seed, capture_trial)?;
    let candidate_score = captures(&vertical, seed, capture_trial)?;
    if candidate_score <= incumbent_score {
        return Err(Error("no improvement on this training sample".into()));
    }
    Ok((
        hex::encode(INCUMBENT),
        hex::encode(VERTICAL_FIRST),
        incumbent_score,
        candidate_score,
    ))
}

pub fn train_with_replay(
    training_seed: &str,
    holdout_seed: &str,
    replay: &str,
) -> Result<serde_json::Value, Error> {
    let training_seed = decode_fixed::<32>(training_seed)?;
    let holdout_seed = decode_fixed::<32>(holdout_seed)?;
    if training_seed == holdout_seed {
        return Err(Error("training and holdout need different seeds".into()));
    }
    let checkpoints = rewind_checkpoints(replay)?;
    let incumbent = FlatCircuit::new(INCUMBENT, 1)?;
    let vertical = FlatCircuit::new(VERTICAL_FIRST, 1)?;
    let mut ordinary = [0u8; 2];
    let mut branched = [0u8; 2];
    for (policy, circuit) in [&incumbent, &vertical].into_iter().enumerate() {
        for index in 0..TRIALS {
            let random = random_trial(training_seed, index);
            let captured = capture_trial(circuit, random)?;
            ordinary[policy] += u8::from(captured);
            let alternative = if index < TRIALS / 2 {
                captured
            } else {
                let checkpoint = checkpoints[usize::from(index - TRIALS / 2) % checkpoints.len()];
                branch_trial(circuit, checkpoint, random)?
            };
            branched[policy] += u8::from(alternative);
        }
    }
    let chosen = [ordinary, branched].map(|scores| usize::from(scores[1] > scores[0]));
    let held_out = [
        captures(&incumbent, holdout_seed, capture_trial)?,
        captures(&vertical, holdout_seed, capture_trial)?,
    ];
    let codes = [hex::encode(INCUMBENT), hex::encode(VERTICAL_FIRST)];
    Ok(serde_json::json!({
        "trials_per_policy": TRIALS,
        "ordinary": { "scores": ordinary, "policy": codes[chosen[0]], "holdout_captures": held_out[chosen[0]] },
        "with_rewind": { "scores": branched, "policy": codes[chosen[1]], "holdout_captures": held_out[chosen[1]] },
        "incumbent_holdout_captures": held_out[0],
        "rewind_checkpoints": checkpoints.len(),
    }))
}

#[cfg(not(any(target_os = "zkvm", target_arch = "wasm32")))]
pub fn train_arcade(
    training_seed: &str,
    holdout_seed: &str,
    replay: &str,
) -> Result<serde_json::Value, Error> {
    use crate::{
        arcade,
        tapeout::builtin_policies::{ALWAYS_HORIZONTAL, IDENTITY},
    };

    let training_seed = decode_fixed::<32>(training_seed)?;
    let holdout_seed = decode_fixed::<32>(holdout_seed)?;
    if training_seed == holdout_seed {
        return Err(Error("training and holdout need different seeds".into()));
    }
    let (incumbent, checkpoints) = arcade::rewind_checkpoints(replay)?;
    let incumbent = decode_netlist(&incumbent)?;
    let policies = [
        incumbent.as_slice(),
        INCUMBENT,
        VERTICAL_FIRST,
        ALWAYS_HORIZONTAL,
        IDENTITY,
    ];
    let mut scores = Vec::new();
    for code in policies {
        let circuit = FlatCircuit::new(code, 1)?;
        let mut ordinary = 0;
        let mut branched = 0;
        for index in 0..TRIALS {
            let random = random_trial(training_seed, index);
            let captured = arcade::capture_trial(&circuit, random)?;
            ordinary += u8::from(captured);
            let alternative = if index < TRIALS / 2 {
                captured
            } else {
                let checkpoint = checkpoints[usize::from(index - TRIALS / 2) % checkpoints.len()];
                arcade::branch_trial(&circuit, checkpoint, random)?
            };
            branched += u8::from(alternative);
        }
        scores.push((ordinary, branched));
    }
    let winner = |score: fn(&(u8, u8)) -> u8| {
        scores
            .iter()
            .enumerate()
            .max_by_key(|(index, result)| (score(result), std::cmp::Reverse(*index)))
            .map(|(index, _)| index)
            .expect("the incumbent is a candidate")
    };
    let ordinary = winner(|result| result.0);
    let branched = winner(|result| result.1);
    let held_out = |index: usize| {
        captures(
            &FlatCircuit::new(policies[index], 1)?,
            holdout_seed,
            arcade::capture_trial,
        )
    };
    Ok(serde_json::json!({
        "trials_per_policy": TRIALS,
        "policies": policies.map(hex::encode),
        "ordinary": { "scores": scores.iter().map(|result| result.0).collect::<Vec<_>>(), "policy": hex::encode(policies[ordinary]), "holdout_captures": held_out(ordinary)? },
        "with_rewind": { "scores": scores.iter().map(|result| result.1).collect::<Vec<_>>(), "policy": hex::encode(policies[branched]), "holdout_captures": held_out(branched)? },
        "incumbent_holdout_captures": held_out(0)?,
        "rewind_checkpoints": checkpoints.len(),
    }))
}

fn captures(
    circuit: &FlatCircuit<'_>,
    seed: [u8; 32],
    trial: fn(&FlatCircuit<'_>, [u8; 32]) -> Result<bool, Error>,
) -> Result<u8, Error> {
    let mut score = 0;
    for index in 0..TRIALS {
        score += u8::from(trial(circuit, random_trial(seed, index))?);
    }
    Ok(score)
}

fn random_trial(seed: [u8; 32], index: u8) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(seed);
    hash.update([index]);
    hash.finalize().into()
}
