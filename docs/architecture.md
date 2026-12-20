# Architecture

repopilot is a pipeline of small modules with one direction of data
flow and one guarded exit for writes.

```text
directory or fixture
        |
     index  ---- files, symbols, imports, test markers
        |
     rank   ---- scored files with evidence lines
        |
     plan   ---- context, steps, selected tests, risks
        |
    patch   ---- structured edits, validation, diff preview
        |
    review  ---- checklist for the human approver
        |
     gate   ---- proposed -> approved (named) -> applied once
```

## Modules

- `text` tokenizes identifiers and prose the same way everywhere, so
  ranking, evidence, and symbol matching agree on terms. Underscores
  and camel case split, stopwords drop, light stemming folds plurals.
- `index` builds a `RepoIndex` from a directory walk or from in memory
  files. The in memory path is what the fixture and tests use, so
  evaluation is hermetic. Symbol extraction is line based per language
  keyword tables; imports are captured as target strings.
- `rank` combines term frequency inverse document frequency over file
  content with symbol name and path boosts. Test files are down
  weighted for issue ranking but stay visible. Evidence lines are the
  highest term density lines, cited with path and line number.
- `plan` assembles the work plan. Confident source files (score at
  least 55 percent of the top file, at most three) drive test
  selection; weaker matches remain context. Risks are named when
  coverage is missing, the ranking is close, or the touched surface is
  wide.
- `patch` owns the proposal format. Validation is total: paths must
  stay inside the repository, ranges must fall inside indexed files,
  edits must not overlap. The diff preview is a pure render.
- `testsel` selects tests by symbol mention with identifier
  boundaries, by import edge, or by naming convention.
- `review` builds the checklist from the proposal and the index, with
  pass, warn, or block per item.
- `gate` is the only module that mutates anything, and only an in
  memory file map. Its state machine and audit trail make the zero
  unapproved writes invariant directly testable.
- `fixture` holds the sample store repository: payments, ledger,
  money, auth, sessions, cart, pricing, notify, search, inventory,
  plus four test files.
- `evaluate` runs labeled tasks through rank, plan, test selection,
  and a gate probe, and reports the metrics with pass gates.

## Contracts

Functions that other modules rely on state requires and ensures
contracts in doc comments. Examples: `rank_files` ensures sorted,
deduplicated, positive scores; `validate_path` ensures accepted paths
are relative and segment safe; `ApprovalGate::apply` ensures the file
map is untouched unless the state is Approved. Debug assertions check
the cheap invariants at runtime, and property style tests check the
gate and ranking invariants across many inputs.

## Design choices

- Zero external crates. The whole pipeline is standard library, so
  builds are reproducible offline and the audit surface stays small.
- Deterministic by default. No model call, no randomness outside the
  seeded property tests, no clock reads in ranking or planning. The
  same index and issue always produce the same plan.
- Evidence over assertion. Ranked files cite lines, the checklist
  names its reasons, and the gate audits every transition, so a human
  approver can verify before approving.
- Writes are the guarded exit. Everything before the gate is advice:
  indexing, ranking, planning, proposing, and reviewing change
  nothing.
