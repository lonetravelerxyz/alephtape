use std::{fs, process::Command};

use darwin_core::evaluate_folded_tap10;
use serde::Deserialize;
use serde_json::{json, Value};

type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

pub fn usage(name: &str) -> String {
    format!(
        "{name} genesis eval <folded.json> <0xINPUT>\n       \
         {name} genesis circuits <prover-url>\n       \
         {name} genesis prove <prover-url> <circuit-or-key> <0xINPUT>"
    )
}

pub fn run(name: &str, args: &[String]) -> CliResult<()> {
    let result = match args {
        [] => return Err(format!("usage: {}", usage(name)).into()),
        [flag] if matches!(flag.as_str(), "-h" | "--help") => {
            println!("usage: {}", usage(name));
            return Ok(());
        }
        [verb, path, input] if verb == "eval" => {
            let artifact: FoldedCircuit = serde_json::from_reader(fs::File::open(path)?)?;
            json!({ "x": input, "y": artifact.evaluate(input)? })
        }
        [verb, url] if verb == "circuits" => {
            let response = request(url, "circuits", None)?;
            if !response.is_array() {
                return Err("Expected a circuit list from the Genesis prover".into());
            }
            response
        }
        [verb, url, circuit, input] if verb == "prove" => {
            // The prover determines the appropriate input width for the selected circuit.
            let input = format!("0x{}", hex::encode(packed_input(input)?));
            let body = json!({ "circuit": circuit, "x": input });
            let response = request(url, "prove", Some(&body))?;
            let words = response["proof"].as_array();
            let valid = response["system"] == "groth16"
                && response["x"] == input
                && response["y"]
                    .as_str()
                    .is_some_and(|y| packed_input(y).is_ok())
                && words.is_some_and(|proof| {
                    proof.len() == 24
                        && proof.iter().all(|word| {
                            word.as_str()
                                .is_some_and(|x| packed_input(x).is_ok_and(|w| w.len() == 32))
                        })
                });
            if !valid {
                return Err("Unexpected Genesis Groth16 proof response".into());
            }
            response
        }
        _ => return Err(format!("usage: {}", usage(name)).into()),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

#[derive(Deserialize)]
struct FoldedCircuit {
    n_in: usize,
    n_out: usize,
    netlist: String,
}

impl FoldedCircuit {
    fn evaluate(&self, input: &str) -> CliResult<String> {
        let input = packed_input(input)?;
        if input.len() != self.n_in.div_ceil(8) {
            return Err(format!("Expected {} packed input bytes", self.n_in.div_ceil(8)).into());
        }
        let remaining = self.n_in % 8;
        if remaining != 0 && input[input.len() - 1] >> remaining != 0 {
            return Err("Unused input bits must be zero".into());
        }
        let code = hex::decode(self.netlist.strip_prefix("0x").unwrap_or(&self.netlist))?;
        let input_bits: Vec<_> = (0..self.n_in)
            .map(|bit| input[bit / 8] & (1 << (bit % 8)) != 0)
            .collect();
        let output_bits =
            evaluate_folded_tap10(&code, &input_bits, self.n_out).map_err(|error| error.0)?;
        let mut output = vec![0; self.n_out.div_ceil(8)];
        for (bit, signal) in output_bits.into_iter().enumerate() {
            output[bit / 8] |= u8::from(signal) << (bit % 8);
        }
        Ok(format!("0x{}", hex::encode(output)))
    }
}

fn packed_input(input: &str) -> CliResult<Vec<u8>> {
    let hex = input
        .strip_prefix("0x")
        .ok_or("Expected 0x-prefixed input bytes")?;
    Ok(hex::decode(hex)?)
}

fn request(base: &str, endpoint: &str, body: Option<&Value>) -> CliResult<Value> {
    let base = base.trim_end_matches('/');
    if !(base.starts_with("https://") || base.starts_with("http://")) || base.contains(['?', '#']) {
        return Err("Use an HTTP(S) base URL for the Genesis prover".into());
    }

    let mut curl = Command::new("curl");
    curl.args([
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--globoff",
        "--proto",
        "=http,https",
        "--connect-timeout",
        "10",
        "--max-time",
        "300",
        "--max-filesize",
        "1048576",
    ]);
    if let Some(body) = body {
        curl.args([
            "--header",
            "Content-Type: application/json",
            "--data-binary",
        ])
        .arg(body.to_string());
    }
    let output = curl.arg("--").arg(format!("{base}/{endpoint}")).output()?;
    if !output.status.success() {
        return Err(format!(
            "Genesis prover request failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[cfg(test)]
mod tests {
    use super::FoldedCircuit;

    #[test]
    fn evaluates_multiple_little_endian_outputs() {
        // The first gate is NAND(input0, input1), and the second is NOT(input0).
        let circuit = FoldedCircuit {
            n_in: 2,
            n_out: 2,
            netlist: "0000000200000300000002000002".into(),
        };
        assert_eq!(circuit.evaluate("0x01").unwrap(), "0x01");
        assert_eq!(circuit.evaluate("0x02").unwrap(), "0x03");
        assert!(circuit.evaluate("0x04").is_err());
        assert!(circuit.evaluate("0x0100").is_err());
    }

    #[test]
    fn rejects_non_nand_and_forward_reference() {
        let mut circuit = FoldedCircuit {
            n_in: 1,
            n_out: 1,
            netlist: "01000002000002".into(),
        };
        assert!(circuit.evaluate("0x01").is_err());
        circuit.netlist = "00000003000003".into();
        assert!(circuit.evaluate("0x01").is_err());
    }

    #[test]
    fn evaluates_genesis_widths_beyond_the_score_probe_limits() {
        // Read pin 258 (input bit 256), across both the packed-input and pin byte boundaries.
        let circuit = FoldedCircuit {
            n_in: 257,
            n_out: 9,
            netlist: "00000102000102".repeat(130),
        };
        assert_eq!(
            circuit
                .evaluate(&format!("0x{}00", "00".repeat(32)))
                .unwrap(),
            "0xff01"
        );
        assert_eq!(
            circuit
                .evaluate(&format!("0x{}01", "00".repeat(32)))
                .unwrap(),
            "0x0000"
        );
    }
}
