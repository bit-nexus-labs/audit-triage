# Demo script

Planned length: **2 minutes 20 seconds**. The recording of the demo working is in the repository as `demo.cast` (a terminal recording made with `asciinema`; play it with `asciinema play demo.cast`).

## Recording

- File: `demo.cast`, made with `asciinema` 2.4.0 in a terminal of 120 by 30 characters.
- **Recorded length: 0:40** (40.5 seconds). It shows steps 2, 4 and 5 only: the three commands, typed one after another with a pause to read each output. There is no sound and no spoken part; the opening sentence, steps 1, 3 and 6 and the "What I say" column belong to the live demo. The planned live length is 2:20; the limit is 3:10.
- The outputs in the recording are the real outputs of the commands above; I checked that the two scan outputs are identical to a fresh run, and the first one to `fixtures/vault/EXPECTED.txt`.
- One edit was made after recording: the shell prompt and the window title showed the real user and machine names, and they were replaced with `user@host`, so the personal names are not published. Nothing else in the file was changed.

## Opening sentence

> `audit-triage` takes the raw findings of a lint for Anchor programs and puts them in the order a security auditor should read them, with the reason for each position.

## Before the demo (not timed)

Done once, so that nothing in the timed part needs the network or a long build.

```sh
git clone https://github.com/bit-nexus-labs/audit-triage
cd audit-triage
cargo build --release -p triage-cli
git clone https://github.com/deepesh-sr/Dev3pack-Counter-example-program- /tmp/counter-example
git -C /tmp/counter-example checkout a054a93
```

The last two lines fetch a public Anchor example, the one used in [docs/EVIDENCE.md](docs/EVIDENCE.md), E2.

## Steps

| # | Time | Command | What I say |
|---|---|---|---|
| 1 | 0:10 | (the opening sentence) | |
| 2 | 0:35 | `./target/release/audit-triage scan fixtures/vault` | "This is a small sample program with a deposit and a withdraw instruction. The tool finds six things and sorts them. The first line is a `+=` on a balance inside an instruction: score 10, and under it the three parts, so you can see why: 4 for unchecked arithmetic, 3 for being in a public instruction, 3 for a money-like name." |
| 3 | 0:25 | (no command, point at the findings `src/lib.rs:9`, `:10` and `:35`) | "The same rule, unchecked arithmetic, scores 10 here, 7 here, and 4 in a helper at the bottom. That is the whole idea: the auditor reads the 10 first. The `msg!` call and the test module are not reported." |
| 4 | 0:40 | `./target/release/audit-triage scan /tmp/counter-example/programs` | "A real example I did not write. Four findings. The one in production code is first: a counter increment in an instruction, Medium. The three below are `unwrap` in a helper of a test file; they are noise, and they are at the bottom. The tool does not remove them yet; I know that, it is decision D6." |
| 5 | 0:15 | `./target/release/audit-triage report fixtures/vault; echo "exit $?"` | "Here is what does not exist yet: the report, and the memory of decisions between runs. The command says so and exits 2, so a script does not think it worked." |
| 6 | 0:15 | (the closing sentence) | |

## Closing sentence

> It ranks and explains; remembering my decisions between runs and the report are the next milestones, and the two weaknesses I know are written in `docs/EVIDENCE.md`: a line guarded by a check still scores High, and an unchecked account alone scores Low.

## If the live run fails

If the build or a command fails, say so, say what I know about the cause, and play the recording: `asciinema play demo.cast`. It shows the same commands and output. The recording is the fallback; the live run is the proof.

## Expected output, so a difference is noticed

- Step 2 matches [`fixtures/vault/EXPECTED.txt`](fixtures/vault/EXPECTED.txt) exactly and exits with code 1 (a test checks this).
- Step 4 prints `4 finding(s): 0 High, 1 Medium, 3 Low` and exits with code 0.
- Step 5 prints "not implemented yet" and `exit 2`.
