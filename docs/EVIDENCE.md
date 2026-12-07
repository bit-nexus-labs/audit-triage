# Evidence

What was measured, how to repeat it, and what it does not show. E1 to E4 were run on commit `802f125`; E5 and the changes to E2 and E3 were added in week 6 (see the `scan` commit). Numbers are from one machine and one run; where time is given it is a rough figure, not a benchmark.

## E1. Why the rule engine reads the syntax tree and not the text

**Question.** Would `grep` have been enough for R1 (`unwrap` / `expect`) and R2 (`+`)?

**Method.** The unit test `test_rules` in `crates/anchor-lint/src/lib.rs` has a 16-line sample (constant `SRC`) built to contain the hard cases: the word `unwrap` inside a string and inside a comment, `checked_add`, a `+` inside a logging macro, a `+` between two constants, a `#[cfg(test)]` module, a `#[test]` function. The sample was copied into a file, a text search was run on it, then `anchor-lint`.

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

**What this does not show.** The sample is built to contain these cases, so it shows that the engine handles them, not that they are common. It is one sample, not a measured rate on real code.

## E2. A real run on code I did not write

**Method.** The `anchor-lint` binary was run on the `programs/` folder of a public Anchor example, `deepesh-sr/Dev3pack-Counter-example-program-`, commit `a054a93`: 287 lines of Rust.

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

**Same repository with `scan` (week 6).** `audit-triage scan <clone>/programs` on the same commit gives the same 4 findings, now ranked: `counter/src/lib.rs:28` first, Medium (7 = 4 for R2 + 3 for a public handler; `count` is not a money-like name), then the three `setup()` helpers, Low (3 each). Exit code 0, because nothing is High. The noise is not removed (D6 is still open) but it is at the bottom of the list. The guard (`require!`) is still invisible to the tool.

## E3. The tests and the quality gates

```sh
cargo test --workspace                      # 11 tests pass
cargo clippy --all-targets -- -D warnings   # no warnings
cargo fmt --check                           # clean
```

The 11 passing tests (week 6): engine 2 (`test_rules`, `test_context`); core 3 (`test_priority_boundaries`, `test_score_parts_add_up`, `test_handler_money_is_high_helper_is_low`); CLI 6 (`--help` and the `report` stub; scan output equals `fixtures/vault/EXPECTED.txt`, twice; a clean directory exits 0; a missing path exits 2; a broken file exits 2 while the other file is still scanned; `--state` is refused). At commit `802f125` there were 3 tests, one per crate.

The tool run on its own `crates` folder (`audit-triage scan crates`) gives 3 findings, all Low: `total += 1` in `crates/anchor-lint/src/main.rs:32` (a counter of findings that cannot realistically overflow) and two `.unwrap()` in helper functions of `crates/triage-cli/tests/cli.rs` (`bin`, `scratch`), which is the same noise as in E2 and D6, now on this repository's own code. There is no `unwrap` or `expect` in non-test code, so the tool passes its own R1 outside test helpers. The hits are left as they are and are not hidden with a rewrite.

**What this does not show.** Of the specification's checks, V4 to V6 (fingerprint, memory, diff) cannot be run: fingerprint, state and report are not written. V10 needs a measured false-positive rate on real repositories, and only one small repository was run (E2).

## E4. The dependency picture

`Cargo.lock` has two versions of `syn`: 2.0.119, used by `anchor-lint`, and 3.0.10, which comes from `clap_derive`. I did not choose the second one; `clap` pulls it in. Compiling both costs build time and nothing else. I left it alone because forcing one version would mean pinning `clap`, which is worse.

## E5. The vault sample and the scan command (week 6)

**Question.** Does `scan` rank findings as a reader would expect, on a sample where the right answer is known in advance?

**Method.** `fixtures/vault/src/lib.rs` (44 lines) is a small Anchor-style program with two handlers (`deposit`, `withdraw`) in a `#[program]` module, an `Accounts` struct, a helper function and a `#[cfg(test)]` module. It was written to contain six findings, listed in advance. The output of `audit-triage scan fixtures/vault` was then saved as `fixtures/vault/EXPECTED.txt` after reading each line against that list, and the test `test_scan_matches_expected_and_is_deterministic` compares the real output with the file byte by byte, twice.

```sh
cargo run -p triage-cli -- scan fixtures/vault
```

**Result.**

| Line | Rule | Score | Priority | Why |
|---|---|---|---|---|
| 9 `vault.balance += amount` | R2 | 10 | High | 4 + handler 3 + money-like name 3 |
| 17 `vault.balance -= amount` | R2 | 10 | High | same; line 16 checks `balance >= amount` with `require!`, the tool cannot see it |
| 18 `...fee_bps.unwrap()` | R1 | 9 | High | 3 + handler 3 + money-like name (`fee`) 3 |
| 10 `vault.counter += 1` | R2 | 7 | Medium | 4 + handler 3, no money-like name |
| 29 `pub treasury: UncheckedAccount` | R3 | 5 | Low | 5 only; the field `oracle` on line 31 has a `CHECK:` comment and is not reported |
| 35 `i * width + 1` | R2 | 4 | Low | 4, in a helper, no money name |

The `msg!` call on line 19 and the `#[cfg(test)]` module are not reported. Exit code 1 (there are High findings).

**What this shows.** The same rule (R2) gets 10, 7 or 4 depending on where it is and what it touches, which is what the scoring was meant to do. Every score is the sum of the parts printed below it.

**What this does not show.** The sample was built to contain these cases, so it shows that the scoring handles them, not that they are common (the same limit as E1). `EXPECTED.txt` is the tool's own output, checked by eye, so the test guards against regressions and does not prove the ranking is right. The weights are a guess (D5). Two weaknesses are visible: line 17 scores High although it is guarded, and the unchecked account on line 29 scores Low, below the counter increment on line 10.
