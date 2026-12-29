//! Public predicate views expose each normalized operand without requiring a SQL adapter.

use restqs::{Field, FieldCatalog, PredicateRef, RqsQuery, RqsResult, RqsValue, ValueKind, parse};

/// Return an owned plan so each view borrows only from the filter, independent of the catalog.
fn query(input: &str) -> RqsResult<RqsQuery> {
    let catalog = FieldCatalog::new()
        .allow_integer("age")?
        .allow(Field::new("name", ValueKind::Text)?.allow_regex())?;
    parse(input, &catalog)
}

#[test]
fn presence_needs_no_operand() -> RqsResult<()> {
    let plan = query("age")?;
    assert_eq!(plan.filters()[0].predicate(), PredicateRef::Exists);
    Ok(())
}

#[test]
fn absence_needs_no_operand() -> RqsResult<()> {
    let plan = query("!age")?;
    assert_eq!(plan.filters()[0].predicate(), PredicateRef::NotExists);
    Ok(())
}

#[test]
fn equality_borrows_the_original_text_operand() -> RqsResult<()> {
    let plan = query("name=Ada")?;
    let filter = &plan.filters()[0];
    assert!(matches!(
        (filter.predicate(), filter.value()),
        (PredicateRef::Eq(actual), Some(original)) if std::ptr::eq(actual, original)
    ));
    Ok(())
}

#[test]
fn inequality_preserves_a_null_operand() -> RqsResult<()> {
    let plan = query("age!=null")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::Ne(&RqsValue::Null)
    );
    Ok(())
}

#[test]
fn greater_than_preserves_the_typed_value() -> RqsResult<()> {
    let plan = query("age>18")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::Gt(&RqsValue::Integer(18))
    );
    Ok(())
}

#[test]
fn greater_than_or_equal_preserves_the_typed_value() -> RqsResult<()> {
    let plan = query("age>=18")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::Gte(&RqsValue::Integer(18))
    );
    Ok(())
}

#[test]
fn less_than_preserves_the_typed_value() -> RqsResult<()> {
    let plan = query("age<18")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::Lt(&RqsValue::Integer(18))
    );
    Ok(())
}

#[test]
fn less_than_or_equal_preserves_the_typed_value() -> RqsResult<()> {
    let plan = query("age<=18")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::Lte(&RqsValue::Integer(18))
    );
    Ok(())
}

#[test]
fn membership_borrows_the_original_slice() -> RqsResult<()> {
    let plan = query("age=list(3,2,3)")?;
    let filter = &plan.filters()[0];
    assert!(matches!(
        (filter.predicate(), filter.value()),
        (PredicateRef::In(actual), Some(RqsValue::List(original)))
            if std::ptr::eq(actual, original.as_slice())
    ));
    Ok(())
}

#[test]
fn empty_membership_remains_a_list() -> RqsResult<()> {
    let plan = query("age=in()")?;
    assert_eq!(plan.filters()[0].predicate(), PredicateRef::In(&[]));
    Ok(())
}

#[test]
fn exclusion_preserves_item_order_and_duplicates() -> RqsResult<()> {
    let plan = query("age!=in(3,2,3)")?;
    assert_eq!(
        plan.filters()[0].predicate(),
        PredicateRef::NotIn(&[
            RqsValue::Integer(3),
            RqsValue::Integer(2),
            RqsValue::Integer(3)
        ])
    );
    Ok(())
}

#[test]
fn regex_borrows_the_original_literal() -> RqsResult<()> {
    let plan = query("name=/^A/i")?;
    let filter = &plan.filters()[0];
    assert!(matches!(
        (filter.predicate(), filter.regex_literal()),
        (PredicateRef::Regex(actual), Some(original)) if std::ptr::eq(actual, original)
    ));
    Ok(())
}
