use sha2::{Digest, Sha256};
use std::borrow::Cow;

use crate::Error;

const NAND_BYTES: usize = 7;
const MAX_GATES: usize = 128;
type Nand = [u8; NAND_BYTES];

pub(crate) mod codec {
    use super::{Error, MAX_GATES, NAND_BYTES};

    pub(crate) fn decode_fixed<const N: usize>(value: &str) -> Result<[u8; N], hex::FromHexError> {
        let mut bytes = [0; N];
        hex::decode_to_slice(value.strip_prefix("0x").unwrap_or(value), &mut bytes)?;
        Ok(bytes)
    }

    pub(crate) fn decode_netlist(value: &str) -> Result<Vec<u8>, Error> {
        if value.len() > MAX_GATES * NAND_BYTES * 2 {
            return Err(Error("netlist exceeds 128 TAP-10 gates".into()));
        }
        hex::decode(value).map_err(|_| Error("invalid netlist hexadecimal encoding".into()))
    }

    pub(crate) fn word(bytes: &[u8]) -> [u8; 32] {
        let mut word = [0; 32];
        word[32 - bytes.len()..].copy_from_slice(bytes);
        word
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "zkvm")))]
pub(crate) mod builtin_policies {
    pub(crate) const ALWAYS_HORIZONTAL: &[u8] = &[0, 0, 0, 1, 0, 0, 1];
    pub(crate) const IDENTITY: &[u8] = &[0, 0, 0, 2, 0, 0, 2, 0, 0, 0, 3, 0, 0, 3];
}

pub(crate) struct FlatCircuit<'a> {
    code: Cow<'a, [u8]>,
    inputs: u8,
    outputs: u8,
}

impl<'a> FlatCircuit<'a> {
    pub(crate) fn new(code: &'a [u8], inputs: u8) -> Result<Self, Error> {
        Self::with_outputs(code, inputs, 1)
    }

    pub(crate) fn with_outputs(code: &'a [u8], inputs: u8, outputs: u8) -> Result<Self, Error> {
        let (gates, trailing) = code.as_chunks::<NAND_BYTES>();
        if gates.is_empty() || !trailing.is_empty() || gates.len() > MAX_GATES {
            return Err(Error("expected 1 to 128 complete TAP-10 NAND gates".into()));
        }
        if outputs == 0 || usize::from(outputs) > gates.len() {
            return Err(Error("TAP-10 needs one final gate per output".into()));
        }
        validate_gates(gates, usize::from(inputs)).map_err(|(_, reason)| Error(reason.into()))?;
        Ok(Self {
            code: Cow::Borrowed(code),
            inputs,
            outputs,
        })
    }

    pub(crate) fn into_owned(self) -> FlatCircuit<'static> {
        FlatCircuit {
            code: Cow::Owned(self.code.into_owned()),
            inputs: self.inputs,
            outputs: self.outputs,
        }
    }

    pub(crate) fn id(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"darwin/tap10/flat-probe/v1\0");
        hash.update([self.inputs, self.outputs]);
        hash.update(&self.code);
        hash.finalize().into()
    }

    pub(crate) fn evaluate(&self, inputs: &[bool]) -> Result<bool, Error> {
        let mut result = [false];
        self.evaluate_into(inputs, &mut result)?;
        Ok(result[0])
    }

    pub(crate) fn evaluate_into(&self, inputs: &[bool], outputs: &mut [bool]) -> Result<(), Error> {
        if inputs.len() != usize::from(self.inputs) {
            return Err(Error("circuit input width does not match".into()));
        }
        if outputs.len() != usize::from(self.outputs) {
            return Err(Error("circuit output width does not match".into()));
        }
        let mut signals = [false; 2 + u8::MAX as usize + MAX_GATES];
        let (gates, _) = self.code.as_chunks::<NAND_BYTES>();
        execute_gates(gates, inputs, outputs, &mut signals);
        Ok(())
    }
}

/// Evaluate a folded Genesis netlist. Inputs are in pin order, and outputs are
/// the final gate signals in the order they appear in the netlist.
#[cfg(not(any(target_arch = "wasm32", target_os = "zkvm")))]
pub fn evaluate_folded_tap10(
    code: &[u8],
    inputs: &[bool],
    output_width: usize,
) -> Result<Vec<bool>, Error> {
    let (gates, trailing) = code.as_chunks::<NAND_BYTES>();
    if !trailing.is_empty() || output_width == 0 || output_width > gates.len() {
        return Err(Error(
            "Expected complete folded TAP-10 NAND records and the final output gates".into(),
        ));
    }
    let signal_count = inputs
        .len()
        .checked_add(gates.len())
        .and_then(|count| count.checked_add(2))
        .ok_or_else(|| Error("Folded TAP-10 signal count is too large".into()))?;
    validate_gates(gates, inputs.len())
        .map_err(|(index, _)| Error(format!("Invalid folded TAP-10 NAND record {index}")))?;
    let mut signals = vec![false; signal_count];
    let mut outputs = vec![false; output_width];
    execute_gates(gates, inputs, &mut outputs, &mut signals);
    Ok(outputs)
}

fn validate_gates(gates: &[Nand], input_width: usize) -> Result<(), (usize, &'static str)> {
    for (index, gate) in gates.iter().enumerate() {
        if gate[0] != 0 {
            return Err((index, "probe supports only TAP-10 NAND gates"));
        }
        let signal_count = 2 + input_width + index;
        if pin(&gate[1..4]) >= signal_count || pin(&gate[4..7]) >= signal_count {
            return Err((index, "NAND refers to a signal that does not exist yet"));
        }
    }
    Ok(())
}

fn execute_gates(gates: &[Nand], inputs: &[bool], outputs: &mut [bool], signals: &mut [bool]) {
    signals[1] = true;
    let gate_offset = 2 + inputs.len();
    signals[2..gate_offset].copy_from_slice(inputs);
    for (index, gate) in gates.iter().enumerate() {
        signals[gate_offset + index] = !(signals[pin(&gate[1..4])] && signals[pin(&gate[4..7])]);
    }
    let end = gate_offset + gates.len();
    outputs.copy_from_slice(&signals[end - outputs.len()..end]);
}

fn pin(bytes: &[u8]) -> usize {
    u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]) as usize
}
