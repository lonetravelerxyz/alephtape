<p align="center"><b>English</b> | <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-paper.svg">
    <img alt="AlephTape" src="assets/logo-ink.svg" height="72">
  </picture>
</p>

<h3 align="center">AlephTape is TapeOut’s ZK coprocessor, enabling verifiable on-chain circuit evolution.</h3>

<p align="center">
  <img alt="X Layer mainnet" src="https://img.shields.io/badge/X%20Layer-mainnet-0b6e4f">
  <img alt="TapeOut processor" src="https://img.shields.io/badge/TapeOut-processor%20%23287-0b6e4f">
  <img alt="license" src="https://img.shields.io/badge/license-MIT-555555">
</p>

<p align="center"><b><a href="https://alephtape.xyz/?lang=en">Website</a> | <a href="https://alephtape.xyz/tapeman/?lang=en">Play Tapeman</a> | <a href="https://alephtape.xyz/more/tools/?lang=en">Developer tools</a></b></p>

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
