//! Shared deterministic logic for Darwin's opening acceptance samples.

pub mod arcade;

pub mod evolution;

pub mod probe;
pub mod replay;
mod tapeout;
#[cfg(not(any(target_arch = "wasm32", target_os = "zkvm")))]
pub use tapeout::evaluate_folded_tap10;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod wasm;

#[derive(Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub mod score_attack;
