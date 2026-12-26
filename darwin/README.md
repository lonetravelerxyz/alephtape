# Darwin developer guide

Use the AlephTape CLI to replay Tapeman runs, including current v8 score replays, and compare circuit candidates. The RISC Zero walkthrough below verifies a separate, synthetic Tapeman Evolution round against a specific guest program and input.

Run the commands below from the public repository's `darwin` directory.

## Build and run the CLI

Use Rust 1.88 or newer and Node.js 22 or newer for the workflow scripts. The release binaries use Rust 1.100.0.

```sh
cargo test --locked
cargo build --locked --release --bin alephtape
./target/release/alephtape --version
./target/release/alephtape genesis --help
./target/release/alephtape arcade tests/fixtures/arcade-escape.json
```

The [AlephTape tools page](https://alephtape.xyz/more/tools/?lang=en) also provides an installer, checksums, and the supported macOS and Linux downloads. The [Tapeman training guide](https://alephtape.xyz/more/tapeman-training/?lang=en) shows how to evaluate a candidate with current player replays.

## Reproduce a circuit upgrade offline

```sh
DARWIN_BIN="$PWD/target/release/alephtape" node distribution/circuit-workflow.mjs demo
```

In this fixed Ghost circuit sample, the candidate scores 7 captures and the incumbent scores 6 across 16 starts. The script prints a directory with the commission, proposal, independently recomputed review, and local before and after decisions. Repeat the roles independently with the [portable walkthrough](docs/developers/circuit-workflow-portable.md).

## Verify a Tapeman Evolution delivery

On a [supported RISC Zero host](https://dev.risczero.com/api/3.0/zkvm/install), use `rzup 0.6.0` to install the pinned guest toolchain and prover. Set `RISC0_SERVER_PATH` to the installed `r0vm` executable. Build the verifier locally from the locked dependencies.

```sh
rzup install rust 1.97.0
rzup install r0vm 3.1.0
RISC0_BUILD_LOCKED=1 cargo build --locked --release --manifest-path zkvm/Cargo.toml
```

The synthetic [Tapeman Evolution round](tests/fixtures/pac-local-round.json) uses local chain ID 31337 and a placeholder registry. Create a composite receipt and verify it against the same round and build. The Guest Image ID can depend on the toolchain and build path. The verifier uses the historical sample identifier `pac-evolution` in its command line.

```sh
work=$(mktemp -d)
probe="$PWD/zkvm/target/release/darwin-zkvm-probe"
round="$PWD/tests/fixtures/pac-local-round.json"
RISC0_DEV_MODE=0 RISC0_PROVER=ipc "$probe" prove pac-evolution "$round" "$work/pac.receipt"
RISC0_DEV_MODE=0 "$probe" verify pac-evolution "$round" "$work/pac.receipt" > "$work/verification.txt"
cat "$work/verification.txt"
image=$(awk '/^image ID: / { print $3 }' "$work/verification.txt")
jq --arg imageId "0x$image" '. + {imageId: $imageId}' tests/fixtures/pac-local-commission.json > "$work/commission.json"
node settlement/a2a-delivery.mjs "$work/commission.json" "$round" "$work/pac.receipt" "$probe" > "$work/delivery.json"
jq '.evidence.result' "$work/delivery.json"
```

The synthetic sample should print scores of 30416 and 32507. The example uses jq to fill the local Guest Image ID.

For a delivery, give the packer the exact bytes of the commission agreed before review, the round input, the receipt, and a trusted verifier for its Guest Image ID. The four Skills are in the repository root's [skills](../skills) directory. Follow their command examples from `darwin`.

```sh
node settlement/a2a-delivery.mjs commission.json round-input.json proof.receipt "$probe"
```

The packer checks the chain, registry, round, circuits, seed, Guest Image ID, and score improvement bound by the receipt. Its order reference is delivery metadata. For an on-chain upgrade, compare the verified fields with the registry and the transaction receipt. Historic testnet receipts can require a different Guest Image ID. The offline Ghost and Tapeman Evolution examples use separate evaluators and statements.

## Quick tests

```sh
cargo test --locked
node --test distribution/test/circuit-workflow.test.mjs settlement/test/a2a-delivery.test.mjs
```

The Node tests cover candidate and delivery packaging. The local RISC Zero walkthrough above checks the cryptographic receipt independently.

## License

AlephTape’s Darwin developer tools are available under the [MITNC-1.0](../LICENSE). The v0.1.0 CLI retains its original MIT license and includes [third-party license notices](https://github.com/lonetravelerxyz/alephtape/releases/download/v0.1.0/THIRD_PARTY_NOTICES.txt).
