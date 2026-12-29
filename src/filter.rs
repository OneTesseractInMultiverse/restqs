//! Filter expression types and parsing helpers.

use crate::{
    FieldRef, ParserLimits, RqsError, RqsResult, RqsValue, limits::validate_value_size,
    value::parse_value,
};

/// Supported filter operators.
///
/// List operands support equality and inequality only, parsed as [`Self::In`]
/// and [`Self::NotIn`]. Ordered comparisons with lists are rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilterOp {
    /// Equals.
    Eq,
    /// Not equals.
    Ne,
    /// Greater than.
    Gt,
    /// Greater than or equal.
    Gte,
    /// Less than.
    Lt,
    /// Less than or equal.
    Lte,
    /// Field is not null.
    Exists,
    /// Field is null.
    NotExists,
    /// Field is in list.
    In,
    /// Field is not in list.
    NotIn,
    /// Regex match, parsed only from equality with a regex literal.
    Regex,
}

impl FilterOp {
    /// Return the RQS operator token.
    #[must_use]
    pub fn token(self) -> &'static str {
        match self {
            Self::Eq => "=",
            Self::Ne => "!=",
            Self::Gt => ">",
            Self::Gte => ">=",
            Self::Lt => "<",
            Self::Lte => "<=",
            Self::Exists => "exists",
            Self::NotExists => "not_exists",
            Self::In => "in",
            Self::NotIn => "not_in",
            Self::Regex => "regex",
        }
    }
}

/// Regex literal parsed from slash form.
///
/// Suffix flags are unique lowercase letters from `i`, `m`, `s`, and `x`.
/// Adapters must translate each requested flag or explicitly reject it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexLiteral {
    /// Uncompiled database regex pattern, excluding slash delimiters.
    pattern: String,
    /// Validated unique lowercase suffix flags in request order.
    flags: String,
}

impl RegexLiteral {
    /// Return the raw pattern without slash delimiters.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Return validated regex flags in input order, without duplicates.
    #[must_use]
    pub fn flags(&self) -> &str {
        &self.flags
    }

    /// Construct a literal directly for adapter rejection tests, bypassing parser flag
    /// validation.
    #[cfg(all(test, feature = "sqlx"))]
    pub(crate) fn new_for_test(pattern: &str, flags: &str) -> Self {
        Self {
            pattern: pattern.to_owned(),
            flags: flags.to_owned(),
        }
    }
}

/// Comparison operators that can occur at a field boundary in the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    /// Equal to a scalar or a member of a list.
    Eq,
    /// Unequal to a scalar or outside a list.
    Ne,
    /// Greater than a scalar.
    Gt,
    /// Greater than or equal to a scalar.
    Gte,
    /// Less than a scalar.
    Lt,
    /// Less than or equal to a scalar.
    Lte,
}

/// A normalized operation and its operands borrowed from an authorized [`Filter`].
///
/// [`Filter::predicate`] returns a view into the owned plan without allocating.
/// Scalar comparisons can contain [`RqsValue::Null`]. List comparisons always
/// produce [`Self::In`] or [`Self::NotIn`], including empty lists. A regex
/// literal preserves the requested flags and remains uncompiled.
///
/// Consumers should reject unsupported operations, including future variants.
/// Constructing a view directly does not authorize an operation or change a plan.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum PredicateRef<'a> {
    /// Require a present field, with no operand.
    Exists,
    /// Require an absent field, with no operand.
    NotExists,
    /// Compare for equality with a single value.
    Eq(&'a RqsValue),
    /// Compare for inequality with a single value.
    Ne(&'a RqsValue),
    /// Require a value above the operand.
    Gt(&'a RqsValue),
    /// Require a value at or above the operand.
    Gte(&'a RqsValue),
    /// Require a value below the operand.
    Lt(&'a RqsValue),
    /// Require a value at or below the operand.
    Lte(&'a RqsValue),
    /// Require membership in the given slice, preserving request order and duplicates.
    In(&'a [RqsValue]),
    /// Exclude values in the given slice, preserving request order and duplicates.
    NotIn(&'a [RqsValue]),
    /// Match a pattern using all its requested flags.
    Regex(&'a RegexLiteral),
}

/// Each predicate owns precisely the operands needed for its kind.
#[derive(Debug, Clone, PartialEq)]
enum Predicate {
    /// Require a present field.
    Exists,
    /// Require an absent field.
    NotExists,
    /// Typed comparison; only equality and inequality accept a list.
    Compare(Comparison, RqsValue),
    /// Match the field against an authorized literal.
    Regex(RegexLiteral),
}

/// One authorized predicate in an RQS plan.
///
/// [`Self::predicate`] exposes the operation and its typed operand together.
/// Scalar and membership predicates have a [`Self::value`]. Regex predicates
/// have a [`Self::regex_literal`]. Existence predicates have no operand.
/// Parser construction enforces these shapes before an adapter receives the node.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    /// Owned logical field metadata resolved from the catalog.
    field: FieldRef,
    /// Authorized operation and its associated operand.
    predicate: Predicate,
}

impl Filter {
    /// Construct an existence predicate with no value.
    pub(crate) fn presence(field: FieldRef, present: bool) -> Self {
        let predicate = if present {
            Predicate::Exists
        } else {
            Predicate::NotExists
        };
        Self { field, predicate }
    }

    /// Pair a comparison with its operand, rejecting ordered list comparisons.
    pub(crate) fn comparison(field: FieldRef, op: Comparison, value: RqsValue) -> RqsResult<Self> {
        if matches!(value, RqsValue::List(_)) && !matches!(op, Comparison::Eq | Comparison::Ne) {
            return Err(RqsError::InvalidOperator);
        }
        Ok(Self {
            field,
            predicate: Predicate::Compare(op, value),
        })
    }

    /// Pair an authorized field with its regex literal.
    pub(crate) fn regex(field: FieldRef, regex: RegexLiteral) -> Self {
        Self {
            field,
            predicate: Predicate::Regex(regex),
        }
    }

    /// Borrow the normalized operator and its typed operands together.
    ///
    /// The view borrows this filter, so a consumer can inspect the plan after
    /// the query string and catalog have gone out of scope.
    ///
    /// ```
    /// use restqs::{FieldCatalog, PredicateRef, RqsValue, parse};
    ///
    /// let plan = parse("age>=18", &FieldCatalog::new().allow_integer("age")?)?;
    /// let minimum = match plan.filters()[0].predicate() {
    ///     PredicateRef::Gte(RqsValue::Integer(value)) => Some(*value),
    ///     _ => None,
    /// };
    /// assert_eq!(minimum, Some(18));
    /// # Ok::<(), restqs::RqsError>(())
    /// ```
    #[must_use]
    pub fn predicate(&self) -> PredicateRef<'_> {
        match &self.predicate {
            Predicate::Exists => PredicateRef::Exists,
            Predicate::NotExists => PredicateRef::NotExists,
            Predicate::Regex(literal) => PredicateRef::Regex(literal),
            Predicate::Compare(Comparison::Eq, RqsValue::List(items)) => PredicateRef::In(items),
            Predicate::Compare(Comparison::Ne, RqsValue::List(items)) => PredicateRef::NotIn(items),
            Predicate::Compare(Comparison::Eq, value) => PredicateRef::Eq(value),
            Predicate::Compare(Comparison::Ne, value) => PredicateRef::Ne(value),
            Predicate::Compare(Comparison::Gt, value) => PredicateRef::Gt(value),
            Predicate::Compare(Comparison::Gte, value) => PredicateRef::Gte(value),
            Predicate::Compare(Comparison::Lt, value) => PredicateRef::Lt(value),
            Predicate::Compare(Comparison::Lte, value) => PredicateRef::Lte(value),
        }
    }

    /// Return the field.
    #[must_use]
    pub fn field(&self) -> &FieldRef {
        &self.field
    }

    /// Return the operator.
    #[must_use]
    pub fn op(&self) -> FilterOp {
        match self.predicate() {
            PredicateRef::Exists => FilterOp::Exists,
            PredicateRef::NotExists => FilterOp::NotExists,
            PredicateRef::Regex(_) => FilterOp::Regex,
            PredicateRef::In(_) => FilterOp::In,
            PredicateRef::NotIn(_) => FilterOp::NotIn,
            PredicateRef::Eq(_) => FilterOp::Eq,
            PredicateRef::Ne(_) => FilterOp::Ne,
            PredicateRef::Gt(_) => FilterOp::Gt,
            PredicateRef::Gte(_) => FilterOp::Gte,
            PredicateRef::Lt(_) => FilterOp::Lt,
            PredicateRef::Lte(_) => FilterOp::Lte,
        }
    }

    /// Return the scalar/list operand, or None for existence and regex predicates.
    #[must_use]
    pub fn value(&self) -> Option<&RqsValue> {
        match &self.predicate {
            Predicate::Compare(_, value) => Some(value),
            _ => None,
        }
    }

    /// Return the parsed literal only for a Regex predicate; no regex engine has compiled it.
    #[must_use]
    pub fn regex_literal(&self) -> Option<&RegexLiteral> {
        match &self.predicate {
            Predicate::Regex(regex) => Some(regex),
            _ => None,
        }
    }
}

/// Parse an RQS value into a filter.
pub(crate) fn build_value_filter(
    field: FieldRef,
    op: Comparison,
    raw_value: &str,
    limits: ParserLimits,
) -> RqsResult<Filter> {
    validate_value_size(field.public_name(), raw_value, limits.max_value_bytes)?;
    if raw_value.is_empty() {
        return Err(RqsError::MissingValue {
            field: field.public_name().to_owned(),
        });
    }

    if let Some(regex) = parse_regex_literal(raw_value) {
        validate_regex_operator(op)?;
        if !field.regex_allowed() {
            return Err(RqsError::RegexDisabled {
                field: field.public_name().to_owned(),
            });
        }
        validate_regex_flags(regex.flags())?;
        return Ok(Filter::regex(field, regex));
    }

    let value = parse_value(field.public_name(), raw_value, field.value_kind(), limits)?;
    Filter::comparison(field, op, value)
}

/// Accept equality only; regex inequality and ordered comparisons have no core semantics.
fn validate_regex_operator(op: Comparison) -> RqsResult<()> {
    if op == Comparison::Eq {
        Ok(())
    } else {
        Err(RqsError::InvalidOperator)
    }
}

/// Reject unknown or repeated suffix flags; permit each of lowercase `i`, `m`, `s`, `x` once.
fn validate_regex_flags(flags: &str) -> RqsResult<()> {
    let mut seen = 0_u8;
    for flag in flags.bytes() {
        let bit = match flag {
            b'i' => 1,
            b'm' => 2,
            b's' => 4,
            b'x' => 8,
            _ => return Err(RqsError::InvalidRegexFlags),
        };
        if seen & bit != 0 {
            return Err(RqsError::InvalidRegexFlags);
        }
        seen |= bit;
    }
    Ok(())
}

/// Split a leading slash literal at its last slash; return None when no closing delimiter exists.
/// Pattern syntax and flags are validated elsewhere.
fn parse_regex_literal(raw: &str) -> Option<RegexLiteral> {
    if !raw.starts_with('/') {
        return None;
    }

    let offset = raw[1..].rfind('/')?;
    let end = offset + 1;

    let pattern = raw[1..end].to_owned();
    let flags = raw[end + 1..].to_owned();
    Some(RegexLiteral { pattern, flags })
}
