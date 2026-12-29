# Dependency Maintenance

The published library has **no runtime or development dependencies**, including with its optional `sqlx` feature.
External drivers and test tools live in separate unpublished crates. Updating them does not raise the library's
Rust 1.85 minimum or change a previously published crate.

This inventory describes the development checkout. Each release tag preserves the dependency inventory for that version. [Release history](../CHANGELOG.md)

## Current Direct Dependencies

The two SQLx fixtures and the locked `cargo-fuzz` and `cargo-semver-checks` tools now use `serde_json` 1.0.157.
This resolves [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
[RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) and
[RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html). Their lockfiles also replace
yanked `serde`, `serde_core` and `serde_derive` 1.0.229 with 1.0.230. Run `make fuzz-setup` and
`make semver-setup` to rebuild previously installed tools with these lockfiles.

On 2026-11-24, RustSec reported [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html)
in both SQLx execution fixtures. Their lockfiles now select `url` 2.5.9, which fixes a stack overflow in URL origin
calculation. Dependabot had no open alerts at review time. The published library does not depend on SQLx or `url`.

The tables record versions used by this checkout; tool and image pins not changed here retain their earlier
verification dates. Committed lockfiles record transitive resolution. The SQLite advisory fixed during 0.2.2
preparation remains resolved by the upstream pin described below.

| Dependency | Version | Scope |
| --- | --- | --- |
| [SQLx](https://crates.io/crates/sqlx) | 0.9.1 release for PostgreSQL/MySQL; upstream revision `10462fa4` for SQLite | Execution fixtures; Rust 1.94+ |
| [Tokio](https://crates.io/crates/tokio) | 1.54.1 | Async fixture runtimes |
| [Proptest](https://crates.io/crates/proptest) | 1.11.0 | Generated properties; Rust 1.85+ |
| [Syn](https://crates.io/crates/syn) | 3.0.10 | Syntax-aware assertion-policy checker |
| [proc-macro2](https://crates.io/crates/proc-macro2) | 1.0.107 | Source spans and tokens for the checker |
| [libfuzzer-sys](https://crates.io/crates/libfuzzer-sys) | 0.4.13 | Isolated fuzz entry points |

SQLite uses `libsqlite3-sys` 0.39.1 and bundled SQLite 3.54.1. Released SQLx 0.9.0 only accepts versions below 0.38,
so the SQLite fixture temporarily pins SQLx to upstream commit
[`10462fa4414c6c7f1ed1d39bb31678e3b726878c`](https://github.com/transact-rs/sqlx/commit/10462fa4414c6c7f1ed1d39bb31678e3b726878c).
This revision permits patched 0.39.x and includes upstream changes since the 0.9.0 release; the complete SQLite
execution suite validates that snapshot. PostgreSQL/MySQL use the published 0.9.1 dependency. Both driver fixtures
require Rust 1.94 and run on stable CI; core, property, and policy-checker tests retain Rust 1.85 checks.

[RUSTSEC-2026-0459](https://github.com/RustSec/advisory-db/blob/main/crates/libsqlite3-sys/RUSTSEC-2026-0459.md)
concerns memory disclosure when opening a crafted database/WAL file pair. This repository uses fresh in-memory
fixtures, and the published RestQS library does not include SQLite. Applications own their database dependencies
and should audit their own lockfiles; upgrading RestQS alone does not upgrade their SQLite engine.

The published SQLx SQLite driver 0.9.1 accepts `libsqlite3-sys >=0.30.1, <0.41.0`, including the fixture's patched
0.39.1. Switching the fixture from its tested Git revision to this registry release requires checking the resolved
lockfile, Rust 1.94 build, RustSec audit and SQLite execution suite, then updating the example manifests together.
[SQLx SQLite 0.9.1 dependency metadata](https://crates.io/api/v1/crates/sqlx-sqlite/0.9.1/dependencies)

Fixture examples use SQLx 0.9's `AssertSqlSafe` only for repository-built statements;
request values stay separate binds.

## Tools and CI

| Tool or CI dependency | Pinned release |
| --- | --- |
| Coverage Rust toolchain | 1.98.1 |
| cargo-llvm-cov | 0.9.2 |
| cargo-audit | [RustSec revision `865ea9d8`](https://github.com/RustSec/rustsec/commit/865ea9d8f7b69e4262cc4ad236fa98e881d7f21f), built with its upstream lockfile |
| cargo-fuzz | 0.13.2 |
| cargo-semver-checks | 0.51.0 |
| Fuzz Rust toolchain | nightly-2026-09-27 |
| actions/checkout | v7.0.1, full commit pinned |
| actions/upload-artifact | v7.0.2, full commit pinned |
| rust-lang/crates-io-auth-action | v1.0.6, full commit pinned |
| PostgreSQL service image | 18.7, manifest digest pinned |
| MySQL service image | 26.10.0, manifest digest pinned |

Use `make audit-setup`, `make coverage-setup`, `make fuzz-setup`, and `make semver-setup` from a full checkout.
The audit tool's published 0.23.0 lockfile includes affected Quinn and URL packages. Use the pinned upstream
revision until a registry release ships an audited lockfile. Coverage 0.9.2 updates the affected quick-xml
and ruzstd dependencies. The fuzz tool uses a reviewed lockfile to pick up the crossbeam-epoch fix.

The API checker uses a small manifest patch to select gix 0.91. Its older Git backend requires a version of
faster-hex that still resolves heapless 0.8, which has outstanding soundness advisories. The new graph removes
heapless and selects url 2.5.9. Remove the patch when a released checker resolves these fixes. Both locally
maintained tool lockfiles are checked by `make audit` with warnings denied. To refresh one, verify the upstream
crate checksum, apply its manifest patch if present, update its lockfile with Rust 1.98.1, then audit, build
and exercise the tool before committing the replacement.

GitHub Action pins resolve to the reviewed upstream release tags. The database versions identify the official Docker
images used for conformance. PostgreSQL 18.7 includes the November 2026 security fixes, and MySQL 26.10.0 supersedes the affected
26.7 releases in Oracle's October 2026 advisory. See the [PostgreSQL 18 security table](https://www.postgresql.org/support/security/18/)
and [MySQL Community security advisory](https://dev.mysql.com/community/security/advisories/2026-10-20/).
Production database upgrades are application-owned; these services are disposable test databases.

The service fixture uses ctutils 0.4.8, rustls 0.23.46, rustls-webpki 0.103.17, and webpki-roots 1.0.12 to resolve
RUSTSEC-2026-0385, RUSTSEC-2026-0346 through RUSTSEC-2026-0349, RUSTSEC-2026-0382, and RUSTSEC-2026-0381.
The benchmark harness depends only on the local RestQS checkout. All seven manifest scopes must pass the release audit.

## Transitive Constraints

Update to the latest versions accepted by the upstream dependency graph and supported toolchains; do not force a new
major version into a dependency that requires an older incompatible API. Current exceptions are:

- The SQLite fixture retains patched libsqlite3-sys 0.39.1. The newer 0.40.0 is outside the pinned SQLx range;
  both bundle SQLite 3.54.1, so selecting 0.40.0 is not required to retain the existing SQLite security fix.
- Proptest remains at 1.11.0 for the property fixture's Rust 1.85 coverage. Version 1.12.0 requires Rust 1.88.
- Some driver/property transitive dependencies still require Syn 2. The direct checker uses Syn 3; replacing a nested
  `^2` requirement with 3 is an upstream migration, not a lockfile refresh.
- The property fixture keeps wasip2 1.0.1+wasi-0.2.4 under its Rust 1.85 resolution policy. The newer
  1.0.4+wasi-0.2.12 requires Rust 1.87 and is not compatible with that fixture's declared minimum.

Other older major versions can coexist when required by upstream ranges. `cargo update --verbose` reports available
alternatives; inspect reverse dependency trees before changing constraints. A passing audit is distinct from having
no newer releases, and current versions still need behavior tests.

## Update Procedure

Dependabot checks all seven Cargo manifest scopes and GitHub Actions weekly. Review image and tool pins against upstream
release metadata as part of dependency maintenance; `latest` tags are discovery aids, never committed deployment pins.

1. Check stable releases on crates.io, GitHub release/tag references, official Docker Hub tags/digests, and Rust channel
   manifests. Confirm the minimum Rust version and migration requirements before changing a manifest.
2. Update exact direct versions, then run `cargo update --manifest-path <path>/Cargo.toml --verbose` for each isolated
   crate. Review lockfile additions/removals, licenses, RustSec status, and any constrained older versions.
3. Preserve full action commit hashes and image manifest digests. Update Makefile/CI tool pins together and keep
   installation and integration docs consistent with executable examples.
4. Run `make verify`, `make verify-sqlite`, `make verify-properties`, `make verify-services` with disposable databases,
   `make fuzz-smoke`, `make coverage`, and `make audit`. Keep MSRV tests and the package-content check.
5. Record changed versions, upstream constraints, and validation in the PR. A dependency-only developer-tool update
   does not require republishing an unchanged, dependency-free library.
