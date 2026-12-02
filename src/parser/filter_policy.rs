//! Pure filter identity and duplicate-rejection policy.

use std::collections::BTreeSet;

use crate::{Filter, RqsError, RqsResult};

/// Duplicate identity composed of a logical field name and normalized operator token.
pub(super) type FilterKey = (String, &'static str);

/// Identify a filter by logical field name and normalized operator, independently of its value.
pub(super) fn filter_key(filter: &Filter) -> FilterKey {
    (filter.field().public_name().to_owned(), filter.op().token())
}

/// Reject a second predicate with the same normalized field/operator identity.
pub(super) fn validate_new_filter(key: &FilterKey, seen: &BTreeSet<FilterKey>) -> RqsResult<()> {
    if seen.contains(key) {
        Err(RqsError::DuplicateFilter {
            field: key.0.clone(),
            operator: key.1,
        })
    } else {
        Ok(())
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

        assert_eq!(filter_key(&first), filter_key(&second));
        Ok(())
    }

    #[test]
    fn duplicate_policy_reports_the_conflicting_identity() {
        let key = ("age".to_owned(), ">=");
        let seen = BTreeSet::from([key.clone()]);

        assert_eq!(
            validate_new_filter(&key, &seen),
            Err(RqsError::DuplicateFilter {
                field: "age".to_owned(),
                operator: ">=",
            })
        );
    }

    #[test]
    fn duplicate_policy_accepts_a_different_operator() {
        let seen = BTreeSet::from([("age".to_owned(), ">=")]);

        assert_eq!(validate_new_filter(&("age".to_owned(), "<"), &seen), Ok(()));
    }
}
