//! Opening experiment: compare two two-input TAP-10 circuits against XOR.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{tapeout::FlatCircuit, Error};

const CIRCUIT_HEX_LIMIT: usize = 128 * 7 * 2;
const JOURNAL_DOMAIN: &[u8; 8] = b"DARWIN01";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    seed: String,
    incumbent: String,
    candidate: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Comparison {
    pub seed: [u8; 32],
    pub incumbent_id: [u8; 32],
    pub candidate_id: [u8; 32],
    pub incumbent_score: u8,
    pub candidate_score: u8,
}

impl Comparison {
    pub fn journal(&self) -> [u8; 106] {
        let mut journal = [0; 106];
        journal[..8].copy_from_slice(JOURNAL_DOMAIN);
        journal[8..40].copy_from_slice(&self.seed);
        journal[40..72].copy_from_slice(&self.incumbent_id);
        journal[72..104].copy_from_slice(&self.candidate_id);
        journal[104] = self.incumbent_score;
        journal[105] = self.candidate_score;
        journal
    }
}

pub fn run(input: &str) -> Result<Comparison, Error> {
    if input.len() > 8192 {
        return Err(Error("comparison input exceeds 8 KiB".into()));
    }
    let input: Input = serde_json::from_str(input).map_err(|error| Error(error.to_string()))?;
    let mut seed = [0; 32];
    hex::decode_to_slice(&input.seed, &mut seed)
        .map_err(|_| Error("expected a 32-byte seed".into()))?;
    let incumbent_bytes = decode_circuit(&input.incumbent)?;
    let candidate_bytes = decode_circuit(&input.candidate)?;
    let incumbent = FlatCircuit::new(&incumbent_bytes, 2)?;
    let candidate = FlatCircuit::new(&candidate_bytes, 2)?;

    let offset = Sha256::digest(seed)[0] & 3;
    let mut incumbent_score = 0;
    let mut candidate_score = 0;
    for case in 0..4 {
        let sample = (offset + case) & 3;
        let a = sample & 1 != 0;
        let b = sample & 2 != 0;
        let expected = a ^ b;
        incumbent_score += u8::from(incumbent.evaluate(&[a, b])? == expected);
        candidate_score += u8::from(candidate.evaluate(&[a, b])? == expected);
    }
    Ok(Comparison {
        seed,
        incumbent_id: incumbent.id(),
        candidate_id: candidate.id(),
        incumbent_score,
        candidate_score,
    })
}

fn decode_circuit(value: &str) -> Result<Vec<u8>, Error> {
    if value.len() > CIRCUIT_HEX_LIMIT {
        return Err(Error("TAP-10 stream exceeds 128 NAND gates".into()));
    }
    hex::decode(value).map_err(|_| Error("invalid TAP-10 stream hex".into()))
}

/// Both native and zkVM execution produce the same public bytes.
#[derive(Deserialize, Serialize, Clone, Copy)]
pub enum Sample {
    Compare,
    Replay,
    Evolution,
    Arcade,
    ArcadeEvolution,
    PacEvolution,
}

pub fn public_output(sample: Sample, input: &str) -> Result<Vec<u8>, Error> {
    match sample {
        Sample::Evolution => crate::evolution::evaluate(input),
        Sample::ArcadeEvolution => crate::evolution::evaluate_arcade(input),
        Sample::PacEvolution => crate::arcade::league::proof::evolution(input),
        Sample::Compare => Ok(run(input)?.journal().to_vec()),
        Sample::Arcade => {
            let result = crate::arcade::Session::from_json(input)?.summary()?;
            let mut output = b"REPLAY02".to_vec();
            serde_json::to_writer(&mut output, &result)
                .map_err(|error| Error(error.to_string()))?;
            Ok(output)
        }
        Sample::Replay => {
            let result = crate::replay::run(input)?;
            let mut output = b"REPLAY01".to_vec();
            serde_json::to_writer(&mut output, &result)
                .map_err(|error| Error(error.to_string()))?;
            Ok(output)
        }
    }
}
