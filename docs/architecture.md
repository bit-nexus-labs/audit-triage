# Architecture

This page describes what `audit-triage` is made of and what happens to one finding. It is checked against the code at the week 6 `scan` commit (it was first written for commit `802f125`, where the commands were stubs). Where a part is only planned, it is marked **planned** and drawn with a dashed line. Nothing planned is described as working.

## 1. The picture

A rendered copy is in [architecture.png](architecture.png).

```mermaid
flowchart LR
    U([auditor]) -->|"audit-triage scan / report / mark"| CLI

    CLI["triage-cli<br/>binary audit-triage<br/>clap: parses arguments<br/><b>scan works; report and mark exit 2</b>"]
    CORE["triage-core<br/>library<br/><b>works: Priority, scoring with reasons</b>"]
    LINT["anchor-lint library<br/>syn parses source, rules R1 R2 R3<br/>returns findings with context<br/><b>works</b>"]
    LBIN["anchor-lint binary<br/>walks files, prints findings<br/><b>works</b>"]

    CLI -->|"scan: lint_source_with_context per file"| LINT
    CLI -->|"scan: score_finding"| CORE
    CORE -->|"types Rule and Context"| LINT
    CLI -->|"ranked findings with reasons, exit 0 / 1 / 2"| U
    CLI -.->|"planned: fingerprint, state, report"| CORE
    LBIN -->|"calls lint_source per file"| LINT
    LBIN -->|"path:line: [rule]"| U

    CORE -.->|"planned: reads / writes"| ST[(".triage/state.json")]
    CORE -.->|"planned"| REP["report.md / report.json"]
    REP -.-> U
```

Solid arrows work today (covered by the tests in [EVIDENCE.md](EVIDENCE.md), E3 and E5). Dashed arrows are planned in [SPEC.md](SPEC.md) and not written yet.

## 2. What each part owns

| Part | Owns | Does not own | State today |
|---|---|---|---|
| `anchor-lint` (library) | Turning one source string into findings: parsing with `syn`, rules R1, R2, R3, skipping test code. `lint_source` returns a set of `(line, rule)`; `lint_source_with_context` returns the same findings with the enclosing function, "public instruction handler" and "money-like name" (D10). Also lists the `.rs` files under a path | Printing, priorities, memory between runs | Works. Two tests (`test_rules`, `test_context`) |
| `anchor-lint` (binary) | Walking a directory (skips `target` and dot-folders), reading files, printing `path:line: [rule] message`, exit code 0 / 1 / 2 (2 wins over 1) | The rules themselves | Works |
| `triage-core` | Everything that is about a finding after it is found: score with its list of reasons, priority; later fingerprint, state, report. Pure functions over data. Uses the `Rule` and `Context` types of `anchor-lint` | Terminal, argument parsing | Priority, thresholds (9 and 6), `score_finding`. Three tests |
| `triage-cli` | Arguments, calling the other two, printing, exit codes. The only crate that touches the terminal | Rules, scoring | `scan <path>` works (ranked output, exit 0 / 1 / 2). `report`, `mark` and `scan --state` print a message and exit 2. Six tests |

The rule for the split is: **the library that finds things never prints; the core never reads the terminal; only the CLI talks to the user.** That is why `lint_source` takes a `&str` and returns data.

## 3. What happens to a message, step by step

Here "message" means one finding, for example `x.unwrap()` on line 12 of `lib.rs`.

**Works today (anchor-lint binary):**

1. The binary receives a path. It walks the folder, skips `target` and folders starting with a dot, and reads each `.rs` file.
2. For each file it calls `lint_source(src)`. This parses the text with `syn::parse_str::<syn::File>`. If the text is not valid Rust, the call returns an error and the binary reports the file and goes on.
3. A visitor walks the syntax tree. It looks at method calls (`unwrap`, `expect`), binary operators (`+ - *` and `+= -= *=` unless both sides are constants), macro arguments (logging macros are skipped), and structs with `#[derive(Accounts)]` (fields of type `AccountInfo` or `UncheckedAccount` without a `/// CHECK:` comment). Functions marked `#[test]` and modules marked `#[cfg(test)]` are skipped.
4. Each hit is stored as `(line, rule)` in a `BTreeSet`. The set removes duplicates and keeps a fixed order, so two runs give the same output.
5. The binary prints `path:line: [Rx] message`, the trimmed source line, the total, and sets the exit code: 2 if any file could not be read or parsed, otherwise 1 if there is at least one finding, otherwise 0. Files are sorted by path first, so the output order is fixed.

**Works today (`audit-triage scan`, week 6).** Steps 1 to 4 run through the library (`collect_rs_files`, `lint_source_with_context`), not through the `anchor-lint` binary. Then:

6. Enrich: the engine adds the enclosing function, whether it is a public handler inside `#[program]`, and whether the flagged expression has a money-like name.
7. Score: `score_finding` adds base points by rule (R3 5, R2 4, R1 3), 3 for a handler and 3 for a money-like name, and keeps each part as a named reason. Priority is High at 9 or more, Medium at 6 to 8, Low below.
8. Print: findings sorted by score (then file and line), each with its reasons, then a summary line. Exit code 2 if a file could not be read or parsed (the other files are still scanned), otherwise 1 if any finding is High, otherwise 0.

**Planned (not written yet):**

9. Fingerprint: `sha256(rule | relative path | function name | normalised line)`. No line number, so inserting blank lines does not change it.
10. Match against `.triage/state.json`. A known fingerprint keeps its status and note. An unknown one is `new`. A fingerprint that is gone is `fixed`.
11. Report: Markdown or JSON, grouped by priority, with the score reasons and a diff against the last run.

## 4. Differences between the picture and the specification

These are the places where the code today is not the same as what [SPEC.md](SPEC.md) said in week 2. They are also listed at the top of the SPEC.

- `Finding` is a tuple `(usize, Rule)`, not a struct with file, line, rule and snippet. The file and the line text are added by the caller.
- `report`, `mark` and `scan --state` exit with code 2, which the SPEC reserves for "run problem". For now this is on purpose: a script that calls an unfinished command must not think it succeeded.
- `fixtures/vault/` exists, but fingerprint, state and report do not, so checks V4 to V6 cannot run. See [EVIDENCE.md](EVIDENCE.md), E3 and E5.
- `triage-core` depends on `anchor-lint` (for `Rule` and `Context`); the SPEC had the core without dependencies (D10).
