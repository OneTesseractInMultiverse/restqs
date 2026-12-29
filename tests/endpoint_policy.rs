//! Endpoint field permissions and independent ordering and projection budgets.

use restqs::{
    Field, FieldCatalog,
    FieldUse::{Filter, Project, Sort},
    Parser, ParserConfig, ParserLimits, RqsError, RqsQuery, RqsResult, ValueKind, parse,
};

/// Parse against an endpoint with separate filter, sort and response fields.
fn endpoint(raw: &str) -> RqsResult<RqsQuery> {
    let catalog = FieldCatalog::new()
        .allow(Field::new("status", ValueKind::Text)?.allow_only(&[Filter]))?
        .allow(Field::new("age", ValueKind::Integer)?.allow_only(&[Sort]))?
        .allow(
            Field::new("name", ValueKind::Text)?
                .allow_only(&[Project])
                .allow_regex(),
        )?
        .allow(Field::new("id", ValueKind::Integer)?.allow_only(&[Sort, Project]))?;
    parse(raw, &catalog)
}

/// Denied operations must expose the same public error as an absent field.
fn unknown(field: &str) -> RqsResult<RqsQuery> {
    Err(RqsError::UnknownField {
        field: field.to_owned(),
    })
}

#[test]
fn field_defaults_preserve_all_uses() -> RqsResult<()> {
    let field = Field::new("id", ValueKind::Integer)?;
    assert_eq!(
        [Filter, Sort, Project].map(|usage| field.allows(usage)),
        [true; 3]
    );
    Ok(())
}

#[test]
fn allow_only_replaces_the_previous_set_and_ignores_repetitions() -> RqsResult<()> {
    let field = Field::new("id", ValueKind::Integer)?
        .allow_only(&[Filter])
        .allow_only(&[Sort, Sort, Project]);
    assert_eq!(
        [Filter, Sort, Project].map(|usage| field.allows(usage)),
        [false, true, true]
    );
    Ok(())
}

#[test]
fn empty_permissions_deny_every_use() -> RqsResult<()> {
    let field = Field::new("id", ValueKind::Integer)?.allow_only(&[]);
    assert_eq!(
        [Filter, Sort, Project].map(|usage| field.allows(usage)),
        [false; 3]
    );
    Ok(())
}

#[test]
fn mixed_request_can_use_each_field_in_its_permitted_roles() {
    assert!(endpoint("status=active&sort=-age,id&fields=id,name").is_ok());
}

#[test]
fn denied_comparison_precedes_value_conversion() {
    assert_eq!(endpoint("age=invalid"), unknown("age"));
}

#[test]
fn existence_requires_filter_permission() {
    assert_eq!(endpoint("!id"), unknown("id"));
}

#[test]
fn signed_sort_terms_require_sort_permission_after_decoding() {
    assert_eq!(endpoint("sort=id,%2Bstatus"), unknown("status"));
}

#[test]
fn projection_requires_permission_on_every_field() {
    assert_eq!(endpoint("fields=name,status"), unknown("status"));
}

#[test]
fn regex_opt_in_cannot_authorize_filtering() {
    assert_eq!(endpoint("name=/Ada/"), unknown("name"));
}

#[test]
fn filter_permission_cannot_authorize_regex() {
    assert_eq!(
        endpoint("status=/open/"),
        Err(RqsError::RegexDisabled {
            field: "status".into()
        })
    );
}

#[test]
fn filter_permission_preserves_an_existing_regex_opt_in() -> RqsResult<()> {
    let field = Field::new("name", ValueKind::Text)?
        .allow_regex()
        .allow_only(&[Filter]);
    let catalog = FieldCatalog::new().allow(field)?;
    assert!(parse("name=/Ada/", &catalog).is_ok());
    Ok(())
}

/// Parse with an unrestricted one-letter field so byte and term limits can be tested separately.
fn controls(raw: &str, config: ParserConfig) -> RqsResult<RqsQuery> {
    let catalog = FieldCatalog::new().allow_integer("a")?;
    Parser::with_config(&catalog, config).parse(raw)
}

/// Construct the expected control-specific count error.
fn too_many(parameter: &'static str, max_terms: usize) -> RqsResult<RqsQuery> {
    Err(RqsError::TooManyTerms {
        parameter,
        max_terms,
    })
}

#[test]
fn default_sort_width_is_unrestricted() {
    assert_eq!(ParserConfig::default().max_sort_terms(), None);
}

#[test]
fn custom_input_limits_leave_projection_width_unrestricted() {
    let config = ParserConfig::with_limits(ParserLimits::default());
    assert_eq!(config.max_projection_fields(), None);
}

#[test]
fn setting_projection_width_preserves_sort_width() {
    let config = ParserConfig::default()
        .with_max_sort_terms(2)
        .with_max_projection_fields(0);
    assert_eq!(config.max_sort_terms(), Some(2));
}

#[test]
fn setting_sort_width_preserves_projection_width() {
    let config = ParserConfig::default()
        .with_max_projection_fields(3)
        .with_max_sort_terms(1);
    assert_eq!(config.max_projection_fields(), Some(3));
}

#[test]
fn default_widths_accept_repetition_up_to_the_decoded_byte_budget() {
    let terms = vec!["a"; 1024].join(",");
    let raw = format!("sort={terms}&fields={terms}");
    assert!(controls(&raw, ParserConfig::default()).is_ok());
}

#[test]
fn empty_controls_fit_zero_widths() {
    let config = ParserConfig::default()
        .with_max_sort_terms(0)
        .with_max_projection_fields(0);
    assert_eq!(controls("sort=&fields=", config), Ok(RqsQuery::new()));
}

#[test]
fn zero_sort_width_rejects_one_term() {
    let config = ParserConfig::default().with_max_sort_terms(0);
    assert_eq!(controls("sort=a", config), too_many("sort", 0));
}

#[test]
fn zero_projection_width_rejects_one_field() {
    let config = ParserConfig::default().with_max_projection_fields(0);
    assert_eq!(controls("fields=a", config), too_many("fields", 0));
}

#[test]
fn exact_sort_width_preserves_repeated_terms() -> RqsResult<()> {
    let config = ParserConfig::default()
        .with_max_sort_terms(2)
        .with_max_projection_fields(1);
    let query = controls("sort=-a%2Ca&fields=a", config)?;
    assert_eq!(query.sort().len(), 2);
    Ok(())
}

#[test]
fn exact_projection_width_preserves_repeated_fields() -> RqsResult<()> {
    let config = ParserConfig::default()
        .with_max_projection_fields(2)
        .with_max_sort_terms(1);
    let query = controls("sort=a&fields=a%2Ca", config)?;
    assert_eq!(query.projection().fields().len(), 2);
    Ok(())
}

#[test]
fn maximum_widths_do_not_overflow_or_preallocate_the_limit() {
    let config = ParserConfig::default()
        .with_max_sort_terms(usize::MAX)
        .with_max_projection_fields(usize::MAX);
    assert!(controls("sort=a,a&fields=a,a", config).is_ok());
}

#[test]
fn decoded_sort_width_precedes_field_lookup() {
    let config = ParserConfig::default().with_max_sort_terms(1);
    assert_eq!(controls("sort=missing%2Ca", config), too_many("sort", 1));
}

#[test]
fn decoded_projection_width_precedes_field_lookup() {
    let config = ParserConfig::default().with_max_projection_fields(1);
    assert_eq!(
        controls("fields=missing%2Ca", config),
        too_many("fields", 1)
    );
}

#[test]
fn missing_first_field_precedes_a_long_run_of_invalid_items() {
    let raw = format!("fields=missing{}", ",".repeat(2_041));
    assert_eq!(controls(&raw, ParserConfig::default()), unknown("missing"));
}

#[test]
fn empty_final_term_is_still_invalid_within_budget() {
    let config = ParserConfig::default().with_max_sort_terms(2);
    assert_eq!(
        controls("sort=a,", config),
        Err(RqsError::InvalidFieldName {
            field: String::new()
        })
    );
}

#[test]
fn duplicate_control_precedes_term_count() {
    let config = ParserConfig::default().with_max_projection_fields(1);
    assert_eq!(
        controls("fields=&%66ields=a,a", config),
        Err(RqsError::DuplicateControl {
            parameter: "fields"
        })
    );
}

#[test]
fn decoded_byte_limit_precedes_duplicate_and_term_count() {
    let limits = ParserLimits {
        max_value_bytes: 2,
        ..ParserLimits::default()
    };
    let config = ParserConfig::with_limits(limits).with_max_sort_terms(1);
    assert_eq!(
        controls("sort=&sort=a%2Ca", config),
        Err(RqsError::ValueTooLarge {
            field: "sort".into(),
            max_bytes: 2
        })
    );
}
