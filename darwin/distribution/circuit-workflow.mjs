import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL("../", import.meta.url));
const manifest = join(root, "Cargo.toml");
const arcadeDomain = "3711c006deaa40a466ab0a9c4b6573be3d9cddd061f008f344fc42729be00e92";
const usage = `Usage: node distribution/circuit-workflow.mjs demo
       node distribution/circuit-workflow.mjs train <commission.json> <replay.json>
       node distribution/circuit-workflow.mjs propose <commission.json> <netlist-hex>
       node distribution/circuit-workflow.mjs review <commission.json> <proposal.json>
       node distribution/circuit-workflow.mjs adopt <commission.json> <proposal.json> <active.json>`;
function runAlephtape(...args) {
    const override = process.env.DARWIN_BIN;
    const fromSource = !override && existsSync(manifest);
    const command = override ? resolve(override) : fromSource ? "cargo" : "alephtape";
    const commandArgs = fromSource
        ? ["run", "--quiet", "--offline", "--locked", "--manifest-path", manifest, "--bin", "alephtape", "--", ...args]
        : args;
    const invoke = (binary) => execFileSync(binary, commandArgs, {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "inherit"],
    }).trim();
    try {
        return invoke(command);
    }
    catch (error) {
        if (error.code !== "ENOENT" || command !== "alephtape")
            throw error;
    }
    try {
        return invoke("darwin");
    }
    catch (error) {
        if (error.code === "ENOENT")
            throw new Error("AlephTape CLI not found. Install alephtape on PATH or set DARWIN_BIN=/absolute/path/to/alephtape.");
        throw error;
    }
}
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
function isRecord(value) {
    return typeof value === "object" && value !== null;
}
function netlist(value) {
    if (typeof value !== "string" || !/^(?:[0-9a-f]{14}){1,128}$/.test(value)) {
        throw new Error("Expected 1 to 128 complete lower-case TAP-10 NAND records in hex");
    }
    return value;
}
function loadCommission(path) {
    const bytes = readFileSync(path);
    const terms = JSON.parse(bytes.toString("utf8"));
    const isSeed = (seed) => typeof seed === "string" && /^[0-9a-f]{64}$/.test(seed);
    if (!isRecord(terms) || typeof terms.jobId !== "string" || !/^[A-Za-z0-9_-]{1,128}$/.test(terms.jobId) ||
        typeof terms.roundId !== "number" || !Number.isSafeInteger(terms.roundId) || terms.roundId < 1 ||
        typeof terms.minimumGain !== "number" || !Number.isInteger(terms.minimumGain) || terms.minimumGain < 1 || terms.minimumGain > 16 ||
        !isSeed(terms.trainingSeed) || !isSeed(terms.evaluationSeed) ||
        terms.trainingSeed === terms.evaluationSeed) {
        throw new Error("Expected a job ID, positive round ID, minimum gain of 1–16 and distinct 32-byte seeds");
    }
    return {
        jobId: terms.jobId, roundId: terms.roundId, minimumGain: terms.minimumGain,
        trainingSeed: terms.trainingSeed, evaluationSeed: terms.evaluationSeed,
        incumbent: netlist(terms.incumbent), sha256: createHash("sha256").update(bytes).digest("hex"),
    };
}
function propose(commission, candidate) {
    return { commissionSha256: commission.sha256, candidate: netlist(candidate) };
}
function train(commission, replay) {
    const output = JSON.parse(runAlephtape("train-arcade", commission.trainingSeed, commission.evaluationSeed, replay));
    if (!isRecord(output) || !Array.isArray(output.policies) || output.policies[0] !== commission.incumbent) {
        throw new Error("Replay circuit differs from the commissioned incumbent");
    }
    return propose(commission, isRecord(output.with_rewind) ? output.with_rewind.policy : undefined);
}
function review(commission, proposal, dir) {
    if (!isRecord(proposal) || proposal.commissionSha256 !== commission.sha256) {
        throw new Error("Proposal references different commission bytes");
    }
    const round = {
        chain_id: 31337,
        registry: "0000000000000000000000000000000000000000",
        round_id: commission.roundId,
        seed: commission.evaluationSeed,
        incumbent: commission.incumbent,
        candidate: netlist(proposal.candidate),
    };
    const path = join(dir, "round-input.json");
    writeFileSync(path, json(round));
    const journal = runAlephtape("arcade-evolution", path);
    if (!/^[0-9a-f]{576}$/.test(journal) || !journal.startsWith(arcadeDomain)) {
        throw new Error("Expected a nine-word arcade-evolution journal from Darwin");
    }
    const incumbentId = journal.slice(4 * 64, 5 * 64);
    const candidateId = journal.slice(5 * 64, 6 * 64);
    const incumbentScore = Number.parseInt(journal.slice(7 * 64, 8 * 64), 16);
    const candidateScore = Number.parseInt(journal.slice(8 * 64), 16);
    return {
        jobId: commission.jobId,
        commissionSha256: commission.sha256,
        round,
        journal: `0x${journal}`,
        incumbentId: `0x${incumbentId}`,
        candidateId: `0x${candidateId}`,
        incumbentScore,
        candidateScore,
        minimumGain: commission.minimumGain,
        eligible: candidateScore - incumbentScore >= commission.minimumGain,
    };
}
function nextActive(result, active) {
    if (netlist(isRecord(active) ? active.circuit : undefined) !== result.round.incumbent) {
        throw new Error("Active circuit differs from the commissioned incumbent");
    }
    if (!result.eligible)
        throw new Error("Candidate fell short of the commissioned gain");
    return { circuit: result.round.candidate, circuitId: result.candidateId, jobId: result.jobId };
}
function demo() {
    const dir = mkdtempSync(join(tmpdir(), "darwin-circuit-"));
    const commissionPath = join(dir, "commission.json");
    copyFileSync(join(root, "docs/developers/circuit-workflow-commission.json"), commissionPath);
    const commission = loadCommission(commissionPath);
    const proposal = train(commission, join(root, "tests/fixtures/arcade-escape.json"));
    const result = review(commission, proposal, dir);
    const active = { circuit: commission.incumbent };
    const next = nextActive(result, active);
    if (result.incumbentScore !== 6 || result.candidateScore !== 7 || next.circuit !== "00000000000000") {
        throw new Error("Walkthrough fixture drifted from the expected 6 → 7 result");
    }
    for (const [name, data] of Object.entries({
        "proposal": proposal, "review": result, "active-before": active, "active-after": next,
    })) {
        writeFileSync(join(dir, `${name}.json`), json(data));
    }
    console.log(`Eligible: ${result.incumbentScore}/16 → ${result.candidateScore}/16 captures`);
    console.log(`Local owner decision and round evidence: ${dir}`);
}
function main([command, ...args]) {
    if (command === "demo" && args.length === 0)
        return demo();
    const arity = { train: 2, propose: 2, review: 2, adopt: 3 };
    if (!Object.hasOwn(arity, command) || args.length !== arity[command])
        throw new Error(usage);
    const commission = loadCommission(args[0]);
    if (command === "train")
        return process.stdout.write(json(train(commission, args[1])));
    if (command === "propose")
        return process.stdout.write(json(propose(commission, args[1])));
    const dir = mkdtempSync(join(tmpdir(), "darwin-circuit-review-"));
    try {
        const result = review(commission, readJson(args[1]), dir);
        const output = command === "adopt" ? nextActive(result, readJson(args[2])) : result;
        process.stdout.write(json(output));
    }
    finally {
        // Review and adoption stream their results. Only demo keeps the round file.
        rmSync(dir, { recursive: true });
    }
}
try {
    main(process.argv.slice(2));
}
catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
}
