**English** | [简体中文](README.zh-CN.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-paper.svg">
  <img alt="AlephTape" src="assets/logo-ink.svg" height="72">
</picture>

# AlephTape

AlephTape brings verifiable TapeOut circuits to X Layer. **Genesis** proves what a circuit outputs for a given input. **Darwin** uses Proof of Evolution to compare a candidate circuit with the active circuit under the same evaluation rules and verify an upgrade on chain.

## Explore AlephTape

| Goal | Where to start |
| --- | --- |
| Play Tapeman and share a run | [Tapeman](https://alephtape.xyz/tapeman/?lang=en) |
| View scores and replay cleared runs | [Tapeman leaderboard](https://alephtape.xyz/tapeman/leaderboard/?lang=en) |
| Train a circuit from replays | [Tapeman circuit training](https://alephtape.xyz/more/tapeman-training/?lang=en) |
| See how circuit upgrades are evaluated | [Darwin](https://alephtape.xyz/darwin/?lang=en) and the [commissioning guide](https://alephtape.xyz/more/commissioning/?lang=en) |
| Run verifiable inference applications | [Genesis](https://alephtape.xyz/genesis/?lang=en) and the [circuit catalog](https://alephtape.xyz/more/circuits/?lang=en) |

## Developer tools

- [Darwin developer guide](darwin/README.md) for building the AlephTape CLI and running an offline upgrade walkthrough.
- [CLI and Agent Skills](https://alephtape.xyz/more/tools/?lang=en) for installing the CLI and finding the four Skills for task design, commissioning, candidate preparation, and proof review.
- [Technical architecture](https://alephtape.xyz/more/architecture/?lang=en) for the Genesis and Darwin proof paths.

## Genesis reference

[Genesis benchmark, applications, and X Layer mainnet deployment](docs/genesis.md) records the original results and their measurement conditions. See [Genesis contracts](contracts/README.md) for the Foundry tests and [zkgen and ceremonies](zk/README.md) for verifier generation.

AlephTape’s Genesis code, Darwin developer tools and Agent Skills are available under the [MIT License](LICENSE). Third-party components retain their original terms. See the [Darwin third-party notices](https://github.com/lonetravelerxyz/alephtape/releases/download/v0.1.0/THIRD_PARTY_NOTICES.txt).
