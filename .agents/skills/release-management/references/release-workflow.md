# Release Workflow (canonical)

Matches `.github/workflows/release.yml` as of the do-harness pipeline port (which added
`.github/workflows/auto-release.yml` and `scripts/release-derive.sh`). Prefer the skill
entrypoint `SKILL.md` for operator steps; this file holds detail and recovery.

## Trigger and tag owner

| Item | Value |
|------|-------|
| Workflow | `.github/workflows/release.yml` |
| Triggers | `push` of `v*` tags; `workflow_dispatch` with a `tag` input (that tag = release/recovery; empty tag = dry run) |
| Tag owner | `auto-release.yml`'s `ship` job (automation) or a human push — **never** `release.yml` |
| Tag format | `v` + version from root `Cargo.toml` |

```text
merge PR to main (bump via auto-release's release/vX.Y.Z PR or manual)
  → ship tags the main tip v$VERSION (or a human pushes the tag)
  → release.yml starts on the tag push (or the explicit -f tag= dispatch)
  → validate: tag == Cargo.toml version, CI + Pre-Release Gate green for the
    tagged commit, changelog, sync-version clean, package list
  → build matrix / publish crates / npm / GitHub release
```

`release.yml` never creates the tag. A tagged dispatch
(`gh workflow run release.yml -f tag=vX.Y.Z`) releases that tag's commit and is the recovery
path; an untagged dispatch is a dry run that builds everything and publishes nothing. Both run
the same `validate` as a tag push: the target SHA must have green `CI` **and** green
`Pre-Release Gate` runs (bounded 30 m poll, fail-closed) before anything is published.

A tag pushed with `GITHUB_TOKEN` does not trigger tag-push workflows, which is why
`auto-release.yml`'s `ship` dispatches `release.yml` explicitly after pushing the tag — a
`workflow_dispatch` always creates a run.

## Protected-main policy

1. Create `release/vX.Y.Z` (or `chore/release-…`) from updated `main` — or let
   `auto-release.yml`'s `prepare` job open/refresh it after green CI on `main`
2. Run `scripts/sync-version.sh <version>` BEFORE editing manifests manually, then fix CHANGELOG and complete version
   changes (`auto-release` does this via `scripts/release-derive.sh prepare <version>`)
3. Open PR; required CI must pass — a GITHUB_TOKEN-pushed release PR starts in "approval required", so trigger its
   checks with `gh workflow run ci.yml -f ref=release/vX.Y.Z`
4. Merge (squash preferred). Never `git push origin main` for releases
5. Tag the updated `main` tip (`git tag vX.Y.Z && git push origin vX.Y.Z`) or let `auto-release.yml`'s `ship` do it,
   then watch `release.yml`; do not re-tag while it is running

AGENTS.md / hard constraints: main is protected; multi-PR never use `gh pr merge --auto` (stale-base loops).

## CHANGELOG extraction pitfalls

`release.yml` requires:

- Exactly one `## [VERSION]` header
- Header includes date: `## [VERSION] - YYYY-MM-DD`
- Keep a Changelog sections as needed

`body_path` and `generate_release_notes: true` are mutually exclusive in `softprops/action-gh-release` — workflow uses
changelog extraction, not dual modes.

## Idempotent behavior

1. Every publish step is coupled to the tag `release.yml` was given — the workflow never creates one
2. crates.io / npm paths should skip or tolerate already-published versions
3. GitHub release creation should not fail the whole world if re-run after partial success — verify with `gh release list`

## Recovery (approval-gated)

Only after confirming publish state and team approval:

```bash
# Inspect
gh release list --limit 5
gh run list --workflow=release.yml --limit 5
curl -s https://crates.io/api/v1/crates/chaotic_semantic_memory/versions | head

# Re-drive a partial release for an existing tag (idempotent; never delete the tag)
gh workflow run release.yml -f tag=vX.Y.Z

# Already on crates.io and need yank
cargo yank --version X.Y.Z chaotic_semantic_memory
```

Prefer **fix-forward** (patch release) over deleting published artifacts.

## Recovery dispatch (workflow_dispatch)

A tagged dispatch is the recovery path — **one** dispatch covers all three channels, crates.io
included:

```bash
# GitHub Release + npm + crates.io: retry missing artifacts for an existing tag
gh workflow run release.yml -f tag=v0.3.9
# → the same run publishes crates from within release.yml, in dependency order
```

Prove the crates.io side without spending a version — an **untagged** dispatch runs the
`publish-crates` job with `DRY_RUN=true`: the OIDC exchange happens (that is the only
sensor for the configs) and every `cargo publish` carries `--dry-run`, so nothing uploads.

```bash
gh workflow run release.yml          # exchange + packaging, no upload
```

The version comes from the tree's `Cargo.toml` and is cross-checked against what
`cargo metadata` reports for all nine crates before the first upload.

The recovery workflow:

1. Resolves the tagged commit (`git rev-list -n 1 <tag>`) and runs the same `validate` as a tag
   push: tag == version, green CI + green Pre-Release Gate **for that commit**, changelog, sync
2. Each job checks if its artifact already exists → skips if so
3. Publishes only missing artifacts (idempotent) — the crate loop skips by index row, and an
   existing GitHub Release has its assets replaced

**Prerequisites for recovery:**

- Nine **crates.io trusted-publisher configs** exist (owner `d-o-hub`, repository
  `chaotic_semantic_memory`, workflow filename `release.yml`, environment exactly
  `crates.io`) — see `trusted-publishing.md`. No `CARGO_REGISTRY_TOKEN` is read by any
  workflow: #967's nine 403s came from that expired long-lived secret, and OIDC is what
  replaced it. `publish-crates`'s final step re-probes the sparse index for all nine and
  reds the run on any gap, so a missing config shows up as a named missing crate rather than
  a green run with eight of nine published.
- The tagged commit still has a green history: a tagged dispatch gates on the **newest** `CI` and
  `Pre-Release Gate` runs *for the commit the tag points at* (`git rev-list -n 1 <tag>`), not on the current head, so
  an open-PR queue does **not** block a recovery. Verify before promising either — for `v0.3.9`
  (`642238f0`) both are green (41104878082 / 41110522706). Re-running that commit's CI is the way to spoil it:
  the new gate run re-reads today's open-PR list and can refuse where history passed
- `publish-crates` has no CI gate of its own: it runs after `validate` has proven the tag,
  and it refuses to publish unless `cargo metadata` reports the released version for all
  nine crates. That cross-check is the only thing between a mis-tagged release and nine
  `cargo publish` calls.
- Workspace crate names must not be taken by unrelated projects (see below)

## crates.io name conflicts

Workspace crate names may be taken by unrelated projects on crates.io. If so, `cargo publish` will fail with:

```text
403 Forbidden: this crate exists but you don't seem to be an owner.
```

**Solution:** Rename crates before first publish. Use prefixes like `chaotic-semantic-memory-*` or suffixes like `-lib`
to avoid conflicts.

```bash
# Check if names are available
for crate in csm-chaos csm-core-lib csm-traits csm-embedding csm-memory csm-retrieval csm-persistence \
  chaotic_semantic_memory csm-duckdb; do
  echo -n "$crate: "
  cargo search "$crate" 2>/dev/null | head -1
done
```

**Known conflicts (as of 2026-07-22):**

- `csm-core`: Taken by Sesame CSM-1B TTS project → renamed to `csm-core-lib`

## Environment protection (measured 2026-10-31: there is no wait timer here)

This section previously asserted a "default 15 minutes" wait timer on the `crates.io` environment and told
you to remove it. Measured on this repo, `crates.io`, `npm` and `npm-cli` all report `protection_rules: []`;
only `github-pages` carries a rule (`branch_policy`). Nothing can stall `publish-crates` behind an approval
or a timer, so a failed publish has a real cause — on v0.3.9 it was nine `403 authentication failed` uploads
from a dead `CARGO_REGISTRY_TOKEN` (issue #967), not a waiting deployment. Keep it that way: reviewers on the
`crates.io` environment would park the job *between* crate uploads, which is how a partial publish is made.
Since ADR-0107 the publish is a job in `release.yml`, so a protection rule on `crates.io` parks the
release run itself — visible as a job held at `Waiting for approval` rather than a separate workflow
expiring its wait. That is louder, not safer: the job sits between crate uploads.

```bash
gh api repos/{owner}/{repo}/environments \
  --jq '.environments[] | "\(.name) \([.protection_rules[].type])"'
gh api repos/{owner}/{repo}/actions/runs/{run_id}/pending_deployments   # [] when nothing waits (top-level array)
```

**If** protection is ever added to a publish environment, remove it in GitHub Settings → Environments or wait
it out — but query first: an ungated run answers `[]`, and reading that as "the cause" is how a wrong
diagnosis survives a release.

## Local helpers

| Path | Role |
|------|------|
| `scripts/pre-release-validate.sh` | Canonical local gates |
| `scripts/sync-version.sh` | Propagate version |
| `scripts/release-manager.sh` | validate / prepare helpers |
| `.agents/skills/release-management/scripts/validate-release.sh` | Skill-local preflight |
| `.agents/skills/release-management/scripts/create-github-release.sh` | Manual GH release notes helper |

## Not used (stale docs)

This repository does **not** use a separate `semantic-release.yml` or npm `semantic-release` bot for tagging. Version
bumps arrive as `release/vX.Y.Z` pull requests (opened by `auto-release.yml` or by hand); after the merge,
`auto-release.yml`'s `ship` job — not a human — pushes the tag and starts `release.yml`.

## Post-release checklist

- [ ] crates.io shows new version
- [ ] npm packages (WASM + CLI) updated if in scope
- [ ] GitHub Release notes non-empty
- [ ] Pages/docs still building
- [ ] No accidental second tag for same version
- [ ] Workspace crate names verified available before next release
