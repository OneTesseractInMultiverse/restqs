//! Repository pagination checks using explicit, single-assertion cases.
#![cfg(feature = "sqlx")]

#[path = "../examples/support/pagination.rs"]
mod pagination;

#[path = "../examples/support/tenant.rs"]
mod tenant;

use pagination::{SqlStatement, append_postgres_pagination, append_sqlite_pagination};
use restqs::{
    FieldCatalog, RqsError, RqsResult, RqsValue,
    adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxQueryParts},
    parse,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// Build trusted column mappings for this suite, independently of catalog authorization.
fn columns() -> RqsResult<restqs::adapters::sqlx::SqlxColumnMap> {
    restqs::adapters::sqlx::SqlxColumnMap::new()
        .map("id", "users.id")?
        .map("status", "users.status")
}

/// Parse and translate fixture input for the selected SQL dialect before pagination assembly.
fn query_parts(raw: &str, dialect: SqlDialect) -> RqsResult<SqlxQueryParts> {
    let catalog = FieldCatalog::new()
        .allow_integer("id")?
        .allow_text("status")?;
    let query = parse(raw, &catalog)?;
    SqlxAdapter::new(dialect, columns()?).build(&query)
}

/// Compose trusted fixture SELECT, filter, and ordering fragments without pagination.
fn base_sql(parts: &SqlxQueryParts) -> String {
    let mut sql = "SELECT * FROM users".to_owned();
    if let Some(clause) = &parts.where_clause {
        sql.push_str(" WHERE ");
        sql.push_str(clause);
    }
    if let Some(order_by) = &parts.order_by {
        sql.push_str(" ORDER BY ");
        sql.push_str(order_by);
    }
    sql
}

/// Build the fixture's PostgreSQL statement from raw input, propagating parse and repository
/// errors.
fn postgres(raw: &str) -> TestResult<SqlStatement> {
    let parts = query_parts(raw, SqlDialect::Postgres)?;
    Ok(append_postgres_pagination(base_sql(&parts), parts)?)
}

/// Build the fixture's SQLite statement from raw input, propagating parse and repository errors.
fn sqlite(raw: &str) -> TestResult<SqlStatement> {
    let parts = query_parts(raw, SqlDialect::Sqlite)?;
    Ok(append_sqlite_pagination(base_sql(&parts), parts)?)
}

/// Construct pagination metadata directly to exercise database signed-integer boundaries.
fn numeric_parts(limit: Option<u64>, offset: Option<u64>) -> SqlxQueryParts {
    SqlxQueryParts {
        where_clause: None,
        projection: Vec::new(),
        order_by: None,
        limit,
        offset,
        binds: Vec::new(),
    }
}

/// Identify the first text allocation without depending on the enclosing vector's capacity.
fn text_buffer(binds: &[RqsValue]) -> TestResult<*const u8> {
    match binds.first() {
        Some(RqsValue::Text(text)) => Ok(text.as_ptr()),
        _ => Err("expected a text filter bind".into()),
    }
}

#[test]
fn postgres_moves_the_filter_text_buffer_when_appending_pagination() -> TestResult {
    let parts = query_parts("status=active&limit=2&skip=1", SqlDialect::Postgres)?;
    let original = text_buffer(&parts.binds)?;
    let statement = append_postgres_pagination(base_sql(&parts), parts)?;

    assert_eq!(text_buffer(&statement.binds)?, original);
    Ok(())
}

#[test]
fn sqlite_reuses_the_sql_buffer_when_it_has_room_for_pagination() -> TestResult {
    let parts = query_parts("status=active&limit=2&skip=1", SqlDialect::Sqlite)?;
    let mut sql = base_sql(&parts);
    sql.reserve(" LIMIT ? OFFSET ?".len());
    let original = sql.as_ptr();
    let statement = append_sqlite_pagination(sql, parts)?;

    assert_eq!(statement.sql.as_ptr(), original);
    Ok(())
}

#[test]
fn postgres_appends_limit_after_filter_and_sort() -> TestResult {
    let statement = postgres("status=active&sort=id&limit=25")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = $1 ORDER BY \"users\".\"id\" ASC LIMIT $2"
    );
    Ok(())
}

#[test]
fn postgres_binds_limit_after_filter() -> TestResult {
    let statement = postgres("status=active&limit=25")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Text("active".to_owned()), RqsValue::Integer(25)]
    );
    Ok(())
}

#[test]
fn postgres_numbers_pagination_after_list_bind_values() -> TestResult {
    let statement = postgres("status=null&id=in(10,20,30)&limit=1&skip=2")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" IS NULL AND \"users\".\"id\" IN ($1, $2, $3) LIMIT $4 OFFSET $5"
    );
    Ok(())
}

#[test]
fn postgres_binds_limit_then_offset_after_list_values() -> TestResult {
    let statement = postgres("status=null&id=in(10,20,30)&skip=2&limit=1")?;

    assert_eq!(
        statement.binds,
        vec![
            RqsValue::Integer(10),
            RqsValue::Integer(20),
            RqsValue::Integer(30),
            RqsValue::Integer(1),
            RqsValue::Integer(2)
        ]
    );
    Ok(())
}

#[test]
fn postgres_supports_offset_without_limit() -> TestResult {
    let statement = postgres("status=active&skip=2")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = $1 OFFSET $2"
    );
    Ok(())
}

#[test]
fn postgres_binds_only_offset_when_limit_is_absent() -> TestResult {
    let statement = postgres("status=active&skip=2")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Text("active".to_owned()), RqsValue::Integer(2)]
    );
    Ok(())
}

#[test]
fn postgres_starts_pagination_at_first_placeholder_without_filter_binds() -> TestResult {
    let statement = postgres("status=null&limit=1&skip=1")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" IS NULL LIMIT $1 OFFSET $2"
    );
    Ok(())
}

#[test]
fn postgres_preserves_zero_limit_and_offset_binds() -> TestResult {
    let statement = postgres("limit=0&skip=0")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Integer(0), RqsValue::Integer(0)]
    );
    Ok(())
}

#[test]
fn postgres_keeps_zero_limit_in_sql() -> TestResult {
    let statement = postgres("limit=0")?;

    assert_eq!(statement.sql, "SELECT * FROM users LIMIT $1");
    Ok(())
}

#[test]
fn postgres_omitted_pagination_leaves_sql_uncapped() -> TestResult {
    let statement = postgres("status=active")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = $1"
    );
    Ok(())
}

#[test]
fn postgres_omitted_pagination_preserves_filter_binds() -> TestResult {
    let statement = postgres("status=active")?;

    assert_eq!(statement.binds, vec![RqsValue::Text("active".to_owned())]);
    Ok(())
}

#[test]
fn sqlite_appends_limit_after_filter_and_sort() -> TestResult {
    let statement = sqlite("status=active&sort=id&limit=25")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = ? ORDER BY \"users\".\"id\" ASC LIMIT ?"
    );
    Ok(())
}

#[test]
fn sqlite_binds_limit_after_filter() -> TestResult {
    let statement = sqlite("status=active&limit=25")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Text("active".to_owned()), RqsValue::Integer(25)]
    );
    Ok(())
}

#[test]
fn sqlite_appends_limit_and_offset_after_list_placeholders() -> TestResult {
    let statement = sqlite("status=null&id=in(10,20,30)&limit=1&skip=2")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" IS NULL AND \"users\".\"id\" IN (?, ?, ?) LIMIT ? OFFSET ?"
    );
    Ok(())
}

#[test]
fn sqlite_binds_limit_then_offset_after_list_values() -> TestResult {
    let statement = sqlite("status=null&id=in(10,20,30)&skip=2&limit=1")?;

    assert_eq!(
        statement.binds,
        vec![
            RqsValue::Integer(10),
            RqsValue::Integer(20),
            RqsValue::Integer(30),
            RqsValue::Integer(1),
            RqsValue::Integer(2)
        ]
    );
    Ok(())
}

#[test]
fn sqlite_offset_only_uses_fixed_unlimited_sentinel() -> TestResult {
    let statement = sqlite("status=active&skip=2")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = ? LIMIT -1 OFFSET ?"
    );
    Ok(())
}

#[test]
fn sqlite_offset_only_does_not_bind_the_sentinel() -> TestResult {
    let statement = sqlite("status=active&skip=2")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Text("active".to_owned()), RqsValue::Integer(2)]
    );
    Ok(())
}

#[test]
fn sqlite_preserves_zero_limit_and_offset_binds() -> TestResult {
    let statement = sqlite("limit=0&skip=0")?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Integer(0), RqsValue::Integer(0)]
    );
    Ok(())
}

#[test]
fn sqlite_keeps_zero_limit_in_sql() -> TestResult {
    let statement = sqlite("limit=0")?;

    assert_eq!(statement.sql, "SELECT * FROM users LIMIT ?");
    Ok(())
}

#[test]
fn sqlite_omitted_pagination_leaves_sql_uncapped() -> TestResult {
    let statement = sqlite("status=active")?;

    assert_eq!(
        statement.sql,
        "SELECT * FROM users WHERE \"users\".\"status\" = ?"
    );
    Ok(())
}

#[test]
fn sqlite_omitted_pagination_preserves_filter_binds() -> TestResult {
    let statement = sqlite("status=active")?;

    assert_eq!(statement.binds, vec![RqsValue::Text("active".to_owned())]);
    Ok(())
}

#[test]
fn postgres_accepts_maximum_signed_pagination_values() -> TestResult {
    let parts = numeric_parts(
        Some(9_223_372_036_854_775_807),
        Some(9_223_372_036_854_775_807),
    );
    let statement = append_postgres_pagination("SELECT * FROM users".to_owned(), parts)?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Integer(i64::MAX), RqsValue::Integer(i64::MAX)]
    );
    Ok(())
}

#[test]
fn sqlite_accepts_maximum_signed_pagination_values() -> TestResult {
    let parts = numeric_parts(
        Some(9_223_372_036_854_775_807),
        Some(9_223_372_036_854_775_807),
    );
    let statement = append_sqlite_pagination("SELECT * FROM users".to_owned(), parts)?;

    assert_eq!(
        statement.binds,
        vec![RqsValue::Integer(i64::MAX), RqsValue::Integer(i64::MAX)]
    );
    Ok(())
}

#[test]
fn postgres_rejects_limit_one_above_signed_range() {
    let parts = numeric_parts(Some(9_223_372_036_854_775_808), None);

    assert!(append_postgres_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn postgres_rejects_offset_one_above_signed_range() {
    let parts = numeric_parts(None, Some(9_223_372_036_854_775_808));

    assert!(append_postgres_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn sqlite_rejects_limit_one_above_signed_range() {
    let parts = numeric_parts(Some(9_223_372_036_854_775_808), None);

    assert!(append_sqlite_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn sqlite_rejects_offset_one_above_signed_range() {
    let parts = numeric_parts(None, Some(9_223_372_036_854_775_808));

    assert!(append_sqlite_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn postgres_rejects_maximum_unsigned_limit() {
    let parts = numeric_parts(Some(u64::MAX), None);

    assert!(append_postgres_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn sqlite_rejects_maximum_unsigned_limit() {
    let parts = numeric_parts(Some(u64::MAX), None);

    assert!(append_sqlite_pagination("SELECT * FROM users".to_owned(), parts).is_err());
}

#[test]
fn postgres_rejects_oversized_offset_from_parser() -> RqsResult<()> {
    let parts = query_parts("skip=18446744073709551615", SqlDialect::Postgres)?;

    assert!(append_postgres_pagination("SELECT * FROM users".to_owned(), parts).is_err());
    Ok(())
}

#[test]
fn sqlite_rejects_oversized_offset_from_parser() -> RqsResult<()> {
    let parts = query_parts("skip=18446744073709551615", SqlDialect::Sqlite)?;

    assert!(append_sqlite_pagination("SELECT * FROM users".to_owned(), parts).is_err());
    Ok(())
}

/// Build the fixture query with an authenticated tenant prefix and the suite's explicit mappings.
fn tenant_statement(raw: &str) -> TestResult<SqlStatement> {
    let catalog = FieldCatalog::new()
        .allow_integer("id")?
        .allow_text("status")?;
    let query = parse(raw, &catalog)?;
    tenant::tenant_users_statement(&query, columns()?, 42)
}

#[test]
fn tenant_predicate_keeps_first_placeholder_before_filters_and_pagination() -> TestResult {
    let statement = tenant_statement("status=active&sort=-id&limit=1&skip=2")?;
    assert_eq!(
        statement.sql,
        r#"SELECT "users"."id", "users"."status" FROM users WHERE "users"."tenant_id" = $1 AND ("users"."status" = $2) ORDER BY "users"."id" DESC LIMIT $3 OFFSET $4"#
    );
    Ok(())
}

#[test]
fn tenant_bind_precedes_filters_limit_and_offset() -> TestResult {
    let statement = tenant_statement("status=active&limit=1&skip=2")?;
    assert_eq!(
        statement.binds,
        vec![
            RqsValue::Integer(42),
            RqsValue::Text("active".to_owned()),
            RqsValue::Integer(1),
            RqsValue::Integer(2)
        ]
    );
    Ok(())
}

#[test]
fn tenant_predicate_is_preserved_without_filters() -> TestResult {
    let statement = tenant_statement("")?;
    assert_eq!(
        statement.sql,
        r#"SELECT "users"."id", "users"."status" FROM users WHERE "users"."tenant_id" = $1"#
    );
    Ok(())
}

#[test]
fn tenant_predicate_is_bound_without_filters() -> TestResult {
    assert_eq!(tenant_statement("")?.binds, vec![RqsValue::Integer(42)]);
    Ok(())
}

#[test]
fn tenant_pagination_follows_null_and_list_filters() -> TestResult {
    let statement = tenant_statement("status=null&id=in(10,20)&skip=2")?;
    assert_eq!(
        statement.sql,
        r#"SELECT "users"."id", "users"."status" FROM users WHERE "users"."tenant_id" = $1 AND ("users"."status" IS NULL AND "users"."id" IN ($2, $3)) OFFSET $4"#
    );
    Ok(())
}

#[test]
fn tenant_composition_preserves_authorized_projection() -> TestResult {
    assert_eq!(
        tenant_statement("fields=status")?.sql,
        r#"SELECT "users"."status" FROM users WHERE "users"."tenant_id" = $1"#
    );
    Ok(())
}

#[test]
fn request_cannot_replace_tenant_authorization() {
    let result = tenant_statement("tenant_id=99");
    let error = result
        .as_ref()
        .err()
        .and_then(|err| err.downcast_ref::<RqsError>());

    assert!(matches!(error, Some(RqsError::UnknownField { field }) if field == "tenant_id"));
}
