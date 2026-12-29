//! Independent dialect expectations for the fully mapped, regex-enabled fuzz fixture.

use restqs::{
    Filter, FilterOp, RqsError, RqsQuery, RqsResult, RqsValue,
    adapters::sqlx::{SqlDialect, SqlxQueryParts},
};

use crate::{expected_binds, placeholders_match};

/// Predict rejection from the public plan alone. Supported filters allow the scan to continue.
fn unsupported_feature(filter: &Filter, dialect: SqlDialect) -> Option<&'static str> {
    match (filter.op(), filter.value()) {
        (FilterOp::In | FilterOp::NotIn, Some(RqsValue::List(items))) if items.is_empty() => {
            Some("empty list")
        }
        (FilterOp::Gt | FilterOp::Gte | FilterOp::Lt | FilterOp::Lte, Some(RqsValue::Null)) => {
            Some("ordered null comparison")
        }
        (FilterOp::Regex, _) => unsupported_regex(dialect, filter.regex_literal()?.flags()),
        _ => None,
    }
}

/// The fixture enables regex on both sides. Only dialect support and suffix flags can reject it.
fn unsupported_regex(dialect: SqlDialect, flags: &str) -> Option<&'static str> {
    match dialect {
        SqlDialect::Postgres => (!["", "i"].contains(&flags)).then_some("postgres regex flags"),
        SqlDialect::MySql => (!flags.is_empty()).then_some("mysql regex flags"),
        SqlDialect::Sqlite => Some("sqlite regex"),
    }
}

/// Require the exact first refusal in request order. Otherwise translation must succeed with
/// the expected values and positions, even when the plan needs no binds.
pub(super) fn translation_matches(
    query: &RqsQuery,
    dialect: SqlDialect,
    first: usize,
    actual: RqsResult<SqlxQueryParts>,
) -> bool {
    let expected = query
        .filters()
        .iter()
        .find_map(|filter| unsupported_feature(filter, dialect));
    match (expected, actual) {
        (Some(reason), Err(RqsError::AdapterUnsupported { feature })) => reason == feature,
        (None, Ok(parts)) => {
            parts.binds == expected_binds(query) && placeholders_match(&parts, dialect, first)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Inject faulty translations to ensure the checker catches plausible adapter regressions.

    use super::*;
    use crate::{build, generous_limits, parse};

    #[test]
    fn refuses_unexpected_rejection_of_supported_equality() -> RqsResult<()> {
        let query = parse("age=42", generous_limits())?;
        let refusal = Err(RqsError::AdapterUnsupported {
            feature: "empty list",
        });
        assert!(!translation_matches(&query, SqlDialect::MySql, 98, refusal));
        Ok(())
    }

    #[test]
    fn refuses_success_for_an_ordered_null_even_with_matching_binds() -> RqsResult<()> {
        let query = parse("age>null", generous_limits())?;
        let equality = parse("age=null", generous_limits())?;
        let parts = build(&equality, SqlDialect::Postgres, 1)?;
        assert!(!translation_matches(
            &query,
            SqlDialect::Postgres,
            1,
            Ok(parts)
        ));
        Ok(())
    }

    #[test]
    fn refuses_a_later_error_in_place_of_the_first_rejection() -> RqsResult<()> {
        let query = parse("id!=in()&age<=null", generous_limits())?;
        let refusal = Err(RqsError::AdapterUnsupported {
            feature: "ordered null comparison",
        });
        assert!(!translation_matches(&query, SqlDialect::Sqlite, 1, refusal));
        Ok(())
    }

    #[test]
    fn refuses_an_unrelated_error_for_an_unsupported_plan() -> RqsResult<()> {
        let query = parse("id=in()", generous_limits())?;
        let failure = Err(RqsError::BindPositionOverflow);
        assert!(!translation_matches(&query, SqlDialect::MySql, 1, failure));
        Ok(())
    }

    #[test]
    fn refuses_changed_bind_values() -> RqsResult<()> {
        let query = parse("age=42", generous_limits())?;
        let mut parts = build(&query, SqlDialect::MySql, 1)?;
        parts.binds = vec![RqsValue::Integer(41)];
        assert!(!translation_matches(
            &query,
            SqlDialect::MySql,
            1,
            Ok(parts)
        ));
        Ok(())
    }

    #[test]
    fn refuses_displaced_placeholders() -> RqsResult<()> {
        let query = parse("age=42", generous_limits())?;
        let parts = build(&query, SqlDialect::Postgres, 2)?;
        assert!(!translation_matches(
            &query,
            SqlDialect::Postgres,
            1,
            Ok(parts)
        ));
        Ok(())
    }
}
