# RestQS

RestQS parses REST Query Syntax, or RQS, into a typed query plan for REST
APIs. The core crate does not generate SQL. It accepts query-string-like input,
checks every requested field against an explicit catalog, casts values, and
returns a database-neutral `RqsQuery`.

The crate suits services that treat raw request input as boundary data. A web
handler reads the query string. RestQS parses it into a plan. A repository
adapter translates the plan into database-specific query parts. Domain code
receives typed data and does not parse query strings.

```mermaid
flowchart LR
  request["HTTP request query"] --> handler["Application handler"]
  handler --> catalog["FieldCatalog"]
  handler --> parser["RestQS parser"]
  catalog --> parser
  parser --> plan["RqsQuery plan"]
  plan --> adapter["Repository adapter"]
  adapter --> database["Database library"]
```

## Install

**RestQS 0.2.4** adds optional endpoint policies and a borrowed view of typed predicates while preserving
existing 0.2 query syntax and defaults. The core parser and optional SQL adapter require Rust 1.85 or newer
and have no external dependencies.
[0.2.4 on crates.io](https://crates.io/crates/restqs/0.2.4) · [API documentation](https://docs.rs/restqs/0.2.4/restqs/)

Applications upgrading from 0.1.x need to update their catalog and column mappings.
[Migration guide](docs/migration-0.2.md)

Use the core parser with no runtime dependencies:

```toml
[dependencies]
restqs = "0.2.4"
```

Turn on the SQLx-oriented adapter contract with the `sqlx` feature:

```toml
[dependencies]
restqs = { version = "0.2.4", features = ["sqlx"] }
```

The `sqlx` feature exposes fragment generation for SQLx-style repositories.
It returns SQL text fragments and typed bind values. It does not open a
connection, run a query, or own transaction logic.

Repositories must append parsed pagination and bind its values before execution.
The [pagination examples](docs/integrations.md#pagination-contract) cover PostgreSQL
placeholder numbering, SQLite offset-only requests, and checked integer conversion.

## Performance in 0.2.4

In a local comparison with 0.2.3, median time to parse a request and build PostgreSQL fragments fell
**20.6%** for two filters with sorting, projection and a limit, **45.1%** for 64 sort terms and **46.7%**
for a 100-item boolean list. Results varied by workload and run. These timings exclude database execution
and network I/O. [All workloads, measurements and reproduction steps](docs/testing-guide.md#performance-measurements)

## Quick Start

Start with a catalog. The catalog authorizes logical query fields and defines
their value types and capabilities. It contains no storage column metadata.
The exact lowercase names `sort`, `fields`, `limit`, and `skip` are reserved for
query controls; registering one returns `reserved_field_name`. Use a public alias
such as `row_limit`; see [the 0.2 migration guide](docs/migration-0.2.md#reserved-query-control-names).
Register each public name once. Repeating a name, even with the same definition,
returns `duplicate_field`. Configure its type and permissions before insertion.
See [catalog migration](docs/migration-0.2.md#duplicate-catalog-registrations).

```rust
use restqs::{FieldCatalog, FilterOp, parse};

let catalog = FieldCatalog::new()
    .allow_integer("age")?
    .allow_text("status")?;

let query = parse("age>=18&status=in(active,pending)", &catalog)?;

assert_eq!(query.filters()[0].op(), FilterOp::Gte);
# Ok::<(), restqs::RqsError>(())
```

The parser returns a plan. It never emits a finished SQL statement.

```rust
use restqs::{FieldCatalog, RqsValue, parse};

let catalog = FieldCatalog::new().allow_text("status")?;
let query = parse("status=active", &catalog)?;
let value = query.filters()[0].value();

assert_eq!(value, Some(&RqsValue::Text("active".to_owned())));
# Ok::<(), restqs::RqsError>(())
```

## Endpoint policies

Use `Field::allow_only` to limit which fields clients can filter, sort or select. By default, every
registered field allows all three operations. Regex requires separate permission.

This endpoint accepts a status filter and lets clients sort by name and request the name field.

```rust
use restqs::{Field, FieldCatalog, FieldUse, Parser, ParserConfig, ValueKind};

let catalog = FieldCatalog::new()
    .allow(Field::new("status", ValueKind::Text)?.allow_only(&[FieldUse::Filter]))?
    .allow(Field::new("name", ValueKind::Text)?.allow_only(&[FieldUse::Sort, FieldUse::Project]))?;
let config = ParserConfig::default()
    .with_max_sort_terms(1)
    .with_max_projection_fields(1);
let parser = Parser::with_config(&catalog, config);
let plan = parser.parse("status=active&sort=name&fields=name")?;
assert_eq!(plan.projection().fields()[0].public_name(), "name");
# Ok::<(), restqs::RqsError>(())
```

The same parser rejects `fields=status` with `unknown_field` and `sort=name,name` with `too_many_terms`.
The two count limits are independent and opt-in. The repository still controls the default response and
row access. See [endpoint policies](docs/api-guide.md#endpoint-policies).

Adapters can match the `PredicateRef` returned by `Filter::predicate()` to inspect each operation and
its typed operand together. This borrows values, list slices and regex literals from the owned plan.
See [borrowed predicates](docs/api-guide.md#borrowed-predicates).

## Syntax Overview

RQS uses ordinary query-string parameters. Each parameter either creates a
filter or configures sorting, projection, or pagination.

| RQS | Plan meaning |
| --- | --- |
| `field=value` | Equals |
| `field!=value` | Not equals |
| `field>value` | Greater than |
| `field>=value` | Greater than or equal |
| `field<value` | Less than |
| `field<=value` | Less than or equal |
| `field` | Field exists |
| `!field` | Field does not exist |
| `field=in(a,b)` | Value appears in a list |
| `field!=in(a,b)` | Value does not appear in a list |
| `sort=-created_at,name` | Descending and ascending sort terms |
| `fields=id,status` | Projection fields |
| `skip=20` | Offset |
| `limit=50` | Maximum row count |

Comparison operators are recognized at the field boundary after URL decoding.
Later operator characters belong to the value: `name=a%3Eb` and
`name=str(a%3Eb)` both produce the text `a>b`.

Each of `sort`, `fields`, `limit`, and `skip` may appear once per query. Repeats,
including identical or empty values and encoded equivalent names, return
`duplicate_control`. See [repeated query controls](docs/api-guide.md#repeated-query-controls).

The parser supports text, integer, float, boolean, date, date-time, UUID, null,
and list values. Typed cast wrappers clarify intent for ambiguous values:
`str(value)`, `int(18)`, `float(1.5)`, `bool(true)`, `date(2026-06-06)`,
`datetime(2026-06-06T12:30:00Z)`, and
`uuid(550e8400-e29b-41d4-a716-446655440000)`.

Lists use `in(...)` or `list(...)` with `=` or `!=`, producing `In` or `NotIn`
filters. Ordered comparisons (`>`, `>=`, `<`, `<=`) with lists return
`invalid_operator` during parsing. The SQLx adapter expands accepted list
items into individual binds.

Dates use Gregorian calendar validation. Timestamps require a valid date,
time, and `Z` or numeric offset; both offset signs and fractional seconds are
supported. Leap seconds are rejected. Encode positive offset signs as `%2B`
in query strings. See the [date-time format](docs/api-guide.md#dates-and-date-times)
for the complete grammar.

Float fields accept finite `f64` results. NaN, positive or negative infinity,
and overflow such as `1e999` return `invalid_value` in scalars, `float(...)`,
and list items. Subnormal values and signed zero remain supported; underflow
may round to zero. See [float values](docs/api-guide.md#float-values).

The SQLx adapter translates `name=null` to `IS NULL` and `name!=null` to
`IS NOT NULL`, without bind values. Ordered comparisons with null return
`adapter_unsupported`. Use `str(null)` to compare against the text `null`.

Text search is not part of this release. Regex parsing exists, but it stays
off by default. A field must permit regex values, and the adapter must allow
regex SQL generation.

Regex literals support `=` only. Using `!=`, `>`, `>=`, `<`, or `<=` with a
regex literal returns `invalid_operator`; regex negation is unsupported.

Suffix flags must be unique lowercase letters from `i`, `m`, `s`, and `x`;
unknown or repeated flags return `invalid_regex_flags`. The SQLx adapter supports
no flags or `i` for PostgreSQL, no flags for MySQL, and no regex for SQLite.
Other recognized flags return `adapter_unsupported`. See the
[regex support matrix](docs/api-guide.md#regex) for dialect behavior.

## Safe Defaults

RestQS treats the query string as untrusted input. The parser never accepts a
user field name as a database column. Every field must exist in
`FieldCatalog`. SQL repositories configure a separate `SqlxColumnMap`, which
validates physical identifiers and rejects missing mappings during translation.

The default limits reduce accidental high-cost queries:

| Limit | Default |
| --- | --- |
| Raw query length | 8 KiB |
| Parameter count | 128 |
| Decoded value length | 2 KiB |
| List item count | 100 |
| Maximum `limit` value | 100 |

`max_value_bytes` counts decoded UTF-8 bytes for filter values and the `sort`,
`fields`, `limit`, and `skip` controls. It includes wrappers, regex delimiters and
flags, and entire comma-separated lists. Existence filters have no value to
limit. The raw query byte limit applies separately, before decoding.

Display error messages name failure classes and valid identifiers up to 128
bytes. Malformed or longer identifiers are replaced with `[redacted]`. Use
Display or error codes for ordinary logs; error fields and Debug output retain
the original input.

## SQLx-Oriented Adapter

The SQLx adapter turns a parsed plan into query fragments. The caller owns the
base SQL, bind calls, connection, transaction, and result mapping.

```rust
# #[cfg(feature = "sqlx")]
# {
use restqs::{
    FieldCatalog, parse,
    adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxColumnMap},
};

let catalog = FieldCatalog::new()
    .allow_integer("age")?
    .allow_text("status")?;
let query = parse("age>=18&status=active", &catalog)?;
let columns = SqlxColumnMap::new()
    .map("age", "users.age")?
    .map("status", "users.status")?;
let parts = SqlxAdapter::new(SqlDialect::Postgres, columns).build(&query)?;

assert_eq!(
    parts.where_clause,
    Some("\"users\".\"age\" >= $1 AND \"users\".\"status\" = $2".to_owned())
);
# }
# Ok::<(), restqs::RqsError>(())
```

The adapter resolves every filter, sort, and projection through its trusted
column map and returns bind values in placeholder order. A missing mapping
returns `missing_column_mapping`; public field names never become SQL directly.

```mermaid
sequenceDiagram
  participant H as Handler
  participant R as RestQS
  participant A as Adapter
  participant Q as SQLx query builder
  H->>R: parse raw query with catalog
  R-->>H: RqsQuery
  H->>A: build fragments
  A-->>H: where, order, limit, binds
  H->>Q: assemble SQL and bind values
```

Use `adapter.build_with_bind_start(&query, 2)` when a PostgreSQL base statement already uses `$1`.
`build` still starts at `$1`. Returned binds contain only generated filter values; prepend caller-owned values
before execution. Zero positions return `invalid_bind_position`, and position arithmetic overflow returns
`bind_position_overflow`. MySQL and SQLite keep `?` placeholders. See the
[tenant composition example](docs/integrations.md#composing-with-caller-owned-predicates).

## Documented SQLx Examples

The crate does not depend on SQLx, Tokio, PostgreSQL, or SQLite. Application
code adds those crates in its own manifest. The integration guide links the
compiled PostgreSQL, MySQL, and SQLite repository examples and their execution
tests. All request values remain separate binds in dynamic SQL.

The PostgreSQL example uses SQLx 0.9.1 and requires Rust 1.94 or newer.

```toml
[dependencies]
restqs = { version = "0.2.4", features = ["sqlx"] }
sqlx = { version = "0.9.1", default-features = false, features = ["postgres", "runtime-tokio"] }
```

To reproduce the SQLite example, use Rust 1.94 or newer and the SQLx revision below.
The fixture locks `libsqlite3-sys` 0.39.1 with bundled SQLite 3.54.1. [Dependency details](docs/dependencies.md#current-direct-dependencies)

```toml
[dependencies]
restqs = { version = "0.2.4", features = ["sqlx"] }
sqlx = { git = "https://github.com/transact-rs/sqlx", rev = "10462fa4414c6c7f1ed1d39bb31678e3b726878c", default-features = false, features = ["sqlite", "runtime-tokio"] }
```

The documented examples keep the security boundary visible. SQL text contains
trusted adapter column mappings, fixed SQL keywords, and placeholders. User values
enter the database only through `.bind(...)`.

## Architecture

Each module owns one concern. `parameter` decodes query-string text. `parser`
coordinates the plan build. `value` casts scalar and list values. `catalog`
owns public field authorization, value kinds, and capabilities. `filter`, `sort`,
`projection`, and `pagination` compute plan pieces. `adapters` translate
completed plans and own physical storage mappings.

The [in-memory example](examples/in_memory.rs) consumes logical fields and typed
values without SQL metadata: `cargo run --example in_memory --no-default-features`.

Functions either coordinate work or compute a value. Tests follow the same
rule: each test function checks one fact.

## Publishing Updates

GitHub releases trigger the crates.io publishing workflow. Each release checks
one immutable tagged commit on stable Rust and the minimum supported version,
validates both feature configurations, audits dependencies, and verifies
coverage and packaging. Publication uses Trusted Publishing after approval in
the `crates-io` environment. Manual validation defaults to a dry run.

Update the manifest and changelog to an unpublished version before tagging
each release. See [Publishing](docs/publishing.md)
for setup and release commands.

## Documentation

Published crate documentation is a snapshot of its release. The [repository documentation](https://github.com/OneTesseractInMultiverse/restqs#documentation)
contains subsequent corrections; updating `main` does not replace the README or rustdoc bundled with a published version.

- [Latest published API](https://docs.rs/restqs/latest/restqs/)
- [API Guide](docs/api-guide.md)
- [Architecture](docs/architecture.md)
- [Integration Guide](docs/integrations.md)
- [Security Model](docs/security-model.md)
- [Testing Guide](docs/testing-guide.md)
- [Publishing](docs/publishing.md)
- [Compatibility Policy](docs/compatibility.md)
- [Dependency Maintenance](docs/dependencies.md)
- [Release Checklist](docs/release-checklist.md)
- [Open Source Practices](docs/open-source.md)
- [Support](SUPPORT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)

## Local Commands

```sh
make setup
make test
make coverage
make verify
make package-list
make package
```

`make test` runs the library and example tests. `make coverage` fails on any uncovered
source line. `make verify` checks formatting, type checking, Clippy, tests,
doctests (including this README and the API guide), and rustdoc with and without
the `sqlx` feature. It also verifies the Rust/Python assertion-policy tools.
Those isolated developer tools have dependencies; the published library has none.

## License

Licensed under the MIT License. See [LICENSE](LICENSE).
