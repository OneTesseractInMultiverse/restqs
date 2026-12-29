//! RQS parser orchestration.

mod filter_policy;
mod parameter_policy;

use std::collections::BTreeSet;

use self::{
    filter_policy::{FilterKey, filter_key, validate_new_filter},
    parameter_policy::{
        Parameter, classify_parameter, control_key, validate_control_size, validate_new_control,
    },
};
use crate::{
    FieldCatalog, FieldRef, FieldUse, Filter, ParserLimits, Projection, RqsError, RqsQuery,
    RqsResult, SortTerm,
    catalog::validate_public_name,
    filter::{Comparison, build_value_filter},
    limits::bounded_item_count,
    parameter::decode_parameters,
    sort::split_sort_token,
};

/// Parser configuration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParserConfig {
    /// Input budgets applied during decoding and typed-plan construction.
    limits: ParserLimits,
    /// Optional inclusive bound for requested ordering terms.
    max_sort_terms: Option<usize>,
    /// Optional inclusive bound for selected fields.
    max_projection_fields: Option<usize>,
}

impl ParserConfig {
    /// Create a config with custom limits.
    #[must_use]
    pub fn with_limits(limits: ParserLimits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    /// Bound the number of decoded sort terms. Repetitions count separately.
    /// Zero permits only an omitted or empty `sort` control.
    #[must_use]
    pub fn with_max_sort_terms(mut self, max: usize) -> Self {
        self.max_sort_terms = Some(max);
        self
    }

    /// Bound the number of requested projection fields, counting repetitions.
    /// Zero permits only an omitted or empty `fields` control.
    #[must_use]
    pub fn with_max_projection_fields(mut self, max: usize) -> Self {
        self.max_projection_fields = Some(max);
        self
    }

    /// Return the optional sort term budget. Byte limits always apply.
    #[must_use]
    pub fn max_sort_terms(&self) -> Option<usize> {
        self.max_sort_terms
    }

    /// Return the optional projection field budget. Byte limits always apply.
    #[must_use]
    pub fn max_projection_fields(&self) -> Option<usize> {
        self.max_projection_fields
    }

    /// Return parser limits.
    #[must_use]
    pub fn limits(&self) -> ParserLimits {
        self.limits
    }
}

/// Parse a raw URL query component with default input budgets.
///
/// Pass the text after `?`, without the leading delimiter or prior URL decoding.
/// Empty input returns an empty plan. The catalog must come from trusted application
/// configuration; it authorizes fields, not tenants or individual database rows.
///
/// # Errors
///
/// Returns [`RqsError`] for malformed encoding/syntax, unauthorized fields,
/// incompatible values/operators, duplicate predicates/controls, or exceeded
/// [`ParserLimits`]. See [`Parser::parse`] for decoding and validation order.
pub fn parse(query: &str, catalog: &FieldCatalog) -> RqsResult<RqsQuery> {
    Parser::new(catalog).parse(query)
}

/// RQS parser bound to one allowlist catalog.
///
/// The parser borrows trusted configuration and keeps no per-request state.
/// Returned plans own their field metadata and outlive the parser and catalog.
/// The parser performs no I/O and never executes a query.
pub struct Parser<'a> {
    /// Borrowed authorization catalog; resulting plans own their resolved field metadata.
    catalog: &'a FieldCatalog,
    /// Parser input-budget configuration, independent of repository execution budgets.
    config: ParserConfig,
}

impl<'a> Parser<'a> {
    /// Create a parser with default config.
    #[must_use]
    pub fn new(catalog: &'a FieldCatalog) -> Self {
        Self {
            catalog,
            config: ParserConfig::default(),
        }
    }

    /// Create a parser with explicit config.
    #[must_use]
    pub fn with_config(catalog: &'a FieldCatalog, config: ParserConfig) -> Self {
        Self { catalog, config }
    }

    /// Parse a raw URL query component into an owned database-neutral plan.
    ///
    /// Split on raw ampersands before decoding each component exactly once.
    /// Empty components are ignored, `+` decodes to a space, and percent escapes
    /// must form valid UTF-8. Encode a literal plus as `%2B`.
    /// Filters, sort terms, and projected fields preserve request order.
    ///
    /// Filter operators are recognized at the field boundary after decoding.
    /// Later comparison characters remain part of the value.
    /// Each of `sort`, `fields`, `limit`, and `skip` may appear only once after
    /// decoding, including empty values. Repeats return [`RqsError::DuplicateControl`]
    /// after the value-size check and before interpreting the repeated value.
    ///
    /// # Errors
    ///
    /// Raw size and parameter-count limits precede interpretation. Optional term
    /// limits follow control byte and duplicate checks, before field resolution.
    /// Field syntax is checked before catalog lookup. Typed filter validation precedes duplicate
    /// field/operator rejection. The first encountered error aborts the whole parse;
    /// no partial plan is returned. Omitted pagination remains unspecified and must
    /// be bounded by the executing application.
    pub fn parse(&self, query: &str) -> RqsResult<RqsQuery> {
        let parameters = decode_parameters(query, self.config.limits())?;
        let mut output = RqsQuery::new();
        let mut seen_filters = BTreeSet::new();
        let mut seen_controls = BTreeSet::new();
        for parameter in &parameters {
            self.apply_parameter(
                parameter,
                &mut output,
                &mut seen_filters,
                &mut seen_controls,
            )?;
        }
        Ok(output)
    }

    /// Classify one decoded component, validate control size and uniqueness, then dispatch its
    /// plan update. Record control ownership only after the update succeeds.
    fn apply_parameter<'q>(
        &self,
        parameter: &'q str,
        output: &mut RqsQuery,
        seen_filters: &mut BTreeSet<FilterKey<'q>>,
        seen_controls: &mut BTreeSet<&'static str>,
    ) -> RqsResult<()> {
        let parameter = classify_parameter(parameter)?;
        validate_control_size(parameter, self.config.limits().max_value_bytes)?;
        let key = control_key(parameter);
        validate_new_control(key, seen_controls)?;
        match parameter {
            Parameter::Sort(value) => self.apply_sort(value, output),
            Parameter::Projection(value) => self.apply_projection(value, output),
            Parameter::Limit(value) => self.apply_limit(value, output),
            Parameter::Offset(value) => self.apply_offset(value, output),
            Parameter::Filter(value) => self.apply_filter(value, output, seen_filters),
        }?;
        seen_controls.extend(key);
        Ok(())
    }

    /// Parse and validate a filter, reject an existing normalized identity, then append it in
    /// input order.
    fn apply_filter<'q>(
        &self,
        parameter: &'q str,
        output: &mut RqsQuery,
        seen_filters: &mut BTreeSet<FilterKey<'q>>,
    ) -> RqsResult<()> {
        let (name, filter) = self.parse_filter(parameter)?;
        let key = filter_key(name, &filter);
        let fresh = seen_filters.insert(key);
        validate_new_filter(key, fresh)?;
        output.push_filter(filter);
        Ok(())
    }

    /// Replace the ordering only after validating all requested terms.
    fn apply_sort(&self, value: &str, output: &mut RqsQuery) -> RqsResult<()> {
        let terms = parse_terms("sort", value, self.config.max_sort_terms(), |item| {
            self.parse_sort_term(item)
        })?;
        output.set_sort(terms);
        Ok(())
    }

    /// Resolve one signed sort token against the catalog and construct its logical sort node.
    fn parse_sort_term(&self, item: &str) -> RqsResult<SortTerm> {
        let (field_name, direction) = split_sort_token(item);
        let field = self.resolve_field(field_name, FieldUse::Sort)?;
        Ok(SortTerm::new(field, direction))
    }

    /// Assign the projection only after validating every requested field.
    fn apply_projection(&self, value: &str, output: &mut RqsQuery) -> RqsResult<()> {
        let fields = parse_terms(
            "fields",
            value,
            self.config.max_projection_fields(),
            |name| self.resolve_field(name, FieldUse::Project),
        )?;
        output.set_projection(Projection::new(fields));
        Ok(())
    }

    /// Parse an unsigned limit, enforce the configured maximum, and store the explicit value.
    fn apply_limit(&self, value: &str, output: &mut RqsQuery) -> RqsResult<()> {
        let limit = parse_limit(value, self.config.limits().max_limit)?;
        output.pagination_mut().set_limit(limit);
        Ok(())
    }

    /// Parse and store an unsigned offset without imposing an application execution budget.
    fn apply_offset(&self, value: &str, output: &mut RqsQuery) -> RqsResult<()> {
        let offset = parse_pagination_value("skip", value)?;
        output.pagination_mut().set_offset(offset);
        Ok(())
    }

    /// Return the decoded name for duplicate tracking alongside the independently owned node.
    fn parse_filter<'q>(&self, parameter: &'q str) -> RqsResult<(&'q str, Filter)> {
        let (field_name, expression) = split_filter(parameter)?;
        let field = self.resolve_field(field_name, FieldUse::Filter)?;
        let parsed = match expression {
            Expression::Presence(present) => Ok(Filter::presence(field, present)),
            Expression::Comparison(op, value) => {
                build_value_filter(field, op, value, self.config.limits())
            }
        }?;
        Ok((field_name, parsed))
    }

    /// Check syntax before lookup. Absent and disallowed fields share a single diagnostic.
    fn resolve_field(&self, field_name: &str, usage: FieldUse) -> RqsResult<FieldRef> {
        validate_public_name(field_name)?;
        self.catalog
            .get(field_name)
            .filter(|field| field.allows(usage))
            .map(crate::Field::to_ref)
            .ok_or_else(|| RqsError::UnknownField {
                field: field_name.to_owned(),
            })
    }
}

/// Interpret a decoded control independently of plan mutation. A completely empty
/// control has no terms. Count repeated terms before resolving any field.
fn parse_terms<T>(
    parameter: &'static str,
    value: &str,
    maximum: Option<usize>,
    resolve: impl Fn(&str) -> RqsResult<T>,
) -> RqsResult<Vec<T>> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let max_terms = maximum.unwrap_or(usize::MAX);
    let count = bounded_item_count(value, max_terms).ok_or(RqsError::TooManyTerms {
        parameter,
        max_terms,
    })?;
    // Split always yields the first item, even for a leading comma. Reject an
    // invalid first name before reserving space for the remainder of the input.
    let mut items = value.split(',');
    let first = resolve(items.next().unwrap_or_default())?;
    let mut terms = Vec::with_capacity(count);
    terms.push(first);
    for term in items {
        terms.push(resolve(term)?);
    }
    Ok(terms)
}

/// Syntax identified before catalog authorization and value parsing.
enum Expression<'a> {
    /// Bare or negated field name.
    Presence(bool),
    /// Field-boundary operator and the complete remaining value.
    Comparison(Comparison, &'a str),
}

/// Split at the first comparison character and consume the longest supported operator there;
/// preserve later operator characters as value data.
fn split_filter(parameter: &str) -> RqsResult<(&str, Expression<'_>)> {
    if let Some(field) = parameter.strip_prefix('!') {
        return Ok((field, Expression::Presence(false)));
    }

    let Some(boundary) = parameter.find(['!', '>', '<', '=']) else {
        return Ok((parameter, Expression::Presence(true)));
    };
    let (field, expression) = parameter.split_at(boundary);
    if field.is_empty() {
        return Err(RqsError::InvalidOperator);
    }

    for (token, op) in [
        (">=", Comparison::Gte),
        ("<=", Comparison::Lte),
        ("!=", Comparison::Ne),
        (">", Comparison::Gt),
        ("<", Comparison::Lt),
        ("=", Comparison::Eq),
    ] {
        if let Some(value) = expression.strip_prefix(token) {
            return Ok((field, Expression::Comparison(op, value)));
        }
    }

    Err(RqsError::InvalidOperator)
}

/// Validate an explicit limit against both the pagination grammar and the endpoint cap.
fn parse_limit(value: &str, max_limit: u64) -> RqsResult<u64> {
    let limit = parse_pagination_value("limit", value)?;
    if limit > max_limit {
        return Err(RqsError::LimitTooLarge { max_limit });
    }
    Ok(limit)
}

/// Parse an unsigned decimal control, treating empty input as zero and distinguishing negative
/// values from malformed numbers.
fn parse_pagination_value(parameter: &'static str, value: &str) -> RqsResult<u64> {
    if value.is_empty() {
        return Ok(0);
    }
    if value.starts_with('-') {
        return Err(RqsError::NegativePagination { parameter });
    }
    value
        .parse::<u64>()
        .map_err(|_| RqsError::InvalidPagination { parameter })
}
