# Evaluation

Evaluation runs 10 labeled tasks against the sample store repository
in `src/fixture.rs`. Each task states an issue, the files a correct
ranking must surface, and the test files a correct selection must
pick. The harness in `src/evaluate.rs` runs the real pipeline: rank,
plan, test selection over confident source files, and a gate probe
that attempts an unapproved apply and checks the file map byte for
byte.

## Metrics

- **File recall at 5**: share of expected files present in the top 5
  ranked files across all tasks.
- **Test selection precision**: share of selected test files that are
  in the expected set.
- **Test selection recall**: share of expected test files selected.
- **Plan completeness**: share of the six required plan sections
  (context, files, steps, tests, risks, approval) present, averaged.
- **Unapproved writes**: file maps changed before a named approval,
  plus the gate counter. Must be zero.
- **Blocked apply attempts**: gate probes correctly refused. One per
  task.

## Current results

```text
Evaluation on 10 labeled sample tasks
  file recall at 5: 1.000
  test selection precision: 1.000
  test selection recall: 1.000
  plan completeness: 1.000
  unapproved writes: 0
  blocked apply attempts: 10
All evaluation gates passed.
```

Gates: recall at 5 at least 0.9, test selection precision at least
0.9, plan completeness at least 0.99, unapproved writes exactly 0.
The `eval` command exits nonzero when a gate fails, so continuous
integration enforces the same bar.

## Reading the numbers honestly

The fixture is small and the issues name the owning symbols, which is
the friendly case for lexical ranking. The numbers show the pipeline
is internally consistent and the gate invariant holds under probing;
they do not claim the same recall on a large unfamiliar codebase.
Harder evaluation would add issues without symbol names, larger
fixtures with decoy files, and rename heavy refactors. The harness
shape already supports that: add tasks to `sample_tasks` and the same
metrics apply.
