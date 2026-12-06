# Evidence

What was measured, how to repeat it, and what it does not show. Everything here was run on commit `802f125` (the code has not changed since). Numbers are from one machine and one run; where time is given it is a rough figure, not a benchmark.

## E1. Why the rule engine reads the syntax tree and not the text

**Question.** Would `grep` have been enough for R1 (`unwrap` / `expect`) and R2 (`+`)?

**Method.** The unit test `test_rules` in `crates/anchor-lint/src/lib.rs` has a 16-line sample (constant `SRC`) built to contain the hard cases: the word `unwrap` inside a string and inside a comment, `checked_add`, a `+` inside a logging macro, a `+` between two constants, a `#[cfg(test)]` module, a `#[test]` function. I wrote the sample to a file and ran a text search on it, then ran `anchor-lint` on it.

```sh
grep -nE '\.(unwrap|expect)\(' sample.rs        # lines 2 3 4 15
grep -nE '[^+]\+[^+]|\+=' sample.rs              # lines 4 5 7 8 9 16
cargo run -p anchor-lint -- <folder with sample.rs>
```

**Result.**

| | grep | syntax tree (anchor-lint) | correct |
|---|---|---|---|
| R1 lines | 2, 3, 4, 15 | 2, 3 | 2, 3 |
| R2 lines | 4, 5, 7, 8, 9, 16 | 5, 7, 8, 9 | 5, 7, 8, 9 |
| R3 | cannot be done by one-line search (the `/// CHECK:` comment is on the line before the field) | 11 | 11 |

Text search gives 2 wrong lines for R1 (line 4: the words are in a string and a comment; line 15: test code) and 2 wrong lines for R2 (line 4 again; line 16: test code). The syntax tree gives none on this sample.

**What this does not show.** The sample was written by me to contain these cases, so it proves the engine handles them, not that they are common. It is one sample, not a measured rate on real code.

## E2. A real run on code I did not write

**Method.** I ran the `anchor-lint` binary on the `programs/` folder of a public Anchor example, `deepesh-sr/Dev3pack-Counter-example-program-`, commit `a054a93`: 287 lines of Rust.

```sh
cargo build --release -p anchor-lint
./target/release/anchor-lint <clone>/programs
```

**Result.** 4 findings, about 4 ms, exit code 1.

| Where | Rule | What it is | Real problem? |
|---|---|---|---|
| `counter/src/lib.rs:28` | R2 | `ctx.accounts.counter.count += 1;` inside the `increment` instruction | Not here: lines 23 to 26 check `count < MAX_COUNT` with `require!` first. The engine cannot see that. This is the case the triage layer is for: it is in a handler and touches a counter, so a human must look and decide |
| `counter/tests/test_initialize.rs:23, 24, 48` | R1 | `.unwrap()` | No. It is in a helper function `setup()` in a test file. The function is not marked `#[test]`, so the engine does not skip it |

**What this shows.** 3 of 4 findings (75 %) are noise from one cause: code under `tests/` that is not marked `#[test]`. The only finding in production code is a true "look here" that turns out to be guarded. That is one small repository, so this is an example, not a false-positive rate. It does show a concrete weakness: skipping files under `tests/` is not implemented, and I have not decided whether it should be in the engine or in the enrichment step (see DECISIONS.md, D6).

## E3. The tests and the quality gates

```sh
cargo test                                  # 3 tests pass, one per crate
cargo clippy --all-targets -- -D warnings   # no warnings
cargo fmt --check                           # clean
```

The 3 passing tests are: `test_rules` (engine), `test_priority_boundaries` (thresholds 9 and 6), and `test_cli_help_and_scan_stub` in `tests/cli.rs` (`--help` succeeds; `scan .` exits 2 with the "not implemented" message).

The tool run on its own source (`anchor-lint crates`) gives 1 finding: `total += 1` in `crates/anchor-lint/src/main.rs:49`, a counter of findings that cannot realistically overflow. There is no `unwrap` or `expect` outside tests, so the tool passes its own R1. I left the R2 hit as it is and did not hide it with a rewrite.

**What this does not show.** The checks V1 to V10 from the specification cannot be run yet: the sample project `fixtures/vault/` does not exist, and scoring, fingerprint, state and report are not written. Only V9 (quality gates) can be run today, and it passes.

## E4. The dependency picture

`Cargo.lock` has two versions of `syn`: 2.0.119, used by `anchor-lint`, and 3.0.10, which comes from `clap_derive`. I did not choose the second one; `clap` pulls it in. Compiling both costs build time and nothing else. I left it alone because forcing one version would mean pinning `clap`, which is worse.
