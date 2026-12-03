---
name: alephtape-design-task
description: Draft a Darwin circuit-upgrade task from an objective, a baseline circuit and an evaluation policy. Use when a commissioner needs a reviewable task manifest before commissioning or publishing.
---

# Design a Darwin upgrade task

Take the objective, baseline circuit ID and artifact digest, representative inputs, and desired improvement. Use the [AlephTape circuit catalog](https://alephtape.xyz/circuits/) to identify the evaluator and circuit format supported by the target environment.

1. Pin the baseline, input and output encoding, evaluator version and digest, and permissible circuit resources. Record training data references, usage rights, and sharing limits.
2. Define the scoring rule, required improvement over the baseline, tie handling, and automatic rejection conditions. Require evaluation of both circuits against the same blind cases. Record the holdout commitment and who controls the seed and its release. Keep the unreleased inputs with the evaluator.
3. Return a draft manifest with pinned references, acceptance rules, and a short list of unresolved decisions. Include budget and deadline if provided. Flag missing values explicitly and leave the manifest in draft.
