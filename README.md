<p align="center"><b>English</b> | <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-paper.svg">
    <img alt="AlephTape" src="assets/logo-ink.svg" height="72">
  </picture>
</p>

<h1 align="center">AlephTape</h1>

<h3 align="center">AlephTape is TapeOut’s ZK coprocessor, enabling verifiable on-chain circuit evolution.</h3>

<p align="center">
  <img alt="X Layer mainnet" src="https://img.shields.io/badge/X%20Layer-mainnet-0b6e4f">
  <img alt="TapeOut processor" src="https://img.shields.io/badge/TapeOut-processor%20%23287-0b6e4f">
  <img alt="license" src="https://img.shields.io/badge/license-MITNC--1.0-555555">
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

## License

AlephTape’s own code, documentation and Agent Skills are available under [MITNC-1.0 (MIT + NO CLAUDE)](LICENSE). Commercial use is permitted, subject to the license terms. Anthropic and the other parties defined in Section 2 receive no license. Redistributors must preserve the exclusion.

Earlier [MIT grants](https://github.com/lonetravelerxyz/alephtape/blob/b7f656b20dac3dbcf0a7bf4afcaf690ba608f5d9/LICENSE), including those for v0.1.0, remain in effect. Third-party components retain their own terms. See the [v0.1.0 CLI third-party notices](https://github.com/lonetravelerxyz/alephtape/releases/download/v0.1.0/THIRD_PARTY_NOTICES.txt).
