//! Measure public parsing and PostgreSQL translation with reusable endpoint configuration.
use restqs::adapters::sqlx::{SqlDialect, SqlxAdapter, SqlxColumnMap};
use restqs::{FieldCatalog, RqsResult, parse};
use std::hint::black_box;
use std::time::Instant;

/// Number of batches printed per workload after warming up.
const SAMPLES: usize = 11;

/// Run one measured batch, consuming and dropping each result inside the timer.
fn batch<T>(iterations: u32, work: &mut impl FnMut() -> RqsResult<T>) -> RqsResult<f64> {
    let start = Instant::now();
    for _ in 0..iterations {
        drop(black_box(work()?));
    }
    Ok(start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations))
}

/// Warm up an operation and emit its individual batch timings as CSV.
fn measure<T>(
    case: &str,
    stage: &str,
    iterations: u32,
    mut work: impl FnMut() -> RqsResult<T>,
) -> RqsResult<()> {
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

/// Compare workloads with endpoint setup and input generation outside the timed loops.
fn main() -> RqsResult<()> {
    let config = configuration(0)?;
    let numbers = (0..100)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let wide = (0..64)
        .map(|i| format!("f{i}={i}"))
        .collect::<Vec<_>>()
        .join("&");
    println!("workload,stage,batch,ns_per_operation");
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
    workload("in100", &format!("age=in({numbers})"), 2_000, &config)?;
    workload("wide64", &wide, 600, &configuration(64)?)
}
