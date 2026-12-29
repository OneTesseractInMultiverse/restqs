# PostgreSQL and MySQL execution tests

This unpublished fixture tests SQLx repositories against PostgreSQL 18.7 and MySQL 26.10.0. CI pins their Docker image
digests. The PostgreSQL normal-query path uses the same `examples/support/users.rs` builder documented in the integration
guide. Both PostgreSQL and MySQL reject regex through `list_users`. Each service has a separate `regex_users`
entry point with regex enabled for `name` in the catalog and explicitly enabled in the adapter.

Each test uses a single-connection pool and a temporary `users` table. Closing the pool after the query or a seed
failure drops the table. [Rejection tests](../../docs/testing-guide.md#database-rejection-checks) check the exact
error with one assertion. Missing URLs, connection failures and seed errors fail the test.

Use a disposable test database with permission to create temporary tables. For example:

```sh
docker run -d --name restqs-pg-tests -p 127.0.0.1:55432:5432 \
  -e POSTGRES_USER=restqs -e POSTGRES_PASSWORD=restqs-test -e POSTGRES_DB=restqs postgres:18.7
docker run -d --name restqs-mysql-tests -p 127.0.0.1:53306:3306 \
  -e MYSQL_ROOT_PASSWORD=restqs-root-test -e MYSQL_USER=restqs \
  -e MYSQL_PASSWORD=restqs-test -e MYSQL_DATABASE=restqs mysql:26.10.0
# Wait for both databases to be ready before running the suite.
export RESTQS_POSTGRES_URL='postgres://restqs:restqs-test@127.0.0.1:55432/restqs'
export RESTQS_MYSQL_URL='mysql://restqs:restqs-test@127.0.0.1:53306/restqs?ssl-mode=required'
make verify-services
# Remove only the disposable containers created above, including their anonymous volumes.
docker rm -fv restqs-pg-tests restqs-mysql-tests
```

`make test-services` runs only execution checks. A plain `cargo test --manifest-path integration-tests/services/Cargo.toml`
compiles the tests but leaves service tests ignored. The Make targets and stable CI pass `--ignored` explicitly.

The tests cover scalar comparisons, null equality/inequality, list expansion/exclusion, boolean and hostile text binds,
fixed projection and rejection of partial projection, ordering, limits, offsets, and regex. PostgreSQL checks native
case-sensitive and case-insensitive operators; MySQL tests no-flags regex and rejects unsupported flags. Results use
explicit values and ordering rather than assuming insertion order. SQLite conformance lives in the separate SQLite
fixture and additionally checks actual default result caps.

SQLx 0.9.1 (MIT OR Apache-2.0) provides PostgreSQL/MySQL drivers; Tokio (MIT) runs async execution. Their versions and all
transitives are committed in `Cargo.lock` and audited in CI. These maintained upstream dependencies add isolated compile
time, lockfile/update review, and disposable service startup costs. Dependabot checks the manifest weekly. Neither adds
dependencies to the published library. Both SQLx fixtures require Rust 1.94 or newer; the core and generated-property fixture retain
Rust 1.85 coverage. SQLx 0.9's optional RSA authentication feature is not enabled; MySQL uses TLS in local and CI examples.

SQLx 0.9 requires `AssertSqlSafe` for dynamically assembled SQL. The private executors accept only statements built from
fixed repository syntax, authorized mapped identifiers, and placeholders. Values are bound separately. This marker
performs no sanitization and must never be applied to raw request SQL. The hostile-value execution test guards this
boundary. The SQLite fixture uses the same marker with a temporary upstream SQLx pin for patched SQLite; see
[dependency maintenance](../../docs/dependencies.md).
