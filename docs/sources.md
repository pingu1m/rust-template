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
