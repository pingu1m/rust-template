# Sources

The research behind this template (late 2026). Numbers are as reported by their sources; most
industry figures are self-reported or observational, so treat them as directional.

## Why review must change

- **DORA 2025:** about 90% of developers use AI; adoption correlates with higher throughput but
  lower delivery stability. https://cloud.google.com/blog/products/ai-machine-learning/announcing-the-2025-dora-report
- **Faros AI 2026** (vendor, 22,000 developers): under high AI use, median review time +441%,
  incidents per PR +243%. https://www.faros.ai/blog/ai-code-quality-senior-engineer-review-burden
- **CMU/Stanford "2x mandate" study:** substantive human review fell from about 39% to 21% of PRs as
  volume tripled.
- **CR-Bench-v2** (Nov 2026): the best AI reviewers find about a third of known defects; AI review
  is not a certificate. https://arxiv.org/html/2611.02566

## Teams merging at volume

- **Meta RADAR:** 60.31% of eligible diffs auto-approved; reverts a third and incidents a fiftieth
  of other diffs (observational). https://arxiv.org/html/2605.30208
- **Lauren Tan, Grok Bot:** 10,926 merges in October 2026, about 0.5% reverted; "turn every
  correction into a deterministic check." https://ai.engineer/talks/O_zcc6Xl12g-all-code-is-slop-except-mine
- **OpenAI harness engineering:** human review optional on one internal codebase; architecture
  enforced by custom linters. https://openai.com/index/harness-engineering
- **StrongDM software factory:** no human code review; held-out scenarios and service twins.
  https://factory.strongdm.ai/
- **Claude Ship:** review, repair, approval and merge are separate roles. https://code.claude.com/docs/en/claude-ship
- **Stripe Minions:** 1,300+ agent PRs a week, all human-reviewed. https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents-part-2

## Proofs and specifications

- **Kani** (2026 paper): https://arxiv.org/pdf/2607.01504 · Rust standard library verification:
  https://model-checking.github.io/verify-rust-std/
- **Verus** (SOSP 2024): https://verus-lang.github.io/verus/guide/ · AutoVerus: https://arxiv.org/abs/2409.13082
- **Aeneas and SymCrypt:** https://arxiv.org/html/2609.15648 · hax: https://hax.cryspen.com/
- **Cedar, verification-guided development:** https://arxiv.org/pdf/2407.01688
- **Spec-Harness** (only 35.6% of verified LLM specs adequate): https://arxiv.org/html/2604.00280
- **CLEVER** (two certificates): https://arxiv.org/html/2505.13938v4
- **Certificate-Carrying Patch Promotion:** https://neurips.cc/virtual/2026/171439
- **Proof-carrying code** (Necula): https://people.eecs.berkeley.edu/~necula/pcc.html
- **ExVerus** proof repair: https://arxiv.org/pdf/2603.25810

## Rust practice

- **Microsoft Pragmatic Rust Guidelines** (AI chapter, rule IDs): https://microsoft.github.io/rust-guidelines/
- **TigerStyle:** https://github.com/tigerbeetle/tigerbeetle/blob/main/docs/TIGER_STYLE.md
- **matklad, large Rust workspaces:** https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- **Scott Wlaschin, Domain Modeling Made Functional;** Alexis King, "Parse, don't validate";
  the decider pattern (Jérémie Chassaing).

## Event sourcing (see functional-patterns.md)

- **The decider** (Chassaing, 2021): decide, evolve, initial state, terminal; optimistic append
  with an expected version; snapshots as an optimisation for long streams. https://thinkbeforecoding.com/post/2021/12/17/functional-event-sourcing-decider
- **Overeem, Spoor, Jansen, Brinkkemper**, "An Empirical Characterization of Event Sourced Systems
  and Their Schema Evolution — Lessons from Industry", JSS 178 (2021): 19 systems, 25 engineers,
  five challenges. https://arxiv.org/abs/2104.01146

## Test quality (see test-quality.md)

- **cargo-mutants in-diff:** https://mutants.rs/in-diff.html
- **Inozemtseva and Holmes, ICSE 2014:** coverage is not strongly correlated with suite
  effectiveness once size is controlled (31,000 suites, five Java systems). https://cs.ubc.ca/~rtholmes/papers/icse_2014_inozemtseva.pdf
- **Hora and Robbes, MSR 2026:** agents add mocks in 36% of test-changing commits against 26%. https://arxiv.org/abs/2602.00409
- **MockBench** (preprint, Oct 2026): agent mocks are executable but not more faithful. https://arxiv.org/pdf/2610.14629
- **LLM oracles follow the implementation** (GPT-3.5, 24 Java projects): https://arxiv.org/html/2410.21136v1
- **Test smells in LLM-written tests** (assertion roulette in 92.8–99%): https://arxiv.org/html/2410.10628v2

## CI and supply chain

- **Kani solver tuning:** https://model-checking.github.io/kani-verifier-blog/2023/08/03/turbocharging-rust-code-verification.html
- **Predictive test selection** (Meta): https://dl.acm.org/doi/10.1109/ICSE-SEIP.2019.00018
- **cargo-mutants in-diff:** https://mutants.rs/in-diff.html
- **SLSA, in-toto, Sigstore:** https://slsa.dev/ · https://github.com/in-toto/attestation · https://docs.sigstore.dev/
- **OPA PR checks:** https://www.openpolicyagent.org/docs/cicd/pr-checks

## Code quality (see code-quality.md)

- Rust API Guidelines, naming and checklist: https://rust-lang.github.io/api-guidelines/
- Clippy lint configuration: https://doc.rust-lang.org/clippy/lint_configuration.html
- Microsoft Pragmatic Rust Guidelines (2026.6): https://microsoft.github.io/rust-guidelines/
- Ousterhout vs Martin: https://github.com/johnousterhout/aposd-vs-clean-code
- Kang et al., inaccurate LLM-generated comments: https://arxiv.org/abs/2406.14836
- Comment Traps (FSE 2026): https://arxiv.org/abs/2512.20334
- Liu et al., AI-introduced static-analysis issues: https://arxiv.org/abs/2603.28592
- Agent bug-fix PR quality (MSR '26): https://arxiv.org/pdf/2601.20109
- Semantic redundancy in agent PRs: https://arxiv.org/html/2601.21276
- LLM code smells in Java: https://arxiv.org/html/2510.03029v1
- GitClear AI code quality 2025: https://www.gitclear.com/ai_assistant_code_quality_2025_research

## CI at volume (see ci-budget.md)

- DORA, continuous integration ("upper limit of about 10 minutes"): https://dora.dev/capabilities/continuous-integration/
- Martin Fowler, continuous integration (the ten-minute build): https://martinfowler.com/articles/continuousIntegration.html
- Meta's 10-minute design goal for diff-time results is in the predictive test selection paper
  under "CI and supply chain".
- Jaspan and Green, build latency and predictability (Google): https://research.google/pubs/developer-productivity-for-humans-part-4-build-latency-predictability-and-developer-productivity/
  · DX summary (vendor): https://newsletter.getdx.com/p/build-times-and-developer-productivity
- Google presubmit efficacy (missed presubmit failures caught post-submit): https://testing.googleblog.com/2018/09/efficacy-presubmit.html
- Google TAP, continuous testing at scale: https://research.google/pubs/pub45861/
- Google regression test selection at scale (40% of failing commits caught pre-merge): https://research.google/pubs/regression-test-selection-at-scale-2/
- BMW monorepo CI (Zuul check, gate, post): https://arxiv.org/pdf/2501.11550
- Uber SubmitQueue (EuroSys '19): https://eng.uber.com/research/keeping-master-green-at-scale
  · 2025 follow-up, P95 wait and CI cost: https://arxiv.org/html/2501.03440v2
  · builds per landed change: https://www.uber.com/blog/slashing-ci-costs-at-uber/
- Uber flaky-test overhaul: https://www.uber.com/blog/flaky-tests-overhaul/
- Slack flaky-test detection and suppression: https://slack.engineering/handling-flaky-tests-at-scale-auto-detection-suppression
- Shopify merge queue (batches of 8): https://shopify.engineering/successfully-merging-work-1000-developers
- GitHub merge queue settings: https://github.com/github/docs/blob/main/content/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue.md
- Google SafeRevert (ICST 2024): https://research.google/pubs/saferevert-when-can-breaking-changes-be-automatically-reverted/
- Google flake-aware culprit finding: https://research.google/pubs/flake-aware-culprit-finding/
- Mercari remote cache: https://engineering.mercari.com/en/blog/entry/20260216-turborepo-remote-cache-accelerating-ci-to-move-fast/
- Sentry with Nx caching (vendor co-authors): https://blog.sentry.io/reduce-ci-time-with-nx-caching/
- Bazel remote caching (only CI writes): https://bazel.build/remote/caching
- sccache limits: https://github.com/mozilla/sccache
- Anthropic, agentic coding and CI (25x jobs; vendor): https://claude.com/resources/articles/agentic-coding-is-straining-ci-heres-how-we-scaled-test-impact-analysis-at-anthropic

## Delivery metrics (see delivery-metrics.md)

- DORA metrics guide: https://dora.dev/guides/dora-metrics/ · history (rework rate added in 2024):
  https://dora.dev/guides/dora-metrics/history/
- DORA 2024 report: https://services.google.com/fh/files/misc/2024_final_dora_report.pdf
- DORA 2025 report: https://services.google.com/fh/files/misc/2025_state_of_ai_assisted_software_development.pdf
  · AI as amplifier: https://dora.dev/dora-report-2025/
- DORA 2025 change-fail buckets (secondary summary): https://rdel.substack.com/p/rdel-115-what-are-the-2025-benchmarks
- Google, reliable releases and rollbacks: https://cloud.google.com/blog/products/gcp/reliable-releases-and-rollbacks-cre-life-lessons/
- Shopify release culture: https://shopify.engineering/software-release-culture-shopify
  · Shopify merge queue and canary: https://shopify.engineering/introducing-the-merge-queue
- Meta continuous deployment (OSDI '23): https://www.usenix.org/conference/osdi23/presentation/grubic
- Kayenta automated canary analysis: https://cloud.google.com/blog/products/gcp/introducing-kayenta-an-open-automated-canary-analysis-tool-from-google-and-netflix
- SRE Workbook, error budget policy: https://sre.google/workbook/error-budget-policy/
- Four Keys (archived): https://github.com/dora-team/fourkeys
- Apache DevLake DORA metrics: https://devlake.apache.org/docs/DORA
- Faros AI productivity paradox 2025 (vendor): https://www.faros.ai/blog/ai-productivity-paradox-report-2025
- Jellyfish, 20 million PRs (vendor): https://www.ai.engineer/talks/WqZq8L-v9pA-what-data-from-20-million-pull-requests
- Microsoft and Accenture Copilot field trials: https://www.microsoft.com/en-us/research/?p=1148213
- AIDev agent PR dataset: https://arxiv.org/html/2507.15003v1 · agent PR rejection (MSR '26):
  https://arxiv.org/html/2601.15195
- Claude Code agent PRs, matched study: https://arxiv.org/html/2509.14745v3
- METR 2025 trial: https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/
  · 2026 update: https://metr.org/blog/2026-02-24-uplift-update/

## Skills and planning (see agent-setup.md)

- Agent Skills donated to the Agentic AI Foundation: https://www.anthropic.com/news/donating-agent-skills-to-the-agentic-ai-foundation
- Vercel, AGENTS.md beat skills in its evals (vendor): https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals
- SWE-Skills-Bench (92 of 98 skills no effect): https://arxiv.org/abs/2603.15401
- SkillsBench: https://arxiv.org/abs/2602.12670
- Anthropic, Claude Code best practices (interview, spec, fresh session, review): https://code.claude.com/docs/en/best-practices
- OpenAI, Codex best practices (plan mode): https://developers.openai.com/codex/learn/best-practices.md
- Plans for coding agents (ASE '26): https://arxiv.org/pdf/2608.06113 · https://arxiv.org/pdf/2604.12147
- Spec-driven development in practice: https://arxiv.org/pdf/2608.25202

## Review and ops agents (see trusted-merge.md)

- AI review comment acceptance (CodeRabbit, 36.4%): https://arxiv.org/abs/2607.03316
- AI vs human review suggestion adoption: https://arxiv.org/html/2603.15911v1
- LLM triage of SAST findings (SastBench): https://arxiv.org/html/2601.02941v1
- Predicting review effort of agent PRs: https://arxiv.org/html/2601.00753v2
- Claude Code security-review action: https://github.com/anthropics/claude-code-security-review
- CI-Repair-Bench: https://arxiv.org/pdf/2604.27148
- Cloud-OpsBench root-cause accuracy: https://arxiv.org/html/2603.00468
- ITBench-AA, longer investigations: https://huggingface.co/blog/ibm-research/itbench-aa
- Google SRE, AI for reliable operations (guardrails): https://sre.google/resources/practices-and-processes/ai-engineering-reliable-operations/
