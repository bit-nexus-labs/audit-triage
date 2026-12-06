# Architecture

This page describes what `audit-triage` is made of and what happens to one finding. It is checked against the code at commit `802f125` plus the documents of this hand-in. Where a part is only planned, it is marked **planned** and drawn with a dashed line. Nothing planned is described as working.

## 1. The picture

A rendered copy is in [architecture.png](architecture.png).

```mermaid
flowchart LR
    U([auditor]) -->|"audit-triage scan / report / mark"| CLI

    subgraph WS["Cargo workspace"]
        direction LR
        CLI["triage-cli<br/>binary audit-triage<br/>clap: parses arguments<br/><b>today: every command exits 2</b>"]
        CORE["triage-core<br/>library, no dependencies<br/><b>today: Priority and its thresholds</b>"]
        LINT["anchor-lint library<br/>syn parses source, rules R1 R2 R3<br/><b>works</b>"]
        LBIN["anchor-lint binary<br/>walks files, prints findings<br/><b>works</b>"]
    end

    CLI -.->|"planned: calls lint_source on each file"| LINT
    CLI -.->|"planned: score, fingerprint, state, report"| CORE
    LBIN -->|"calls lint_source per file"| LINT
    LBIN -->|"path:line: [rule]"| U

    CORE -.->|"planned: reads / writes"| ST[(".triage/state.json")]
    CORE -.->|"planned"| REP["report.md / report.json"]
    REP -.-> U
```

Solid arrows work today (the library is covered by a test, the file walk and printing by hand runs, see [EVIDENCE.md](EVIDENCE.md)). Dashed arrows are planned in [SPEC.md](SPEC.md) and not written yet.

## 2. What each part owns

| Part | Owns | Does not own | State today |
|---|---|---|---|
| `anchor-lint` (library) | Turning one source string into a set of `(line, rule)` findings: parsing with `syn`, rules R1, R2, R3, skipping test code | Reading files, printing, priorities, memory between runs | Works. One test (`test_rules`) |
| `anchor-lint` (binary) | Walking a directory (skips `target` and dot-folders), reading files, printing `path:line: [rule] message`, exit code 0 / 1 / 2 (2 wins over 1) | The rules themselves | Works |
| `triage-core` | Everything that is about a finding after it is found: context, score, priority, fingerprint, state, report. Pure functions over data | Terminal, argument parsing | Only `Priority`, `priority_from_score` and the two thresholds (9 and 6). One test |
| `triage-cli` | Arguments, calling the other two, printing, exit codes. The only crate that touches the terminal | Rules, scoring | Argument parsing for `scan`, `report`, `mark` works. Each command prints "not implemented yet" and exits 2. One test (`--help` works, `scan` exits 2) |

The rule for the split is: **the library that finds things never prints; the core never reads the terminal; only the CLI talks to the user.** That is why `lint_source` takes a `&str` and returns data.

## 3. What happens to a message, step by step

Here "message" means one finding, for example `x.unwrap()` on line 12 of `lib.rs`.

**Works today (anchor-lint binary):**

1. The binary receives a path. It walks the folder, skips `target` and folders starting with a dot, and reads each `.rs` file.
2. For each file it calls `lint_source(src)`. This parses the text with `syn::parse_str::<syn::File>`. If the text is not valid Rust, the call returns an error and the binary reports the file and goes on.
3. A visitor walks the syntax tree. It looks at method calls (`unwrap`, `expect`), binary operators (`+ - *` and `+= -= *=` unless both sides are constants), macro arguments (logging macros are skipped), and structs with `#[derive(Accounts)]` (fields of type `AccountInfo` or `UncheckedAccount` without a `/// CHECK:` comment). Functions marked `#[test]` and modules marked `#[cfg(test)]` are skipped.
4. Each hit is stored as `(line, rule)` in a `BTreeSet`. The set removes duplicates and keeps a fixed order, so two runs give the same output.
5. The binary prints `path:line: [Rx] message`, the trimmed source line, the total, and sets the exit code: 2 if any file could not be read or parsed, otherwise 1 if there is at least one finding, otherwise 0. Files are sorted by path first, so the output order is fixed.

**Planned (not written yet):**

6. `triage-cli scan` does steps 1 to 4 through the library, not through the binary.
7. Enrich: find the enclosing function, whether it is a public handler inside `#[program]`, whether the line touches a money-like name.
8. Score: base points by rule, plus points for handler and for money. Priority High / Medium / Low from the thresholds that already exist in `triage-core`.
9. Fingerprint: `sha256(rule | relative path | function name | normalised line)`. No line number, so inserting blank lines does not change it.
10. Match against `.triage/state.json`. A known fingerprint keeps its status and note. An unknown one is `new`. A fingerprint that is gone is `fixed`.
11. Report: Markdown or JSON, grouped by priority, with the score reasons and a diff against the last run.

## 4. Differences between the picture and the specification

These are the places where the code today is not the same as what [SPEC.md](SPEC.md) said in week 2. They are also listed at the top of the SPEC.

- `Finding` is a tuple `(usize, Rule)`, not a struct with file, line, rule and snippet. The file and the line text are added by the caller.
- The CLI stubs exit with code 2, which the SPEC reserves for "run problem". For now this is on purpose: a script that calls an unfinished command must not think it succeeded.
- `fixtures/vault/` does not exist yet, so checks V1 to V10 cannot be run in full. See [EVIDENCE.md](EVIDENCE.md) for what was measured instead.
- `triage-cli` lists `anyhow`, `anchor-lint` and `triage-core` in its `Cargo.toml` but the code does not use them yet. They are there because the next milestone needs them.
