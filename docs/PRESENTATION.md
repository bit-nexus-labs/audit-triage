# Presentation notes

About four minutes. Each part has what to say and what to show. Say plainly what is done and what is not; the repository says the same.

## 1. The problem (30 seconds)

*Show: the first lines of SPEC section 1.*

A security auditor gets hundreds of lint findings from an Anchor program. The list is flat, has no memory between runs, and is not a report. `audit-triage` is meant to turn that list into a prioritised, persistent, reportable one. It does not find new kinds of bugs.

## 2. Where the project stands (30 seconds)

*Show: the Status table in the README.*

The rule engine works. The rest of the tool is specified but not written: only the priority thresholds exist in the core, and the three commands are stubs that exit 2. I say this first so nothing later sounds bigger than it is.

## 3. The architecture (60 seconds)

*Show: the picture in docs/architecture.png.*

Three crates. `anchor-lint` finds: it reads a source string and returns a set of line and rule. `triage-core` will decide: score, fingerprint, state, report. `triage-cli` is the only part that talks to the user. Solid arrows work; dashed arrows are planned. The rule behind the split: the library that finds never prints, so I can test a rule with a string.

## 4. One finding, step by step (45 seconds)

*Show: section 3 of docs/architecture.md.*

Take `x.unwrap()`. The binary walks the folder and reads the file. `syn` parses it. A visitor sees a method call named `unwrap` outside test code. The pair line and rule goes into a sorted set. The binary prints it. Planned: the core adds context, a score, a fingerprint without the line number, matches it with the state file, and puts it in the report.

## 5. Two things I can prove (45 seconds)

*Show: docs/EVIDENCE.md, E1 and E2.*

- Syntax tree against text search: on a 16-line sample, text search gives 2 wrong lines for each of two rules; the tree gives none.
- A real repository, 287 lines: 4 findings in about 4 ms. One is a real "look here" that is guarded by a check. Three are noise from a helper in a `tests/` file. This changed my plan for test code.

## 6. What I would do differently (30 seconds)

*Show: the last section of the README.*

First the sample project and expected findings, then the code. Second, measure on real repositories before writing scoring weights. Third, add a dependency only when the code uses it.

## Questions I should be ready for

- **Is the tool finished?** No. The engine is. Scoring, fingerprint, state and report are not written; the specification and the milestones say so.
- **Why not grep?** E1 shows the cases where it is wrong, and R3 cannot be done on one line at all.
- **Why does the CLI exit 2 now?** So a script does not think an unfinished command worked. It overlaps with the meaning "run problem" until M2 (D8).
- **Which of the two measured decisions are you most sure of?** D1 (syntax tree) and D2 (library does not print). Both have a test or a measurement; D4 and D5 are only reasoning so far.
- **Why does `Cargo.lock` have two versions of `syn`?** `clap` brings the second one; I did not choose it (E4).
