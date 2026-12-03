# AlephTape Genesis

**English** | [简体中文](genesis.zh-CN.md) | [AlephTape](../README.md)

Genesis was AlephTape's entry to the TapeOut Genesis Transistor Hackathon. This reference records the applications, proof pipeline, measurements, and X Layer mainnet deployment from the October 2026 release. Gas figures are specific to the listed workloads and environments. [Original release README](https://github.com/lonetravelerxyz/alephtape/blob/d61e937021cdecfef8905219a9326041bcb4b6e3/README.md)

## What it does

TapeOut runs a circuit gate by gate on chain (`eval`), so big circuits do not fit in a block. The Genesis digit-recognition neural net flattens to 161,220 gates. Direct `eval` used **396,410,201 gas** in the mainnet fork measurement, about 1.89 blocks at that block gas limit.

AlephTape turns "circuit C outputs y on input x" into a Groth16 proof. One `verifyEval` checks it on chain and caches the result for any contract to read.

| | gas |
|---|---|
| Direct `eval` of the digit net (mainnet fork) | 396,410,201 |
| AlephTape `verifyEval` (X Layer mainnet, including the initial cache write) | 296,826 |
| Ratio | **about 1/1,335** |

The proof refers to the public TapeOut circuit. This path supports verification of inferences too large for direct evaluation in one block.

## Six games, seven AIs

Each AI was implemented as a TapeOut circuit on ℵ₀. A game contract replays the run, checks proofs of the AI moves, and records the result in one settlement transaction.

| Game | AI | Direct eval per move | One game settled (X Layer mainnet) |
|---|---|---|---|
| Digit recognition | digit net | 396M gas | 296,826 |
| Gomoku (human vs AI) | ℵ-1 | ~351M | 1,303,714 |
| Snake | snake | ~359M | 6,702,505 |
| 2048 | 2048 | ~430M | 18,753,289 |
| Pixel bird | flappy | ~353M | 8,155,199 |
| AI vs AI (Elo) | ℵ-2, ℵ-3, ℵ-1 | ~350M | 3,509,643 |

AI vs AI is open: any registered circuit with the gomoku interface can enter.

**Neuron reuse.** Only the generic neurons burn transistors (7 tape-outs, 8,038 transistors). The 34 layer and top circuits REF them with the weights tied to constants and burn none, so new weights make a new AI.

## Architecture

```mermaid
graph LR
  N[TapeOut netlist<br/>taped out on ℵ₀] --> Z[zk pipeline<br/>REF expansion, circom R1CS]
  Z --> C[Groth16 ceremony<br/>one per circuit]
  C --> V[verifier contract]
  V --> R[AlephRegistry<br/>verifyEval + result cache]
  R --> G[game contracts]
  W[web app] -->|x| P[prover<br/>rapidsnark]
  P -->|y + proof| W
  W -->|one settle tx| G
  K[zkgen] -->|verifier, zkey| R
  U[developer] -->|pays with a Stamp tape-out| K
```

- **`zk/`** expands a netlist and its REF sub-circuits into one flat circuit, compiles it to R1CS (one constraint per NAND), runs the ceremony and exports the verifier.
- **`contracts/`** AlephRegistry binds a processor, circuit ID, and verifier. A passing `verifyEval` caches `y` for `keccak(x)` so callers can reuse the result.
- [`zkgen.py`](../zk/README.md) generates a verifier for supported ℵ₀ circuits locally. Genesis also described a hosted workflow that used a 152-NAND Stamp on ℵ₀ as payment.
- [`zk/ceremony/`](../zk/ceremony/) contains the Genesis ceremony transcripts.
- The hosted prover computes the output and generates a proof. Clients can verify the result against the registered verifier.

## Run it locally

```bash
git submodule update --init
(cd contracts && forge test)
python3 zk/zkgen.py --help
```

Use Foundry v1.7.1 for the gas regressions. The suite includes real Groth16 fixtures. Follow the [zkgen setup guide](../zk/README.md) to generate a verifier.

## Deployment (X Layer mainnet, chain 196)

Processor ℵ₀: AlephTape / ALEPH0, supply 21,000,000 transistors at 0.000066 OKB, set at deployment.

| | Address |
|---|---|
| ℵ₀ processor (factory #287) | [`0xb00E17789f905234F1890C22E6C01015c10d2f54`](https://www.oklink.com/x-layer/address/0xb00E17789f905234F1890C22E6C01015c10d2f54) |
| Transistors | [`0xb6C399a31e976C6d497EC66570238159432D09cD`](https://www.oklink.com/x-layer/address/0xb6C399a31e976C6d497EC66570238159432D09cD) |
| createCPU tx | [`0xb4c12546…62d3`](https://www.oklink.com/x-layer/tx/0xb4c12546fe32aa80f8d7326bfbf6efdd7d1823f55197cac8516f8fa5417e62d3) (2026-10-07) |
| First circuit taped out | [`0xad86bf18…b8c2`](https://www.oklink.com/x-layer/tx/0xad86bf1853c0b2fe7759254c903aad242a9e381077c1e650eb410b6c92edb8c2) (TapeID `1.2.287`) |
| Deployer | [`0x65E9483960015EBDDC9EE37b184211E2802d9bcd`](https://www.oklink.com/x-layer/address/0x65E9483960015EBDDC9EE37b184211E2802d9bcd) |
| AlephRegistry | [`0x5f385e5621a4330BA959a3041159A6dB2AB1ddda`](https://www.oklink.com/x-layer/address/0x5f385e5621a4330BA959a3041159A6dB2AB1ddda) |
| AiJudge | [`0xB955bFb1FE228f3447f3387aa034eB975c034aCE`](https://www.oklink.com/x-layer/address/0xB955bFb1FE228f3447f3387aa034eB975c034aCE) |
| AlephGomoku | [`0xECA8B1eb49d6a8CaA0CaD5B80E81254260ACD467`](https://www.oklink.com/x-layer/address/0xECA8B1eb49d6a8CaA0CaD5B80E81254260ACD467) |
| AlephSnake | [`0xa8754fA49671d69fF6954C4309E9575C12B9cfa0`](https://www.oklink.com/x-layer/address/0xa8754fA49671d69fF6954C4309E9575C12B9cfa0) |
| AlephGame2048 | [`0xe125eA6c0EF688c283CC074CF719A437dF0E92Eb`](https://www.oklink.com/x-layer/address/0xe125eA6c0EF688c283CC074CF719A437dF0E92Eb) |
| AlephFlappy | [`0x0cACBf6e3E0619Fb7A96E9dE1D31062b6a897cDb`](https://www.oklink.com/x-layer/address/0x0cACBf6e3E0619Fb7A96E9dE1D31062b6a897cDb) |
| AlephGomokuArena | [`0xCAEC34ba7FF7C48096b738092D0aFF005579000c`](https://www.oklink.com/x-layer/address/0xCAEC34ba7FF7C48096b738092D0aFF005579000c) |

TapeIDs (`circuit.2.287`): digit net `11.2.287`, ℵ-1 `17.2.287`, 2048 `21.2.287`, snake `25.2.287`, pixel bird `29.2.287`, ℵ-2 `35.2.287`, ℵ-3 `41.2.287`.

## Security

- **Verifier checks.** Rebuild the R1CS from the on-chain netlists with `zk/zkgen.py`. Check the published zkey with `snarkjs zkey verify`, export the verifier, and compare its bytecode with the deployment. The [ceremony guide](../zk/README.md#check-a-ceremony) shows how to check a transcript.
- **Ceremony.** Phase 1 used the PSE perpetual powers of tau. Phase 2 recorded one contribution per circuit and an X Layer block beacon. The transcripts are in `zk/ceremony/`. Anyone can add a contribution and register a new key.
- **TapeOut factory.** The Genesis contracts read the processor at registration. Verification and settlement use the already registered circuit and verifier.
