# Post-publish verification — what a green Release run still does not prove

`verify-release` enumerates the full set — **9** crates.io index paths, both npm packages, and the expected
release assets (5 CLI targets → 7 files with `SHA256SUMS` and the WASM tarball, from the same
`scripts/release-cli-matrix.sh` output that drives the build) — and accumulates misses instead of aborting at
the first. It waits on `publish-crates`, so the crates it probes are the ones that job just
tried to publish: a crates.io gap is a *failure with a named job to open*, not an instruction to go dispatch
something by hand — re-driving the release with `gh workflow run release.yml -f tag=v*` is the recovery path
(re-dispatching that tag covers a crates-only gap, and an untagged `release.yml` dispatch is
the build-only dry run). Inside the
publishing path, the set is split across steps — seven members in one loop, then the root crate, then
`csm-duckdb` last because it path-depends on the root and polls the sparse index for it — so read every
`run:` block, not just the loop header, before claiming a crate was covered.

Rules that came out of validating the 0.3.9 scripts against the *previous* release:

- **A green `Release` run is not proof that a release happened.** Every publish job keys on
  `needs.validate.outputs.release-needed == 'true'`, which only a tag-carrying trigger (push of `v*` or a
  tagged dispatch) sets — an untagged dispatch is a dry run — so a mis-triggered run can conclude `success`
  having published nothing. Measured: run **41186134783** (2026-10-31T08:49Z, the old `workflow_run` trigger)
  had all nine jobs skipped, only `notify` (`if: always()`) green, and crates.io still at 0/9. Read the job
  list, then the registry (#969).
- **Run the control, don't hope for it.** A verifier is trusted only after one input that must pass **and**
  one that must fail produce those outputs. Most verifier bugs do not crash — they print a confident
  sentence about a different fact ("release missing" for a **lightweight** tag whose `.object.url` contains
  `commits/`, never `tags/`; "published without provenance" for a version that was never published).
- **Probe a tag with `GET /repos/{o}/{r}/git/matching-refs/tags/{t}`** and match `.ref`; `git/ref/{t}` +
  `.object.url` only answers for annotated tags.
- **Make the scratch dir disposable.** `gh release download` refuses to overwrite, so a re-run of an otherwise
  correct script fails its own asset check; `rm -rf "$WORK"` at the top, not EEXIST handling per call.
- **Pin the repository, not the cwd.** `gh …`/`git ls-remote` resolve from the current directory's remote; run
  from outside a checkout they emit a git error into the slot reserved for a verdict. Pass `--repo`/`git -C`
  and give the error branch its own label (`FAIL`, not `MISS`).
- Before a release, confirm the publish environments cannot stall: `protection_rules: []` means no wait timer
  and no required reviewer; mid-run use `…/actions/runs/{id}/pending_deployments`.
- **Intra-workspace version pins drift silently — run the edge audit, not the version grep.**
  `^0.3.8` accepts `0.3.9`, so a stale member pin resolves fine, every test passes, and
  `Cargo.lock` (which records resolved versions, not requirements) never churns. #964 measured
  18 of 26 pins stale across 11 manifests while `verify-version-sync.sh` printed
  `✓ All local versions synchronized`. `python3 scripts/workspace-version-edges.py --check`
  is the sensor; `--sync <ver>` is the writer, from the same parser.
  Detail: [version-pin-edges.md](version-pin-edges.md).
- **A crates.io credential cannot be probed; only the publish itself is evidence.** v0.3.9 burned nine
  `403 authentication failed` uploads ≈142 s apart (run 41110522627) because each crate only fails at *its
  own* upload, after a full verify build. The #967 fix tried to pre-flight that with
  `curl -H "Authorization: api-token $T" https://crates.io/api/v1/me` and require **200** — a probe that can
  never pass: crates.io serves `/api/v1/me` behind `AuthCheck::only_cookie()`, so no token, valid or dead,
  returns 200. It survived review because its own fixture stubbed the 200 (ADR-0104). What actually closes
  the window: guard on an **empty** exchange output, abort the loop on the first 401/403 instead of repeating
  a dead credential per crate, and re-probe the sparse index for all nine at the end and red the run on any
  gap. The related trap moved too: a token-based job declaring `environment: crates.io` silently used the
  *environment* secret over a differing repo copy; under OIDC the environment is a claim in the assertion, so
  the config must name environment `crates.io` exactly or that crate's exchange fails alone.
- **Do not chase the `E0432` you see in a later crate's verify build.** `cargo publish` verifies in an
  isolated build that resolves companions from the **registry**, so when the root crate's upload 403s, the
  next crate rebuilds against the *previous* published version and fails on symbols that exist in the tree.
  It reads like a feature-gate defect and is a consequence of the credential.
- If anything after the tag exists, recover with `gh workflow run release.yml -f tag=v*`
  — never delete or re-create the tag. The guards are idempotent, so a partial release is re-driven, not
  rebuilt.
