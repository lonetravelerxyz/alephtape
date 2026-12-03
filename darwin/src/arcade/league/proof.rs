//! Public journal for Pac policy evaluation.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{
    opening, outcome, pellet_cells, policy, table_from_netlist, FlatCircuit, Status, INCUMBENT,
};
use crate::{
    tapeout::codec::{decode_fixed, word},
    Error,
};
// Preserve the deployed journal domain and evaluation seed prefix byte for byte.
pub const EVOLUTION_DOMAIN: &[u8] = b"darwin/\x69\x6e\x66\x69\x70\x61\x63-pac-evolution/v1";
const EVALUATION_TRIALS: u16 = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvolutionRound {
    chain_id: u64,
    registry: String,
    round_id: u64,
    incumbent: String,
    candidate: String,
    seed: String,
}

pub fn evolution(input: &str) -> Result<Vec<u8>, Error> {
    if input.len() > 8192 {
        return Err(Error("evolution input exceeds 8 KiB".into()));
    }
    let input: EvolutionRound = from_json(input)?;
    let registry = decode::<20>(&input.registry)?;
    let seed = decode::<32>(&input.seed)?;
    if input.round_id == 0 || input.chain_id == 0 || seed == [0; 32] || registry == [0; 20] {
        return Err(Error(
            "expected a registered round and a recorded seed".into(),
        ));
    }
    let circuit = |bytes: &str| -> Result<_, Error> {
        let bytes = hex::decode(bytes).map_err(|_| Error("invalid TAP-10 stream hex".into()))?;
        let table = table_from_netlist(&bytes)?;
        let id = decode::<32>(&policy(table)?.id)?;
        Ok((table, id))
    };
    let (incumbent, incumbent_id) = circuit(&input.incumbent)?;
    let (candidate, candidate_id) = circuit(&input.candidate)?;
    if incumbent == candidate {
        return Err(Error("candidate must differ from the public Pac".into()));
    }
    let pellets = pellet_cells();
    let ghost = FlatCircuit::new(INCUMBENT, 1)?;
    let mut totals = [0u64; 2];
    let clear_weight = EVALUATION_TRIALS as u64 * pellets.len() as u64 + 1;
    for index in 0..EVALUATION_TRIALS {
        let value = Sha256::new()
            .chain_update(EVOLUTION_DOMAIN)
            .chain_update(seed)
            .chain_update(index.to_be_bytes())
            .finalize();
        let opening_seed = u32::from_be_bytes(value[..4].try_into().expect("u32 is four bytes"));
        let start = opening(opening_seed, &pellets);
        for (total, table) in totals.iter_mut().zip([incumbent, candidate]) {
            let result = outcome(start, opening_seed, table, &ghost, &pellets)?;
            *total += u64::from(result.score)
                + u64::from(result.status == Status::Cleared) * clear_weight;
        }
    }
    let mut journal = Vec::with_capacity(9 * 32);
    journal.extend(Sha256::digest(EVOLUTION_DOMAIN));
    journal.extend(word(&input.chain_id.to_be_bytes()));
    journal.extend(word(&registry));
    journal.extend(word(&input.round_id.to_be_bytes()));
    journal.extend(incumbent_id);
    journal.extend(candidate_id);
    journal.extend(seed);
    journal.extend(word(&totals[0].to_be_bytes()));
    journal.extend(word(&totals[1].to_be_bytes()));
    Ok(journal)
}

fn from_json<'a, T: Deserialize<'a>>(input: &'a str) -> Result<T, Error> {
    serde_json::from_str(input).map_err(|error| Error(error.to_string()))
}

fn decode<const N: usize>(hex: &str) -> Result<[u8; N], Error> {
    decode_fixed(hex).map_err(|_| Error(format!("expected {N} bytes of hex")))
}
