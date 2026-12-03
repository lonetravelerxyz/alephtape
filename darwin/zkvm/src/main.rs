use std::{env, fs, io::Read, time::Instant};

use bincode::Options;
use darwin_core::probe::{public_output, Sample};
use risc0_zkvm::{default_executor, default_prover, sha::Digest, ExecutorEnv, ProverOpts, Receipt};
use sha2::{Digest as _, Sha256};

include!(concat!(env!("OUT_DIR"), "/methods.rs"));

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let encoding = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(16 * 1024 * 1024);
    let [command, sample, path, output @ ..] = args.as_slice() else {
        return Err(usage().into());
    };
    let sample = match sample.as_str() {
        "compare" => Sample::Compare,
        "replay" => Sample::Replay,
        "evolution" => Sample::Evolution,
        "arcade" => Sample::Arcade,
        "arcade-evolution" => Sample::ArcadeEvolution,
        "pac-evolution" => Sample::PacEvolution,
        _ => return Err(usage().into()),
    };
    let input = fs::read_to_string(path)?;
    let expected = public_output(sample, &input)?;
    let image_id = DARWIN_PROBE_GUEST_ID.into();
    let elf = DARWIN_PROBE_GUEST_ELF;

    match (command.as_str(), output) {
        ("execute", []) => {
            let session = default_executor().execute(guest_env(sample, &input)?, elf)?;
            if session.journal.bytes != expected {
                return Err("native and guest public outputs differ".into());
            }
            println!("execution verified against native output");
            println!("cycles: {}", session.cycles());
        }
        ("prove" | "prove-groth16", [destination]) => {
            let options = if command == "prove" {
                ProverOpts::composite()
            } else {
                ProverOpts::groth16()
            };
            let start = Instant::now();
            let proof =
                default_prover().prove_with_opts(guest_env(sample, &input)?, elf, &options)?;
            let proving_seconds = start.elapsed().as_secs_f64();
            validate(&proof.receipt, image_id, &expected)?;
            let bytes = encoding.serialize(&proof.receipt)?;
            fs::write(destination, &bytes)?;
            println!("receipt: {} bytes", bytes.len());
            println!("proving: {proving_seconds:.3} s");
        }
        ("verify", [receipt_path]) => {
            let bytes = read_receipt(receipt_path)?;
            let receipt: Receipt = encoding.deserialize(&bytes)?;
            validate(&receipt, image_id, &expected)?;
            if matches!(
                sample,
                Sample::Evolution | Sample::ArcadeEvolution | Sample::PacEvolution
            ) {
                println!("journal: 0x{}", hex::encode(&receipt.journal.bytes));
                if let Ok(proof) = receipt.inner.groth16() {
                    println!(
                        "seal: 0x{}{}",
                        hex::encode(&proof.verifier_parameters.as_bytes()[..4]),
                        hex::encode(&proof.seal)
                    );
                }
            }
        }
        ("compress", [source, destination]) => {
            let composite: Receipt = encoding.deserialize(&read_receipt(source)?)?;
            validate(&composite, image_id, &expected)?;
            let start = Instant::now();
            let proof = default_prover().compress(&ProverOpts::groth16(), &composite)?;
            validate(&proof, image_id, &expected)?;
            fs::write(destination, encoding.serialize(&proof)?)?;
            println!("compression: {:.3} s", start.elapsed().as_secs_f64());
        }
        _ => return Err(usage().into()),
    }
    println!("image ID: {image_id}");
    println!(
        "journal SHA-256: {}",
        hex::encode(Sha256::digest(&expected))
    );
    Ok(())
}

fn read_receipt(path: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("receipt exceeds 16 MiB".into());
    }
    Ok(bytes)
}

fn guest_env(sample: Sample, input: &str) -> anyhow::Result<ExecutorEnv<'static>> {
    ExecutorEnv::builder()
        .write(&sample)?
        .write(&input)?
        .build()
}

fn validate(
    receipt: &Receipt,
    image: Digest,
    expected: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    receipt.verify(image)?;
    if receipt.journal.bytes != expected {
        return Err("verified receipt does not match the expected sample".into());
    }
    println!("cryptographic receipt verified");
    Ok(())
}

fn usage() -> &'static str {
    "usage: darwin-zkvm-probe <execute|prove|prove-groth16|verify|compress> <compare|replay|evolution|arcade|arcade-evolution|pac-evolution> <input.json> [receipt.bin] [compressed.bin]"
}
