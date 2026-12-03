---
name: alephtape-review-upgrade
description: Independently review a Darwin upgrade delivery against its order, evaluation receipt and X Layer registry. Use when a commissioner needs an evidence-based accept, reject or wait recommendation.
---

# Review a Darwin upgrade

Use the commissioner's saved manifest, order terms and expected round as the reference. Obtain the candidate artifact, delivery package and proof receipt.

1. Check the order reference and recompute the artifact digest. Match the chain, registry, round, incumbent, candidate, seed and evaluator identity to trusted round data. Compare the bound scores with the agreed threshold and eligibility rules.
2. Verify the proof with a trusted verifier and expected image or verification key. For Tapeman Pac Evolution, rerun the packer with the saved commission and trusted verifier. The order ID is delivery metadata. The proof binds the evaluated round, circuits, seed and scores.

```sh
node settlement/a2a-delivery.mjs commission.json round-input.json groth16.receipt /path/to/darwin-zkvm-probe
```

3. Check the verifier transaction, finality and active circuit in the expected X Layer registry. Check acceptance, escrow release and payment in the provider's order records when authorized. Report proof, activation and payment statuses individually, with links or IDs for observed evidence.

Recommend accept, reject or wait with reasons and missing evidence. Ask for authorization before accepting an order, activating a circuit or releasing funds. See the [AlephTape circuit catalog](https://alephtape.xyz/circuits/).
