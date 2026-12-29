//! Measure public parsing and PostgreSQL translation with reusable endpoint configuration.
use restqs::adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxColumnMap};
use restqs::{FieldCatalog, RqsError, RqsResult, parse};
use std::hint::black_box;
use std::time::Instant;

/// Number of batches printed per workload after warming up.
const SAMPLES: usize = 11;

/// Run one measured batch, consuming and dropping each result inside the timer.
fn batch<T, E>(iterations: u32, work: &mut impl FnMut() -> Result<T, E>) -> Result<f64, E> {
    let start = Instant::now();
    for _ in 0..iterations {
        drop(black_box(work()?));
    }
    Ok(start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations))
}

/// Warm up an operation and emit its individual batch timings as CSV.
fn measure<T, E>(
    case: &str,
    stage: &str,
    iterations: u32,
    mut work: impl FnMut() -> Result<T, E>,
) -> Result<(), E> {
    batch(128, &mut work)?;
    for sample in 0..SAMPLES {
        let ns = batch(iterations, &mut work)?;
        println!("{case},{stage},{sample},{ns:.2}");
    }
    Ok(())
}

/// Construct the fixed public catalog and its independently trusted PostgreSQL mapping.
fn configuration(extra_fields: usize) -> RqsResult<(FieldCatalog, SqlxAdapter)> {
    let mut catalog = FieldCatalog::new()
        .allow_integer("age")?
        .allow_text("status")?
        .allow_integer("id")?;
    let mut columns = SqlxColumnMap::new()
        .map("age", "users.age")?
        .map("status", "users.status")?
        .map("id", "users.id")?;
    for i in 0..extra_fields {
        let name = format!("f{i}");
        catalog = catalog.allow_integer(&name)?;
        columns = columns.map(&name, format!("users.{name}"))?;
    }
    Ok((catalog, SqlxAdapter::new(SqlDialect::Postgres, columns)))
}

/// Time parsing, translation of an existing plan, and the full path independently.
fn workload(
    name: &str,
    input: &str,
    iterations: u32,
    config: &(FieldCatalog, SqlxAdapter),
) -> RqsResult<()> {
    let (catalog, adapter) = config;
    let plan = parse(input, catalog)?;
    measure(name, "parse", iterations, || {
        parse(black_box(input), black_box(catalog))
    })?;
    measure(name, "build", iterations, || {
        black_box(adapter).build(black_box(&plan))
    })?;
    measure(name, "both", iterations, || {
        adapter.build(&parse(black_box(input), black_box(catalog))?)
    })
}

/// Build an integer membership query at the default list limit.
fn integer_list() -> String {
    let values = (0..100)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("age=in({values})")
}

/// Build wide filter, sort and projection queries using the same logical fields.
fn wide_queries() -> (String, String, String) {
    let filters = (0..64)
        .map(|i| format!("f{i}={i}"))
        .collect::<Vec<_>>()
        .join("&");
    let keys = (0..64)
        .map(|i| format!("f{i}"))
        .collect::<Vec<_>>()
        .join(",");
    (filters, format!("sort={keys}"), format!("fields={keys}"))
}

/// Compare scalar filters, equivalent plain and encoded requests, and integer membership.
fn common_requests() -> RqsResult<()> {
    let config = configuration(0)?;
    workload("scalar", "age=42", 30_000, &config)?;
    workload(
        "mixed",
        "age>=18&status=active&sort=-age&fields=id,status&limit=25",
        10_000,
        &config,
    )?;
    workload(
        "encoded",
        "age%3E%3D18&status=on+hold&sort=-age&fields=id,status&limit=25",
        10_000,
        &config,
    )?;
    workload("in100", &integer_list(), 2_000, &config)
}

/// Measure filters and each list-valued control against one shared 64-field extension.
fn wide_requests() -> RqsResult<()> {
    let config = configuration(64)?;
    let (filters, sort, fields) = wide_queries();
    workload("wide64", &filters, 600, &config)?;
    workload("sort64", &sort, 700, &config)?;
    workload("project64", &fields, 700, &config)
}

/// Authorize boolean and text membership with corresponding PostgreSQL columns.
fn list_configuration() -> RqsResult<(FieldCatalog, SqlxAdapter)> {
    let catalog = FieldCatalog::new()
        .allow_boolean("flag")?
        .allow_text("status")?;
    let columns = SqlxColumnMap::new()
        .map("flag", "users.flag")?
        .map("status", "users.status")?;
    Ok((catalog, SqlxAdapter::new(SqlDialect::Postgres, columns)))
}

/// Build valid mixed-case boolean and text lists plus a count violation within the byte limit.
fn list_queries() -> (String, String, String) {
    let flags = ["YES", "true", "oN", "0", "no"].repeat(20).join(",");
    let states = ["active", "pending"].repeat(50).join(",");
    let excess = ",".repeat(2_000);
    (
        format!("flag=in({flags})"),
        format!("status=in({states})"),
        format!("flag=in({excess})"),
    )
}

/// Require item-count rejection so an earlier error cannot make the measurement look faster.
fn reject_excess(input: &str, catalog: &FieldCatalog) -> Result<RqsError, &'static str> {
    match parse(input, catalog) {
        Err(error @ RqsError::TooManyListItems { .. }) => Ok(error),
        Err(error) => Err(error.error_code()),
        Ok(_) => Err("oversized list was accepted"),
    }
}

/// Measure typed lists and the parser-only path for rejected input.
fn list_requests() -> Result<(), Box<dyn std::error::Error>> {
    let config = list_configuration()?;
    let (flags, states, excess) = list_queries();
    workload("boolean100", &flags, 1_200, &config)?;
    workload("text100", &states, 500, &config)?;
    measure("excess", "parse", 1_000, || {
        reject_excess(black_box(&excess), black_box(&config.0))
    })?;
    Ok(())
}

/// Compare workloads with endpoint setup and input generation outside the timed loops.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("workload,stage,batch,ns_per_operation");
    common_requests()?;
    wide_requests()?;
    list_requests()
}
