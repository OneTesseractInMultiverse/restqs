# Security Model

RestQS treats all RQS input as untrusted. The application selects a trusted field catalog and parser limits for
the authenticated caller. In RestQS 0.2.4 the parser can enforce separate permissions for filtering, sorting
and projection. The repository still enforces row access and the response shape.

The core security idea is simple: user field names never become database identifiers. The parser resolves every public
field through `FieldCatalog`. Plans contain logical field references and typed user values. SQL adapters resolve those
references through a separate trusted `SqlxColumnMap`.

```mermaid
flowchart LR
  user["Untrusted query text"] --> parser["Parser"]
  catalog["Trusted FieldCatalog"] --> parser
  parser --> plan["RqsQuery"]
  plan --> adapter["Adapter"]
  columns["Trusted SqlxColumnMap"] --> adapter
  adapter --> sql["SQL fragments"]
  plan --> binds["Typed bind values"]
```

## Threat Model

RQS appears in query strings. Attackers can send arbitrary field names, operators, values, list sizes, regex patterns,
and pagination values. They can try to expose private fields, inject SQL syntax, force expensive scans, or trigger logs
that reveal private input.

RestQS reduces these risks through a narrow parser contract. It rejects unknown fields and casts values into
`RqsValue`. SQL configuration rejects invalid physical identifiers, duplicate mappings, and missing mappings for
referenced fields. Database-specific execution stays in adapters and repositories.

## Identifier Safety

SQL bind parameters protect values. They do not protect column names. A query builder that accepts raw user field names
can still produce unsafe SQL.

RestQS separates logical authorization from trusted SQL configuration:

```rust
use restqs::{FieldCatalog, adapters::sqlx::SqlxColumnMap};

let catalog = FieldCatalog::new()
    .allow_text("status")?
    .allow_integer("amount")?;
let columns = SqlxColumnMap::new()
    .map("status", "orders.status")?
    .map("amount", "orders.amount_cents")?;

assert_eq!(catalog.len(), 2);
# Ok::<(), restqs::RqsError>(())
```

A request for `status` creates a logical field reference; the SQL adapter resolves it to `orders.status` using the
explicit mapping. A request for `secret_token` fails with `unknown_field`, even if the SQL map contains that name.
A field name such as `status drop` fails before the parser builds a plan.

Physical column names must use dotted identifiers. Quotes, spaces, comments, and SQL syntax are rejected when a
`SqlxColumnMap` entry is registered. Every field used by a filter, sort, or projection requires an explicit mapping;
missing entries return `missing_column_mapping`. Logical names never become SQL identifiers by fallback, even when
they look like database paths. Duplicate map keys return `duplicate_column_mapping`. Build these maps from trusted
application configuration, never request parameters.

Comparison parsing separates the field and operator before inspecting value syntax. Once the operator at that boundary
is consumed, later comparison characters stay in the value. Catalog lookup and field diagnostics therefore receive
only the field portion, including when value text contains percent-encoded operators. The adapter keeps accepted text
values in binds.

## Value Safety

The parser casts every value according to the catalog type. The SQLx-oriented adapter returns bind values in placeholder
order. It does not concatenate user values into SQL text.

List operands accept equality and inequality only. The parser rejects ordered list comparisons with `invalid_operator`
after the existing value-size, item-count, and item-type checks. Accepted membership lists become individual scalar
binds in the SQLx adapter, so a list cannot enter a scalar comparison through the public parser API.

Date and date-time parsing checks calendar validity and bounded clock and offset components before constructing typed
values. The [documented grammar](api-guide.md#dates-and-date-times) requires a timestamp offset and rejects leap seconds.
Scalar inputs, cast wrappers, and list items use the same validation; malformed temporal values return `invalid_value`.
Accepted strings retain their original precision and offset and remain subject to the normal query and value limits.

```rust
use restqs::{
    FieldCatalog,
    adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxColumnMap},
    parse,
};

let catalog = FieldCatalog::new().allow_text("status")?;
let query = parse("status=active", &catalog)?;
let columns = SqlxColumnMap::new().map("status", "orders.status")?;
let parts = SqlxAdapter::new(SqlDialect::Postgres, columns).build(&query)?;

assert_eq!(
    parts.where_clause,
    Some("\"orders\".\"status\" = $1".to_owned())
);
# Ok::<(), restqs::RqsError>(())
```

The bind value `active` lives in `parts.binds`. Repository code passes it to SQLx through bind calls. That keeps SQL
syntax and user data separate.

Equality and inequality with the typed null value use fixed `IS NULL` and `IS NOT NULL` predicates without binds.
Scalar values around these predicates keep their placeholder and bind order. Ordered null comparisons are rejected by
the SQLx adapter with `adapter_unsupported` and feature metadata `ordered null comparison`. Explicit text such as
`str(null)` remains a bound string.

## Regex Safety

Regex is disabled by default. A field must permit `FieldUse::Filter` before the parser inspects any
filter value. Enabling `Field::allow_regex()` cannot override this check. To translate regex to SQL,
explicitly enable regex on both the field and the adapter with their respective `allow_regex()` methods.

Regex matching supports `=` only. The parser rejects `!=`, `>`, `>=`, `<`, and `<=` with `invalid_operator` when the value
is a recognized regex literal. Negation and ordered regex comparisons are unsupported; they never become positive-match
plans. After resolving the field, the parser validates value size, then the regex operator, then regex permission,
then suffix flags. Unknown or duplicate suffix flags return `invalid_regex_flags` without echoing the pattern or flags.
The adapter keeps the pattern in a bind value.

The SQLx adapter rejects unsupported flags before adding a bind. PostgreSQL accepts no suffix flags or `i`; MySQL
accepts no suffix flags; SQLite rejects all regex. Requests with other recognized flags return `adapter_unsupported`
instead of silently losing requested behavior. See the [support matrix](api-guide.md#regex). This validates suffix
flags, not the regex language inside a pattern; the database still interprets native syntax and embedded options.

```rust
use restqs::{
    Field, FieldCatalog, FilterOp, ValueKind,
    adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxColumnMap},
    parse,
};

let email = Field::new("email", ValueKind::Text)?.allow_regex();
let catalog = FieldCatalog::new().allow(email)?;
let query = parse("email=/@example.com$/i", &catalog)?;
let columns = SqlxColumnMap::new().map("email", "users.email")?;
let parts = SqlxAdapter::new(SqlDialect::Postgres, columns)
    .allow_regex()
    .build(&query)?;

assert_eq!(query.filters()[0].op(), FilterOp::Regex);
# Ok::<(), restqs::RqsError>(())
```

Regex behavior varies by database. PostgreSQL and MySQL have different syntax and cost profiles. SQLite has no built-in
regex operator in the RestQS adapter. Keep regex off for broad public search endpoints. Turn it on only for fields with
clear bounds, indexes, and operator rules.

## Text Search

RestQS rejects a `$text=` parameter with `text_search_unsupported`.

This choice avoids a false sense of portability. Full-text search differs by database, schema, language, tokenizer,
ranking model, and index type. Applications requiring full-text search must implement their own explicit request and repository contract.

## Resource Limits

Default limits reduce accidental high-cost queries:

| Limit                 | Default |
|-----------------------|---------|
| Raw query length      | 8 KiB   |
| Parameter count       | 128     |
| Decoded value length  | 2 KiB   |
| List item count       | 100     |
| Sort terms            | No separate count limit |
| Projection fields     | No separate count limit |
| Maximum `limit` value | 100     |

`max_value_bytes` counts UTF-8 bytes after percent and plus decoding. It applies to filter values and the `sort`,
`fields`, `limit`, and `skip` controls, including cast wrappers, regex delimiters and flags, and complete comma-separated
lists. For example, `/a/` takes three bytes, while `/é/` takes four. The raw query byte limit applies before decoding.

After resolving a filter's field, the parser checks its value size before interpreting it or checking regex permission.
Oversized values return `value_too_large`, including regex values on fields where regex is disabled. Values within the
size limit still require regex permission. Controls are size-checked before parsing their contents; their error metadata
uses the control name (`sort`, `fields`, `limit`, or `skip`). Existence filters have no value and remain valid when
`max_value_bytes` is zero. List item limits and numeric pagination limits apply independently.

A 2 KiB decoded value can hold 1,024 one-letter field names separated by commas. Use
[endpoint policies](api-guide.md#endpoint-policies) to cap sort and projection counts independently.
The parser counts repetitions and rejects excess terms with `too_many_terms` before resolving any
field in that control. The following endpoint accepts one sort term and no explicit projection fields.

```rust
use restqs::{FieldCatalog, Parser, ParserConfig, ParserLimits};

let catalog = FieldCatalog::new().allow_text("status")?;
let parser = Parser::with_config(
    &catalog,
    ParserConfig::with_limits(ParserLimits {
        max_query_bytes: 1024,
        max_parameters: 16,
        max_list_items: 20,
        max_limit: 50,
        ..ParserLimits::default()
    })
    .with_max_sort_terms(1)
    .with_max_projection_fields(0),
);
let query = parser.parse("status=active&sort=status&limit=25")?;

assert_eq!(query.pagination().limit(), Some(25));
# Ok::<(), restqs::RqsError>(())
```

Limits do not replace database indexes or query planning. They reduce the shape of request input before repository code
builds a database query.

## Repository Execution Budgets

`max_limit` validates only an explicitly supplied request limit; it does not cap an empty query. Offsets have no parser
maximum beyond `u64`. A public repository must add its own default result cap, maximum offset, signed database numeric
conversion, and execution deadlines. See [the production budget example](integrations.md#production-result-budgets): its
default is 25 rows, maximum explicit limit is 100, and maximum offset is 10,000. Rejections happen before database calls.
An explicit application-only internal policy can omit caps; it still checks numeric conversion.

Enforce both database statement timeouts and application deadlines, including connection acquisition and row collection.
Verify cancellation behavior with the chosen driver and release or discard connections as needed after timeout. A row
limit cannot guarantee cheap scanning or sorting. For authorized regex routes, use database execution limits and bounded
concurrency as well as pattern-size checks. Keep regex disabled where that execution policy is not established.

## Authorization Boundary

RestQS does not decide who can use a field. The application decides that by choosing the catalog. A public request and
an administrator request can use different catalogs for the same resource.

```mermaid
flowchart TD
  actor["Actor and route"] --> auth["Application authorization"]
  auth --> public["Public catalog"]
  auth --> admin["Admin catalog"]
  public --> parser["Parser"]
  admin --> parser
```

Choose the catalog before parsing. Use `Field::allow_only` to grant filtering, sorting and projection
separately. Filtering or ordering can reveal information about a field even when the response omits it.
For an omitted or empty `fields` control, the repository chooses the default columns. Keep that selection
within the caller's permissions, including when the projection count limit is zero.

## Logging And Error Responses

`RqsError::error_code()` gives stable strings for API responses. Library-generated Display messages name failure classes
and show field or column names only when they are valid dotted ASCII identifiers of at most 128 bytes. Other names are
replaced in full with `[redacted]`. This prevents embedded newlines, terminal escapes, Unicode direction controls, and
malformed field text containing values from entering the message. Valid identifiers longer than the display limit can
still be registered in the catalog.

Field syntax is validated before catalog lookup for filters, sorting and projection. Malformed names
return `invalid_field_name`. Both unregistered names and denied uses return `unknown_field`.

Use Display (`{}`) or error codes for ordinary logging. Error fields and Debug (`{:?}`) retain the original input; they
are not redacted and should only be exposed under a deliberate debug policy.

Recommended response mapping:

| Error class                     | HTTP status                                |
|---------------------------------|--------------------------------------------|
| Invalid RQS syntax or value     | `400 Bad Request`                          |
| Unknown field or denied use     | `400 Bad Request`                          |
| Application denies the request  | `403 Forbidden` from application code      |
| Adapter unsupported feature     | `400 Bad Request` or `501 Not Implemented` |

Never log full query strings by default on public endpoints. Log error codes, route names, and request identifiers.
Store raw input only under a deliberate debug policy.

## Safe Use Checklist

- Build a catalog per resource or authorization context.
- Keep database column names in code, not in user input.
- Bind every `RqsValue` through the database library.
- Keep regex off for public endpoints until the adapter has dialect rules.
- Keep text search unsupported until a dialect-specific adapter exists.
- Set tighter parser limits for high-traffic endpoints.
- Map `RqsError::error_code()` to stable client responses.
