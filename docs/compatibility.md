# Compatibility Policy

RestQS follows Cargo's compatible release lines and adds explicit guarantees for query behavior, error codes, and the
minimum supported Rust version (MSRV). Being pre-1.0 does not make patch releases unrestricted. This policy applies to
releases from 0.2 onward; it does not change previously published artifacts. For the latest published API comparison baseline, consult the
[current repository baseline](https://github.com/OneTesseractInMultiverse/restqs/blob/main/docs/compatibility.md#public-api-comparison-baseline).
Earlier comparisons remain below as migration history.

## Release Lines

| Version change | RestQS policy |
| --- | --- |
| `0.2.0` → `0.2.1` | Compatible fixes and compatible additions; preserve existing Rust APIs, supported query behavior, error-code meanings, and MSRV, subject to the security exception below. |
| `0.2.x` → `0.3.0` | New incompatible line. API or behavior changes require a migration guide. Cargo requirements such as `restqs = "0.2"` do not select it automatically. |
| `1.2.3` → `1.2.4` | Compatible fixes and documentation updates. |
| `1.2.3` → `1.3.0` | Compatible new APIs/features; existing supported uses continue working. |
| `1.x` → `2.0.0` | Incompatible API, behavior, or MSRV changes, with migration notes. |

Cargo treats a change in the leftmost nonzero version component as incompatible; it does not inspect behavior.
`0.0.x` versions have no shared compatible line and are not used for supported releases here. Prerelease versions are
explicit opt-ins whose APIs may change before the final release. See the
[Cargo compatibility reference](https://doc.rust-lang.org/cargo/reference/semver.html).

The project supports vulnerability fixes on the latest published minor line, as stated in [SECURITY.md](../SECURITY.md).
A compatibility promise within a line does not promise indefinite maintenance of older lines. Unreleased `main` is not
a supported release; applications using a Git/path dependency must review its migration notes before updating.

## Rust API Shape

A change is incompatible when existing supported downstream source stops compiling. Review public paths, signatures,
trait implementations and bounds, feature availability, and construction/pattern-matching syntax, including these cases:

| Change | Classification |
| --- | --- |
| Remove/rename an item, change an argument/type, tighten a bound, remove `Copy` | Incompatible. The 0.2 field constructors and SQL adapter changes are examples. |
| Add a field to a struct whose fields are all public, such as `ParserLimits` | Incompatible: downstream struct literals can break, even with `Default` or an optional field type. Adding a private field also breaks those literals. |
| Add a variant to an exhaustive enum such as `RqsValue`, `ValueKind`, `FilterOp`, or `SqlDialect` | Incompatible: downstream exhaustive matches can break. Changing variant fields can also be incompatible. |
| Add `#[non_exhaustive]` to an already published exhaustive type | Incompatible; the attribute is not a retroactive compatibility escape hatch. |
| Add a variant to the already non-exhaustive `RqsError` | Usually source-compatible; still review its effect on accepted input and error-code behavior separately. Existing code must keep a fallback match arm. |
| Add an independent method, type, or opt-in feature without changing existing signatures or behavior | Compatible after checking trait resolution, feature interactions, and downstream usage. |

Private implementation refactors do not require an incompatible line when observable behavior stays the same. SQL
mapping and application/database execution remain adapter/repository responsibilities; the core plan remains independent
of storage. Renaming fields in the public plan or changing its interpretation is a contract change even if parsing still
succeeds.

## Query and Error Behavior

Compatibility covers supported query syntax, value interpretation, documented validation precedence, parser limits,
plan contents, and adapter semantics, including placeholder/bind correspondence. A previously supported query must keep
its meaning within a compatible line. Removing syntax, tightening a default limit, or rejecting previously supported
values normally requires an incompatible release. Adding syntax must not reinterpret existing valid queries.

Existing `RqsError::error_code()` strings and meanings stay stable within a compatible line. Removing/renaming/reusing a
code, or intentionally assigning a different code to an already specified failure, is incompatible. A code for a new
opt-in feature can be additive. New stricter validation needs a behavior review even when its Rust enum addition is
source-compatible. Human-readable `Display` wording and `Debug` formatting are not stable machine interfaces; use
`error_code()` for classification. Redaction guarantees must still hold when messages change.

Examples are integration guidance rather than additional public Rust APIs, but changes affecting authorization,
projection, pagination, or returned rows still need tests and release/migration notes. Execution timeouts, result budgets,
and database behavior remain application-owned.

## Stricter Validation and Security Fixes

The default is to put intentional accepted-input or validation-precedence changes in an incompatible line. The 0.2
migration therefore records duplicate controls/catalog names, reserved names, finite floats, list/operator rejection,
and regex-flag enforcement alongside the source API changes. Calling a change a bug fix does not by itself exempt it.

A compatible patch may reject input that was already explicitly documented as invalid, or close a demonstrated security
boundary bypass, when preserving the old behavior would leave users exposed. This narrow exception is for validation
and safe failure behavior; it does not permit unrelated source API breaks or an MSRV increase. Prefer preserving existing
error codes for existing failure classes. If a security correction must change acceptance or error classification, explain
the affected requests, security rationale, resulting code, and client migration in the changelog and migration notes;
coordinate disclosure privately when necessary. Do not silently present it as behavior-preserving.

The published 0.1.1 release already tightened calendar validation, operator boundaries, regex/operator combinations, and
value-size enforcement, and corrected SQL null semantics and error redaction. Its changelog remains the historical
record. Version 0.2.0 deliberately groups further validation changes with its incompatible API migration.

## Rust and Tooling Versions

The library MSRV is the `rust-version` in `Cargo.toml`, currently **Rust 1.85**, tested with and without `sqlx`. Keep that
MSRV for all patches in a `0.x` line. Raising the library MSRV requires the next `0.x` line before 1.0, and a major version
after 1.0 under this project's stricter guarantee. Announce the old/new MSRV and reason in release notes and update CI.

Developer tooling and unpublished fixtures may require newer Rust when their requirements are explicit. The SQLx 0.9
database fixtures require Rust 1.94; the coverage job uses pinned Rust 1.98.1; fuzzing uses pinned nightly. These do not
raise the library MSRV or add dependencies to its published manifest. Application dependencies may impose their own
MSRV. Keep installation examples clear about that distinction.

## Public API Comparison Baseline

Use published **0.2.4** as the comparison baseline for the next compatible update. For later releases consult
[the current repository policy](https://github.com/OneTesseractInMultiverse/restqs/blob/main/docs/compatibility.md#public-api-comparison-baseline).

- Tag: [`v0.2.4`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.4).
- Peeled commit: `6661cd8fb976141a3e4959ec4976fd4a7e7ea556` (the annotated tag object has a different ID).
- Published to [crates.io](https://crates.io/crates/restqs/0.2.4) on 2026-12-29 (America/Costa_Rica) through the
  [CI publication workflow](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/52608330837).
- Manifest: version `0.2.4`, edition `2024`, Rust `1.85`, empty default features, optional `sqlx`, no dependencies.
- Released API: [restqs 0.2.4 rustdoc](https://docs.rs/restqs/0.2.4/restqs/), including the
  [SQL adapter](https://docs.rs/restqs/0.2.4/restqs/adapters/sqlx/).

From a full Git checkout, install the pinned comparison tool and run both feature surfaces:

```sh
make semver-setup
git fetch origin tag v0.2.4
git rev-parse 'v0.2.4^{commit}'
cargo +1.98.1 semver-checks --baseline-rev 6661cd8fb976141a3e4959ec4976fd4a7e7ea556 --only-explicit-features --release-type patch
cargo +1.98.1 semver-checks --baseline-rev 6661cd8fb976141a3e4959ec4976fd4a7e7ea556 --all-features --release-type patch
```

The setup target verifies the 0.51.0 crate checksum, applies the reviewed Git backend update and installs from
the committed tool lockfile with Rust 1.98.1. The repository audit checks that lockfile with warnings denied.
See [dependency maintenance](dependencies.md) for the reason and the upstream replacement condition.

Check that the peeled tag matches the recorded commit before comparison. Both comparisons must pass for a compatible
0.2.x update. `--release-type patch` enforces compatibility with the baseline even if the local manifest version has
not changed or has already been bumped. Investigate every diagnostic and distinguish tool/build failures from API
findings. Do not use `|| true` to turn failures into successful verification.

After a new release, record its tag and full commit as the next baseline; never move the old tag. When preparing the
first release of a new incompatible line, keep the latest published release as the comparison baseline until publication
and document every accepted break in that line's migration guide.

The comparison tool is a maintainer-only check, not a parser dependency or an automatic merge gate. Its pinned version
requires a newer toolchain than the library; use the command above. Automated API analysis cannot prove query behavior,
error-code meaning, MSRV, or database semantics. Review the source diff, changelog, focused tests, and migration guide as
part of the [release checklist](release-checklist.md). Record the baseline, command results, accepted changes, and migration
links in the release-preparation PR.

## Historical 0.2.3 to 0.2.4 Comparison

RestQS 0.2.4 passed all 229 API checks for each of the core and all-feature configurations against
[`v0.2.3`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.3), commit
`95f77e4e42812b4e81ee211ffe479903006d19b2`. Field permissions and count limits are opt-in.
The borrowed predicate view leaves existing accessors and owned plans intact. No migration is required
for applications using 0.2.x. See [the release review](https://github.com/OneTesseractInMultiverse/restqs/pull/108).

## Historical 0.2.2 to 0.2.3 Comparison

RestQS 0.2.3 passed all 229 API checks for each of the core and all-feature configurations against
[`v0.2.2`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.2), commit
`401a8862a482244bb80e41192fea80a60f1e9ff1`. The patch reduces allocations during parsing and SQL rendering.
Query semantics, owned plans, default limits, the Rust 1.85 minimum and the dependency-free manifest are preserved.

## Historical 0.2.1 to 0.2.2 Comparison

The 0.2.2 patch was checked against published [0.2.1](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.1),
tag `v0.2.1`, peeled commit `df4606ec519614f15361f53ae5d9fe922a48cc4e`. Both core and all-feature comparisons passed
223 checks with no compatibility findings. The library source and query behavior are unchanged. This release updates
SQLite integration guidance and isolated development dependencies; the library retains Rust 1.85 and no dependencies.

## Historical 0.2.0 to 0.2.1 Comparison

The 0.2.1 patch was checked against published [0.2.0](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.0),
tag `v0.2.0`, peeled commit `e1f3cbdd5e7c722c5eb623a4faaba6a16703fbdc`. Both core and all-feature comparisons passed
223 checks with no compatibility findings. The library source and query behavior are unchanged; the release carries
documentation corrections and isolated development dependency updates. Rust 1.85 remains the library minimum.

## Historical 0.1.1 to 0.2.0 Comparison

The migration to 0.2.0 was reviewed against published [0.1.1](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.1.1),
tag `v0.1.1`, peeled commit `973f2167facc75727e67a19f25bcc819511798d7`.
Its manifest used edition `2024`, Rust `1.85`, empty default features, and optional `sqlx`; its
[released API](https://docs.rs/restqs/0.1.1/restqs/) remains available for migration reference.

The comparison with patch-level compatibility requested reported three failing check categories for core and four with
`sqlx`: changed error discriminants, removed column accessors, changed constructor arity, and removed adapter `Copy`.
These were reviewed findings for the deliberately incompatible 0.2 transition, with no tool/build errors; they are
explained in [the migration guide](migration-0.2.md). They are not accepted failures for subsequent 0.2.x patches.
RestQS exposes error-code strings for machine classification, not numeric enum ordinals; do not serialize memory layout
or `Debug` output. Keep the historical tag and migration notes unchanged when advancing the active baseline.
