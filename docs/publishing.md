# Publishing

This project publishes to crates.io as `restqs`. Each release must use an unpublished version in `Cargo.toml`.
Published crate versions cannot be overwritten; check the [version history](https://crates.io/crates/restqs/versions)
before preparing an update.

The package ships source, tests, examples, docs, policy files, `Makefile`, `SUPPORT.md`, and `LICENSE`. Release automation
and its Python tests stay in `.github/` and are excluded from the crate.

## Publication Records

For the newest release, check the [live publication record](https://github.com/OneTesseractInMultiverse/restqs/blob/main/docs/publishing.md#publication-records).

**RestQS 0.2.4 was published on 2026-12-29** (America/Costa_Rica). Its Rust 1.85 minimum, empty default
features, optional `sqlx` adapter, and dependency-free manifest remain the supported library contract.

| Record | Published value |
| --- | --- |
| Registry | [restqs 0.2.4 on crates.io](https://crates.io/crates/restqs/0.2.4) |
| Release tag | [`v0.2.4`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.4) |
| Peeled commit | `6661cd8fb976141a3e4959ec4976fd4a7e7ea556` |
| Successful publication | [Publish run 52608330837](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/52608330837) |
| Released documentation | [API](https://docs.rs/restqs/0.2.4/restqs/) and [SQL adapter](https://docs.rs/restqs/0.2.4/restqs/adapters/sqlx/) |

Use the [published 0.2.4 API baseline](compatibility.md#public-api-comparison-baseline) for the next compatible release.
The verified registry archive has SHA-256 `c53708527c1cb800760264f0cb13eab1ce4c196ba73e14b58f0a3744e671fadc`. Its embedded source commit matches the release tag.

### Previous publications

- [0.2.3](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.3), published on 2026-12-02 from
  `95f77e4e42812b4e81ee211ffe479903006d19b2` through [Publish run 46948300869](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/46948300869).

- [0.2.2](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.2), published on 2026-11-10 from
  `401a8862a482244bb80e41192fea80a60f1e9ff1` through [Publish run 42933852175](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/42933852175).
- [0.2.1](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.1), published on 2026-10-26 from
  `df4606ec519614f15361f53ae5d9fe922a48cc4e` through [Publish run 40400089944](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/40400089944).
- [0.2.0](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.0), published on 2026-09-26 from
  `e1f3cbdd5e7c722c5eb623a4faaba6a16703fbdc` through [Publish run 36276976250](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/36276976250).

The [changelog](../CHANGELOG.md) records the changes in each version.

## Release Flow

Choose the version using the [compatibility policy](compatibility.md). Before 1.0, an intentional API, query-behavior,
or library-MSRV break requires the next `0.x` line; a compatible `0.2.x` patch must preserve that line's contract, except
for the documented security-fix allowance. Applications moving from 0.1.x to the published 0.2 line must follow
[the migration guide](migration-0.2.md). Compare both feature surfaces against the recorded published baseline before
merging the release-preparation PR; the API review complements CI and is not inferred from a version bump.

Merge the reviewed version and changelog changes into `main`, then create a new tag matching the unpublished version in `Cargo.toml`.
Publishing a GitHub release starts `.github/workflows/publish.yml`.

```mermaid
flowchart LR
  tag["Tag a merged commit"] --> resolve["Resolve tag to commit SHA"]
  resolve --> checks["Stable, MSRV, RustSec, quality policies"]
  checks --> package["Package dry run"]
  package --> approval["Maintainer approves crates-io deployment"]
  approval --> auth["Short-lived Trusted Publishing token"]
  auth --> publish["Publish the validated commit"]
```

The resolver accepts an actual tag in `refs/tags/`, peels annotated tags, and checks the manifest from that commit.
A similarly named branch, missing tag, mismatched version, or commit outside `origin/main` is rejected. Manual publication
must run the workflow from `main`. A release event must reference its own tag and commit.

Every downstream checkout uses the resolved full commit SHA. Moving the tag while validation or approval is pending
cannot change the source that is published. The resolved tag and commit appear in the Actions run summary.

The release workflow reuses CI for stable Rust, Rust 1.85.0, the RustSec audit, and the required quality policies. Both Rust jobs check, test, and build
documentation with and without `sqlx`; stable also runs formatting, Clippy, release-policy tests, and packaging.
The quality job requires the syntax-aware one-assertion policy and 100% source line coverage with pinned tooling.
A separate release job requires `cargo publish --dry-run --locked --registry crates-io`. Publication
requires all these jobs to succeed and the environment approval before requesting a crates.io token.

## GitHub Environment

The repository's `crates-io` environment uses the following policy:

| Setting | Value |
| --- | --- |
| Deployment branches and tags | Selected branches and tags |
| Allowed branch | `main` |
| Allowed tags | `v*` |
| Required reviewer | `OneTesseractInMultiverse` |
| Prevent self-review | Disabled for the solo maintainer |
| Allow administrators to bypass protection rules | Disabled |

This gives the maintainer an explicit release approval while allowing them to approve a workflow they started. Add an
independent reviewer and enable prevention of self-review if maintainership expands. Administrators must still use the
normal approval gate.

Configure or inspect these settings under **Settings → Environments → crates-io**. The branch and tag rules refer to the
workflow's event ref, not its checkout SHA: manual publication runs from `main`, and GitHub releases run from `v*` tags.
The resolver additionally requires the tagged commit to be merged into `main`.

Verify the settings through the GitHub CLI:

```sh
gh api repos/OneTesseractInMultiverse/restqs/environments/crates-io
gh api repos/OneTesseractInMultiverse/restqs/environments/crates-io/deployment-branch-policies
```

Expect `can_admins_bypass: false`, the required reviewer, `prevent_self_review: false`, and exactly the `main` branch and
`v*` tag policies. Referencing an environment in YAML alone does not configure these protections.

## Trusted Publishing

RestQS publishes through GitHub Actions using Trusted Publishing. In
[the crate settings](https://crates.io/crates/restqs/settings), verify the saved GitHub Actions Trusted Publisher matches:

| Setting | Value |
| --- | --- |
| GitHub owner or organization | `OneTesseractInMultiverse` |
| Repository | `restqs` |
| Workflow filename | `publish.yml` |
| Environment | `crates-io` |

Confirm all four values in the saved configuration, including the environment. No persistent crates.io token needs to
be stored in GitHub Secrets. The pinned `rust-lang/crates-io-auth-action` exchanges the publish job's OpenID Connect
identity for a short-lived token; only the publish step receives that token. The action revokes it when the job ends.

The crate already exists, so no bootstrap publication is needed. If Trusted Publishing authentication fails, check the
four settings above and the GitHub environment rules before rerunning the workflow. See the
[crates.io Trusted Publishing documentation](https://crates.io/docs/trusted-publishing) and the
[authentication action](https://github.com/rust-lang/crates-io-auth-action).

## Preparing an Update

The examples below use 0.2.5. Select an available version and use it consistently in the manifest, notes and tag.

1. Update `Cargo.toml` to an unpublished version and update `CHANGELOG.md`. Complete the API/behavior comparison and
   migration-note steps in [the release checklist](release-checklist.md#prepare-the-version), then merge the PR.
2. Create and push the matching tag on the reviewed `main` commit. For example, after changing the manifest to `0.2.5`:

   ```sh
   git switch main
   git pull --ff-only
   git tag -a v0.2.5 -m 'Release v0.2.5'
   git push origin v0.2.5
   ```

3. Validate without publishing or creating a GitHub release:

   ```sh
   gh workflow run publish.yml --ref main -f tag=v0.2.5 -f publish=false
   gh run list --workflow publish.yml
   ```

   Inspect that run and its resolved SHA. Validation-only runs never enter the publishing environment and never request
   an OpenID Connect token. They can also run from a branch when testing changes to the workflow, but the target tag
   still has to resolve to a commit merged into `main`.

4. Prepare a draft GitHub release for the validated tag using the reviewed changelog notes:

   ```sh
   gh release create v0.2.5 --verify-tag --draft --title v0.2.5 --notes-file release-notes.md
   ```

   Keep `release-notes.md` outside the package, or remove it after use. A draft does not publish to crates.io.
   Review the draft and publish it when ready:

   ```sh
   gh release edit v0.2.5 --draft=false
   ```

5. Wait for the release checks, then approve the `crates-io` deployment from the Actions run. Check the published version
   on crates.io and its documentation on docs.rs.
6. Complete the [post-publication documentation updates](release-checklist.md#validate-and-publish), including the active
   API baseline, security support table, installation status, and this release record. Preserve historical release facts.

Use manual publication to retry a failed run for an unpublished version:

```sh
gh workflow run publish.yml --ref main -f tag=v0.2.5 -f publish=true
```

Retries run all gates again and still require approval. If an upload timed out, check crates.io before retrying: a
successful upload cannot be repeated with the same version. Fix a published release by preparing a new version.

## Local Verification

Use Python 3.11 or newer for the release-policy tests:

```sh
python3 -m unittest discover -s .github/scripts -p 'test_*.py'
make verify
make coverage
make package-list
make package
cargo publish --dry-run --locked --registry crates-io
```

The Python unit tests use in-memory event and Git fixtures and one assertion per test. They require no credentials,
network, or repository files. `make verify` covers linting, tests, doctests, and docs for both feature configurations.
`make package-list` shows the files sent to crates.io; package verification compiles the packaged copy.

## docs.rs

The [latest published API documentation](https://docs.rs/restqs/latest/restqs/) tracks the current registry release. docs.rs builds with all features,
exposing the optional adapter alongside the core API.
`make doc` builds documentation with `RUSTDOCFLAGS="--cfg docsrs -D warnings"`, with and without `sqlx`. Broken links
and rustdoc warnings fail the build. GitHub Actions publication does not need a separate docs.rs credential.

crates.io and docs.rs display documentation from the published package. The 0.2.0 package was prepared before upload,
so its bundled README and guides retain their pre-publication wording. Corrections merged into `main` are available in
the [repository documentation](https://github.com/OneTesseractInMultiverse/restqs#documentation); they do not rewrite
the published archive or a docs.rs build of it. Shipping corrected documentation on those versioned surfaces requires
a new crate version. Keep release tags immutable and include the corrections in the next release.
