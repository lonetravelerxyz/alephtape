# Offline Darwin circuit walkthrough

You need Node.js 22 or later and the AlephTape CLI. Check `alephtape --help` for `train-arcade` and `arcade-evolution`. Use a CLI build compatible with this bundle's Tapeman arcade v2 evaluator.

Extract from the directory containing the archive:

```sh
mkdir darwin-circuit-workflow
tar -xzf circuit-workflow.tar.gz -C darwin-circuit-workflow
cd darwin-circuit-workflow
alephtape --help
node distribution/circuit-workflow.mjs demo
```

The extracted script uses `alephtape` on your `PATH`. If the CLI is installed in `~/.local/bin`, run `export PATH="$HOME/.local/bin:$PATH"` first. To select a specific binary, use `DARWIN_BIN=/absolute/path/to/alephtape node distribution/circuit-workflow.mjs demo`.

The demo runs locally with the two supplied fixtures. It proposes a Tapeman Ghost circuit, evaluates it against the incumbent on 16 fixed starts, and prints `Eligible: 6/16 → 7/16 captures` plus a directory containing the commission, proposal, evaluation and owner decision. The scores describe this fixture. Adoption writes a local replacement record for the owner to review.

## Run the three roles individually

Run these commands from the extracted directory. Keep the commission file byte-for-byte intact when sharing it between the roles.

```sh
work=$(mktemp -d)
workflow=distribution/circuit-workflow.mjs
commission=docs/developers/circuit-workflow-commission.json
replay=tests/fixtures/arcade-escape.json

# Developer proposes a candidate from the sample replay.
node "$workflow" train "$commission" "$replay" > "$work/proposal.json"

# Commissioner independently recomputes the scores.
node "$workflow" review "$commission" "$work/proposal.json" > "$work/review.json"
cat "$work/review.json"

# Owner checks the current baseline and prepares a replacement record.
printf '%s\n' '{"circuit":"00000002000002"}' > "$work/active.json"
node "$workflow" adopt "$commission" "$work/proposal.json" "$work/active.json" > "$work/active-next.json"
cat "$work/active-next.json"
```

The sample commission contains a local job label, demo seeds, a netlist and a score threshold. The replay contains a map identifier, a demo seed, the baseline netlist and timed game inputs. The walkthrough uses local files and processes throughout.
