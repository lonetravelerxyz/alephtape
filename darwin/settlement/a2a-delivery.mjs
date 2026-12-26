import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { buffer } from "node:stream/consumers";
import { promisify } from "node:util";
const run = promisify(execFile);
const MAX_U64 = 2n ** 64n - 1n;
const RECEIPT_LIMIT = 16 * 1024 * 1024;
const PAC_DOMAIN = "f05c234219fb074b83ce0d0b9a91fbc736fd8dac8a6947eeb2ff5cfbe598e521";
const sha256 = (data) => `0x${createHash("sha256").update(data).digest("hex")}`;
function hex(value, bytes, field) {
    const digits = typeof value === "string" ? value.replace(/^0x/i, "") : "";
    if (digits.length !== bytes * 2 || !/^[0-9a-f]+$/i.test(digits)) {
        throw new Error(`Invalid ${field}: expected ${bytes} bytes of hex`);
    }
    return `0x${digits.toLowerCase()}`;
}
function id(value, field) {
    if (typeof value === "number" && Number.isSafeInteger(value))
        value = String(value);
    if (typeof value !== "string" || !/^[1-9][0-9]{0,19}$/.test(value) || BigInt(value) > MAX_U64) {
        throw new Error(`Invalid ${field}: expected a positive uint64`);
    }
    return value;
}
function readCommission(bytes) {
    const parsed = JSON.parse(bytes.toString("utf8"));
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed) || Object.keys(parsed).length !== 8
        || !("jobId" in parsed) || typeof parsed.jobId !== "string" || !/^[A-Za-z0-9_-]{1,128}$/.test(parsed.jobId)) {
        throw new Error("Expected a commission with jobId, chainId, registry, roundId, incumbent, candidate, seed and imageId");
    }
    const commission = parsed;
    return {
        jobId: parsed.jobId,
        chainId: id(commission.chainId, "chainId"),
        registry: hex(commission.registry, 20, "registry"),
        roundId: id(commission.roundId, "roundId"),
        incumbent: hex(commission.incumbent, 32, "incumbent"),
        candidate: hex(commission.candidate, 32, "candidate"),
        seed: hex(commission.seed, 32, "seed"),
        imageId: hex(commission.imageId, 32, "imageId"),
    };
}
function reportField(report, label, bytes) {
    const lines = report.split(/\r?\n/).filter((line) => line.startsWith(`${label}: `));
    if (lines.length !== 1)
        throw new Error(`Expected one verifier field: ${label}`);
    return hex(lines[0].slice(label.length + 2), bytes, label);
}
async function readBounded(path, limit, label) {
    const bytes = await buffer(createReadStream(path, { end: limit }));
    if (bytes.length === 0 || bytes.length > limit) {
        throw new Error(`Invalid ${label}: expected 1 to ${limit} bytes`);
    }
    return bytes;
}
async function verify(verifier, input, receipt) {
    // Attach the exact bytes passed to the verifier even if the original files change.
    const directory = await mkdtemp(join(tmpdir(), "darwin-a2a-"));
    try {
        const inputPath = join(directory, "round-input.json");
        const receiptPath = join(directory, "receipt.bin");
        await Promise.all([writeFile(inputPath, input), writeFile(receiptPath, receipt)]);
        const { stdout } = await run(resolve(verifier), ["verify", "pac-evolution", inputPath, receiptPath], {
            env: { ...process.env, RISC0_DEV_MODE: "0" },
            maxBuffer: 64 * 1024,
        });
        if (!stdout.split(/\r?\n/).includes("cryptographic receipt verified")) {
            throw new Error("Verifier did not confirm cryptographic receipt verification");
        }
        return stdout;
    }
    finally {
        await rm(directory, { recursive: true, force: true });
    }
}
async function buildEvidence(commissionPath, inputPath, receiptPath, verifier) {
    const commission = readCommission(await readBounded(commissionPath, 8192, "commission"));
    const [input, receipt] = await Promise.all([
        readBounded(inputPath, 8192, "round input"),
        readBounded(receiptPath, RECEIPT_LIMIT, "receipt"),
    ]);
    const report = await verify(verifier, input, receipt);
    const journal = reportField(report, "journal", 9 * 32);
    const imageId = reportField(report, "image ID", 32);
    const journalSha256 = sha256(Buffer.from(journal.slice(2), "hex"));
    if (reportField(report, "journal SHA-256", 32) !== journalSha256) {
        throw new Error("Verifier journal hash mismatch");
    }
    const [domain, chainId, registry, roundId, incumbent, candidate, seed, before, after] = journal.slice(2).match(/.{64}/g) ?? [];
    if (domain !== PAC_DOMAIN)
        throw new Error("Unexpected pac-evolution journal domain");
    const boundFields = {
        chainId: BigInt(`0x${chainId}`).toString(),
        registry: `0x${registry.slice(24)}`,
        roundId: BigInt(`0x${roundId}`).toString(),
        incumbent: `0x${incumbent}`,
        candidate: `0x${candidate}`,
        seed: `0x${seed}`,
        imageId,
    };
    if (!/^0{24}/.test(registry))
        throw new Error("Invalid journal registry encoding");
    for (const field of Object.keys(boundFields)) {
        if (commission[field] !== boundFields[field])
            throw new Error(`Commission mismatch: ${field}`);
    }
    const incumbentScore = BigInt(`0x${before}`);
    const candidateScore = BigInt(`0x${after}`);
    if (candidateScore <= incumbentScore || candidateScore > MAX_U64) {
        throw new Error("The pac-evolution journal does not show a valid score improvement");
    }
    const evidence = {
        format: "alephtape-pac-evolution-delivery-v1",
        commission,
        result: { incumbentScore: incumbentScore.toString(), candidateScore: candidateScore.toString() },
        proof: {
            journal,
            journalSha256,
            roundInput: new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(input),
            receiptBase64: receipt.toString("base64"),
        },
    };
    return { evidence, evidenceSha256: sha256(JSON.stringify(evidence)) };
}
try {
    const [commission, input, receipt, verifier, ...extra] = process.argv.slice(2);
    if (!commission || !input || !receipt || !verifier || extra.length) {
        throw new Error("Usage: node settlement/a2a-delivery.mjs <commission.json> <round-input.json> <receipt> <verifier-binary>");
    }
    console.log(JSON.stringify(await buildEvidence(commission, input, receipt, verifier)));
}
catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
}
