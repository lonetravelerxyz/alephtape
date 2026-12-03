#![no_main]

use darwin_core::probe::public_output;
use risc0_zkvm::guest::env;

risc0_zkvm::guest::entry!(main);

fn main() {
    let sample = env::read();
    let input: String = env::read();
    let bytes = public_output(sample, &input).expect("invalid Darwin sample");
    env::commit_slice(&bytes);
}
