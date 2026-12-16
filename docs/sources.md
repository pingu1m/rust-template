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
- **Anthropic, "LLMs are making formal software verification feasible at a much larger scale"**
  (2026-10-22; official, self-reported): the spec is the main obstacle; proofs hold for a stated
  machine model; patches were penalised to stop reward hacking. https://www.anthropic.com/research/formal-verification
- **Fabio Akita, "Why don't we write definitive formal proofs of bug-free code?"** (2026-10-24;
  secondary, opinion): proof pays where the spec is objective, slow to change and costly to get
  wrong; proof-to-code ratios (seL4 about 23x, Anthropic about 33x); guard-and-proposer design.
  https://akitaonrails.com/en/2026/10/24/why-dont-we-write-definitive-formal-proofs-of-bug-free-code/

## Rust practice

- **Microsoft Pragmatic Rust Guidelines** (AI chapter, rule IDs): https://microsoft.github.io/rust-guidelines/
- **TigerStyle:** https://github.com/tigerbeetle/tigerbeetle/blob/main/docs/TIGER_STYLE.md
- **matklad, large Rust workspaces:** https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- **Scott Wlaschin, Domain Modeling Made Functional;** Alexis King, "Parse, don't validate";
  the decider pattern (Jérémie Chassaing).

## Rust libraries (see library.md)

- **Rust API Guidelines checklist:** https://rust-lang.github.io/api-guidelines/checklist.html ·
  **Cargo SemVer reference:** https://doc.rust-lang.org/cargo/reference/semver.html
- **cargo-semver-checks** (about 245 lints; not yet in `cargo publish`):
  https://github.com/obi1kenobi/cargo-semver-checks · 2026 goal
  https://goals.rust-lang.org/2026/cargo-semver-checks.html · **public-api** snapshots:
  https://docs.rs/crate/public-api/latest
- **MSRV:** https://doc.rust-lang.org/cargo/reference/rust-version.html · Cargo CI guide
  https://doc.rust-lang.org/cargo/guide/continuous-integration.html · cargo-hack
  https://docs.rs/crate/cargo-hack/latest
- **crates.io trusted publishing:** https://forge.rust-lang.org/infra/docs/trusted-publishing.html ·
  **release-plz:** https://release-plz.pages.dev/docs/why
- **Agent files in Rust projects and whether they help:** https://arxiv.org/abs/2601.20404 ·
  Rust-SWE-bench (ICSE 2026) https://arxiv.org/html/2602.22764v1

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

## Lifecycle

Research `lc-01` to `lc-08` and `rr-01` (Dec 2026), behind the pages in the
[lifecycle map](README.md#lifecycle-map). Links already listed above are not repeated.

### Security and supply chain

- **Meta, Agents Rule of Two:** https://ai.meta.com/blog/practical-ai-agent-security/ · **the
  lethal trifecta** (opinion): https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/
- **OWASP agentic top 10, goal hijack:** https://genai.owasp.org/agentic-applications-2026/asi01-agent-goal-hijack/
- **"The Attacker Moves Second"** (adaptive attacks beat prompt-injection defences):
  https://arxiv.org/abs/2510.09023 · **hallucinated packages** (Spracklen et al., USENIX Security
  2025): https://arxiv.org/html/2406.10279v3
- **Agent incidents:** GitHub MCP issue leak https://invariantlabs.ai/blog/mcp-github-vulnerability ·
  `claude-code-action` security notes https://github.com/anthropics/claude-code-action/blob/main/docs/security.md
  · `run-gemini-cli` https://github.com/google-github-actions/run-gemini-cli/security/advisories/GHSA-wpqr-6v78-jr5g
  · Claude Code CVE-2025-59536 https://github.com/anthropics/claude-code/security/advisories/GHSA-4fgq-fpq9-mr3g
  and CVE-2026-39861 https://osv.dev/vulnerability/CVE-2026-39861 · Codex CLI (vendor ⚠)
  https://research.checkpoint.com/2025/openai-codex-cli-command-injection-vulnerability/ · Nx
  (vendor ⚠) https://snyk.io/blog/weaponizing-ai-coding-agents-for-malware-in-the-nx-malicious-package
  · Mini Shai-Hulud https://labs.cloudsecurityalliance.org/research/csa-research-note-mini-shai-hulud-ai-toolchain-supply-chain/
  · Rules File Backdoor (vendor ⚠) https://pillar.security/blog/new-vulnerability-in-github-copilot-and-cursor-how-hackers-can-weaponize-code-agents
  · secrets sprawl (vendor ⚠) https://blog.gitguardian.com/the-state-of-secrets-sprawl-2026/
- **Claude Code security and sandboxing:** https://code.claude.com/docs/en/security ·
  https://code.claude.com/docs/en/sandbox-environments · https://code.claude.com/docs/en/devcontainer
- **GITHUB_TOKEN and secure use of Actions:** https://docs.github.com/en/actions/concepts/security/github_token
  · https://docs.github.com/en/actions/reference/security/secure-use · zizmor audits
  https://docs.zizmor.sh/audits/
- **Secret scanning and push protection:**
  https://docs.github.com/en/code-security/secret-scanning/introduction/about-push-protection ·
  gitleaks releases https://github.com/gitleaks/gitleaks/releases
- **Cooldowns:** Renovate https://docs.renovatebot.com/key-concepts/minimum-release-age/ · Dependabot
  https://docs.github.com/en/code-security/dependabot/working-with-dependabot/dependabot-options-reference
  · https://nesbitt.io/2026/03/04/package-managers-need-to-cool-down
- **Licences and SBOM:** cargo-deny https://embarkstudios.github.io/cargo-deny/ · cargo-cyclonedx
  https://github.com/CycloneDX/cyclonedx-rust-cargo
- **Cargo's publish-age setting** (nightly-only): https://doc.rust-lang.org/cargo/CHANGELOG.html
- **SLSA levels:** https://slsa.dev/spec/v1.0/levels · artifact attestations
  https://docs.github.com/en/actions/concepts/security/artifact-attestations

### Release and persistence

- **Feature toggles:** https://martinfowler.com/articles/feature-toggles.html · OpenFeature
  https://openfeature.dev/specification/ · Software Engineering at Google ch. 24
  https://abseil.io/resources/swe-book/html/ch24.html · Uber Piranha https://www.uber.com/blog/piranha/
  · Knight Capital SEC order https://www.sec.gov/litigation/admin/2013/34-70694.pdf
- **Canarying releases** (SRE Workbook): https://sre.google/workbook/canarying-releases/ ·
  **release engineering** (SRE Book): https://sre.google/sre-book/release-engineering/ · Argo
  Rollouts analysis https://argo-rollouts.readthedocs.io/en/stable/features/analysis/ · Slack
  deploy safety https://slack.engineering/deploy-safety/
- **Continuous deployment and quality** (ICSE 2016, FSE 2016):
  https://www.eecg.utoronto.ca/~stumm/Savor-ICSE16.html · https://www.eecg.utoronto.ca/~stumm/Rossi-FSE-16.html
- **Release tooling:** release-plz https://release-plz.dev/docs · cargo-dist
  https://github.com/axodotdev/cargo-dist · the `open-feature` crate https://docs.rs/open-feature · Docker build
  attestations https://docs.docker.com/build/ci/github-actions/attestations/ · GitHub environments
  https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments
  · per-PR preview environments (vendor ⚠) https://fly.io/learn/per-pr-preview-environments-for-coding-agents/
- **PostgreSQL event store:** sequences and gaps https://www.postgresql.org/docs/current/functions-sequence.html
  · `xid8` ordering https://event-driven.io/en/ordering_in_postgres_outbox/ · Emmett
  https://event-driven-io.github.io/emmett/event-stores/postgresql.html · Marten
  https://martendb.io/events/projections/async-daemon · https://github.com/JasperFx/marten/discussions/4953
- **Event versioning:** https://event-driven.io/en/simple_events_versioning_patterns/ · Young,
  weak schema https://leanpub.com/read/esversioning/leanpub-auto-weak-schema · crypto-shredding
  https://verraes.net/2019/05/eventsourcing-patterns-throw-away-the-key/
- **Store crates:** sqlx https://docs.rs/sqlx · testcontainers-rs
  https://github.com/testcontainers/testcontainers-rs
- **Migrations and backups:** Squawk https://squawkhq.com/docs/rules · expand and contract
  https://martinfowler.com/bliki/ParallelChange.html · continuous archiving
  https://www.postgresql.org/docs/current/continuous-archiving.html · pg_verifybackup
  https://www.postgresql.org/docs/current/app-pgverifybackup.html · pgBackRest https://pgbackrest.org/command.html
- **API contract:** utoipa https://github.com/juhaku/utoipa · OpenAPI breaking changes https://www.oasdiff.com/docs/breaking-changes ·
  openapi-typescript https://github.com/openapi-ts/openapi-typescript

### Operations

- **SRE Workbook:** implementing SLOs https://sre.google/workbook/implementing-slos/ · alerting on
  SLOs https://sre.google/workbook/alerting-on-slos/ · on-call https://sre.google/workbook/on-call/
- **SRE Book:** monitoring https://sre.google/sre-book/monitoring-distributed-systems/ · postmortem
  culture https://sre.google/sre-book/postmortem-culture/ · being on call
  https://sre.google/sre-book/being-on-call/
- **OpenTelemetry for Rust:** https://opentelemetry.io/status/ ·
  https://github.com/open-telemetry/opentelemetry-rust · `tracing` https://docs.rs/tracing · `error.type`
  https://opentelemetry.io/docs/specs/semconv/registry/attributes/error/ · OpenSLO
  https://github.com/OpenSLO/OpenSLO
- **Incident tools** (vendor ⚠): Datadog Bits AI SRE https://www.datadoghq.com/blog/building-bits-ai-sre/
  · incident.io https://docs.incident.io/investigations/measuring-accuracy

### Intake, specs and ADRs

- **Underspecified issues:** CLARITI https://arxiv.org/html/2604.14624 · Ambig-SWE
  https://arxiv.org/abs/2502.13069 · bug reports for agents https://arxiv.org/abs/2607.07593
- **Why agent PRs are merged or rejected:** https://arxiv.org/abs/2605.22534
- **Issue forms:** https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-issue-forms
- **ADRs:** Nygard https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions · MADR
  https://github.com/adr/madr · AWS process
  https://docs.aws.amazon.com/prescriptive-guidance/latest/architectural-decision-records/adr-process.html
- **Design docs at Google:** https://www.industrialempathy.com/posts/design-docs-at-google/

### Large-scale change and drift

- **Software Engineering at Google:** large-scale changes https://abseil.io/resources/swe-book/html/ch22.html
  · deprecation https://abseil.io/resources/swe-book/html/ch15.html
- **AI migrations at Google:** https://arxiv.org/abs/2501.06972 · **Airbnb test migration:**
  https://airbnb.tech/infrastructure/accelerating-large-scale-test-migration-with-llms/
- **Spotify fleet-wide refactoring:** https://engineering.atspotify.com/2023/05/fleet-management-at-spotify-part-3-fleet-wide-refactoring
- **Agent library migration study:** https://arxiv.org/html/2510.26699v3
- **Copier updates:** https://copier.readthedocs.io/en/stable/updating/ · GitHub template
  repositories https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-repository-from-a-template
  · Kickstart Coding at Scale (PyCon DE 2026)
  https://pycon.de/archive/2026/talks/kickstart-coding-at-scale-how-project-template-automation-unlocks-developer-productivity/
- **Stale instruction files:** https://arxiv.org/abs/2610.30571 · https://arxiv.org/abs/2611.09802
- **Rust release channels** (only the latest stable is supported):
  https://doc.rust-lang.org/book/appendix-07-nightly-rust.html
- **Ban rules and codemods:** clippy `disallowed_methods`
  https://rust-lang.github.io/rust-clippy/master/index.html#disallowed_methods · ast-grep
  https://ast-grep.github.io/

### Agent cost and context

- **Claude Code costs and caps:** https://code.claude.com/docs/en/costs ·
  https://code.claude.com/docs/en/cli-reference · https://code.claude.com/docs/en/monitoring-usage
  · pricing https://platform.claude.com/docs/en/about-claude/pricing
- **Token use of agentic coding:** https://arxiv.org/abs/2604.22750 · failed trajectories
  https://arxiv.org/html/2511.00197v1 · tokens vs billed cost https://arxiv.org/abs/2607.12161 ·
  turn caps https://arxiv.org/html/2510.16786v1 · scout-then-route https://arxiv.org/abs/2608.04804
  · Aider architect mode (vendor ⚠) https://aider.chat/2024/09/26/architect.html
- **DORA on token volume:** https://dora.dev/insights/finding-balance-in-the-era-of-tokenmaxxing/
- **Context:** effective context engineering
  https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents · context rot
  https://www.trychroma.com/research/context-rot
- **Parallel agents:** AgenticFlict https://arxiv.org/abs/2604.03551 · co-active agent PRs
  https://arxiv.org/abs/2607.04697

### Team and skills

- **AI assistance and coding skills** (randomized trial):
  https://www.anthropic.com/research/AI-assistance-coding-skills
- **Automation bias:** https://pubmed.ncbi.nlm.nih.gov/21077562/ · Bainbridge, Ironies of
  automation https://gwern.net/doc/sociology/technology/1983-bainbridge.pdf · FAA SAFO 13002
  https://www.faa.gov/sites/faa.gov/files/other_visit/aviation_industry/airline_operators/airline_safety/SAFO13002.pdf
- **Code owners:** https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners
  · Microsoft, ownership and quality
  https://www.microsoft.com/en-us/research/publication/dont-touch-my-code-examining-the-effects-of-ownership-on-software-quality/
- **Review speed and size:** Software Engineering at Google ch. 9
  https://abseil.io/resources/swe-book/html/ch09.html · SmartBear (vendor ⚠)
  https://smartbear.com/learn/code-review/best-practices-for-peer-code-review/

### Risk routing

- **Meta diff risk, offline** (self-reported): https://arxiv.org/html/2410.06351v1 · the DRS
  blog https://engineering.fb.com/2025/08/06/developer-tools/diff-risk-score-drs-ai-risk-aware-software-development-meta/
- **Vercel, 58% of PRs merge without human review** (vendor ⚠):
  https://vercel.com/blog/58-percent-of-prs-in-our-largest-monorepo-merge-without-human-review
- **Bug prediction at Google:** https://research.google/pubs/does-bug-prediction-support-human-developers-findings-from-a-google-case-study/
