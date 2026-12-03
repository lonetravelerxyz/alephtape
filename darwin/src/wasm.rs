use wasm_bindgen::prelude::*;

use crate::arcade::{self, league, Direction, Session};
use crate::score_attack;

#[wasm_bindgen]
pub fn replay_json(input: &str) -> Result<String, JsError> {
    let result = crate::replay::run(input)?;
    Ok(serde_json::to_string(&result)?)
}

#[wasm_bindgen]
pub fn arcade_layout() -> Result<String, JsError> {
    Ok(serde_json::to_string(&arcade::layout())?)
}

#[wasm_bindgen]
pub struct Arcade(Session);

#[wasm_bindgen]
impl Arcade {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, circuit: &str) -> Result<Arcade, JsError> {
        Ok(Self(Session::new(seed, circuit)?))
    }

    pub fn from_replay(input: &str) -> Result<Arcade, JsError> {
        Ok(Self(Session::from_json(input)?))
    }

    pub fn frame(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.frame())?)
    }

    pub fn step(&mut self, direction: Option<u8>) -> Result<String, JsError> {
        let direction = direction.map(Direction::from_index).transpose()?;
        Ok(serde_json::to_string(&self.0.step(direction)?)?)
    }

    pub fn preview(&self, tick: u16) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.preview(tick)?)?)
    }

    pub fn rewind(&mut self, tick: u16) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.rewind(tick)?)?)
    }

    pub fn replay(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(self.0.run())?)
    }

    pub fn summary(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.summary()?)?)
    }
}

#[wasm_bindgen]
pub fn score_attack_layout(version: Option<u8>) -> Result<String, JsError> {
    let layout = match version {
        Some(version) => score_attack::layout_for(version)?,
        None => score_attack::layout(),
    };
    Ok(serde_json::to_string(&layout)?)
}

#[wasm_bindgen]
pub fn score_attack_metadata() -> Result<String, JsError> {
    Ok(serde_json::to_string(&score_attack::metadata::describe()?)?)
}

#[wasm_bindgen]
pub fn score_attack_trace(input: &str) -> Result<String, JsError> {
    Ok(serde_json::to_string(&score_attack::trace(input)?)?)
}

#[wasm_bindgen]
pub struct ScoreAttack(score_attack::Session);

#[wasm_bindgen]
impl ScoreAttack {
    #[wasm_bindgen(constructor)]
    pub fn new(circuit: &str, version: Option<u8>) -> Result<ScoreAttack, JsError> {
        match version {
            Some(version) => Ok(Self(score_attack::Session::with_version(circuit, version)?)),
            None => Ok(Self(score_attack::Session::new(circuit)?)),
        }
    }

    pub fn from_replay(input: &str) -> Result<ScoreAttack, JsError> {
        Ok(Self(score_attack::Session::from_json(input)?))
    }

    pub fn frame(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.frame())?)
    }

    pub fn step(&mut self, direction: Option<u8>) -> Result<String, JsError> {
        let direction = direction.map(Direction::from_index).transpose()?;
        Ok(serde_json::to_string(&self.0.step(direction)?)?)
    }

    pub fn preview(&self, tick: u16) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.preview(tick)?)?)
    }

    pub fn preview_branch(&self, tick: u16, branch: usize) -> Result<String, JsError> {
        Ok(serde_json::to_string(
            &self.0.preview_branch(tick, branch)?,
        )?)
    }

    pub fn return_to(&mut self, tick: u16, branch: Option<usize>) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.return_to(tick, branch)?)?)
    }

    pub fn route_trace(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.trace())?)
    }

    pub fn rewind(&mut self, tick: u16) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.rewind(tick)?)?)
    }

    pub fn replay(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(self.0.run())?)
    }

    pub fn summary(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.summary()?)?)
    }
}

#[wasm_bindgen]
pub fn league_race(seed: u32, left: u8, right: u8) -> Result<String, JsError> {
    Ok(serde_json::to_string(&league::race(seed, left, right)?)?)
}
