# audit-triage

A command-line tool that turns raw lint findings from Anchor (Solana) programs into a prioritised, persistent, reportable list for a security auditor.

## Status

Honest picture at this commit:

| Part | State |
|---|---|
| Rule engine `anchor-lint` (R1 may panic, R2 unchecked arithmetic, R3 account without `CHECK:`) | **Works.** Library plus small binary, one test, run on a real repository (see [docs/EVIDENCE.md](docs/EVIDENCE.md)) |
| `triage-core` (priority, scoring, fingerprint, state, report) | **Only the priority type and its two thresholds.** The rest is specified, not written |
| `triage-cli` (`scan`, `report`, `mark`) | **Argument parsing works; every command prints "not implemented yet" and exits 2** |
| Sample project `fixtures/vault/` and checks V1 to V10 | **Not written.** Only V9 (quality gates) can be run today |

So this is a working rule engine inside a scaffold of the full tool. The specification is in [`docs/SPEC.md`](docs/SPEC.md); the top of it says what changed since week 2 and why.

## How to Build and Run

```sh
cargo build
cargo test
cargo run -p anchor-lint -- <path to a Rust project>      # works today
cargo run -p triage-cli -- --help                          # parses arguments, commands are stubs
```

## Documents

- [Architecture](docs/architecture.md): the parts, the arrows, what each part owns, what happens to a finding step by step ([picture](docs/architecture.png)).
- [Specification](docs/SPEC.md): the plan, with "what changed and why" at the top.
- [Decisions](DECISIONS.md): choices, options, costs, what would change my mind.
- [Evidence](docs/EVIDENCE.md): what was measured and what it does not prove.
- [Presentation notes](docs/PRESENTATION.md): what I say, in what order.

## Plan and Milestones

- [ ] **M1.** Split anchor-lint into library plus binary (done); `Finding` with span (not done: a finding is `(line, rule)` today, see D3 in DECISIONS.md); tests still green (done).
- [ ] **M2.** Enrichment and scoring, with the reasons list.
- [ ] **M3.** Fingerprint and the state file, `mark` and `scan`.
- [ ] **M4.** Markdown and JSON report, diff section.
- [ ] **M5.** Failure modes, real-world run, README with measured results.

## Crate Layout

| Crate | Kind | Responsibility |
|---|---|---|
| `anchor-lint` | library (+ its own small binary, kept) | `lint_source(src)` returns a set of `(line, rule)`. No printing in the library. The binary walks files and prints. |
| `triage-core` | library | Everything about a finding after it is found: context, scoring, fingerprint, state, report (today only `Priority` and `priority_from_score`). Pure functions over data. |
| `triage-cli` | binary `audit-triage` | Argument parsing, reading files, calling `triage-core`, printing, exit codes. The only place that touches the terminal. |

## Technologies

Every direct dependency, tool and protocol, with the version in `Cargo.lock`, the reason, and what I did not choose. "Planned" means it is in the specification but **not in `Cargo.toml` yet**.

| Technology | Version | Where | Why | Not chosen, and why |
|---|---|---|---|---|
| Rust, stable toolchain, edition 2021 | stable | all | The programs under audit are Rust, the course is Rust, and one static binary is easy for an auditor to run | Python or TypeScript: faster to write, but then the tool needs a runtime and cannot reuse `syn` |
| Cargo workspace, resolver 2 | n/a | root | One build and one lockfile for three crates; each crate can be tested alone | Three separate repositories: versions would drift |
| `syn` | 2.0.119 (features `full`, `visit`) | `anchor-lint` | Parses Rust source into a tree, so rules can tell code from strings and comments. `visit` gives the tree walker | Regex or `grep`: wrong on strings, comments, macros (measured, E1 in docs/EVIDENCE.md). `rustc` lints: much heavier to set up and tied to a compiler version |
| `proc-macro2` | 1.0.107 (feature `span-locations`) | `anchor-lint` | Gives line numbers for tokens outside a procedural macro; the `span-locations` feature is what turns that on | None: without it `syn` spans have no line numbers |
| `clap` | 4.6.9 (feature `derive`) | `triage-cli` | Three subcommands with options (`--state`, `--out`, `--format`, `--note`); gives `--help` for free | Hand-written argument parsing: it was fine for one argument in the first version, but for three commands it is longer and worse |
| `anyhow` | 1.0.104 | `triage-cli` | Errors with a message of context ("reading state file X: ..."). **Declared but not used yet** (see D7 in DECISIONS.md): declared with the workspace scaffold, as the specification lists it; the code that uses it is milestone M2 | `thiserror`: good for a library with its own error types, which a binary does not need; plain `Box<dyn Error>`: no context chain |
| `anchor-lint`, `triage-core` | path dependencies | `triage-cli` | The CLI calls the engine and the core. **Declared but not used yet**: declared with the workspace scaffold, as the specification describes; the code that uses them is milestone M2 | n/a |
| `assert_cmd` | 2.2.2 (dev) | `triage-cli` tests | Runs the built binary and checks exit code and output, which is what the CLI test needs. I chose it in my week-2 specification so the test can run the real binary | `std::process::Command` by hand: I would have to find the path of the built binary myself |
| `serde`, `serde_json` | planned | `triage-core` | The state file and the JSON report: the standard way, readable and diffable in git | Hand-written JSON: error-prone; TOML or a database: less standard for a list of records, or too heavy |
| `sha2` | planned | `triage-core` | A fingerprint must be the same on every machine and Rust version; the standard library hasher does not promise that | `std::hash`: not stable across versions |
| `tempfile` | planned (dev) | tests | Tests that run the binary on a temporary copy of a sample project | Writing into the repository: leaves files behind |
| `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check` | n/a | quality gates | Check V9 in the specification; run before every commit | n/a |
| Git and GitHub | n/a | repository | History and the place the work is reviewed | n/a |
| Mermaid | n/a | docs | The architecture picture is text in a Markdown file, so it can change in the same commit as the code | A drawing tool: the picture drifts away from the code |

`Cargo.lock` also contains `syn` 3.0.10. I did not choose it; `clap_derive` pulls it in (E4 in docs/EVIDENCE.md).

## What I would do differently

In order of how much it would have helped:

1. **Write the sample project and the list of expected findings first.** The specification promises `fixtures/vault/` and ten checks, but I started with the workspace scaffold and the fixture does not exist, so I cannot say whether the tool works as specified. If the fixture and `EXPECTED.txt` had come first, every later step would have had a test to pass or fail.
2. **Measure on two or three real repositories before writing the scoring.** The one real run I did (E2) found that 3 of 4 findings were noise from `tests/` helpers. I wrote scoring weights in the spec without that knowledge. Real data first would have made the weights and the test-code rule (D6) a measurement and not a guess.
3. **Add a dependency in the same commit as its first use.** I declared `anyhow` and two path dependencies in `triage-cli` before using them (D7). Cargo does not warn about it, so I only saw it when I had to give a reason for every dependency. A rule "no dependency without a line of code that uses it" is cheap to follow and easy to check.

## How this was made

The rule engine comes from an earlier project of mine, `anchor-lint-v2`. The specification, the workspace scaffold and the documents were drafted with help from AI assistants: Claude (Anthropic) for the specification and these documents, Gemini in Antigravity for code changes and commits. I read what they wrote, I decide what stays, and I am responsible for every sentence in this repository.
