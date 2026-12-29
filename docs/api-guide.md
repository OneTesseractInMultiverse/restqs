# API Guide

RestQS 0.2.4 preserves the 0.2 query syntax and defaults. It adds [endpoint policies](#endpoint-policies)
for field permissions and control sizes, plus [borrowed predicates](#borrowed-predicates) for inspecting a plan.
The parser returns an owned plan that can outlive both the input and the catalog.
[0.2.4 API reference](https://docs.rs/restqs/0.2.4/restqs/) · [Migration from 0.1.x](migration-0.2.md)

RestQS starts with one explicit catalog and ends with one typed plan. The catalog names the public fields accepted by an
endpoint. The plan describes filters, sort terms, projection fields, and pagination values.

The parser does not know the HTTP framework, database driver, or ORM. That separation keeps the core API small and lets
repository code choose the final query shape.

```mermaid
flowchart TD
  input["RQS text"] --> decode["Decode query parameters"]
  decode --> catalog["Resolve fields in FieldCatalog"]
  catalog --> filters["Build filters"]
  catalog --> sort["Build sort terms"]
  catalog --> projection["Build projection"]
  decode --> pagination["Build pagination"]
  filters --> plan["RqsQuery"]
  sort --> plan
  projection --> plan
  pagination --> plan
```

## Field Catalog

`FieldCatalog` is the public contract for an endpoint. It authorizes logical public names and defines value kinds and
query capabilities. Physical storage names are configured separately by each adapter.

`FieldCatalog::allow` and every `allow_*` builder reject an already registered public name with
`RqsError::DuplicateField` (`duplicate_field`). Identical definitions are also duplicates. Matching uses the exact,
case-sensitive public name; distinct aliases can still map to the same trusted SQL column. There is no replacement
operation. Configure each field's type and permissions before registering it. See
[catalog migration](migration-0.2.md#duplicate-catalog-registrations) for previously composed catalogs that relied on
overwriting entries.

```rust
use restqs::{FieldCatalog, parse};

let catalog = FieldCatalog::new()
    .allow_integer("age")?
    .allow_text("status")?
    .allow_boolean("active")?;

let query = parse("age>=18&status=active&active=true", &catalog)?;

assert_eq!(query.filters().len(), 3);
# Ok::<(), restqs::RqsError>(())
```

The public query grammar accepts dotted names such as `profile.status`. This is logical identity, not a database path.
It rejects spaces, quotes, comments, and other punctuation. The parser validates field syntax and reserved names before
catalog lookup. Malformed names return `invalid_field_name`; other valid names absent from the catalog return `unknown_field`.

The exact lowercase names `sort`, `fields`, `limit`, and `skip` are reserved for query controls. `Field::new`, all
catalog builders, and logical keys in `SqlxColumnMap` reject them with `reserved_field_name`. The same error applies to
field references such as `sort=limit`, `fields=skip`, or `limit!=5`. Control syntax such as `limit=5` remains unchanged.
Matching is exact and case-sensitive: `Limit`, `profile.limit`, and `limit_value` remain valid logical names. In requests,
matching happens after URL decoding. Physical SQL columns may still use these names through a distinct public alias; see
[the migration guide](migration-0.2.md#reserved-query-control-names). `$text` is already invalid field syntax, and
`$text=` retains its `text_search_unsupported` error.

Use a different catalog for each resource shape or authorization context. A public search endpoint can expose a small
set of fields. An internal endpoint can expose a larger set. Both paths use the same parser.

### Endpoint policies

Each registered field permits all three roles by default. Use `Field::allow_only` before registration to
restrict the permitted roles. For example, a field can support filtering while staying out of client-selected columns.

| Role | Requests that require it |
| --- | --- |
| `FieldUse::Filter` | Comparisons, list membership, presence, absence and regex predicates |
| `FieldUse::Sort` | Every term in `sort`, including signed terms |
| `FieldUse::Project` | Every requested field in `fields` |

`allow_only` replaces the set of permitted roles. Repeated entries have no effect, and an empty slice denies
all uses. Inspect the current policy with `field.allows(role)`. Regex also requires `allow_regex()` on the
field and opt-in by the adapter. A denied use returns `unknown_field` before any filter value conversion.

```rust
use restqs::{Field, FieldCatalog, FieldUse, RqsError, ValueKind, parse};

let status = Field::new("status", ValueKind::Text)?.allow_only(&[FieldUse::Filter]);
let catalog = FieldCatalog::new().allow(status)?;
assert_eq!(parse("fields=status", &catalog), Err(RqsError::UnknownField { field: "status".into() }));
# Ok::<(), restqs::RqsError>(())
```

`ParserConfig::with_max_sort_terms` and `with_max_projection_fields` set independent inclusive limits.
The getters `max_sort_terms()` and `max_projection_fields()` return `None` by default. Existing byte
limits still apply. Repeated names count individually after decoding. Setting a limit to zero permits
only an omitted or empty control.

```rust
use restqs::{FieldCatalog, Parser, ParserConfig, ParserLimits, RqsError};

let catalog = FieldCatalog::new().allow_integer("id")?;
let config = ParserConfig::with_limits(ParserLimits::default())
    .with_max_sort_terms(1)
    .with_max_projection_fields(0);
let parser = Parser::with_config(&catalog, config);
assert_eq!(parser.parse("sort=id%2C-id"), Err(RqsError::TooManyTerms {
    parameter: "sort", max_terms: 1,
}));
# Ok::<(), restqs::RqsError>(())
```

The parser checks decoded bytes first, then duplicate controls, then term counts, then individual field
syntax and permissions. `max_list_items` continues to govern membership operands only. Repositories
remain responsible for the default selection, accepted column combinations and row authorization.

## Value Kinds

RestQS supports storage-independent value kinds in the core crate. It avoids database-specific types in the parser.

| Catalog method   | Value kind | Accepted examples                                   |
|------------------|------------|-----------------------------------------------------|
| `allow_text`     | Text       | `active`, `str(active)`                             |
| `allow_integer`  | Integer    | `18`, `int(18)`                                     |
| `allow_float`    | Float      | `1.5`, `float(1.5)`                                 |
| `allow_boolean`  | Boolean    | `true`, `false`, `yes`, `no`, `on`, `off`, `1`, `0` |
| `allow_date`     | Date       | `2026-06-06`, `date(2026-06-06)`                    |
| `allow_datetime` | Date-time  | `2026-06-06T12:30:00Z`                              |
| `allow_uuid`     | UUID       | `550e8400-e29b-41d4-a716-446655440000`              |

`null` becomes `RqsValue::Null`. Lists use `in(...)` or `list(...)`. List items use the field type, so `age=in(18,21)`
returns integer values.

The top-level `null` literal is case-insensitive. The parser retains the comparison operator and a typed null value in
the plan. In the SQLx adapter, equality with null becomes `IS NULL` and inequality becomes `IS NOT NULL` for PostgreSQL,
MySQL, and SQLite. These predicates consume no binds or placeholders. A following scalar value uses the next available
placeholder, starting at `$1` for PostgreSQL when there are no earlier binds.

The SQLx adapter rejects `>`, `>=`, `<`, and `<=` with a null value using `adapter_unsupported` and feature metadata
`ordered null comparison`. This error occurs during SQL translation; the core parser still produces a typed plan.
Use `str(null)` on a text field to compare against the literal text `null` with an ordinary bind value.

```rust
use restqs::{FieldCatalog, RqsValue, parse};

let catalog = FieldCatalog::new().allow_integer("age")?;
let query = parse("age=in(18,21)", &catalog)?;
let value = query.filters()[0].value();

assert_eq!(
    value,
    Some(&RqsValue::List(vec![
        RqsValue::Integer(18),
        RqsValue::Integer(21),
    ]))
);
# Ok::<(), restqs::RqsError>(())
```

`ParserLimits::max_value_bytes` limits decoded UTF-8 bytes for filter values and the `sort`, `fields`, `limit`, and `skip`
controls. Cast wrappers, regex delimiters and flags, and entire comma-separated lists count toward the limit. Existence
filters have no value to limit. Oversized values return `value_too_large` before their contents are interpreted; regex
values within the limit still require field permission.

### Float Values

Float fields accept only finite `f64` results. NaN, positive and negative infinity (including `inf` and `Infinity`
spellings), and numeric overflow such as `1e999` return `invalid_value` with the public field name and expected type
`float`. The policy applies equally to raw scalars, `float(...)` wrappers, and every item of `in(...)` or `list(...)`.
If any item is non-finite, the entire query fails before a plan is returned. There is no option to enable special floats.

Finite boundary values such as `1.7976931348623157e308` and its negative are accepted, as are subnormal values such as
`5e-324` and both signs of zero. Decimal input uses Rust's `f64` parsing and rounding; underflow such as `1e-999` remains
accepted as zero. This is a finite-result policy, not an exact-decimal or lossless-conversion guarantee.

```rust
use restqs::{FieldCatalog, RqsError, parse};

let catalog = FieldCatalog::new().allow_float("score")?;
let result = parse("score=float(-inf)", &catalog);

assert_eq!(
    result,
    Err(RqsError::InvalidValue {
        field: "score".to_owned(),
        expected: "float",
    })
);
# Ok::<(), restqs::RqsError>(())
```

The finite-result guarantee applies to parser output. `RqsValue::Float` remains a public enum variant that can be
constructed directly with any `f64`. SQL fragments built from parsed plans preserve accepted float values as float
binds; they do not substitute null or text for non-finite input. The application still owns database binding and
column-specific range and precision constraints. Explicit `null` retains its existing behavior, and `str(NaN)` on a
text field remains text. See [the 0.2 migration guide](migration-0.2.md#finite-float-values).

### Dates and Date-Times

Dates use `YYYY-MM-DD` with four ASCII year digits (`0000` through `9999`) and Gregorian month lengths and leap-year
rules. This includes the century rule: 1900 is not a leap year, while 2000 is. Years use proleptic Gregorian numbering,
including year zero.

Date-times use this [RFC 3339-based format](https://www.rfc-editor.org/rfc/rfc3339#section-5.6):

```text
YYYY-MM-DD[Tt]HH:MM:SS[.digits](Z|z|+HH:MM|-HH:MM)
```

Here brackets mark optional parts, except `[Tt]`, which means either letter. The final parentheses list offset choices.
Clock and offset hours range from `00` to `23`; minutes and seconds range from `00` to `59`. The offset is mandatory.
Leap seconds (`60`) are outside the supported format. A space cannot replace `T` or `t`.

An optional fraction starts with a period and contains one or more ASCII digits. Fraction precision is preserved and
bounded only by the configured query and value byte limits. Parsed strings retain their original letter case and
offset, including `-00:00`; the parser does not normalize to UTC or round fractions. In query strings, encode positive
offset signs as `%2B`, since a raw `+` decodes to a space.

The same validation applies to scalar values, `date(...)` and `datetime(...)` wrappers, and list items (after the existing
list whitespace trimming). Invalid dates, times, or offsets return `invalid_value` with the field name and expected
`date` or `datetime` type.

## Filters

Filters use the public field name on the left side. The parser resolves that name through `FieldCatalog` and stores a
`FieldRef` in the plan.

After URL decoding, the first `!`, `>`, `<`, or `=` marks the comparison boundary. The parser recognizes the longest
supported operator at that position and passes the remaining text to value parsing without searching it for more
operators. For example, `name=a%3Eb` and `name=str(a%3Eb)` both produce the text `a>b`. Encoded operators at the field
boundary work as well: `age%3E%3D18` means `age>=18`.

A value can itself start with an operator character: `name==value` compares against the text `=value`, and
`name>=<=value` uses `>=` with the text `<=value`. A lone `!` after the field, such as `name!value`, returns
`invalid_operator`. Leading `!` keeps its separate not-exists meaning, and a field without an operator remains an
existence filter. Empty field names are still rejected.

| Syntax                       | Operator              |
|------------------------------|-----------------------|
| `age=18`                     | `FilterOp::Eq`        |
| `age!=18`                    | `FilterOp::Ne`        |
| `age>18`                     | `FilterOp::Gt`        |
| `age>=18`                    | `FilterOp::Gte`       |
| `age<65`                     | `FilterOp::Lt`        |
| `age<=65`                    | `FilterOp::Lte`       |
| `deleted_at`                 | `FilterOp::Exists`    |
| `!deleted_at`                | `FilterOp::NotExists` |
| `status=in(active,pending)`  | `FilterOp::In`        |
| `status!=in(active,pending)` | `FilterOp::NotIn`     |

Both `in(...)` and its alias `list(...)` support `=` and `!=` only. After value-size, list-item-count, and item-type
validation, ordered comparisons (`>`, `>=`, `<`, `<=`) with a list return `invalid_operator` before a plan is produced.
For example, `age>in(1,2)` and `age<=list(1,2)` are rejected, including when the syntax is percent-encoded. Ordered
comparisons with empty lists are rejected as well. Use `str(in(a,b))` on a text field to compare against literal text.

The SQLx adapter expands each accepted `In` or `NotIn` list into one scalar bind per item, preserving item and filter
order across PostgreSQL, MySQL, and SQLite. Empty membership lists (`age=in()` or `age!=list()`) still parse but return
`adapter_unsupported` with feature metadata `empty list` during SQL translation.

Comparison filters map to typed plan nodes:

```rust
use restqs::{FieldCatalog, FilterOp, parse};

let catalog = FieldCatalog::new().allow_integer("age")?;
let query = parse("age>=18", &catalog)?;

assert_eq!(query.filters()[0].op(), FilterOp::Gte);
# Ok::<(), restqs::RqsError>(())
```

Existence filters use field presence. They do not carry a value.

```rust
use restqs::{FieldCatalog, FilterOp, parse};

let catalog = FieldCatalog::new().allow_text("deleted_at")?;
let query = parse("!deleted_at", &catalog)?;

assert_eq!(query.filters()[0].op(), FilterOp::NotExists);
# Ok::<(), restqs::RqsError>(())
```

Duplicate filters with the same field and operator fail. This rule prevents ambiguous plans such as `age>18&age>21`.
Distinct range filters stay valid, so
`age>18&age<65` returns two filters.

### Borrowed predicates

`Filter::predicate()` returns a `PredicateRef<'_>` that borrows from the owned filter without allocating.
It works with default features. Membership variants borrow slices, regex borrows its literal and each
scalar comparison borrows one value, which may be null. Presence and absence have no operand.
The existing `op()`, `value()` and `regex_literal()` accessors remain available.

```rust
use restqs::{FieldCatalog, PredicateRef, RqsError, RqsValue, parse};

let catalog = FieldCatalog::new().allow_integer("id")?;
let query = parse("id=in(7,9)", &catalog)?;
let ids = match query.filters()[0].predicate() {
    PredicateRef::In(items) => items,
    _ => return Err(RqsError::AdapterUnsupported { feature: "expected membership" }),
};
assert_eq!(ids, &[RqsValue::Integer(7), RqsValue::Integer(9)]);
# Ok::<(), RqsError>(())
```

Downstream matches need a fallback for future variants. Reject operations a consumer cannot translate.

## Sorting

Sorting uses `sort=` and comma-separated field names. A `-` prefix means descending order. A `+` prefix means ascending
order. A bare field name means ascending order too.

```rust
use restqs::{FieldCatalog, SortDirection, parse};

let catalog = FieldCatalog::new().allow_datetime("created_at")?;
let query = parse("sort=-created_at", &catalog)?;

assert_eq!(query.sort()[0].direction(), SortDirection::Desc);
# Ok::<(), restqs::RqsError>(())
```

Query strings treat `+` as a space. Encode an explicit plus sign as `%2B`:
`sort=%2Bcreated_at`.

## Projection

Projection uses `fields=` and comma-separated field names. The plan stores the resolved catalog fields, not raw text.

```rust
use restqs::{FieldCatalog, parse};

let catalog = FieldCatalog::new()
    .allow_text("name")?
    .allow_text("email")?;
let query = parse("fields=name,email", &catalog)?;

assert_eq!(query.projection().fields().len(), 2);
# Ok::<(), restqs::RqsError>(())
```

An empty `fields=` value produces an empty projection. Application code can interpret that as a default projection.

## Pagination

`limit=` and `skip=` produce pagination data. `limit` caps the maximum row count. `skip` represents an offset.

```rust
use restqs::{FieldCatalog, parse};

let catalog = FieldCatalog::new().allow_text("status")?;
let query = parse("limit=25&skip=50", &catalog)?;

assert_eq!(query.pagination().limit(), Some(25));
# Ok::<(), restqs::RqsError>(())
```

The default maximum `limit` is 100. Use `ParserConfig` for a resource-specific cap:

```rust
use restqs::{FieldCatalog, Parser, ParserConfig, ParserLimits};

let catalog = FieldCatalog::new().allow_text("status")?;
let limits = ParserLimits {
    max_limit: 250,
    ..ParserLimits::default()
};
let parser = Parser::with_config(&catalog, ParserConfig::with_limits(limits));
let query = parser.parse("limit=200")?;

assert_eq!(query.pagination().limit(), Some(200));
# Ok::<(), restqs::RqsError>(())
```

Negative pagination values fail with `negative_pagination`. Non-numeric values fail with `invalid_pagination`.

## Repeated Query Controls

Each supported control may appear only once per query. The parser rejects every repeat with `duplicate_control`
(`RqsError::DuplicateControl`), even when values are identical or either occurrence is empty. Order does not change
this policy. Matching uses the canonical name after URL decoding, so `limit=1&%6Cimit=5` is also a duplicate.

| Control | Meaning of one empty occurrence | Meaning of a repeated occurrence |
| --- | --- | --- |
| `sort` | No sort terms | `duplicate_control` |
| `fields` | Empty projection | `duplicate_control` |
| `limit` | Limit of zero | `duplicate_control` |
| `skip` | Offset of zero | `duplicate_control` |

```rust
use restqs::{FieldCatalog, RqsError, parse};

let result = parse("limit=1&limit=100", &FieldCatalog::new());

assert_eq!(
    result,
    Err(RqsError::DuplicateControl { parameter: "limit" })
);
```

Parameters are processed in order after query-size, parameter-count, and decoding checks. For each control, decoded
value-size validation runs before duplicate detection, which runs before interpreting its value or resolving its
fields. Thus `limit=bad&limit=5` fails with `invalid_pagination`, while `limit=5&limit=bad` fails with
`duplicate_control`; an oversized repeated value still fails with `value_too_large`. Error metadata contains only the
canonical control name, not either value. Unsupported `$text=` retains `text_search_unsupported`.

Different controls can coexist. Filter identities are still tracked separately: `age>=18&age<65` remains valid, while
repeating the same field and operator still returns `duplicate_filter` after filter value validation. A case variant
such as `Limit` remains a distinct catalog field, not a control. Duplicate tracking resets for each parse call.

## Regex

Regex is an opt-in capability. The field must permit `FieldUse::Filter` and enable `Field::allow_regex()`.
The SQL adapter must also enable `SqlxAdapter::allow_regex()`.

Only equality supports regex literals:

| Syntax | Result |
| --- | --- |
| `email=/admin/` | Positive regex match, requiring both permission gates |
| `email!=/admin/` | `invalid_operator`; regex negation is unsupported |
| `email>/admin/`, `email>=/admin/` | `invalid_operator` |
| `email</admin/`, `email<=/admin/` | `invalid_operator` |

If the field denies filtering, the parser returns `unknown_field` before inspecting the value.
For an authorized filter, the parser checks value size, operator, regex permission and flags in that order.
An unsupported operator returns `invalid_operator` even when the field has regex disabled.
An equality regex without regex permission returns `regex_disabled`. These restrictions apply
to recognized regex literals; `email!=str(/admin/)` compares against the literal text `/admin/`.

The parser recognizes the suffix flags `i` (case insensitive), `m` (multiline), `s` (dot matches newlines), and `x`
(extended syntax). Each flag can occur at most once, in any order. Unknown flags, uppercase flags, whitespace, and
duplicates such as `/admin/ii` return `invalid_regex_flags`. Accepted flags retain their input order in
`RegexLiteral::flags()`. The error does not include the submitted pattern or flags.

The following matrix describes the current SQLx adapter, with both regex permission gates enabled:

| Suffix flags | PostgreSQL | MySQL | SQLite |
| --- | --- | --- | --- |
| None | `column ~ $1` | `column REGEXP ?` | `adapter_unsupported` |
| `i` | `column ~* $1` | `adapter_unsupported` | `adapter_unsupported` |
| `m` | `adapter_unsupported` | `adapter_unsupported` | `adapter_unsupported` |
| `s` | `adapter_unsupported` | `adapter_unsupported` | `adapter_unsupported` |
| `x` | `adapter_unsupported` | `adapter_unsupported` | `adapter_unsupported` |

Any combination containing an unsupported flag is rejected in full, including `/admin/im` on PostgreSQL. The error's
`feature` is `postgres regex flags` or `mysql regex flags` for unsupported flags, and `sqlite regex` for SQLite.
These are limits of this adapter's translation; the parser preserves recognized flags for custom adapters.

Patterns remain unmodified bind values and use the database's native regex syntax. PostgreSQL's `~` and `~*` operators
select case-sensitive and case-insensitive matching, respectively; embedded pattern options can override that choice
as documented in [PostgreSQL pattern matching](https://www.postgresql.org/docs/current/functions-matching.html#FUNCTIONS-POSIX-REGEXP).
With no suffix flags, MySQL matching follows the arguments' collations and its regex engine; omitting flags does not
guarantee case sensitivity. See [MySQL regular expressions](https://dev.mysql.com/doc/refman/8.4/en/regexp.html).

```rust
use restqs::{Field, FieldCatalog, FilterOp, ValueKind, parse};

let email = Field::new("email", ValueKind::Text)?.allow_regex();
let catalog = FieldCatalog::new().allow(email)?;
let query = parse("email=/@example.com$/i", &catalog)?;

assert_eq!(query.filters()[0].op(), FilterOp::Regex);
# Ok::<(), restqs::RqsError>(())
```

Regex support differs across databases. Keep it off for public endpoints until the repository adapter has clear dialect
rules and cost limits.

## Error Codes

`RqsError::error_code()` gives stable strings for API responses and tests. Library-generated Display messages name the
failure class and show only valid dotted ASCII field or column identifiers of at most 128 bytes. Malformed or longer
identifiers are replaced in full with `[redacted]`, so control characters and value text misidentified as a field do not
enter the message. This display limit does not restrict accepted catalog identifiers.

Use Display (`{}`) or error codes for ordinary logs and public error responses. Error fields and Debug (`{:?}`) retain
the original input and are outside this redaction contract.

Malformed nonempty field names return `invalid_field_name`. Reserved control names in field positions return
`reserved_field_name`; other valid unknown names return `unknown_field`. Existing error-code strings are unchanged.

| Code                      | Meaning                                         |
|---------------------------|-------------------------------------------------|
| `query_too_large`        | Raw query exceeded the byte limit |
| `invalid_encoding`       | Percent escapes or decoded UTF-8 were invalid |
| `invalid_field_name`      | Field syntax was empty or invalid               |
| `reserved_field_name`     | Logical field name collides with a query control |
| `duplicate_field`         | Catalog configuration registered the same public field twice |
| `unknown_field`           | Field was absent or its requested use was denied |
| `missing_column_mapping` | SQL adapter has no mapping for a referenced logical field |
| `duplicate_column_mapping` | SQL configuration registered the same logical field twice |
| `invalid_column_name`    | SQL configuration contains an invalid physical identifier |
| `invalid_operator`        | Invalid operator syntax or unsupported operator/value combination |
| `missing_value`           | Comparison operator had no value |
| `invalid_value`           | Value did not match the catalog type            |
| `value_too_large`         | Decoded filter or control value exceeded the byte limit |
| `regex_disabled`          | Regex was used on a field that did not allow it |
| `invalid_regex_flags`     | Regex suffix flags contain an unknown or repeated flag |
| `text_search_unsupported` | `$text=` was requested                          |
| `duplicate_filter`        | Same field and operator appeared twice          |
| `duplicate_control`       | A supported query control appeared more than once, including empty values |
| `invalid_pagination`      | Pagination value could not be parsed as an unsigned integer |
| `negative_pagination`     | Pagination value started with a minus sign |
| `limit_too_large`         | Requested `limit` exceeded parser config        |
| `too_many_parameters`     | Query had more parameters than allowed          |
| `too_many_list_items`     | List had more items than allowed                |
| `too_many_terms`          | Sort or projection exceeded its configured count |
| `invalid_bind_position` | The requested first SQL bind position is zero |
| `bind_position_overflow` | SQL bind position arithmetic exceeds the platform integer range |
| `adapter_unsupported`     | SQL translation cannot represent the requested feature, including regex flags and ordered null comparisons |

For `value_too_large`, the `field` metadata identifies the filter's public field name or the control name (`sort`,
`fields`, `limit`, or `skip`). For `too_many_terms`, `parameter` identifies `sort` or `fields` and
`max_terms` gives the configured limit.

Services can map request parsing errors to HTTP 400 responses. Configuration errors such as `duplicate_field` should
be handled when constructing the catalog, not attributed to request input. Authorization failures belong in application
code, not in RestQS.
