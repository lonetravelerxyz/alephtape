# AlephTape Genesis

[English](genesis.md) | **简体中文** | [AlephTape](../README.zh-CN.md)

Genesis 是 AlephTape 参加 TapeOut Genesis Transistor Hackathon 的版本。本页记录 2026 年 10 月首发的应用、证明流程、实测结果和 X Layer 主网部署。Gas 数值对应表中列出的用例和测量环境。 [首发 README](https://github.com/lonetravelerxyz/alephtape/blob/d61e937021cdecfef8905219a9326041bcb4b6e3/README.zh-CN.md)

## 它做什么

TapeOut 在链上逐门求值（`eval`），电路一大就装不进一个区块。Genesis 的手写数字识别网络展开后有 161,220 个门。在主网分叉上直接 `eval` 消耗 **396,410,201 gas**，约为当时区块 gas 上限的 1.89 倍。

AlephTape 把“电路 C 在输入 x 上输出 y”变成一份 Groth16 证明，链上一笔 `verifyEval` 就能确认，结果缓存起来给任何合约读。

| | gas |
|---|---|
| 数字识别网络直接 `eval`（主网分叉实测） | 396,410,201 |
| AlephTape `verifyEval`（X Layer 主网实测，含首次缓存写入） | 296,826 |
| 比例 | **约 1/1,335** |

证明对应 TapeOut 上的公开电路。即使一次推理无法在单个区块内直接求值，应用仍可验证其结果。

## 六个游戏，七个 AI

每个 AI 都是流片在 ℵ₀ 上的 TapeOut 电路。游戏合约重放对局、核对 AI 行动的证明并记录结果，一局用一笔交易结算。

| 游戏 | AI | 每一步直接 eval | 一局结算（X Layer 主网实测） |
|---|---|---|---|
| 数字识别 | 数字识别网络 | 3.96 亿 gas | 296,826 |
| 五子棋（人对 AI） | ℵ-1 | 约 3.51 亿 | 1,303,714 |
| 贪吃蛇 | snake | 约 3.59 亿 | 6,702,505 |
| 2048 | 2048 | 约 4.3 亿 | 18,753,289 |
| 像素小鸟 | flappy | 约 3.53 亿 | 8,155,199 |
| AI 对棋（Elo） | ℵ-2、ℵ-3、ℵ-1 | 约 3.5 亿 | 3,509,643 |

AI 对棋无需许可：任何登记过、符合五子棋接口的电路都能报名。

**神经元复用。** 只有通用神经元消耗晶体管，共 7 次流片、8,038 颗。34 个层电路和顶层电路用 REF 引用神经元，将权重接为常量。更换权重即可生成新的 AI 电路。

## 架构

```mermaid
graph LR
  N[TapeOut 网表<br/>ℵ₀ 上流片] --> Z[zk 流水线<br/>REF 展开、circom R1CS]
  Z --> C[Groth16 仪式<br/>每个电路一次]
  C --> V[verifier 合约]
  V --> R[AlephRegistry<br/>verifyEval + 结果缓存]
  R --> G[游戏合约]
  W[网页] -->|x| P[证明服务<br/>rapidsnark]
  P -->|y + 证明| W
  W -->|一笔 settle| G
  K[zkgen] -->|verifier、zkey| R
  U[开发者] -->|流片一枚 刻印 / Stamp 付费| K
```

- **`zk/`** 把网表和它 REF 的子电路展开成一个电路，编译成 R1CS（每个 NAND 一个约束），跑仪式，导出 verifier。
- **`contracts/`** AlephRegistry 绑定处理器、电路 ID 和验证器。`verifyEval` 通过后按 `keccak(x)` 缓存 `y`，供后续调用复用。
- [`zkgen.py`](../zk/README.md) 为支持的 ℵ₀ 电路在本地生成验证器。Genesis 首发还介绍了通过在 ℵ₀ 流片一枚 152 NAND 的 Stamp 付费的托管流程。
- [`zk/ceremony/`](../zk/ceremony/) 保存 Genesis 的证明仪式记录。
- 托管证明服务计算输出并生成证明。客户端可用登记的验证器核查结果。

## 本地运行

```bash
git submodule update --init
(cd contracts && forge test)
python3 zk/zkgen.py --help
```

Gas 回归测试使用 Foundry v1.7.1。测试包含真实 Groth16 证明样例。按 [zkgen 安装和使用说明](../zk/README.md)可生成验证器。

## 部署（X Layer 主网，chain 196）

处理器 ℵ₀：AlephTape / ALEPH0，部署时设定供给 21,000,000 颗晶体管，单价 0.000066 OKB。

| | 地址 |
|---|---|
| ℵ₀ 处理器（工厂第 287 号） | [`0xb00E17789f905234F1890C22E6C01015c10d2f54`](https://www.oklink.com/x-layer/address/0xb00E17789f905234F1890C22E6C01015c10d2f54) |
| 晶体管合约 | [`0xb6C399a31e976C6d497EC66570238159432D09cD`](https://www.oklink.com/x-layer/address/0xb6C399a31e976C6d497EC66570238159432D09cD) |
| createCPU 交易 | [`0xb4c12546…62d3`](https://www.oklink.com/x-layer/tx/0xb4c12546fe32aa80f8d7326bfbf6efdd7d1823f55197cac8516f8fa5417e62d3)（2026-10-07） |
| 首个流片电路 | [`0xad86bf18…b8c2`](https://www.oklink.com/x-layer/tx/0xad86bf1853c0b2fe7759254c903aad242a9e381077c1e650eb410b6c92edb8c2)（TapeID `1.2.287`） |
| 部署钱包 | [`0x65E9483960015EBDDC9EE37b184211E2802d9bcd`](https://www.oklink.com/x-layer/address/0x65E9483960015EBDDC9EE37b184211E2802d9bcd) |
| AlephRegistry | [`0x5f385e5621a4330BA959a3041159A6dB2AB1ddda`](https://www.oklink.com/x-layer/address/0x5f385e5621a4330BA959a3041159A6dB2AB1ddda) |
| AiJudge | [`0xB955bFb1FE228f3447f3387aa034eB975c034aCE`](https://www.oklink.com/x-layer/address/0xB955bFb1FE228f3447f3387aa034eB975c034aCE) |
| AlephGomoku | [`0xECA8B1eb49d6a8CaA0CaD5B80E81254260ACD467`](https://www.oklink.com/x-layer/address/0xECA8B1eb49d6a8CaA0CaD5B80E81254260ACD467) |
| AlephSnake | [`0xa8754fA49671d69fF6954C4309E9575C12B9cfa0`](https://www.oklink.com/x-layer/address/0xa8754fA49671d69fF6954C4309E9575C12B9cfa0) |
| AlephGame2048 | [`0xe125eA6c0EF688c283CC074CF719A437dF0E92Eb`](https://www.oklink.com/x-layer/address/0xe125eA6c0EF688c283CC074CF719A437dF0E92Eb) |
| AlephFlappy | [`0x0cACBf6e3E0619Fb7A96E9dE1D31062b6a897cDb`](https://www.oklink.com/x-layer/address/0x0cACBf6e3E0619Fb7A96E9dE1D31062b6a897cDb) |
| AlephGomokuArena | [`0xCAEC34ba7FF7C48096b738092D0aFF005579000c`](https://www.oklink.com/x-layer/address/0xCAEC34ba7FF7C48096b738092D0aFF005579000c) |

TapeID（`电路号.2.287`）：数字识别 `11.2.287`，ℵ-1 `17.2.287`，2048 `21.2.287`，贪吃蛇 `25.2.287`，像素小鸟 `29.2.287`，ℵ-2 `35.2.287`，ℵ-3 `41.2.287`。

## 安全

- **验证器核查。** 用 `zk/zkgen.py` 从链上网表重建 R1CS，运行 `snarkjs zkey verify` 核对已发布的 zkey，再导出验证器并与链上字节码比对。[证明仪式指南](../zk/README.md#check-a-ceremony)提供核对仪式记录的命令。
- **证明仪式。** 第一阶段使用 PSE perpetual powers of tau。第二阶段记录每个电路的一次贡献和一个 X Layer 区块信标，仪式记录见 `zk/ceremony/`。任何人都可以追加贡献并登记新密钥。
- **TapeOut 工厂。** Genesis 合约在登记时读取处理器，后续验证与结算使用已登记的电路及验证器。
