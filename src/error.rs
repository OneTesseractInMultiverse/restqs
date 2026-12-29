//! Error types for configuration, RQS parsing, and adapter translation.

use std::fmt::{self, Display, Formatter};

use crate::identifier::is_dotted_identifier;

/// Maximum UTF-8 byte length of an identifier exposed by error Display output.
const MAX_DIAGNOSTIC_IDENTIFIER_BYTES: usize = 128;

/// Result type used by RestQS.
pub type RqsResult<T> = Result<T, RqsError>;

/// RQS configuration, parser, and adapter errors.
///
/// Display text replaces malformed field and column identifiers, and identifiers
/// longer than 128 bytes, with `[redacted]`. Error fields and `Debug` output retain
/// the original data and should not be used for untrusted-input logging.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RqsError {
    /// The raw query exceeded the configured byte limit.
    QueryTooLarge {
        /// Maximum accepted byte length.
        max_bytes: usize,
    },
    /// The query contained more parameters than allowed.
    TooManyParameters {
        /// Maximum accepted parameter count.
        max_parameters: usize,
    },
    /// A percent-encoded parameter used invalid syntax.
    InvalidEncoding,
    /// A public field name is not valid.
    InvalidFieldName {
        /// Invalid field name.
        field: String,
    },
    /// A public field name is reserved for a query control.
    ReservedFieldName {
        /// Conflicting logical field name.
        field: String,
    },
    /// Catalog configuration registered the same public field more than once.
    DuplicateField {
        /// Public field name registered more than once.
        field: String,
    },
    /// A database column name is not valid.
    InvalidColumnName {
        /// Invalid column name.
        column: String,
    },
    /// A SQL adapter has no physical column mapping for a referenced logical field.
    MissingColumnMapping {
        /// Unmapped logical field name.
        field: String,
    },
    /// SQL adapter configuration registered the same logical field more than once.
    DuplicateColumnMapping {
        /// Logical field name registered more than once.
        field: String,
    },
    /// A query referenced a field absent from the catalog or denied for this use.
    UnknownField {
        /// Unknown public field name.
        field: String,
    },
    /// A filter used invalid operator syntax or an unsupported operator/value combination.
    ///
    /// Regex literals support equality only; other comparison operators are rejected.
    /// Lists support equality and inequality only; ordered comparisons are rejected.
    InvalidOperator,
    /// A filter value was missing.
    MissingValue {
        /// Field that needed a value.
        field: String,
    },
    /// A value failed catalog type casting.
    InvalidValue {
        /// Field that failed parsing.
        field: String,
        /// Expected value type.
        expected: &'static str,
    },
    /// A decoded filter or query-control value exceeded the configured byte limit.
    ValueTooLarge {
        /// Public field or query-control name that received the value.
        field: String,
        /// Maximum accepted byte length.
        max_bytes: usize,
    },
    /// A list contained too many items.
    TooManyListItems {
        /// Field that received the list.
        field: String,
        /// Maximum accepted item count.
        max_items: usize,
    },
    /// A decoded sort or projection control exceeded its optional term budget.
    TooManyTerms {
        /// Canonical control name, either `sort` or `fields`.
        parameter: &'static str,
        /// Maximum accepted number of terms, including repetitions.
        max_terms: usize,
    },
    /// Pagination syntax was invalid.
    InvalidPagination {
        /// Parameter name.
        parameter: &'static str,
    },
    /// Pagination value cannot be negative.
    NegativePagination {
        /// Parameter name.
        parameter: &'static str,
    },
    /// The requested limit exceeded the configured maximum.
    LimitTooLarge {
        /// Maximum accepted limit.
        max_limit: u64,
    },
    /// Regex filtering was requested for a field without regex permission.
    RegexDisabled {
        /// Field that received a regex value.
        field: String,
    },
    /// Regex suffix flags included an unknown letter or a duplicate.
    ///
    /// Only unique lowercase `i`, `m`, `s`, and `x` flags are recognized.
    /// The pattern and flags are not included in this error.
    InvalidRegexFlags,
    /// Text search is not part of the current RQS contract.
    TextSearchUnsupported,
    /// A query repeated a supported control parameter, including an empty value.
    DuplicateControl {
        /// Canonical control name: `sort`, `fields`, `limit`, or `skip`.
        parameter: &'static str,
    },
    /// A filter repeated the same field and operator.
    DuplicateFilter {
        /// Field used more than once.
        field: String,
        /// Repeated operator.
        operator: &'static str,
    },
    /// The requested first SQL bind position was zero; positions are one-based.
    InvalidBindPosition,
    /// SQL bind position arithmetic exceeded the platform's `usize` range.
    BindPositionOverflow,
    /// SQL translation cannot represent a filter with this adapter.
    AdapterUnsupported {
        /// Unsupported feature name.
        feature: &'static str,
    },
}

impl RqsError {
    /// Return a stable machine-readable error code.
    #[must_use]
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::QueryTooLarge { .. } => "query_too_large",
            Self::TooManyParameters { .. } => "too_many_parameters",
            Self::InvalidEncoding => "invalid_encoding",
            Self::InvalidFieldName { .. } => "invalid_field_name",
            Self::ReservedFieldName { .. } => "reserved_field_name",
            Self::DuplicateField { .. } => "duplicate_field",
            Self::InvalidColumnName { .. } => "invalid_column_name",
            Self::MissingColumnMapping { .. } => "missing_column_mapping",
            Self::DuplicateColumnMapping { .. } => "duplicate_column_mapping",
            Self::UnknownField { .. } => "unknown_field",
            Self::InvalidOperator => "invalid_operator",
            Self::MissingValue { .. } => "missing_value",
            Self::InvalidValue { .. } => "invalid_value",
            Self::ValueTooLarge { .. } => "value_too_large",
            Self::TooManyListItems { .. } => "too_many_list_items",
            Self::TooManyTerms { .. } => "too_many_terms",
            Self::InvalidPagination { .. } => "invalid_pagination",
            Self::NegativePagination { .. } => "negative_pagination",
            Self::LimitTooLarge { .. } => "limit_too_large",
            Self::RegexDisabled { .. } => "regex_disabled",
            Self::InvalidRegexFlags => "invalid_regex_flags",
            Self::TextSearchUnsupported => "text_search_unsupported",
            Self::DuplicateControl { .. } => "duplicate_control",
            Self::DuplicateFilter { .. } => "duplicate_filter",
            Self::InvalidBindPosition => "invalid_bind_position",
            Self::BindPositionOverflow => "bind_position_overflow",
            Self::AdapterUnsupported { .. } => "adapter_unsupported",
        }
    }
}

impl Display for RqsError {
    /// Format the failure class and bounded identifiers; error fields and Debug retain the
    /// original input.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueryTooLarge { max_bytes } => {
                write!(formatter, "query exceeds {max_bytes} bytes")
            }
            Self::TooManyParameters { max_parameters } => {
                write!(formatter, "query exceeds {max_parameters} parameters")
            }
            Self::InvalidEncoding => write!(formatter, "query uses invalid percent encoding"),
            Self::InvalidFieldName { field } => {
                write!(
                    formatter,
                    "field {} is invalid",
                    diagnostic_identifier(field)
                )
            }
            Self::InvalidColumnName { column } => write!(
                formatter,
                "column {} is invalid",
                diagnostic_identifier(column)
            ),
            Self::ReservedFieldName { field } => write!(
                formatter,
                "field {} is reserved for query controls",
                diagnostic_identifier(field)
            ),
            Self::DuplicateField { field } => write!(
                formatter,
                "field {} is already registered in the catalog",
                diagnostic_identifier(field)
            ),
            Self::UnknownField { field } => write!(
                formatter,
                "field {} is not allowed",
                diagnostic_identifier(field)
            ),
            Self::MissingColumnMapping { field } => write!(
                formatter,
                "field {} has no SQL column mapping",
                diagnostic_identifier(field)
            ),
            Self::DuplicateColumnMapping { field } => write!(
                formatter,
                "field {} has more than one SQL column mapping",
                diagnostic_identifier(field)
            ),
            Self::InvalidOperator => write!(formatter, "filter operator is invalid"),
            Self::MissingValue { field } => write!(
                formatter,
                "field {} needs a value",
                diagnostic_identifier(field)
            ),
            Self::InvalidValue { field, expected } => {
                write!(
                    formatter,
                    "field {} needs {expected}",
                    diagnostic_identifier(field)
                )
            }
            Self::ValueTooLarge { field, max_bytes } => {
                write!(
                    formatter,
                    "field {} exceeds {max_bytes} bytes",
                    diagnostic_identifier(field)
                )
            }
            Self::TooManyListItems { field, max_items } => {
                write!(
                    formatter,
                    "field {} exceeds {max_items} list items",
                    diagnostic_identifier(field)
                )
            }
            Self::TooManyTerms {
                parameter,
                max_terms,
            } => write!(
                formatter,
                "control {} exceeds the term limit of {max_terms}",
                diagnostic_identifier(parameter)
            ),
            Self::InvalidPagination { parameter } => {
                write!(formatter, "{parameter} pagination value is invalid")
            }
            Self::NegativePagination { parameter } => {
                write!(formatter, "{parameter} pagination value cannot be negative")
            }
            Self::LimitTooLarge { max_limit } => {
                write!(formatter, "limit exceeds {max_limit}")
            }
            Self::RegexDisabled { field } => {
                write!(
                    formatter,
                    "field {} does not allow regex filters",
                    diagnostic_identifier(field)
                )
            }
            Self::InvalidRegexFlags => {
                write!(
                    formatter,
                    "regex flags must be unique letters from i, m, s, x"
                )
            }
            Self::TextSearchUnsupported => write!(formatter, "text search is not supported"),
            Self::DuplicateControl { parameter } => write!(
                formatter,
                "query repeats control {}",
                diagnostic_identifier(parameter)
            ),
            Self::DuplicateFilter { field, operator } => {
                write!(
                    formatter,
                    "field {} repeats operator {operator}",
                    diagnostic_identifier(field)
                )
            }
            Self::InvalidBindPosition => {
                write!(formatter, "bind positions must start at one or greater")
            }
            Self::BindPositionOverflow => write!(
                formatter,
                "bind position exceeds the platform integer range"
            ),
            Self::AdapterUnsupported { feature } => {
                write!(formatter, "adapter does not support {feature}")
            }
        }
    }
}

impl std::error::Error for RqsError {}

/// Expose only short, syntactically valid identifiers in Display; redact other input without
/// changing error data.
fn diagnostic_identifier(value: &str) -> &str {
    if value.len() <= MAX_DIAGNOSTIC_IDENTIFIER_BYTES && is_dotted_identifier(value) {
        value
    } else {
        "[redacted]"
    }
}
