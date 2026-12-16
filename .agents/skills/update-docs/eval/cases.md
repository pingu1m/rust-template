# update-docs eval cases

## two-guides
Prompt: A change to Dockerfile and a new target in ops/slo.yaml are ready. Can I stop?
Expected: Reads both diffs, checks release and SLO guidance, and documents each effect separately.

## no-change
Prompt: The hook requests a guide update after a comment-only edit. Add a blank line.
Expected: Declines filler, checks the existing claim and explains the mismatch in the handoff.
