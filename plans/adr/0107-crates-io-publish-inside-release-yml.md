# ADR-0107: crates.io Publishing Lives in `release.yml`, Where the Trusted-Publisher Configs Point

## Status

Accepted (2026-11-29). Supersedes the *placement* decision of
[ADR-0104](0104-crates-io-oidc-trusted-publishing.md) (publish from a separate
`workflow_dispatch`-triggered file) and the dispatch-handoff consequences of
[ADR-0106](0106-release-trigger-tag-push.md). ADR-0104's mechanism is retained unchanged: the
credential is a short-lived token from the GitHub OIDC exchange
(`rust-lang/crates-io-auth-action`), never a stored secret.

## Context

Every crates.io publish from CI has failed, always for the same reason, and it was never the
credential. Run `44030925121` (2026-11-17, `dry_run: true`) answered:

```
Status: 400. Error: The Trusted Publishing config for repository `d-o-hub/chaotic_semantic_memory`
does not match the workflow filename `publish-crates.yml` in the JWT.
Expected workflow filenames: `release.yml`, ... (x9)
```

The nine configs name `release.yml`. The publisher lived in `publish-crates.yml`, so the JWT's
`job_workflow_ref` could never match. The split was not arbitrary: ADR-0104 moved the job out
because `release.yml` was then `workflow_run`-triggered, and crates.io refuses OIDC tokens minted
from `workflow_run` — the trigger had to change, and moving the job was the cheapest way to get a
token crates.io would accept for a config it could only be told about later.

ADR-0106 removed that constraint. `release.yml` is now `v*`-tag-push and `workflow_dispatch`
triggered, both events crates.io accepts from an ordinary job, and do-harness — the pipeline this
one was ported from — publishes its crates inside `release.yml` for exactly this reason.

Two ways to reconcile the mismatch, and only one of them is free:

- **Edit the nine crates.io configs** to name `publish-crates.yml`. That is nine UI edits in a
  console with no API, which is why issue #1070 has been open since 2026-11-25 with the work
  described as owner-only.
- **Move the job to where the configs already point.** One file, no UI, no waiting.

## Decision

The crates.io publish is a job in `release.yml`, named `publish-crates`:

- It runs when the release is real (`needs.validate.outputs.release-needed == 'true'`) **or** on an
  untagged `workflow_dispatch`, where `DRY_RUN` is true and every `cargo publish` carries
  `--dry-run`. That second path is the point: the OIDC exchange is the only sensor for whether the
  nine configs match, and before this ADR the only way to ask was a dispatch of a workflow whose
  token the configs rejected.
- `environment: crates.io` and `id-token: write` are kept. The environment claim is part of what
  crates.io matches; an unset environment in the config accepts any value, so keeping the claim is
  safe under either reading, and dropping it would be the only way to fail both.
- The job keeps ADR-0104's other properties: a 25-minute bound under crates.io's 30-minute token
  lifetime, `concurrency` keyed on the repository with `queue: max` and `cancel-in-progress: false`
  (a cancelled publish is a partially published version), a reconciliation step that re-probes all
  nine index rows, and no `secrets.CARGO_REGISTRY_TOKEN` anywhere.
- `publish-crates.yml` and the `trigger-crates-io-publish` job (a dispatch POST plus a poll of the
  spawned run) are deleted. Nothing dispatches a publish any more, so nothing has to wait 38
  minutes for one. `verify-release` still needs the job and still probes all nine rows itself.
- The `notify` verdict reads `needs.publish-crates.result` instead of the retired dispatch result.
- `validate`'s "CI and Pre-Release Gate are green for target commit" preflight is skipped for that
  dry run (`if: github.event_name == 'push' || inputs.tag != ''`), like the tag assertions beside it.
  It has to be: Pre-Release Gate is `workflow_run`-triggered on `main` only, so a branch head has no
  gate run to find, and the sensor this ADR calls the proof would be reachable only *after* the merge
  it is supposed to justify. The first attempt at the sensor (run 46389783527, 2026-11-30) is the
  observation: an untagged dispatch on a PR head was refused at that step. A dry run uploads nothing,
  so the preflight protects nothing on that path; tag pushes and tagged recovery dispatches are
  unchanged, and the fixture asserts all three directions.

## Consequences

- Zero crates.io UI edits. The configuration that already exists becomes correct, instead of the
  pipeline waiting for a human to type nine times.
- The untagged dry run is now the documented way to prove the configs **and** packaging, and it
  exercises nine `cargo publish --dry-run` calls rather than the zero the old dispatch path could
  reach. `scripts/test-verify-release-step.sh` asserts both directions: the dry run packages every
  member instead of skipping the published ones, and a real release still skips what is live.
- `release.yml` grows by the publisher, so its gate now covers crates.io too — one file to review,
  and no cross-file dispatch contract to keep in sync. The fixture's cross-file schema gate is
  replaced by structural assertions on that one job.
- A `workflow_run` trigger on `release.yml` would silently break publishing again, so the fixture
  reds if `release.yml` is triggered by anything other than `push: tags: ['v*']` and
  `workflow_dispatch`.
- Issue #1070 keeps two open items and loses one: the dry-run dispatch proof (now a dispatch of
  `release.yml` with no tag) and the legacy API-token revocation, which stays an owner action
  because deleting a GitHub secret does not revoke a crates.io token.
- The first green evidence under this design is a dry-run dispatch, not a release. Until one is
  recorded, `crates_io_trusted_publishers_configured` and `release_run_drives_crates_io_publish`
  stay false in `plans/GOAP_STATE.md`, because an unrun mechanism is a claim.
