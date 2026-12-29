//! REST Query Syntax parser for REST API filtering plans.
//!
//! RestQS parses RQS query strings into typed plans. The core parser does not
//! emit SQL. Database and ORM translation lives in adapters, so application
//! code can keep parsing, authorization, and persistence concerns separate.
//!
//! A service starts with a [`FieldCatalog`]. The catalog authorizes logical query
//! fields and defines their value kinds and capabilities. The parser checks every
//! requested field against that catalog and returns [`RqsQuery`].
//! The exact public names `sort`, `fields`, `limit`, and `skip` are reserved for
//! query controls and rejected with [`RqsError::ReservedFieldName`].
//! Registering the same public field name twice returns [`RqsError::DuplicateField`],
//! including identical definitions. Configure each field before registering it.
//! [`Field::allow_only`] restricts filtering, ordering and selection independently.
//! Consumers can inspect each [`Filter::predicate`] as a borrowed [`PredicateRef`].
//!
//! # Basic Parsing
//!
//! ```
//! use restqs::{FieldCatalog, parse};
//!
//! let catalog = FieldCatalog::new()
//!     .allow_integer("age")?
//!     .allow_text("status")?;
//!
//! let query = parse("age>=18&status=in(active,pending)", &catalog)?;
//!
//! assert_eq!(query.filters().len(), 2);
//! # Ok::<(), restqs::RqsError>(())
//! ```
//!
//! # Safe Defaults
//!
//! RestQS treats query strings as untrusted input. User field names never
//! become database identifiers. SQL adapters resolve logical fields through
//! explicit trusted column mappings and bind typed [`RqsValue`] values.
//!
//! The default [`ParserLimits`] cap raw query length at 8 KiB, parameter count
//! at 128, decoded value length at 2 KiB, list item count at 100, and `limit=`
//! at 100. The value byte limit covers filter values and `sort`, `fields`,
//! `limit`, and `skip` controls, including wrappers, regex delimiters and flags,
//! and complete lists. Existence filters have no value to limit.
//! Each supported query control may appear only once, including empty values.
//! Repeated controls return [`RqsError::DuplicateControl`] after URL decoding.
//! To count terms independently of their byte size, set [`ParserConfig::with_max_sort_terms`]
//! and [`ParserConfig::with_max_projection_fields`]. These optional limits default to off.
//!
//! # Adapter Boundary
//!
//! The `sqlx` feature exposes SQLx-oriented fragment generation through
//! the [`adapters`] module. The adapter returns SQL fragments and bind values. The
//! host repository still owns the final SQL statement, connection, transaction,
//! and result mapping.
//!
//! Version 0.2 removes column arguments from [`Field::new`] and catalog builders.
//! SQL adapter construction now requires an explicit column map. Plans contain
//! no physical storage metadata and can also be consumed without a SQL adapter.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unwrap_used)]
#![deny(rustdoc::bare_urls)]
#![deny(rustdoc::broken_intra_doc_links)]

pub mod adapters;
mod catalog;
mod control;
mod error;
mod filter;
mod identifier;
mod limits;
mod pagination;
mod parameter;
mod parser;
mod projection;
mod query;
mod sort;
mod temporal;
mod value;

pub use catalog::{Field, FieldCatalog, FieldRef, FieldUse, ValueKind};
pub use error::{RqsError, RqsResult};
pub use filter::{Filter, FilterOp, PredicateRef, RegexLiteral};
pub use limits::ParserLimits;
pub use pagination::Pagination;
pub use parser::{Parser, ParserConfig, parse};
pub use projection::Projection;
pub use query::RqsQuery;
pub use sort::{SortDirection, SortTerm};
pub use value::RqsValue;

// Compile the published guide examples as part of both feature configurations.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_examples {}

#[cfg(doctest)]
#[doc = include_str!("../docs/api-guide.md")]
mod api_examples {}

#[cfg(all(doctest, feature = "sqlx"))]
#[doc = include_str!("../docs/integrations.md")]
mod integration_examples {}

#[cfg(doctest)]
#[doc = include_str!("../docs/testing-guide.md")]
mod testing_examples {}

#[cfg(all(doctest, feature = "sqlx"))]
#[doc = include_str!("../docs/security-model.md")]
mod security_examples {}

#[cfg(all(doctest, feature = "sqlx"))]
#[doc = include_str!("../docs/migration-0.2.md")]
mod migration_examples {}
