//! Error checks using explicit, single-assertion cases.

use restqs::RqsError;

#[test]
fn all_error_codes_are_stable() {
    let errors = [
        RqsError::QueryTooLarge { max_bytes: 1 },
        RqsError::TooManyParameters { max_parameters: 1 },
        RqsError::InvalidEncoding,
        RqsError::InvalidFieldName {
            field: "bad".to_owned(),
        },
        RqsError::ReservedFieldName {
            field: "limit".to_owned(),
        },
        RqsError::DuplicateField {
            field: "status".to_owned(),
        },
        RqsError::InvalidColumnName {
            column: "bad".to_owned(),
        },
        RqsError::MissingColumnMapping {
            field: "status".to_owned(),
        },
        RqsError::DuplicateColumnMapping {
            field: "status".to_owned(),
        },
        RqsError::UnknownField {
            field: "bad".to_owned(),
        },
        RqsError::InvalidOperator,
        RqsError::MissingValue {
            field: "age".to_owned(),
        },
        RqsError::InvalidValue {
            field: "age".to_owned(),
            expected: "integer",
        },
        RqsError::ValueTooLarge {
            field: "name".to_owned(),
            max_bytes: 1,
        },
        RqsError::TooManyListItems {
            field: "status".to_owned(),
            max_items: 1,
        },
        RqsError::TooManyTerms {
            parameter: "sort",
            max_terms: 2,
        },
        RqsError::InvalidPagination { parameter: "limit" },
        RqsError::NegativePagination { parameter: "skip" },
        RqsError::LimitTooLarge { max_limit: 1 },
        RqsError::RegexDisabled {
            field: "email".to_owned(),
        },
        RqsError::InvalidRegexFlags,
        RqsError::TextSearchUnsupported,
        RqsError::DuplicateControl { parameter: "sort" },
        RqsError::DuplicateFilter {
            field: "age".to_owned(),
            operator: ">",
        },
        RqsError::InvalidBindPosition,
        RqsError::BindPositionOverflow,
        RqsError::AdapterUnsupported { feature: "regex" },
    ];

    assert_eq!(
        errors.map(|error| error.error_code()),
        [
            "query_too_large",
            "too_many_parameters",
            "invalid_encoding",
            "invalid_field_name",
            "reserved_field_name",
            "duplicate_field",
            "invalid_column_name",
            "missing_column_mapping",
            "duplicate_column_mapping",
            "unknown_field",
            "invalid_operator",
            "missing_value",
            "invalid_value",
            "value_too_large",
            "too_many_list_items",
            "too_many_terms",
            "invalid_pagination",
            "negative_pagination",
            "limit_too_large",
            "regex_disabled",
            "invalid_regex_flags",
            "text_search_unsupported",
            "duplicate_control",
            "duplicate_filter",
            "invalid_bind_position",
            "bind_position_overflow",
            "adapter_unsupported"
        ]
    );
}
