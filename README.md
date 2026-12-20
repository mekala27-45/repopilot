# repopilot

A coding assistant for a sample repository, written in Rust with zero
external crates. It indexes a repository, ranks files for an issue with
evidence lines, maps the issue to a work plan, formats a patch proposal
with a diff preview, selects the tests that cover the touched files,
and holds every write behind a named approval gate.

The hard invariant: **zero writes without approval**. The gate counts
blocked attempts and audits every transition, and evaluation probes the
gate on every labeled task.

[Open the patch review](https://mekala27-45.github.io/repopilot/) or download [docs/index.html](docs/index.html) and open it locally. The three issue reports come from the sample evaluation. Inspect the ranked source lines, review a proposed test edit, then try to apply it before and after approval. Changes stay in this tab.

The demo illustrates the gate with fixture text. The Rust test `cargo test --test review_demo` checks the displayed rankings and selected test paths against the planner. Run `node --test tests/review-demo.test.mjs` for the interactive state checks.

## Quick start

```sh
cargo run -- demo     # sample repository, end to end
cargo run -- eval     # labeled sample task evaluation with gates
cargo test            # full test suite
```

Against a real directory:

```sh
cargo run -- index path/to/repo
cargo run -- plan path/to/repo "refund_payment rejects a partial refund"
```

## What it does

- **Indexing** walks a directory (skipping build output and version
  control folders), records files, languages, symbol definitions with
  line numbers, import targets, and test files by path convention and
  test markers. Rust, Python, TypeScript, JavaScript, Go, Java,
  Markdown, and TOML are recognized.
- **Ranking** scores files for an issue with term frequency inverse
  document frequency, symbol name boosts, and path boosts. Every ranked
  file carries up to three evidence lines with file and line numbers,
  so a plan can be checked against the source.
- **Planning** turns an issue into context, ranked files, ordered steps
  (reproduce, locate, change, verify, review), selected tests, and
  named risks such as missing coverage or a close ranking.
- **Patch proposals** are structured edits with line ranges and a
  rationale per edit. Validation rejects paths that escape the
  repository, ranges outside the file, and overlapping edits. A unified
  diff style preview renders with context lines.
- **Test selection** picks test files that name symbols from the
  confident source files, import their modules, or follow the naming
  convention. Weak ranking matches stay as context and do not pull
  their tests into the plan.
- **Review checklist** covers proposal validity, scope, test coverage,
  symbol definitions inside edited ranges, rationales, and the gate.
- **Approval gate** is a state machine: proposed, approved by a named
  approver, applied once. Apply attempts in any other state change
  nothing, get counted, and land in the audit trail.

## Contracts and invariants

Key functions carry explicit requires and ensures contracts in their
doc comments, with debug assertions on the invariants: ranking output
is sorted, deduplicated, and positive; token output is lowercase and
stopword free; the gate counter for writes without approval stays at
zero. Property style tests drive the gate through hundreds of random
action sequences and assert the file map never changes before a named
approval, and ranking invariants hold across varied issue text.

## Evaluation

`cargo run -- eval` runs 10 labeled tasks against the built in sample
store repository and reports file recall at 5, test selection
precision and recall, plan completeness, unapproved writes, and
blocked apply attempts. Current results: recall at 5 is 1.000, test
selection precision and recall are 1.000, plan completeness is 1.000,
unapproved writes are 0 with 10 blocked attempts. See
[docs/evaluation.md](docs/evaluation.md).

## Layout

- `src/index.rs` repository walking, symbol and import extraction
- `src/rank.rs` evidence based ranking
- `src/plan.rs` issue to plan mapping
- `src/patch.rs` proposal format, validation, diff preview
- `src/testsel.rs` test selection
- `src/review.rs` review checklist
- `src/gate.rs` approval gate and audit trail
- `src/fixture.rs` sample store repository
- `src/evaluate.rs` labeled task evaluation
- `src/cli.rs` command line interface

Architecture notes live in [docs/architecture.md](docs/architecture.md).
A sample issue file is in [examples/sample_issue.txt](examples/sample_issue.txt).

## Limits

- Symbol extraction is line based, not a full parser. Macros, nested
  definitions, and unusual formatting can be missed.
- Ranking is lexical. It does not follow call graphs beyond imports
  and symbol mentions.
- The gate applies proposals to an in memory file map. Wiring it to a
  working tree is a small step, kept out so the invariant is testable
  without touching disk.
- No model call is made. The plan, proposal, and checklist are
  deterministic, which keeps evaluation exact and repeatable.

## License

MIT. See [LICENSE](LICENSE).
