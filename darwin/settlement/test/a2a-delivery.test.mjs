import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("../a2a-delivery.mjs", import.meta.url));
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const word = (value) => value.toString(16).padStart(64, "0");
const domain = "f05c234219fb074b83ce0d0b9a91fbc736fd8dac8a6947eeb2ff5cfbe598e521";
const commission = {
  jobId: "local-order-42",
  chainId: 1952,
  registry: `0x${"ab".repeat(20)}`,
  roundId: "9007199254740993",
  incumbent: "11".repeat(32),
  candidate: `0x${"22".repeat(32)}`,
  seed: `0x${"33".repeat(32)}`,
  imageId: "44".repeat(32),
};
const input = `{"chain_id":1952,"registry":"${commission.registry}","round_id":${commission.roundId},"incumbent":"00000001000001","candidate":"00000002000002","seed":"${commission.seed}"}\n`;
const receipt = Buffer.from([0x00, 0x01, 0x7f, 0x80, 0xff]);
const words = [
  domain, word(commission.chainId), word(commission.registry.slice(2)), word(BigInt(commission.roundId)),
  commission.incumbent, commission.candidate.slice(2), commission.seed.slice(2), word(200), word(210),
];

function verifyReport(journal = words.join("")) {
  return [
    "cryptographic receipt verified",
    `journal: 0x${journal}`,
    `image ID: ${commission.imageId}`,
    `journal SHA-256: ${sha256(Buffer.from(journal, "hex"))}`,
    "",
  ].join("\n");
}

function invoke(t, { expected = commission, report = verifyReport(), receiptBytes = receipt } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "darwin-a2a-test-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const commissionPath = join(dir, "commission.json");
  const inputPath = join(dir, "test input.json");
  const receiptPath = join(dir, "test receipt.bin");
  const verifier = join(dir, "test verifier");
  writeFileSync(commissionPath, JSON.stringify(expected));
  writeFileSync(inputPath, input);
  writeFileSync(receiptPath, receiptBytes);
  writeFileSync(verifier, `#!/usr/bin/env node
const { readFileSync } = require("node:fs");
const [command, sample, inputPath, receiptPath] = process.argv.slice(2);
if (command !== "verify" || sample !== "pac-evolution" || process.env.RISC0_DEV_MODE !== "0" ||
    readFileSync(inputPath, "utf8") !== ${JSON.stringify(input)} ||
    readFileSync(receiptPath, "hex") !== "${receipt.toString("hex")}") {
  console.error("receipt verification failed");
  process.exit(1);
}
process.stdout.write(${JSON.stringify(report)});
`, { mode: 0o700 });
  return spawnSync(process.execPath, [cli, commissionPath, inputPath, receiptPath, verifier], {
    encoding: "utf8",
    env: { ...process.env, RISC0_DEV_MODE: "1" },
  });
}

function rejected(result, error) {
  assert.equal(result.status, 1, result.stderr);
  assert.equal(result.stdout, "");
  assert.match(result.stderr, error);
}

test("packages a verified pac-evolution receipt and hashes the portable evidence", (t) => {
  const result = invoke(t);
  assert.equal(result.status, 0, result.stderr);
  const { evidence, evidenceSha256 } = JSON.parse(result.stdout);
  assert.deepEqual(evidence, {
    format: "alephtape-pac-evolution-delivery-v1",
    commission: {
      ...commission,
      chainId: "1952",
      incumbent: `0x${commission.incumbent}`,
      imageId: `0x${commission.imageId}`,
    },
    result: { incumbentScore: "200", candidateScore: "210" },
    proof: {
      journal: `0x${words.join("")}`,
      journalSha256: `0x${sha256(Buffer.from(words.join(""), "hex"))}`,
      roundInput: input,
      receiptBase64: receipt.toString("base64"),
    },
  });
  assert.equal(evidenceSha256, `0x${sha256(JSON.stringify(evidence))}`);
});

test("requires every agreed round field and the guest image", (t) => {
  const changes = {
    chainId: "1953",
    registry: "fe".repeat(20),
    roundId: "9007199254740994",
    incumbent: "55".repeat(32),
    candidate: "66".repeat(32),
    seed: "77".repeat(32),
    imageId: "88".repeat(32),
  };
  for (const [field, value] of Object.entries(changes)) {
    rejected(invoke(t, { expected: { ...commission, [field]: value } }), new RegExp(`Commission mismatch: ${field}`));
  }
});

test("emits no evidence after a nonzero verifier exit or an unconfirmed report", (t) => {
  rejected(invoke(t, { receiptBytes: Buffer.from([0xff]) }), /receipt verification failed/);
  rejected(invoke(t, { report: verifyReport().replace("cryptographic receipt verified", "") }), /did not confirm/);
});

test("rejects malformed, unrelated, and non-improving journals", (t) => {
  rejected(invoke(t, { report: verifyReport().replace(/journal SHA-256: .+/, `journal SHA-256: ${"00".repeat(32)}`) }), /journal hash mismatch/);
  rejected(invoke(t, { report: verifyReport(`00${words.join("").slice(2)}`) }), /journal domain/);
  rejected(invoke(t, { report: verifyReport([...words.slice(0, -1), word(200)].join("")) }), /score improvement/);
});
