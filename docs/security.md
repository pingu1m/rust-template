# Security: agents, secrets and the supply chain

**Status:** in the template: the lane-D agent-config paths behind CODEOWNERS (with a test), the invisible-character and agent-config checks in `cargo xtask tidy`,
opt-in git hooks (gitleaks on staged changes), gitleaks over each
change's commits, zizmor over the workflows, `persist-credentials: false` on every checkout,
`cargo deny` (licences, advisories, sources), the Renovate config and a signed SBOM. **To
configure:** push protection, a GitHub App identity for agents, the sandbox below. **Not built:** a
weekly verified-secrets scan.

## The threat model

A coding agent reads untrusted text (issues, PR bodies, review comments, dependency docs, web
pages, MCP tool output, CI logs) while it holds tools: a shell, a write token, sometimes secrets.
Text it reads can steer what it does with them.

**No prompt-injection defence is measured as reliable.** Adaptive attacks broke 12 published
defences, most above 90% attack success, though most had reported near zero (study: "The Attacker
Moves Second"). The one design with a security proof, CaMeL, completes 77% of tasks against 84%
without it (study, read once). So the controls here are architectural, and **none of them has a
published effectiveness number: each is here because a named attack would have failed against
it.**

## The Rule of Two, per agent context

Meta's rule (guideline): within one session an agent holds at most two of (A) untrusted input,
(B) sensitive systems or private data, (C) the power to change state or communicate outward.

| Agent context | Untrusted input | Sensitive access | Acts outward | Rule |
|---|---|---|---|---|
| Local authoring agent | yes (deps, web, MCP) | the repository only, no production credentials | pushes a branch | sandbox with a registry-only egress list; `bypassPermissions` only inside a VM |
| CI agent on issues or PRs | yes | `GITHUB_TOKEN` | comments, pushes | read-only token, triggered by write-access users only, no secrets in the job |
| Review or triage agent | yes | none | comments only | no write token at all |

## How attacks arrive, one incident each

| Path | Incident | Tag |
|---|---|---|
| A public issue read by an agent with a GitHub MCP server | A crafted issue made the agent leak private-repository data into a public PR (Invariant Labs, 2025); "not a flaw in the server code" but an architectural one | vendor ⚠ |
| Issue text read by a CI agent | `claude-code-action` let any GitHub App pass its write-access check, so one issue could steer the agent into leaking OIDC token-request credentials (fixed January 2026) | guideline (researcher) |
| Issue triage in CI with tools auto-allowed | `run-gemini-cli` GHSA-wpqr-6v78-jr5g: remote code execution through prompt injection, CVSS 10.0 | official |
| Project config run before the trust prompt | Claude Code CVE-2025-59536: code in a project ran before the user accepted the trust dialog | official |
| Project MCP config loaded without approval | Codex CLI CVE-2025-61260 | vendor ⚠ (Check Point) |
| The agent CLI on a laptop as the payload | The malicious Nx releases (August 2025) ran installed agent CLIs with their bypass flags to hunt for secrets | vendor ⚠ (Snyk) |
| Persistence in agent and editor config | Mini Shai-Hulud (May 2026) added a `SessionStart` hook to `.claude/settings.json` and a `folderOpen` task to `.vscode/tasks.json`; a developer stays compromised until both are cleaned | guideline (CSA) |
| Invisible instructions in a rules file | The Rules File Backdoor hid instructions with zero-width and bidirectional characters (read once) | vendor ⚠ |
| A sandbox escape | Claude Code CVE-2026-39861: sandboxed code made symlinks the unsandboxed process followed, CVSS 10.0 | official |

## The controls

**Agent config is human-owned (lane D).** Every path an attack above used is in the lane-D list in
[trusted-merge.md](trusted-merge.md#lane-d-paths): CODEOWNERS routes it to the owner, the evidence
file records its exact content, and a test fails if a listed path loses its owner. The agent's
session does not prompt before such an edit: an `ask` rule prompts even under
`--dangerously-skip-permissions`, so it stopped unattended sessions without making them safer
(the review on the PR is the guard). What runs on its own when a session opens is checked
instead: the hook allow-list below. `cargo xtask tidy` fails on zero-width and bidirectional control
characters (U+200B–U+200F, U+202A–U+202E, U+2060–U+2064, U+2066–U+2069, U+FEFF) and on the Unicode
Tags block (U+E0000–U+E007F, which spells out hidden ASCII text) in every tracked or new text file.
It also fails when `.claude/settings.json` uses a hook event other than `PreToolUse`,
`PostToolUse` and `Stop`, a hook that is not a `command`, or a command other than one script under
`"$CLAUDE_PROJECT_DIR"/.claude/hooks/`, and on any `runOn: folderOpen` task in `.vscode/tasks.json`
(the Shai-Hulud persistence above).

**Git hooks are fast feedback only; required CI is the gate.** `--no-verify`, `SKIP=`, a
`core.hooksPath` override, Aider's default and some editors' commit buttons all skip them, so every
check in `.pre-commit-config.yaml` also runs in `cargo xtask ci`. The config is executable code, so
it is lane D, people install it with `cargo xtask hooks` (nothing installs it automatically), and
`cargo xtask tidy` allows as a hook entry only the gate, a prek builtin, gitleaks or a tool a gate
runs, and as a `rev:` only a full commit SHA (tags can be moved). The pre-commit stage scans the
staged diff with gitleaks, because a secret pushed once must be rotated. In Claude Code,
`.claude/hooks/before-bash.sh` refuses commands that skip git hooks (`--no-verify`, `-n`, `HUSKY=0`,
`SKIP=`, `core.hooksPath`, writes to the hooks folder); like the deny rules, it stops the easy skip,
not a determined one.

**Sandbox recipe** (local agents; check the keys against Claude Code's sandboxing docs when you set
it up):

- Turn the sandbox on with `allowUnsandboxedCommands: false`, so a failed command is not retried
  outside it. The sandbox covers shell commands only, not file tools, MCP servers or hooks (official).
- Allow only the registries this stack needs: `crates.io`, `static.crates.io` and `index.crates.io`.
  Never allow `github.com` broadly; Anthropic's docs warn broad domains open exfiltration paths
  (official).
- Run `bypassPermissions` or any unattended agent only in a VM or microVM (Docker Sandboxes, or a
  devcontainer with the reference firewall script) with no host secrets mounted. Anthropic calls a
  VM the strongest option because it has its own kernel (official). `build.rs` scripts and
  procedural macros run code at build time, before any review, so this matters more in Rust.
- Keep the agent binary current: sandbox escapes are still being found.

**Tokens:**

- Agents push as a GitHub App: installation tokens expire after an hour (official). Never a
  personal access token; a fine-grained one may never expire unless an org policy says so.
- Workflows set `permissions: contents: read` at the top and grant `id-token` and `attestations`
  per job. Every checkout sets `persist-credentials: false`; zizmor checks the workflows in the
  `gate` job.
- Never `pull_request_target` (GitHub blocks it by default in public repositories from 2026-12-02,
  official). Never set `allowed_non_write_users` on an agent action. Run AI review and
  security-review actions only on trusted PRs.
- **Headless runs** (`claude -p`) show neither the trust dialog nor the `.mcp.json` prompt (official,
  read once). Never run a headless agent on a checkout of an untrusted PR branch.

**Secrets:**

- Push protection and secret scanning are on in the repository settings
  ([repository-setup.md](repository-setup.md#checklist-for-a-new-project)); only the owner bypasses
  a block, with a reason.
- The `gate` job runs gitleaks 8.30.1 (binary pinned by checksum) over the change's commits.
- `.claude/settings.json` denies reading `.env*`. Agents run without production credentials.
- Claude Code keeps session transcripts in plaintext under `~/.claude/projects/` for 30 days by
  default (official): a secret an agent reads is then on disk. Claude Code-assisted public commits
  leaked secrets at 3.2% against a 1.5% baseline (vendor ⚠, GitGuardian).
- Not built: a weekly `trufflehog git file://. --results=verified --fail` job. Keep it off the PR
  path; it calls providers' APIs with each candidate secret.

**Dependencies:** models invent package names (19.7% of recommended packages were hallucinated,
and 43% of those repeated across all ten queries, so attackers can predict them; study), so a new
dependency is a human decision and a lockfile diff that adds a crate is lane D. Cooldown,
Renovate, licences, advisories and SBOM:
[repository-setup.md](repository-setup.md#toolchain-and-supply-chain).

## Gaps

- No measured effectiveness for any control on this page, here or anywhere found.
- MCP server pinning and signing, and the security of the update bot itself (Renovate's hosted
  app has write access), are not covered.
