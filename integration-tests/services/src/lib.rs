//! Executable PostgreSQL and MySQL repository conformance fixtures.

#[path = "../../../examples/support/budget.rs"]
pub mod budget;
#[path = "../../../examples/support/pagination.rs"]
pub mod pagination;
#[path = "../../../examples/support/users.rs"]
pub mod users;

pub mod mysql;
pub mod postgres;

use std::sync::LazyLock;

use budget::QueryBudget;
use pagination::{SqlStatement, append_postgres_pagination};
use restqs::{
    Field, FieldCatalog, RqsError, RqsResult, RqsValue, ValueKind,
    adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxQueryParts},
    parse,
};

/// Result returned by the fixture repositories.
pub type RepositoryResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Regex-enabled field policy used exclusively by the regex fixture endpoints.
static REGEX_CATALOG: LazyLock<RqsResult<FieldCatalog>> = LazyLock::new(regex_catalog);

/// PostgreSQL translation for the regex-enabled fixture.
static POSTGRES_REGEX: LazyLock<RqsResult<SqlxAdapter>> =
    LazyLock::new(|| regex_adapter(SqlDialect::Postgres));

/// MySQL translation for the regex-enabled fixture.
static MYSQL_REGEX: LazyLock<RqsResult<SqlxAdapter>> =
    LazyLock::new(|| regex_adapter(SqlDialect::MySql));

/// Authorize the users fixture fields with regex permitted only for name.
fn regex_catalog() -> restqs::RqsResult<FieldCatalog> {
    FieldCatalog::new()
        .allow_integer("id")?
        .allow(Field::new("name", ValueKind::Text)?.allow_regex())?
        .allow_text("status")?
        .allow_integer("age")?
        .allow_boolean("active")
}

/// Opt into regex execution using the same trusted physical schema as the default endpoint.
fn regex_adapter(dialect: SqlDialect) -> RqsResult<SqlxAdapter> {
    Ok(users::users_adapter(dialect)?.allow_regex())
}

/// Parse, validate the response shape, translate with regex opt-in, and apply the default
/// repository result budget.
fn filter_parts(raw: &str, adapter: &RqsResult<SqlxAdapter>) -> RepositoryResult<SqlxQueryParts> {
    let query = parse(raw, REGEX_CATALOG.as_ref().map_err(Clone::clone)?)?;
    users::validate_users_projection(query.projection())?;
    let parts = adapter.as_ref().map_err(Clone::clone)?.build(&query)?;
    Ok(QueryBudget::default().apply(parts)?)
}

/// Combine fixed response SQL with mapped filter and ordering fragments before pagination.
fn select_sql(parts: &SqlxQueryParts) -> String {
    let mut sql = "SELECT users.id, users.name FROM users".to_owned();
    if let Some(clause) = &parts.where_clause {
        sql.push_str(" WHERE ");
        sql.push_str(clause);
    }
    if let Some(clause) = &parts.order_by {
        sql.push_str(" ORDER BY ");
        sql.push_str(clause);
    }
    sql
}

/// Build bounded PostgreSQL regex SQL and append pagination after filter binds.
fn postgres_regex_statement(raw: &str) -> RepositoryResult<SqlStatement> {
    let parts = filter_parts(raw, &POSTGRES_REGEX)?;
    Ok(append_postgres_pagination(&select_sql(&parts), &parts)?)
}

/// Build bounded MySQL fragments, then assemble fixed response SQL and positional pagination
/// binds.
fn mysql_statement(raw: &str) -> RepositoryResult<SqlStatement> {
    let parts = filter_parts(raw, &MYSQL_REGEX)?;
    let sql = select_sql(&parts);
    mysql_pagination(sql, parts)
}

/// Require an effective limit and append signed limit/offset binds after filter values; reject
/// numeric overflow.
fn mysql_pagination(mut sql: String, parts: SqlxQueryParts) -> RepositoryResult<SqlStatement> {
    // The bounded policy always supplies a limit, including offset-only input.
    let limit = parts.limit.ok_or(RqsError::AdapterUnsupported {
        feature: "mysql offset without limit",
    })?;
    let limit = i64::try_from(limit)?;
    let offset = parts.offset.map(i64::try_from).transpose()?;
    let mut binds = parts.binds;
    sql.push_str(" LIMIT ?");
    binds.push(RqsValue::Integer(limit));
    if let Some(offset) = offset {
        sql.push_str(" OFFSET ?");
        binds.push(RqsValue::Integer(offset));
    }
    Ok(SqlStatement { sql, binds })
}
