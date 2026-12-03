---
name: alephtape-prepare-candidate
description: Preflight and package a Darwin candidate circuit for a specified round or order. Use when a contributor needs versioned artifacts, local diagnostics or proof delivery evidence.
---

# Prepare a Darwin candidate

Retrieve the approved manifest, baseline, round and order terms where applicable. Confirm the evaluator and circuit interface versions before running the candidate.

1. Work on authorized training inputs or examples. Check input and output compatibility, artifact integrity, pinned dependencies and resource limits. Run baseline and candidate with the same evaluator on permitted inputs, with bounded resources for untrusted circuit artifacts.
2. Freeze the artifact bytes and record circuit ID, digest, dependency versions and preflight results before blind evaluation. Label these results as local. Keep missing evaluation evidence explicit.
3. For a Tapeman Pac Evolution proof and an agreed `commission.json`, use the repository's verified delivery packer. For another profile, follow the order's documented evidence format.

```sh
node settlement/a2a-delivery.mjs commission.json round-input.json groth16.receipt /path/to/darwin-zkvm-probe > delivery.json
```

Return the candidate, digest and diagnostics. Include the agreed order ID, round, circuit IDs, verified scores and receipt in the delivery package when available. Obtain scoped authorization before uploading restricted material or submitting a candidate. See the [AlephTape circuit catalog](https://alephtape.xyz/circuits/).
