//! Seeded races for historical replay.

use std::cmp::Ordering;

use serde::Serialize;

use super::super::{frame_at, pellet_cells, FlatCircuit, Frame};
use super::simulation::{opening, simulate, Outcome};
use crate::{replay::INCUMBENT, Error};

#[derive(Serialize)]
pub struct Race {
    pub seed: u32,
    pub left: Outcome,
    pub right: Outcome,
    pub winner: i8,
    pub left_frames: Vec<Frame>,
    pub right_frames: Vec<Frame>,
}

pub fn race(seed: u32, left: u8, right: u8) -> Result<Race, Error> {
    let pellets = pellet_cells();
    let ghost = FlatCircuit::new(INCUMBENT, 1)?;
    let start = opening(seed, &pellets);
    let run = |table| -> Result<_, Error> {
        let trace = simulate(start, seed, table, &ghost, &pellets)?;
        let outcome = Outcome::of(*trace.last().expect("there is an opening"), &pellets);
        Ok((
            outcome,
            trace
                .into_iter()
                .map(|state| frame_at(state, &pellets, state.tick))
                .collect(),
        ))
    };
    let (left, left_frames) = run(left)?;
    let (right, right_frames) = run(right)?;
    let winner = ordering(left.against(&right));
    Ok(Race {
        seed,
        left,
        right,
        winner,
        left_frames,
        right_frames,
    })
}

fn ordering(value: Ordering) -> i8 {
    match value {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}
