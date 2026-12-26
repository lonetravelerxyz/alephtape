<p align="center"><a href="README.md">English</a> | <b>简体中文</b></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-paper.svg">
    <img alt="AlephTape" src="assets/logo-ink.svg" height="72">
  </picture>
</p>

<h3 align="center">AlephTape 是 TapeOut 的 ZK 协处理器，赋能可验证的链上电路进化。</h3>

<p align="center">
  <img alt="X Layer mainnet" src="https://img.shields.io/badge/X%20Layer-mainnet-0b6e4f">
  <img alt="TapeOut processor" src="https://img.shields.io/badge/TapeOut-processor%20%23287-0b6e4f">
  <img alt="license" src="https://img.shields.io/badge/license-MIT-555555">
</p>

<p align="center"><b><a href="https://alephtape.xyz/?lang=zh">官网</a> | <a href="https://alephtape.xyz/tapeman/?lang=zh">试玩 Tapeman</a> | <a href="https://alephtape.xyz/more/tools/?lang=zh">开发者工具</a></b></p>

## 上手体验

| 想做什么 | 入口 |
| --- | --- |
| 试玩 Tapeman 并分享对局 | [Tapeman](https://alephtape.xyz/tapeman/?lang=zh) |
| 查看成绩并重放通关对局 | [Tapeman 排行榜](https://alephtape.xyz/tapeman/leaderboard/?lang=zh) |
| 用回放训练候选电路 | [Tapeman 电路训练](https://alephtape.xyz/more/tapeman-training/?lang=zh) |
| 了解怎么评估电路升级 | [Darwin](https://alephtape.xyz/darwin/?lang=zh)和[委托指南](https://alephtape.xyz/more/commissioning/?lang=zh) |
| 体验可验证推理应用 | [Genesis](https://alephtape.xyz/genesis/?lang=zh)和[电路目录](https://alephtape.xyz/more/circuits/?lang=zh) |

## 开发者工具

- [Darwin 开发者指南](darwin/README.md)介绍如何构建 AlephTape CLI 并运行离线电路升级样例。
- [CLI 和 Agent Skills](https://alephtape.xyz/more/tools/?lang=zh)提供安装入口，以及设计升级任务、发起委托、准备候选电路、复核证明四个 Skill 的用法。
- [技术架构](https://alephtape.xyz/more/architecture/?lang=zh)说明 Genesis 与 Darwin 各自的证明流程。

## Genesis 参考

[Genesis 基准、应用和 X Layer 主网部署](docs/genesis.zh-CN.md)记录首发结果及其测量条件。[Genesis 合约](contracts/README.md)提供 Foundry 测试，[zkgen 与证明仪式](zk/README.md)介绍验证器生成方式。

AlephTape 的 Genesis 原创代码、Darwin 开发工具和 Agent Skills 采用 [MIT 许可证](LICENSE)。第三方组件保留原许可，见 [Darwin 第三方声明](https://github.com/lonetravelerxyz/alephtape/releases/download/v0.1.0/THIRD_PARTY_NOTICES.txt)。
