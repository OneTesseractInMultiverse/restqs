//! Allowlisted logical fields and query capabilities.

use std::collections::BTreeMap;

use crate::{
    RqsError, RqsResult, control::validate_unreserved_name, identifier::is_dotted_identifier,
};

/// Value type expected by an allowlisted field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// UTF-8 text.
    Text,
    /// Signed 64-bit integer.
    Integer,
    /// Finite 64-bit floating point number.
    Float,
    /// Boolean value.
    Boolean,
    /// Calendar date in `YYYY-MM-DD` form.
    Date,
    /// Date-time text in the format described by [`crate::RqsValue::DateTime`].
    DateTime,
    /// UUID text.
    Uuid,
}

impl ValueKind {
    /// Return a human-readable type name.
    #[must_use]
    pub fn expected_name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::DateTime => "datetime",
            Self::Uuid => "uuid",
        }
    }
}

/// The role of a logical field in a request. Regex filtering also requires
/// [`Field::allow_regex`], independently of these permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldUse {
    /// Comparisons, membership, regex and existence predicates.
    Filter,
    /// Signed or unsigned terms in `sort`.
    Sort,
    /// Selection in `fields`.
    Project,
}

/// One authorized logical query field with a value kind and capabilities.
///
/// Build fields from trusted application configuration. A field authorizes a
/// logical name; it does not identify a database column or grant access to rows.
/// All three uses are permitted until restricted by [`Self::allow_only`].
/// Regex is disabled until [`Self::allow_regex`] is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Validated, case-sensitive logical identifier exposed by the query API.
    public_name: String,
    /// Catalog type used to validate scalar and list operands.
    value_kind: ValueKind,
    /// Catalog authorization for slash-form regex values; false unless explicitly enabled.
    regex_allowed: bool,
    /// Permit predicates on the field.
    filterable: bool,
    /// Permit ordering by the field.
    sortable: bool,
    /// Permit selecting the field.
    projectable: bool,
}

impl Field {
    /// Create one allowlisted logical field.
    ///
    /// Exact lowercase names `sort`, `fields`, `limit`, and `skip` return
    /// [`RqsError::ReservedFieldName`]. Use a distinct public alias instead.
    /// Names consist of dot-separated ASCII identifiers: each segment starts
    /// with a letter or underscore and continues with letters, digits, or underscores.
    ///
    /// # Errors
    ///
    /// Returns [`RqsError::InvalidFieldName`] for malformed or empty names, then
    /// [`RqsError::ReservedFieldName`] for a syntactically valid control name.
    pub fn new(public_name: impl Into<String>, value_kind: ValueKind) -> RqsResult<Self> {
        let public_name = public_name.into();
        validate_public_name(&public_name)?;
        Ok(Self {
            public_name,
            value_kind,
            regex_allowed: false,
            filterable: true,
            sortable: true,
            projectable: true,
        })
    }

    /// Replace the allowed uses of this field. An empty slice denies all uses.
    ///
    /// Repeated entries have no effect. Requests using a field in a denied role
    /// receive [`RqsError::UnknownField`], just like an unregistered name.
    /// This leaves the separate regex setting unchanged.
    #[must_use]
    pub fn allow_only(mut self, uses: &[FieldUse]) -> Self {
        self.filterable = uses.contains(&FieldUse::Filter);
        self.sortable = uses.contains(&FieldUse::Sort);
        self.projectable = uses.contains(&FieldUse::Project);
        self
    }

    /// Return whether this catalog field may be used in the specified role.
    #[must_use]
    pub fn allows(&self, usage: FieldUse) -> bool {
        match usage {
            FieldUse::Filter => self.filterable,
            FieldUse::Sort => self.sortable,
            FieldUse::Project => self.projectable,
        }
    }

    /// Permit regex values for this field.
    ///
    /// This authorizes parsing slash-form patterns without compiling them. A
    /// consuming adapter must separately opt in and implement the requested flags.
    /// Database execution cost and pattern syntax remain repository concerns.
    #[must_use]
    pub fn allow_regex(mut self) -> Self {
        self.regex_allowed = true;
        self
    }

    /// Return the public query field name.
    #[must_use]
    pub fn public_name(&self) -> &str {
        &self.public_name
    }

    /// Return the expected value type.
    #[must_use]
    pub fn value_kind(&self) -> ValueKind {
        self.value_kind
    }

    /// Return true when regex values are allowed.
    #[must_use]
    pub fn regex_allowed(&self) -> bool {
        self.regex_allowed
    }

    /// Snapshot the authorized metadata into an owned plan node, independent of the catalog
    /// lifetime.
    pub(crate) fn to_ref(&self) -> FieldRef {
        FieldRef {
            public_name: self.public_name.clone(),
            value_kind: self.value_kind,
            regex_allowed: self.regex_allowed,
        }
    }
}

/// Resolved field data stored in an RQS plan.
///
/// Owns a snapshot of the catalog name, value kind, and regex permission.
/// Consumers can inspect but cannot modify these resolved capabilities. Physical
/// storage identifiers are intentionally absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRef {
    /// Validated, case-sensitive logical identifier exposed by the query API.
    public_name: String,
    /// Catalog type used to validate scalar and list operands.
    value_kind: ValueKind,
    /// Catalog authorization for slash-form regex values; false unless explicitly enabled.
    regex_allowed: bool,
}

impl FieldRef {
    /// Return the public query field name.
    #[must_use]
    pub fn public_name(&self) -> &str {
        &self.public_name
    }

    /// Return the expected value type.
    #[must_use]
    pub fn value_kind(&self) -> ValueKind {
        self.value_kind
    }

    /// Return true when regex values are allowed.
    #[must_use]
    pub fn regex_allowed(&self) -> bool {
        self.regex_allowed
    }
}

/// Explicit allowlist for fields that can appear in RQS input.
///
/// Each public name can be registered only once. [`Self::allow`] and every
/// `allow_*` builder reject duplicates with [`RqsError::DuplicateField`], even
/// when the field definition is identical. Names are case-sensitive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldCatalog {
    /// Authorized logical fields keyed by their unique public names.
    fields: BTreeMap<String, Field>,
}

impl FieldCatalog {
    /// Create an empty catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a field and return the updated catalog.
    ///
    /// Returns [`RqsError::DuplicateField`] if the exact public name is already
    /// registered. Configure the field's type and capabilities before insertion.
    pub fn allow(mut self, field: Field) -> RqsResult<Self> {
        let name = field.public_name().to_owned();
        validate_new_field(&self.fields, &name)?;
        self.fields.insert(name, field);
        Ok(self)
    }

    /// Insert a text field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_text(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Text)
    }

    /// Insert an integer field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_integer(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Integer)
    }

    /// Insert a float field.
    ///
    /// Numeric values must parse to finite `f64` results. NaN, infinities, and
    /// overflow return [`RqsError::InvalidValue`] during parsing.
    pub fn allow_float(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Float)
    }

    /// Insert a boolean field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_boolean(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Boolean)
    }

    /// Insert a date field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_date(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Date)
    }

    /// Insert a date-time field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_datetime(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::DateTime)
    }

    /// Insert a UUID field.
    ///
    /// Uses [`Field::new`] name validation and [`Self::allow`] duplicate checks.
    /// Returns the updated catalog or the corresponding configuration error.
    pub fn allow_uuid(self, public_name: impl Into<String>) -> RqsResult<Self> {
        self.allow_kind(public_name, ValueKind::Uuid)
    }

    /// Return a field by public name.
    #[must_use]
    pub fn get(&self, public_name: &str) -> Option<&Field> {
        self.fields.get(public_name)
    }

    /// Return true when no fields are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Return the number of configured fields.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Validate a typed field definition, then register it without replacing an existing name.
    fn allow_kind(self, public_name: impl Into<String>, value_kind: ValueKind) -> RqsResult<Self> {
        let field = Field::new(public_name, value_kind)?;
        self.allow(field)
    }
}

/// Reject an exact duplicate logical name, including an identical field definition.
fn validate_new_field(fields: &BTreeMap<String, Field>, name: &str) -> RqsResult<()> {
    if fields.contains_key(name) {
        Err(RqsError::DuplicateField {
            field: name.to_owned(),
        })
    } else {
        Ok(())
    }
}

#[cfg(all(test, feature = "sqlx"))]
impl FieldRef {
    /// Construct field metadata directly for adapter invariant tests; unavailable in production
    /// builds.
    pub(crate) fn new_for_test(
        public_name: &str,
        value_kind: ValueKind,
        regex_allowed: bool,
    ) -> Self {
        Self {
            public_name: public_name.to_owned(),
            value_kind,
            regex_allowed,
        }
    }
}

/// Check identifier syntax before checking the reserved control namespace.
pub(crate) fn validate_public_name(name: &str) -> RqsResult<()> {
    validate_name_syntax(name)?;
    validate_unreserved_name(name)
}

/// Accept nonempty dotted ASCII identifiers; return `InvalidFieldName` otherwise.
fn validate_name_syntax(name: &str) -> RqsResult<()> {
    if is_dotted_identifier(name) {
        Ok(())
    } else {
        Err(RqsError::InvalidFieldName {
            field: name.to_owned(),
        })
    }
}
