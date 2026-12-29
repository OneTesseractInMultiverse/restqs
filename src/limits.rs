//! Defensive parser limits.

use crate::{RqsError, RqsResult};

/// Defensive parser limits used by the default parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParserLimits {
    /// Maximum raw query byte length.
    pub max_query_bytes: usize,
    /// Maximum parameter count.
    pub max_parameters: usize,
    /// Maximum decoded UTF-8 value byte length for filters and query controls.
    ///
    /// Includes cast wrappers, regex delimiters and flags, and complete sort or
    /// projection lists. Existence filters have no value to limit.
    pub max_value_bytes: usize,
    /// Maximum membership item count. For `sort` and `fields` counts, see [`crate::ParserConfig`].
    pub max_list_items: usize,
    /// Maximum explicitly requested limit value.
    ///
    /// Does not supply a default row cap or constrain offsets. Repositories own
    /// result defaults, offset budgets, and database execution deadlines.
    pub max_limit: u64,
}

impl Default for ParserLimits {
    /// Set raw/value byte, parameter, list-item, and explicit-limit budgets; no default result
    /// cap is introduced.
    fn default() -> Self {
        Self {
            max_query_bytes: 8 * 1024,
            max_parameters: 128,
            max_value_bytes: 2 * 1024,
            max_list_items: 100,
            max_limit: 100,
        }
    }
}

/// Compare decoded UTF-8 byte length with the inclusive budget and report the affected
/// field/control.
pub(crate) fn validate_value_size(field: &str, value: &str, max_bytes: usize) -> RqsResult<()> {
    if value.len() > max_bytes {
        Err(RqsError::ValueTooLarge {
            field: field.to_owned(),
            max_bytes,
        })
    } else {
        Ok(())
    }
}

/// Count items in a nonempty comma-separated value, stopping at the first excess delimiter.
/// Callers decide what constitutes an empty value. The observed count is bounded by the input
/// length even when the configured maximum is `usize::MAX`.
pub(crate) fn bounded_item_count(value: &str, maximum: usize) -> Option<usize> {
    let commas = value
        .bytes()
        .filter(|&byte| byte == b',')
        .take(maximum)
        .count();
    (commas < maximum).then_some(commas + 1)
}
