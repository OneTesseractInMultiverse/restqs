//! Pure filter identity and duplicate-rejection policy.

use crate::{Filter, RqsError, RqsResult};

/// Borrow the decoded field name only during parsing and pair it with the normalized operator.
pub(super) type FilterKey<'q> = (&'q str, &'static str);

/// Identify a filter by logical field name and normalized operator, independently of its value.
pub(super) fn filter_key<'q>(name: &'q str, filter: &Filter) -> FilterKey<'q> {
    (name, filter.op().token())
}

/// Interpret the set insertion result, owning the name only for a duplicate diagnostic.
pub(super) fn validate_new_filter(key: FilterKey<'_>, fresh: bool) -> RqsResult<()> {
    if fresh {
        Ok(())
    } else {
        Err(RqsError::DuplicateFilter {
            field: key.0.to_owned(),
            operator: key.1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, RqsValue, ValueKind, filter::Comparison};

    #[test]
    fn filter_identity_ignores_its_value() -> RqsResult<()> {
        let field = Field::new("age", ValueKind::Integer)?.to_ref();
        let first = Filter::comparison(field.clone(), Comparison::Gte, RqsValue::Integer(18))?;
        let second = Filter::comparison(field, Comparison::Gte, RqsValue::Integer(21))?;

        assert_eq!(
            filter_key(first.field().public_name(), &first),
            filter_key(second.field().public_name(), &second)
        );
        Ok(())
    }

    #[test]
    fn duplicate_policy_reports_the_conflicting_identity() {
        let key = ("age", ">=");
        let mut seen = std::collections::BTreeSet::from([key]);

        assert_eq!(
            validate_new_filter(key, seen.insert(key)),
            Err(RqsError::DuplicateFilter {
                field: "age".to_owned(),
                operator: ">=",
            })
        );
    }

    #[test]
    fn duplicate_policy_accepts_a_different_operator() {
        let mut seen = std::collections::BTreeSet::from([("age", ">=")]);
        let key = ("age", "<");

        assert_eq!(validate_new_filter(key, seen.insert(key)), Ok(()));
    }
}
