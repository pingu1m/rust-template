# Code quality

How code in this template should read, and what checks it. The rule behind every section: if a
machine can check it, a lint, `tidy` or a test does; what's left is a short list of review
questions. Each rule is tagged with its evidence: **official** (Rust API Guidelines, Clippy
docs), **guideline** (one organization's documented opinion, mostly Microsoft's Pragmatic Rust
Guidelines), or **study** (measured data). Most rules here are convention, not measurement; the
"what we know about AI-written code" section is the measured part.

## Naming

| Rule | Example | Checked by | Evidence |
|---|---|---|---|
| `snake_case` functions, modules, locals; `UpperCamelCase` types, traits, variants; `SCREAMING_SNAKE_CASE` constants | `Amount`, `checked_add`, `MAX_PRODUCTION_LINES` | rustc casing lints | official (RFC 430) |
| Acronyms are one word | `Uuid`, `HttpClient`, not `UUID`, `HTTPClient` | `clippy::upper_case_acronyms` | official |
| Conversions say their cost: `as_` free borrow→borrow, `to_` expensive, `into_` consumes | `as_str`, `to_string`, `into_inner` | `clippy::wrong_self_convention` | official (C-CONV) |
| Getters drop `get_` | `balance()`, not `get_balance()` | review | official (C-GETTER) |
| Iterators are `iter`, `iter_mut`, `into_iter` | | review | official (C-ITER) |
| No abbreviations; units last | `timeout_ms_max`, not `tmo` | review | house standard |
| No weasel words in type names | `Bookings`, not `BookingManager`; `Builder`, not `Factory`; avoid `Service`, `Manager`, `Helper`, `Util` | review | guideline (M-WEASEL-WORDS) |
| Short names: at most two short words where possible | `AppConfig`, not `GlobalApplicationConfiguration` | review | guideline (M-SHORT-NAMES) |
| Domain words from the spec | `Withdrawn`, `CommandId` as in the spec in `specs/` | review | DDD ubiquitous language |

## Meaning in types, not primitives

| Rule | Checked by |
|---|---|
| Newtypes for ids, money, units (`Amount`, `CommandId`) | review; the core's `arithmetic_side_effects` deny forces checked math on them |
| No `bool` parameters: an enum names both cases (`Depth::Direct`/`Depth::WholeTree`) | `fn_params_excessive_bools` with `max-fn-params-bools = 0` |
| No structs of flags | `struct_excessive_bools` |
| No `Option` argument used as a mode switch | review (C-CUSTOM-TYPE) |
| State as an enum, so impossible states can't be built (`Status::Open { balance }`) | exhaustive `match`, `wildcard_enum_match_arm` |
| Strings parsed into types at the edge, never passed around raw | review; `cli::parse_command` is the example |

## Code smells and what catches them

From Fowler and Beck's *Refactoring* catalog, mapped to Rust.

| Smell | What it looks like here | Caught by |
|---|---|---|
| Long function | Over 70 lines | `too_many_lines` (threshold 70) |
| Deep nesting | Logic four blocks deep | `excessive_nesting` (threshold 4) |
| Long parameter list | Eight or more parameters | `too_many_arguments` (default 7) |
| Primitive obsession | `u64` money, `String` ids | review; newtypes |
| Flag argument | `fn run(x, dry: bool)` | `fn_params_excessive_bools` |
| Complex types | Nested generics nobody can read | `type_complexity` |
| Large file | Over 800 lines before tests | `xtask tidy` |
| Duplicated code (local) | Identical `match` arms or `if` branches, statements repeated in every branch | `match_same_arms`, `if_same_then_else`, `branches_sharing_code` (nursery, enabled in `Cargo.toml`) |
| Duplicated code (across files) | The same helper written twice | **review**; no clone detector is in the gate. Token clone tools (cargo-dupes, jscpd) are argued, not shown, to miss the same-logic-different-words copies agents write |
| Dead code and unused dependencies | | `dead_code`, cargo-machete, cargo-shear |
| Magic number | A bare `86_400` | `xtask tidy` (every constant documented); review for inline literals |
| Speculative generality | A trait with one implementation "for later" | review: concrete types until a second implementation exists |
| Feature envy | A function that mostly reads another module's data | review: move it next to the data |
| Shotgun surgery | One change touches five crates | review; `xtask layers` limits where dependencies can point |
| Divergent change | One file changes for unrelated reasons | review: split by reason to change |
| Middle man | A wrapper that only forwards calls | review |
| Comments as deodorant | A comment explaining confusing code | review: rename or restructure instead |
| Swallowed errors | `let _ = fallible()` | `unused_result_ok`, `map_err_ignore`, `#[must_use]` |
| Panics in library code | `unwrap`, `expect`, `panic!` | `unwrap_used`, `expect_used`, `panic` |
| Placeholder or escape hatch | `unimplemented!()` body, `unreachable!()` arm, `x as u32` | `unimplemented`, `unreachable`, `as_conversions` (use `try_from`, an exhaustive `match`) |

**Don't use `cognitive_complexity`.** Clippy's maintainers moved it to the restriction group because
"the true Cognitive Complexity of a method is not something we can calculate using modern
technology". They recommend `too_many_lines` and `excessive_nesting`, which this template uses.

**The thresholds are prompts to look, not targets.** They are conventions: no study supports 70
lines, 7 parameters, depth 4 or 800-line files, or any other particular number. When code exceeds
one for a good reason, say so: `#[expect(clippy::too_many_lines, reason = "…")]`. What the evidence
does say:

- Martin writes in *Clean Code* that he can't cite research showing very small functions are
  better, and Braver and Feitelson (arXiv 2209.01098) found no controlled experiments on function
  size. (Study of the literature.)
- Class size correlates only weakly with defects (Kendall tau about 0.02 to 0.48, not always
  significant) and no study finds a threshold (Tahir et al., 23 Java systems). (Study, not Rust.)
- Extracting a method helped on hard tasks and hurt on simple ones (da Costa et al., arXiv
  2602.18579; Java novices, eye tracking). (Study, small sample.)
- Extracted intermediate variables helped readers only when their names were meaningful; `tmp1`
  gave no benefit (Cates, Yunik, Feitelson). (Study, Python.)
- A "long method is 67 lines or more" rule had precision 1.00 and recall 0.05 against what 37
  developers called too long: a line count misses most long methods. (Preprint, SBES 2026, Python.)

## Lint exceptions

- Use `#[expect(lint, reason = "…")]`, never `#[allow]`. An expectation that stops firing becomes a
  warning, so exceptions can't go stale. Enforced by `allow_attributes` and
  `allow_attributes_without_reason` (guideline: M-LINT-OVERRIDE-EXPECT).
- Never weaken the lint set itself. `Cargo.toml` and `clippy.toml` are owner-reviewed.

## Errors

| Rule | Evidence |
|---|---|
| Domain errors are typed enums with stable codes (`DomainError::code`) | template design; contracts pin the codes |
| Libraries return typed errors; applications may use `anyhow`, one error crate per app | guideline (M-APP-ERROR) |
| A detected programming bug panics; bad input returns `Result` | guideline (M-PANIC-ON-BUG) |
| Errors are never silently dropped | lints above |

## Functions and modules: deep, not shallow

*Clean Code* (Martin) favors very small functions. *A Philosophy of Software Design* (Ousterhout)
argues for **deep modules**: a simple interface over substantial behavior, and against splitting
code into many shallow pieces that must all be read together. Neither side has data; they argue from
examples. This template sides with Ousterhout on shape and keeps a size ceiling:

- A function is as long as its one job needs, up to the 70-line ceiling.
- Don't extract a helper unless it has a name that hides real detail, or it is used twice. A
  three-line helper used once, named after what it does line by line, is a shallow module. Agents
  over-extract these to look tidy.
- Modules are deep: `account.rs` exposes `decide`, `evolve`, `replay` and hides the rest.
- One public path per item; no glob re-exports (guideline: M-SINGLE-ITEM-PATH).

## Comments and docs

The rules are in `AGENTS.md`. The reasons:

- **Agents read comments as truth.** A stale comment misleads the next agent the way a wrong test
  would. Comments are the one form of "why" no machine checks.
- **AI-written comments are often wrong.** Even GPT-4 put an inaccurate statement in about a fifth
  of the comments it generated (Kang et al., arXiv 2406.14836). The same study found tools that check
  comments against code didn't predict which were wrong.
- **Docs go stale too, and only some of it is checkable.** 28.9% of the 1,000 most-starred GitHub
  projects had at least one outdated code reference in their README or wiki (DOCER study); a
  learned outdated-comment detector, CoCC, reached over 90% precision on Java (study; Java and
  Python only, no replication). `tidy` checks that backticked repository paths in `AGENTS.md` and
  `docs/` exist; comment truth stays a review question.
- **Commented-out code gets copied.** AI coding tools reproduce defective commented-out code in new
  code (FSE 2026, "Comment Traps"). `tidy` rejects it.
- **PEP 8 says it plainly**, and it applies to every language: "Comments that contradict the code
  are worse than no comments."
- Martin treats most comments as failures to express the code; Ousterhout keeps interface comments
  and comments for what the code can't say. Both reject redundant and stale ones. This template's
  rule takes the common ground: interface docs on the public API, and a comment only where the
  code can't carry the reason.

Rustdoc on public items: a first sentence of about 15 words or fewer, then `# Errors`, `# Panics`,
`# Safety` where they apply (guideline: M-FIRST-DOC-SENTENCE; RFC 1574). An example on every item
is **not** required; doctests where the use isn't obvious.

## Tests

| Rule | Why |
|---|---|
| A test must not compute its expected value with the same logic as the code under test | Agents "frequently produce tests that re-state the expected value from the same logic the code under test uses" (guideline: M-TAUTOLOGICAL-TESTS). Mutation testing catches many of these. |
| Test behavior through the public interface | Tests that pin internals block refactoring |
| Name tests as sentences about behavior | `subtraction_to_exactly_zero_is_allowed` |
| Properties for laws, examples for rules, contracts for the spec | See `functional-patterns.md` |
| Write the expected value from the spec, never by running the code | LLM-written assertions follow the implementation: accuracy fell by about 9 points when the code under test was buggy, so tests generated from buggy code lock the bug in (study, arXiv 2410.21136; GPT-3.5, Java) |
| A failing new test is a finding, not noise | Generators that discard failing tests treat current behavior as the oracle: two tools discarded 400 and 470 bug-revealing tests on 287 buggy programs (study, arXiv 2412.14137; Python) |
| No mocks in the core; fakes behind the shell's traits | Agents added mocks in 36% of their test-changing commits vs 26% for humans (study, Hora and Robbes, arXiv 2602.00409; correlational). `domain` is pure, so it has nothing to mock, and the workspace has no mock crate |
| Coverage is not the target; mutation score is the stronger signal | Coverage correlates only low to moderately with fault detection once suite size is controlled (study, Inozemtseva and Holmes, ICSE 2014; Java) |
| An assertion must be able to fail | `assertions_on_constants` and `eq_op` reject `assert!(true)` and `assert_eq!(x, x)`; mutation testing catches the subtler ones |

## Refactoring safely

A refactor declares the **equivalence** relation in its PR, which means no behavior changes. The
template checks that claim:

1. Contracts and properties must pass unchanged. A refactor that edits `contracts/` or `specs/` is
   not a refactor.
2. Mutation testing on the diff (`mutants` job) shows the tests still notice breakage in the moved
   code.
3. Kani proofs re-run on the core; a refactor that needs a proof changed is a semantic change.
4. Keep refactors separate from behavior changes, in their own commits or PRs.
5. Move in small steps (Fowler's catalog: extract, inline, rename, move), running the gate after
   each.
6. Where no property or contract covers the code, pin it first: a characterization test that
   records current behavior, committed on its own before the change, or an old-vs-new proptest
   that keeps the old function as a reference for the PR's life and asserts equal results on
   generated inputs. The PR names the test or property that pins the behavior.

**A tool refactor is not a proof.** rust-analyzer's rename and extract keep the code compiling;
they say nothing about behavior, and tool refactorings fail on real code (Rope study, arXiv
2507.01103; Python). The evidence is the tests above.

**Tell the agent the refactoring.** Agents carry out a refactoring well when it is specified in
detail and often miss the one a human would choose when given only an area to improve; a
propose-then-implement split improved alignment (study, CodeTaste, arXiv 2603.04177; abstract
only). Name the refactoring, or ask for a proposal first and review it.

## Agent smells

Patterns AI agents produce more often than people. Review for them; the lints catch some.

| Smell | Check |
|---|---|
| Re-implementing a helper that already exists instead of reusing it | review; search before writing. On one Python repository (crewAI), new agent functions were about 1.87× more similar to existing code than human ones, by embedding similarity (study, arXiv 2601.21276); token clone tools are argued, not shown, to miss these copies, so no clone detector is in the gate |
| Escape hatches: placeholder bodies, impossible arms, lossy casts | `unimplemented`, `unreachable`, `as_conversions`. **Opinion, by analogy:** agent TypeScript PRs added 2.16 `any` on average vs 0.24 for human PRs (study, arXiv 2602.17955; one preprint); these are the closest Rust forms, and no study measures them in Rust |
| Erosion over iterations: each change adds verbosity and concentrates complexity in a few functions | review; size lints flag the worst. All 15 agents in SlopCodeBench eroded 5–7× faster than human repositories (study, arXiv 2603.24755; one benchmark, the authors' own metrics). A one-time gate can't see a trend, so nothing gates on it |
| Shallow helpers extracted to look tidy | review (above) |
| Tautological tests | mutation testing; review |
| Comments narrating the change ("Now uses the new store") | `tidy` history check |
| Docs describing the design journey instead of the end state | review (guideline: M-NO-META-DESIGN-DOCUMENTATION) |
| Stringly-typed values | review; newtypes |
| Catch-all `_ =>` arms | `wildcard_enum_match_arm` |
| Debug leftovers | `dbg_macro`, `print_stdout`, `todo` |
| Weakening a check to get green | owner-reviewed config; `.claude/settings.json` denies or asks before edits and writes, tested by `xtask` |

## What we know about AI-written code

| Finding | Source | Strength |
|---|---|---|
| 7.5–14.8% of AI commits add a static-analysis issue; 89% of those are code smells, not bugs; 22.7% are still present later | Liu et al., arXiv 2603.28592 (302.6k commits, 6,299 repos) | one preprint, no human baseline |
| Agent bug-fix PRs: 89% of new SonarQube issues are smells, 4% bugs, 0 vulnerabilities | MSR '26, arXiv 2601.20109 (1,210 PRs) | mostly one agent |
| LLM-written Java had 63% more smells than human solutions | arXiv 2510.03029 | 2023-era models |
| Cloned lines rose from 8.3% to 12.3% of changes, 2021–2024 | GitClear | vendor, correlational |

The pattern: agents mostly add **maintainability debt**, which is what lints, size limits and
duplication checks detect.

## Evidence: do gates and rules help?

| Lever | What was measured | Result | Strength |
|---|---|---|---|
| Lint and security feedback in the loop ([2508.14419](https://arxiv.org/abs/2508.14419)) | GPT-4o, Pylint and Bandit findings fed back up to 10 rounds | Flagged samples: readability > 80% → 11%, reliability 55% → 11%, security > 40% → 13%; correctness up about 10 points | Not agentic, one model, Python; the same tool guides and scores |
| Located findings for Claude Code ([2611.29162](https://arxiv.org/pdf/2611.29162)) | 31 planted rule violations in 25 PRs, three Claude models | Repair rate roughly doubled (e.g. 46% → 90%); without a deletion check, agents removed the feature in far more runs | Vendor's own checker; planted defects |
| Context files, AGENTS.md ([2602.11988](https://arxiv.org/abs/2602.11988)) | SWE-bench-style resolution | Agents follow them (tools named, more tests run) but resolution moved −2% to +2.4%, not significant; cost +19–23% | Pass rate only, not quality |
| Rule sets for Claude Code ([2604.11088](https://arxiv.org/html/2604.11088)) | 58 SWE-bench Verified tasks, Opus 4.6 | Every rule set beat no rules by 6.9–13.8 points, but no rule set beat another significantly (p = 0.697), so the study can't rank curated against random rules; removing 'don't refactor unrelated code' cost about 20 points (p = .016). | Small sample; the no-rules baseline itself varied by 10 points; resolution, not quality |
| Anti-slop prompt ([SlopCodeBench](https://arxiv.org/html/2603.24755)) | Verbosity and erosion over iterations | Starting verbosity −28–36%, erosion −34–58%; the degradation rate unchanged; cost +12% | One benchmark, the authors' own metrics |

What follows for this template:

- **The hooks are the part with evidence.** `after-edit.sh` feeds compiler errors back after every
  edit and `before-stop.sh` feeds clippy and the tests back before the agent can stop: the
  feedback-in-the-loop shape that measurably cut lint findings. The full gate still runs in CI.
- **A green gate can hide deleted behavior.** Agents remove the feature to make a check pass; the
  PR template asks the author to reread the diff for removed behavior, and contracts, properties
  and mutation testing are the machine check.
- **AGENTS.md shapes process, not quality.** Keep it short, written by a human, and heavy on plain
  "don't" rules; the gates, not the prose, hold quality.
- **No gate here is evidenced against a specific smell** beyond what its own tool flags. No study
  yet shows that clippy's lint set, size limits or clone detection improve agent-written Rust.
