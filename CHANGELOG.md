# Changelog

User-facing changes are tracked in this file.

The project uses the [documented compatibility policy](docs/compatibility.md): compatible patches within each `0.x`
line and migration notes for new incompatible lines, with a narrow documented security-fix exception.

## Unreleased

## 0.2.4 - 2026-12-29

Published on [crates.io](https://crates.io/crates/restqs/0.2.4) from tag
[`v0.2.4`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.4), commit
`6661cd8fb976141a3e4959ec4976fd4a7e7ea556`, through [the CI publication workflow](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/52608330837).

RestQS 0.2.4 adds endpoint policies and a borrowed predicate view while reducing the cost of query
construction. Applications using 0.2.x can keep their existing query syntax, catalog definitions and
parser limits. The library still requires Rust 1.85 and has no external dependencies.

### Added

- Use `Field::allow_only` with `FieldUse` to restrict filtering, sorting and projection independently.
  Denied uses return `unknown_field`. Existing catalogs retain all three uses.
- Set inclusive sort and projection counts with `ParserConfig::with_max_sort_terms` and
  `with_max_projection_fields`. Both default to no additional count limit. Exceeding a configured count
  returns `too_many_terms`.
- Match `Filter::predicate()` through `PredicateRef` to inspect typed operands without copying them.
  Existing accessors and owned query plans remain available.

### Performance

- Count membership items before allocating, compare boolean aliases without temporary strings and
  borrow duplicate keys during parsing. Reuse clause and pagination buffers and render ordering directly.
- Extend the benchmark to cover sorting, projection, boolean and text lists, and oversized input.
- In local measurements against 0.2.3, median time to parse and build PostgreSQL fragments fell 20.6%
  for a mixed query, 45.1% for 64 sort terms and 46.7% for 100 booleans. Results varied across runs.
  The [benchmarks](docs/testing-guide.md#024-measurements) exclude database execution and network I/O.

### Verification and maintenance

- Database rejection tests check precise policy errors and propagate setup failures. The dialect checks
  require successful translation for supported plans and the first expected refusal for unsupported ones.
- Update the database fixtures and maintenance tools to `serde_json` 1.0.157 and Serde 1.0.230.
  The library dependency graph is unchanged. [Advisories and tool updates](docs/dependencies.md)

## 0.2.3 - 2026-12-02

Published on [crates.io](https://crates.io/crates/restqs/0.2.3) from tag
[`v0.2.3`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.3), commit
`95f77e4e42812b4e81ee211ffe479903006d19b2`, through [the CI publication workflow](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/46948300869).

This patch reduces the cost of parsing and translating queries. Applications can keep their existing 0.2 query syntax,
public API, feature flags and Rust 1.85 minimum. The library continues to have zero external dependencies.

### Performance

- Plain query components borrow their original UTF-8 during decoding. Returned query plans still own their fields and values.
- The SQL adapter quotes mapped identifiers and writes membership placeholders directly into their destination strings.
  It validates the entire bind range before appending list values.
- Across five in-memory workloads, median parse-and-build time fell 26–47% on an Apple M5 with Rust 1.100.0.
  A 100-item PostgreSQL membership build fell from 4.43 to 1.40 µs. Parsing that list alone moved from 1.84 to 1.86 µs.
  These measurements exclude database execution. [Benchmark methodology and results](https://github.com/OneTesseractInMultiverse/restqs/pull/95)
- The fixed users repository examples reuse immutable field catalogs and dialect adapters across requests.
  Regex-enabled endpoints retain their separate authorization policy.

### Development and security

- Filters pair operators with their operands. The parser validates pagination limits before updating the plan.
- Add `make benchmark` to measure parsing, SQL translation and the combined path independently.
- Update the PostgreSQL/MySQL test fixture to SQLx 0.9.1. Both database fixtures use the patched URL dependency for
  RUSTSEC-2026-0592. The SQLite fixture retains its reviewed upstream SQLx revision.
- Update the CI database images to PostgreSQL 18.7 and MySQL 26.10.0. Refresh isolated test dependencies, the audit,
  coverage and fuzz tools, and the API checker. The fixture and API-checker lockfiles use pin-project-lite 0.2.19
  after the registry yanked their previous versions.

## 0.2.2 - 2026-11-10

Published on [crates.io](https://crates.io/crates/restqs/0.2.2) from tag
[`v0.2.2`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.2), commit
`401a8862a482244bb80e41192fea80a60f1e9ff1`, through
[the CI publication workflow](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/42933852175).

Compatible maintenance release. The library API, query behavior, Rust 1.85 minimum, and dependency-free manifest
are unchanged. Database drivers are application-owned and are not installed or upgraded by updating RestQS.

### Security

- Replace the SQLite fixture's vulnerable `libsqlite3-sys` 0.37.0 (SQLite 3.51.3) with 0.39.1 (SQLite 3.54.1), resolving
  RUSTSEC-2026-0459 / CVE-2026-119375. Temporarily pin SQLx to upstream commit
  `10462fa4414c6c7f1ed1d39bb31678e3b726878c`, which permits the patched dependency; released SQLx 0.9.0 does not.
  The advisory concerns opening crafted database/WAL files; the fixture itself uses fresh in-memory databases.
- Update SQLite installation guidance to use the same reviewed upstream pin and explain application-owned dependency
  audits and the condition for returning to a registry release. No advisory exclusions were added.

### Changed

- Update the assertion-policy checker to Syn 3.0.10 and the local/CI audit tool to cargo-audit 0.23.0.
- Refresh compatible transitive dependencies in the isolated fixtures, fuzz harness, and policy checker while retaining
  their declared Rust minimums. Keep Proptest 1.11.0 for Rust 1.85; newer 1.12.0 requires Rust 1.88.
- Document the current dependency inventory and verify compatibility against published 0.2.1. After publication,
  record 0.2.2 as the active API baseline while preserving the historical comparison.

## 0.2.1 - 2026-10-26

Published on [crates.io](https://crates.io/crates/restqs/0.2.1) from tag
[`v0.2.1`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.1), commit
`df4606ec519614f15361f53ae5d9fe922a48cc4e`, through
[the CI publication workflow](https://github.com/OneTesseractInMultiverse/restqs/actions/runs/40400089944).

Compatible maintenance release with no changes to the library API or query behavior. The published crate remains
dependency-free, with Rust 1.85 as its minimum, empty default features, and the optional `sqlx` fragment adapter.

### Documentation

- Reflect the published 0.2.0 release in installation instructions, the 0.2.x security support policy, and the active
  API comparison baseline. Record the publication date and workflow, refresh future-release instructions, and distinguish
  current repository documentation from published snapshots. Correct the policy checker's documented Syn version.

### Security

- Update isolated service-fixture dependencies to ctutils 0.4.6, rustls 0.23.46, rustls-webpki 0.103.16, and
  webpki-roots 1.0.11, resolving seven RustSec advisories. Replace yanked yoke-derive 0.8.3 with 0.8.4 in both database
  fixtures. These dependencies are not part of the published library.

### Changed

- Update SQLite execution to SQLx 0.9.0, including its dynamic-SQL marker and argument types, and refresh its locked
  transitive dependencies. Both database fixtures now require Rust 1.94 and run on stable CI; the library keeps
  Rust 1.85 and no runtime dependencies.
- Apply Dependabot updates for Syn 3.0.9, actions/upload-artifact 7.0.2, and rust-lang/crates-io-auth-action 1.0.6.
  Advance Tokio in both database fixtures to stable 1.54.1, superseding the proposed 1.53.3 update.
  Keep action pins at verified full commit hashes.
- Update cargo-audit to 0.22.2, the coverage toolchain to Rust 1.98.1, and
  fuzzing to nightly-2026-09-27. Preserve the coverage and single-assertion gates.
- Refresh digest-pinned test services to PostgreSQL 18.6 and MySQL 26.7.0.
  Document current dependency versions and unavoidable upstream/MSRV constraints.

## 0.2.0 - 2026-09-26

Published on [crates.io](https://crates.io/crates/restqs/0.2.0) from tag
[`v0.2.0`](https://github.com/OneTesseractInMultiverse/restqs/releases/tag/v0.2.0), commit
`e1f3cbdd5e7c722c5eb623a4faaba6a16703fbdc`. The entries below describe that release snapshot;
later dependency and tooling updates are recorded under 0.2.1.

This release introduces breaking API and validation changes from 0.1.x. Follow
[the migration guide](docs/migration-0.2.md). The library keeps Rust 1.85 as its minimum supported version,
empty default features, and zero dependencies, including when `sqlx` is enabled.

### Added

- `SqlxColumnMap` explicitly maps authorized logical fields to trusted physical columns. Missing or duplicate mappings
  fail with `missing_column_mapping` or `duplicate_column_mapping`; request names never become SQL identifiers.
- `SqlxAdapter::build_with_bind_start` composes PostgreSQL fragments after caller-owned binds. Zero and overflowing
  positions fail explicitly. The tested tenant example preserves its mandatory authorization predicate.
- Repository examples apply a 25-row default, 100-row maximum, and 10,000-row offset cap. Custom application budgets
  and an explicit trusted internal unbounded policy are available, with checked signed database integer conversion.
- SQLite, PostgreSQL 17.6, and MySQL 8.4.6 execution fixtures check filtering, projection, ordering, pagination, binds,
  and supported regex behavior. Driver dependencies remain outside the published crate; PostgreSQL/MySQL fixtures
  use SQLx 0.9.0 on Rust 1.94+, while SQLite uses SQLx 0.8.6 and retains Rust 1.85 support.
- Generated properties and bounded sanitizer-backed fuzz targets exercise decoding, typed plans, limit boundaries,
  bind correspondence, and SQL/value separation with reproducible regression inputs.
- Required CI and release gates enforce one assertion per Rust/Python test and 100% library source-line coverage.
  Release jobs validate and publish the same immutable tagged commit after environment approval.
- Public and internal Rust documentation covers validation and adapter boundaries. README and guide examples run as
  doctests; missing private implementation docs fail Clippy, and docs.rs includes the optional adapter. Integration docs link
  compiled driver sources instead of duplicating them; unsupported adapter designs and stale support links are removed.
- Compatibility policy covers Rust API shape, query behavior, error codes, MSRV, and security fixes. Private security
  reports use GitHub as the sole disclosure channel, with documented maintainer verification.

### Changed

- `Field::new` and catalog builders no longer accept physical columns; `column_name()` accessors are removed.
  `SqlxAdapter::new` now requires an owned `SqlxColumnMap`, and the adapter is no longer `Copy`.
  Core plans contain only logical field identity, value kinds, and capabilities.
- Classification, control budgets, duplicate identity, sort-prefix interpretation, and placeholder formatting are
  separate internal computations coordinated by parser/adapter functions.
- Repeated `sort`, `fields`, `limit`, or `skip` controls fail with `duplicate_control`, including empty values and encoded
  equivalent names. Value-size validation precedes duplicate detection and interpretation of the repeated value.
- Duplicate catalog names fail with `duplicate_field`. The exact control names `sort`, `fields`, `limit`, and `skip`
  fail registration with `reserved_field_name`; use public aliases for affected fields.
- Ordered list comparisons fail with `invalid_operator`; equality and inequality retain `In` and `NotIn` semantics.
- Regex suffixes must be unique lowercase `i`, `m`, `s`, or `x`. Unknown/repeated flags fail with `invalid_regex_flags`.
  PostgreSQL translates no flags or `i`, MySQL translates no flags, and unsupported dialect/flag combinations fail
  with `adapter_unsupported`. SQLite continues to reject regex.
- Float conversion rejects NaN, infinities, and overflow with `invalid_value`, including casts and list items.
  Finite extremes, subnormals, signed zero, and underflow rounded to zero remain accepted.

### Fixed

- Repository examples apply authorized ordering before pagination and bind pagination after all filter values.
  PostgreSQL numbering and SQLite offset-only syntax are covered by shared executable helpers.
- Fixed `(id, name)` responses reject incompatible projections before execution. Omitted/empty projection or exactly
  both fields in either order is supported; dynamic projections require an application-owned decoder.
- Focused tests verify complete typed bind order and error-display redaction, separately from stable error codes.

## 0.1.1 - 2026-09-24

### Fixed

Release validation and publication now use the same immutable tagged commit. Publication requires stable and minimum
supported Rust checks, both feature configurations, the dependency audit, source coverage, package verification, and
approval through the configured `crates-io` environment. Manual publication accepts an existing release tag from `main`.

Default-feature Clippy and documentation builds now pass without suppressing warnings. CI and local verification check
the parser both with and without the `sqlx` feature.

Date and date-time parsing now validates Gregorian month lengths and leap years, clock components, and numeric offsets.
Timestamps accept `Z`/`z`, positive and negative offsets, and fractional seconds while preserving the decoded string.
The documented format requires four-digit years, `T`/`t`, seconds `00..59`, and an explicit offset; leap seconds are
unsupported. Scalars, typed wrappers, and list items share validation and return `invalid_value` for invalid input.

Filter operators are recognized at the field boundary instead of being selected from anywhere in the decoded parameter.
Plain text, cast wrappers, lists, and regex patterns can contain comparison tokens without having value text mistaken
for a field name. Percent-encoded comparison syntax remains supported. The longest supported operator at the boundary
is consumed, and the remaining value text is preserved for value parsing. A lone `!` after a field now returns
`invalid_operator` instead of `invalid_field_name`; leading `!` and existence filters retain their existing behavior.

The SQLx adapter translates null equality and inequality to `IS NULL` and `IS NOT NULL` in PostgreSQL, MySQL, and SQLite.
These predicates no longer consume binds or placeholders, so subsequent scalar binds retain their correct positions.
Ordered comparisons with null now return `adapter_unsupported` with feature metadata `ordered null comparison`.
The core plan remains unchanged, and explicit text values such as `str(null)` remain ordinary bound comparisons.

Regex literals used with `!=`, `>`, `>=`, `<`, or `<=` now return `invalid_operator` instead of silently becoming positive
matches. Regex matching supports equality only; negation is unsupported. Value-size validation precedes operator
validation, which precedes field permission. Equality regex matching still requires both field and adapter permission.

Error Display messages redact malformed field and column identifiers and identifiers longer than 128 bytes. This
prevents control-character injection and disclosure of value text misidentified as a field. Error fields and Debug
output retain the original input.

`max_value_bytes` now rejects oversized regex values and `sort`, `fields`, `limit`, and `skip` controls, closing paths
that bypassed the value-size check. The limit counts decoded UTF-8 bytes, including wrappers, regex delimiters and flags,
and complete lists. Existence filters have no value to limit. Oversized regex values return `value_too_large` before
regex permission is checked; values within the limit still require permission.

### Changed

The parser validates field syntax before catalog lookup. Malformed nonempty field names now return
`invalid_field_name` instead of `unknown_field`; valid names absent from the catalog still return `unknown_field`.

## 0.1.0 - 2026-06-06

### Added

Initial RestQS crate with REST Query Syntax parsing, explicit field allowlists, typed query plans, safe parser limits,
SQLx-oriented fragments behind the `sqlx` feature, documentation-only SQLx examples, tests, docs, and release files.
