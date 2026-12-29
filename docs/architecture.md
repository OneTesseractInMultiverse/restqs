# Architecture

RestQS accepts request query text and returns a typed plan that application adapters can translate into database
calls. In 0.2.4, applications can configure [field permissions and control limits](api-guide.md#endpoint-policies)
and inspect [typed predicates](api-guide.md#borrowed-predicates) through the same database-independent API.

The core design follows hexagonal architecture. The inbound side accepts raw RQS text and a trusted field catalog. The
outbound side receives `RqsQuery`. Adapters live at that outbound edge and translate the plan for a database library.

```mermaid
flowchart LR
  http["HTTP framework"] --> app["Application service"]
  app --> catalog["Endpoint catalog"]
  app --> limits["Parser configuration"]
  app --> parser["RestQS core"]
  catalog --> parser
  limits --> parser
  parser --> plan["RqsQuery"]
  plan --> sqlx["SQLx adapter"]
  columns["Trusted SQL column map"] --> sqlx
  plan --> custom["Custom repository adapter"]
  sqlx --> repo["Application repository"]
  repo --> db["Relational database"]
  custom --> db
```

The host application chooses the catalog and limits for each endpoint, tenant or role. The parser enforces that
policy, resolves fields, casts values and returns data. Only the application repository executes SQL.

## Responsibility Model

Each module owns one reason to change. `parameter` decodes query-string text.
`parser` coordinates the parsing flow. `catalog` owns logical field validation, value kinds, and capabilities. `value` casts
scalar and list values. `filter`,
`sort`, `projection`, and `pagination` construct plan pieces. `adapters`
translate finished plans.

```mermaid
flowchart TD
  parser["parser: coordinates"] --> parameter["parameter: decode text"]
  parser --> catalog["catalog: resolve fields"]
  parser --> filter["filter: build filter nodes"]
  filter --> value["value: cast values"]
  parser --> sort["sort: build sort terms"]
  parser --> projection["projection: build projection"]
  parser --> pagination["pagination: build pagination"]
  parser --> query["query: store plan"]
```

A function either coordinates work or computes a value. A coordinator calls smaller functions and assembles state. A
computation receives input and returns one result. It does not perform unrelated orchestration.

The internal `control` module owns the authoritative query-control name recognition shared by parameter classification
and reserved field-name validation. Public-name validation coordinates syntax checking followed by reserved-name
checking before catalog construction or lookup. SQL mappings apply this policy to logical keys only; physical column
syntax stays at the adapter boundary.

Catalog registration uses a pure duplicate-name validator over the existing field map. `FieldCatalog::allow`
coordinates this check before inserting the field, and every convenience builder delegates to that path. Uniqueness
depends on the exact public name, not its value kind or capabilities. Physical column configuration remains a separate
adapter concern: distinct public aliases may resolve to the same column.

Each field permits filtering, sorting and projection by default. `Field::allow_only` replaces that set
before registration. The parser checks the requested `FieldUse` during lookup, before cloning the
field metadata. An absent field and a denied use share the same error. Regex requires both filtering
permission and the existing regex opt-in. The repository still chooses the response shape and enforces
row permissions.

The parser's internal `parameter_policy` module classifies decoded text into an explicit parameter kind, validates
control value sizes, and computes canonical control keys and duplicate rejection without changing the plan.
`apply_parameter` coordinates classification, size validation, duplicate validation, and dispatch, then records a
successfully applied control. Both identity sets are created afresh per parse. Control duplicates are rejected before
the repeated value is interpreted, including when either value is empty or the names use equivalent URL encoding.

The pure `parse_terms` computation treats an empty control as zero terms. It counts comma-separated terms,
including repetitions, after the control byte and duplicate checks. Exceeding either optional count on
`ParserConfig` returns `too_many_terms` before name resolution. For a nonempty control within budget, it
resolves the first field before reserving space for the observed count. The sort and projection coordinators
assign a complete collection only on success.

The internal `filter_policy` module pairs a borrowed decoded name with the normalized operator token.
The parser keeps decoded components alive for the entire parse so the duplicate keys can borrow those names.
`apply_filter` validates each filter before inserting the key once and checking the insertion result.
Only a duplicate diagnostic needs its own copy of the key's name. Distinct operators on the same field
retain distinct identities.

Raw splitting and decoding complete before field authorization. Plain components borrow their original UTF-8
slices, while percent escapes and plus signs use an owned decoding buffer. The resulting plan owns every field
and value it exposes. Limit parsing and cap validation complete before the parser writes pagination to the plan.

Membership parsing stops counting at the first excess delimiter. It checks the count before converting any
item, then reserves the observed number of typed values. Boolean aliases use ASCII case-insensitive comparison
without allocating a lowercase copy.

Filter splitting is a pure computation over decoded text. It finds the field boundary, recognizes the longest supported
operator at that position, and returns borrowed field and value slices. The parser coordinates catalog resolution and
typed value parsing after this split; it does not reinterpret comparison characters inside the value as field syntax.

Sort-token interpretation is a pure computation in `sort`. It removes at most one leading `-` or `+` from a decoded
token and returns the borrowed logical field name and direction, defaulting bare names to ascending. `parse_sort_term`
coordinates this split, authorized catalog resolution, and `SortTerm` construction. Empty or malformed names still
fail field validation, and valid unknown names still fail catalog lookup. URL decoding remains in `parameter`, so
an explicit ascending prefix in a query string must use `%2B`.

Float conversion is a pure computation in `value`: it parses an `f64` and accepts it only when finite. Scalar dispatch
maps conversion failures to the existing typed-value error. Raw scalars, cast wrappers, and list items share this path,
so the finite-result policy belongs to the database-neutral core and adapters receive the same validated values.

The internal `temporal` module owns pure calendar, clock, fraction, and offset validation. The value layer uses those
computations before constructing date or date-time values. Scalars, wrappers, and lists share that path, so validation
does not depend on an adapter, external configuration, or a clock.

The filter coordinator calls pure regex-operator and suffix-flag validators before creating a regex plan node. These
policies stay in the core, so every adapter receives the same equality-only contract with unique, recognized flags.
Dialect support stays in the adapter: a pure computation selects the regex operator or returns an unsupported error.
The regex clause coordinator calls that computation before adding the pattern bind, then delegates SQL formatting.

Each filter owns a predicate enum. Existence predicates carry no operand, regex predicates own their literal,
and comparisons own the typed value. The comparison constructor rejects ordered lists. The public operator
accessor reports `In` or `NotIn` for list equality or inequality. The SQL adapter and in-memory example both
match the borrowed `PredicateRef` returned by `Filter::predicate()`. This view exposes normalized operations
and typed operands while the parser retains control of plan construction.

This rule keeps changes local. A new scalar type belongs in `catalog` and
`value`. A new RQS operator belongs in `filter` and the parser split logic. A new database integration belongs in
`adapters`.

## Plan Shape

`RqsQuery` is the stable core output. It contains four sections:

| Section    | Rust type       | Purpose                           |
|------------|-----------------|-----------------------------------|
| Filters    | `Vec<Filter>`   | Field predicates and typed values |
| Sort       | `Vec<SortTerm>` | Ordered field directions          |
| Projection | `Projection`    | Fields requested for selection    |
| Pagination | `Pagination`    | Limit and offset data             |

Each resolved `FieldRef` owns a snapshot of the logical name, value kind and regex setting. Field-use checks
take place during parsing. The plan contains only the approved operations, so it can outlive the catalog.
Physical column names stay in a separate trusted adapter map. SQL repositories bind the typed values through
the database library.

The plan is database-neutral. SQLx-oriented and custom repositories can read the same plan. This keeps parsing tests
independent from database tests.

## Adapter Boundary

Adapters depend on the plan. The plan does not depend on adapters. The optional `sqlx` feature adds dependency-free SQL translation. Actual driver dependencies live in isolated
integration-test crates and application repositories.

`SqlxColumnMap` lives at the SQL adapter boundary and validates physical identifiers when configured. `SqlxAdapter`
requires this mapping and resolves every referenced field explicitly, including fields used only for sorting or
projection. It rejects missing entries instead of deriving identifiers from logical names. Catalog authorization
remains independent: a mapping cannot make an unlisted request field valid.

The same plan can be translated with different physical schemas or consumed without SQL. The
[in-memory example](../examples/in_memory.rs) reads logical `age` and its integer value to filter application records.
It explicitly rejects unsupported plan shapes. See the [0.2 migration](migration-0.2.md) for the API transition.

The SQLx-oriented adapter returns:

| Fragment       | Meaning                                          |
|----------------|--------------------------------------------------|
| `where_clause` | SQL predicate text without the `WHERE` keyword   |
| `projection`   | Quoted columns for select lists                  |
| `order_by`     | SQL ordering text without the `ORDER BY` keyword |
| `limit`        | Row cap as an integer                            |
| `offset`       | Offset as an integer                             |
| `binds`        | Values in placeholder order                      |

The adapter does not own connection state. It does not execute SQL. The host repository builds the final query and binds
values.

SQL null comparison semantics belong in the adapter. A pure computation selects `IS NULL`, `IS NOT NULL`, or an
unsupported-comparison error from the typed value and operator. The comparison coordinator returns a null predicate
without changing bind state, or allocates a scalar bind and delegates SQL formatting to a pure computation. The core
plan retains its comparison operator and typed null value.

SQL identifier quoting emits every validated segment into one string using the dialect's delimiter.
Sort terms write directly into the ordering buffer. Projection reserves a slot for every requested field.
The filter builder reuses the first predicate string for the full clause and appends subsequent predicates in order.
A shared placeholder formatter writes numbered PostgreSQL positions or anonymous MySQL and SQLite placeholders.
Membership translation checks the entire inclusive position range before rendering a single clause and extending
the bind vector. Null comparisons and existence predicates consume no positions.

The [0.2.3 benchmark](https://github.com/OneTesseractInMultiverse/restqs/pull/95) measured translation
of an existing 100-integer membership plan with a reusable PostgreSQL adapter. Compared with 0.2.2, allocations
fell from 110 to five and reallocations from 106 to zero. The [0.2.4 benchmark suite](testing-guide.md#performance-measurements)
also covers boolean and text lists, sorting, projection and oversized membership input.

```mermaid
sequenceDiagram
  participant P as Parser
  participant Q as RqsQuery
  participant A as Adapter
  participant R as Repository
  P->>Q: build typed plan
  R->>A: pass plan
  A-->>R: fragments and bind values
  R->>R: assemble final query
```

## Error Boundary

`RqsError` gives stable error codes. Services can map those codes to HTTP responses, metrics, or tests. Display text
uses a pure identifier-redaction computation: valid dotted ASCII names up to 128 bytes remain visible, and other names
become `[redacted]`. The internal `identifier` module supplies the syntax computation shared by catalog validation and
error formatting. The parser coordinates public-name validation and catalog lookup. Error fields and Debug output retain
the original input and are outside the Display redaction contract.

Configuration errors such as duplicate catalog names are reported while building trusted configuration. Parser errors
represent invalid RQS input. Adapter errors represent unsupported translation for a valid plan.
Authorization errors belong outside RestQS. The application decides the catalog and can reject the request before
parsing.

## Test Architecture

Tests mirror the module boundaries. Parser tests prove syntax and plan shape. Catalog tests prove identifier validation.
Value tests prove type parsing. Adapter tests prove fragment text and bind order. The dialect checks require
successful translation for supported plans and the first expected rejection in request order for unsupported
plans. [Database rejection tests](testing-guide.md#database-rejection-checks) distinguish policy errors from
fixture setup failures.

Each test has one assertion. A test can prepare data, parse input, and call a helper. The final verification checks one
fact. This keeps failures precise and keeps test intent clear during review.

## Source Ownership and Maintenance

| Location | Responsibility |
| --- | --- |
| `src/` | Dependency-free core and optional SQL fragment translation |
| `examples/support/` | Application-owned SQL assembly, result budgets, and tenant composition |
| `integration-tests/` | Isolated SQLite, PostgreSQL/MySQL, and generated-property fixtures with locked dependencies |
| `fuzz/` | Bounded sanitizer-backed entry points and regression corpus seeds |
| `tools/benchmarks/` | Isolated release-mode measurements for the parser and SQL adapter |
| `tools/test-policy/` | Pure Rust syntax analysis plus a filesystem/CLI adapter |
| `.github/scripts/` | Release-ref validation and Python assertion-policy checks |

Public plans are immutable to downstream consumers. Parser-only mutators assemble authorized nodes, while test-only
constructors intentionally bypass those invariants to exercise adapter rejection paths. They are not dead production
code. Preserve explicit unsupported-feature errors when a consumer cannot implement a valid plan.

Parser budgets bound request shape. Repository result budgets supply omitted limits and reject excessive rows/offsets;
connection timeouts, cancellation, tenant predicates, and row authorization remain application responsibilities.

Public and private implementation documentation describes contracts, failure cases, and trust boundaries. Clippy denies
missing private-item docs in the library, fixtures, and Rust policy tool. Test modules describe their scope; explicit test names state the single fact
under test, and setup helpers document their inputs and purpose. `make doc-internal` renders the private API for review.
