//! Pac policy encoding, historical races, and evolution proof evaluation.

mod competition;
pub mod proof;
mod simulation;

use super::{pellet_cells, FlatCircuit, Status};
use crate::{replay::INCUMBENT, Error};
use serde::Serialize;

pub use competition::{race, Race};
pub use simulation::Outcome;
use simulation::{opening, outcome};

const INPUTS: u8 = 3;

#[derive(Serialize)]
pub struct Policy {
    pub table: u8,
    pub id: String,
    pub netlist: String,
}

pub fn policy(table: u8) -> Result<Policy, Error> {
    let bytes = netlist(table);
    Ok(Policy {
        table,
        id: hex::encode(FlatCircuit::new(&bytes, INPUTS)?.id()),
        netlist: hex::encode(bytes),
    })
}

fn netlist(table: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut nand = |left: u8, right: u8| {
        let output = 2 + INPUTS + (bytes.len() / 7) as u8;
        bytes.extend([0, 0, 0, left, 0, 0, right]);
        output
    };
    if table == 0 || table == u8::MAX {
        let signal = u8::from(table == 0);
        nand(signal, signal);
        return bytes;
    }
    let negative = [nand(2, 2), nand(3, 3), nand(4, 4)];
    let mut term_complements = 1;
    for row in (0..8).filter(|row| table & (1 << row) != 0) {
        let [a, b, c] = std::array::from_fn(|bit| {
            if row & (1 << bit) == 0 {
                negative[bit]
            } else {
                bit as u8 + 2
            }
        });
        let not_ab = nand(a, b);
        let ab = nand(not_ab, not_ab);
        let not_term = nand(ab, c);
        let either_term = nand(term_complements, not_term);
        term_complements = nand(either_term, either_term);
    }
    nand(term_complements, term_complements);
    bytes
}

pub fn table_from_netlist(bytes: &[u8]) -> Result<u8, Error> {
    let circuit = FlatCircuit::new(bytes, INPUTS)?;
    let mut table = 0;
    for row in 0..8 {
        let inputs = std::array::from_fn::<_, 3, _>(|bit| row & (1 << bit) != 0);
        table |= u8::from(circuit.evaluate(&inputs)?) << row;
    }
    if netlist(table) != bytes {
        return Err(Error("noncanonical Pac circuit".into()));
    }
    Ok(table)
}
