import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import test from "node:test";

const script = fileURLToPath(new URL("../circuit-workflow.mjs", import.meta.url));
const commission = fileURLToPath(new URL("../../docs/developers/circuit-workflow-commission.json", import.meta.url));

test("circuit proposal binds the exact commission bytes and validates TAP-10 records", async () => {
  const valid = "00000000000000";
  const run = (netlist) => spawnSync(process.execPath, [script, "propose", commission, netlist], { encoding: "utf8" });
  const result = run(valid);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), {
    commissionSha256: createHash("sha256").update(await readFile(commission)).digest("hex"),
    candidate: valid,
  });

  for (const candidate of ["", valid.slice(1), valid.replace(/0$/, "A"), valid.repeat(129)]) {
    const invalid = run(candidate);
    assert.equal(invalid.status, 1);
    assert.equal(invalid.stdout, "");
    assert.match(invalid.stderr, /Expected 1 to 128 complete lower-case TAP-10 NAND records/);
  }
});
