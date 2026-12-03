use super::{
    coop, rules_for, Session, CURRENT_RULES, INITIAL_POLICY, JSON_LIMIT, MAX_EVENTS, MAX_TICKS, V4,
    V6, V7, V8,
};
use crate::{tapeout::FlatCircuit, Error};
use serde::Serialize;

#[derive(Serialize)]
pub struct Metadata {
    schema: u8,
    current_version: u8,
    replay_versions: Vec<u8>,
    branch_version: u8,
    return_version: u8,
    cooperative_version: u8,
    max_ticks: u16,
    max_events: usize,
    max_replay_bytes: usize,
    rules: Vec<RuleMetadata>,
    first_ranked_circuit: CircuitMetadata,
    first_cooperative_circuit: CircuitMetadata,
    decision_proof: DecisionProof,
}

#[derive(Serialize)]
struct RuleMetadata {
    version: u8,
    map: &'static str,
    default_circuit: CircuitMetadata,
}

#[derive(Serialize)]
struct CircuitMetadata {
    circuit: String,
    circuit_id: String,
}

#[derive(Serialize)]
struct DecisionProof {
    replay_versions: [u8; 4],
    map: &'static str,
}

pub fn decision_circuit_id() -> Result<String, Error> {
    Ok(hex::encode(FlatCircuit::new(INITIAL_POLICY, 1)?.id()))
}

pub fn describe() -> Result<Metadata, Error> {
    // Include every accepted replay version, even when the active version is rolled back.
    let rules = (u8::MIN..=u8::MAX)
        .rev()
        .filter_map(|version| rules_for(version).ok())
        .map(|rules| {
            let game = Session::with_rules("", rules)?;
            Ok(RuleMetadata {
                version: rules.version,
                map: rules.map,
                default_circuit: CircuitMetadata {
                    circuit: game.run.circuit,
                    circuit_id: game.circuit_id,
                },
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let first_cooperative_circuit =
        FlatCircuit::with_outputs(&coop::FIRST_PUBLISHED, coop::INPUTS, coop::OUTPUTS)?;
    Ok(Metadata {
        schema: 1,
        current_version: CURRENT_RULES.version,
        replay_versions: rules.iter().map(|rules| rules.version).collect(),
        branch_version: V6.version,
        return_version: V7.version,
        cooperative_version: V8.version,
        max_ticks: MAX_TICKS,
        max_events: MAX_EVENTS,
        max_replay_bytes: JSON_LIMIT,
        rules,
        first_ranked_circuit: CircuitMetadata {
            circuit: hex::encode(INITIAL_POLICY),
            circuit_id: decision_circuit_id()?,
        },
        first_cooperative_circuit: CircuitMetadata {
            circuit: hex::encode(coop::FIRST_PUBLISHED),
            circuit_id: hex::encode(first_cooperative_circuit.id()),
        },
        // These versions share the published decision circuit's original rules and
        // remain frozen when the active score rules change.
        decision_proof: DecisionProof {
            replay_versions: [4, 5, 6, 7],
            map: V4.map,
        },
    })
}
