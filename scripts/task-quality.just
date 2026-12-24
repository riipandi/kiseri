[doc('Format Rust and Markdown')]
[group('quality')]
format:
    cargo fmt --all
    rumdl fmt --silent .

[doc('Check formatting without writing')]
[group('quality')]
format-check:
    cargo fmt --all --check
    rumdl fmt --check --quiet .

[doc('Type-check every target')]
[group('quality')]
check *args: kache
    cargo check --workspace --all-targets {{ args }}

[doc('Clippy on every target, warnings as errors')]
[group('quality')]
lint *args: kache
    cargo clippy --workspace --all-targets --all-features {{ args }} -- -D warnings

[doc('Unit, SQL snapshot, and SQLite tests (nextest when installed), then doctests')]
[group('quality')]
test *args: kache
    @if command -v cargo-nextest >/dev/null; then cargo nextest run --workspace --all-features --no-tests=pass {{ args }}; else cargo test --workspace --all-features {{ args }}; fi
    @if command -v cargo-nextest >/dev/null; then cargo test --workspace --all-features --doc -q; fi

[doc('SQLite integration tests (the engine is embedded)')]
[group('quality')]
test-sqlite *args: kache
    cargo test -p kiseri-sqlite --all-features {{ args }}

[doc('Turso integration tests, in memory and on a file (the engine is embedded)')]
[group('quality')]
test-turso *args: kache
    cargo test -p kiseri-turso --all-features {{ args }}

[doc('DuckDB integration tests, in memory and on a file (the engine is embedded)')]
[group('quality')]
test-duckdb *args: kache
    cargo test -p kiseri-duckdb --all-features {{ args }}

[doc('Turso sync tests against a local sync server (a pinned, checksum-verified `tursodb` release)')]
[group('quality')]
test-turso-sync *args: kache
    #!/usr/bin/env bash
    set -euo pipefail
    version=v0.9.0-pre.9
    case "$(uname -s)-$(uname -m)" in
        Darwin-arm64) target=aarch64-apple-darwin; sum=2cfb0c9deb9dbd8c6afbd161efc771d8aa6f738957be7b0f55c94b8f5d7ccf83 ;;
        Darwin-x86_64) target=x86_64-apple-darwin; sum=c9942f80e0d7bee597c57ce5084378142e41742afbc91bab4cb725b04f37fbfd ;;
        Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-gnu; sum=c097e4318ada41d437452bd5d56994f248a6c5276b1171f8b237dda5544f6958 ;;
        Linux-x86_64) target=x86_64-unknown-linux-gnu; sum=7657eb8189093729a17a59e7569dd0f3d5073d0964eac2598c9d7d568e4d7980 ;;
        *) echo "error: no tursodb release is pinned for $(uname -s)-$(uname -m)" >&2; exit 1 ;;
    esac
    cache="target/tursodb-$version"
    if [ ! -x "$cache/tursodb" ]; then
        mkdir -p "$cache"
        archive="$cache/turso_cli-$target.tar.xz"
        curl -fsSL -o "$archive" "https://github.com/tursodatabase/turso/releases/download/$version/turso_cli-$target.tar.xz"
        echo "$sum  $archive" | shasum -a 256 -c - >/dev/null || { rm -f "$archive"; echo 'error: the tursodb archive does not match its pinned sha256' >&2; exit 1; }
        tar -xJf "$archive" -C "$cache" --strip-components=1 "turso_cli-$target/tursodb"
        rm -f "$archive"
    fi
    data="$(mktemp -d)"
    port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
    "$cache/tursodb" --sync-dir "$data" --sync-server "127.0.0.1:$port" >"$data/server.log" 2>&1 &
    server=$!
    trap 'kill "$server" 2>/dev/null || true; rm -rf "$data"' EXIT
    for _ in $(seq 50); do
        (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null && break
        sleep 0.2
    done
    KISERI_TURSO_SYNC_URL="http://127.0.0.1:$port" cargo test -p kiseri-turso --features sync --test sync {{ args }} -- --include-ignored

[doc('libSQL integration tests against the libsql-server of `just compose-up` (namespaces enabled)')]
[group('quality')]
test-libsql *args: kache
    cargo test -p kiseri-libsql --all-features {{ args }} -- --include-ignored

[doc('Postgres integration tests against DATABASE_URL (see .env.example); the conformance suite runs on tokio and on smol')]
[group('quality')]
test-pg *args: kache
    @[ -n "${DATABASE_URL:-}" ] || { echo 'error: set DATABASE_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-postgres -p kiseri-cli --all-features {{ args }} -- --include-ignored --skip pgbouncer:: --skip on_neon:: --skip against_mysql --skip against_mariadb --skip against_mssql --skip against_clickhouse

# Skipped: the migration cases, because a transaction pooler cannot hold the migration lock.
[doc('Postgres tests through PgBouncer in transaction mode: the driver on PGBOUNCER_URL, setup and checks on DATABASE_URL (see .env.example)')]
[group('quality')]
test-pgbouncer *args: kache
    @[ -n "${DATABASE_URL:-}" ] && [ -n "${PGBOUNCER_URL:-}" ] || { echo 'error: set DATABASE_URL and PGBOUNCER_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-postgres -p kiseri-cli --all-features --test conformance --test transaction_pooler --test postgres {{ args }} -- pgbouncer:: --include-ignored --skip conformance::migrations::

# The two URLs come from `.env.neon`, or from the file `NEON_ENV_FILE` names. Nothing else in it is read, and nothing prints them.
[doc('Postgres driver and CLI tests on both endpoints of a real Neon database: DATABASE_URL (pooled) and DATABASE_URL_UNPOOLED in `.env.neon`')]
[group('quality')]
test-neon *args: kache
    #!/usr/bin/env bash
    set -euo pipefail
    file="${NEON_ENV_FILE:-.env.neon}"
    [ -f "$file" ] || { echo "error: $file not found; it holds DATABASE_URL (pooled) and DATABASE_URL_UNPOOLED" >&2; exit 1; }
    value() { sed -n -E "s/^(export )?$1=[\"']?([^\"']*)[\"']?[[:space:]]*\$/\2/p" "$file" | tail -n 1; }
    NEON_POOLED_URL="$(value DATABASE_URL)" NEON_DIRECT_URL="$(value DATABASE_URL_UNPOOLED)"
    [ -n "$NEON_POOLED_URL" ] && [ -n "$NEON_DIRECT_URL" ] || { echo "error: set DATABASE_URL and DATABASE_URL_UNPOOLED in $file" >&2; exit 1; }
    export NEON_POOLED_URL NEON_DIRECT_URL
    cargo test -p kiseri-postgres -p kiseri-cli --all-features --test neon {{ args }} -- on_neon:: --include-ignored

[doc('MySQL integration tests against MYSQL_URL (see .env.example; the user may create and drop databases): the conformance suite, the driver tests, and the CLI')]
[group('quality')]
test-mysql *args: kache
    @[ -n "${MYSQL_URL:-}" ] || { echo 'error: set MYSQL_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-mysql --all-features {{ args }} -- --include-ignored --skip against_mariadb
    cargo test -p kiseri-cli --all-features --test mysql {{ args }} -- --include-ignored --skip against_mariadb

[doc('MariaDB integration tests against MARIADB_URL (see .env.example; the user may create and drop databases): the conformance suite, the dialect tests, and the CLI')]
[group('quality')]
test-mariadb *args: kache
    @[ -n "${MARIADB_URL:-}" ] || { echo 'error: set MARIADB_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-mysql --all-features --test mariadb --test conformance_mariadb {{ args }} -- --include-ignored
    cargo test -p kiseri-cli --all-features --test mysql {{ args }} -- --include-ignored --skip against_mysql

[doc('SQL Server integration tests against MSSQL_URL (see .env.example; the login may create and drop databases and `KILL`): the conformance suite, the driver tests, and the CLI')]
[group('quality')]
test-mssql *args: kache
    @[ -n "${MSSQL_URL:-}" ] || { echo 'error: set MSSQL_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-mssql --all-features {{ args }} -- --include-ignored
    cargo test -p kiseri-cli --all-features --test mssql {{ args }} -- --include-ignored

[doc('ClickHouse integration tests against CLICKHOUSE_URL (see .env.example; the user may create and drop databases): the conformance suite, the driver tests, and the CLI')]
[group('quality')]
test-clickhouse *args: kache
    @[ -n "${CLICKHOUSE_URL:-}" ] || { echo 'error: set CLICKHOUSE_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-clickhouse --all-features {{ args }} -- --include-ignored
    cargo test -p kiseri-cli --all-features --test clickhouse {{ args }} -- --include-ignored

[doc('Time the driver hot paths: SQLite parameter sizes, a repeated Postgres statement (needs DATABASE_URL)')]
[group('quality')]
bench *args: kache
    @[ -n "${DATABASE_URL:-}" ] || { echo 'error: set DATABASE_URL (see .env.example)' >&2; exit 1; }
    cargo test --release -p kiseri-sqlite -p kiseri-postgres --all-features --test bench {{ args }} -- --ignored --nocapture

[doc('Build the docs, warnings as errors')]
[group('quality')]
doc *args: kache
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features {{ args }}

[doc('Advisories, bans, licenses, and sources')]
[group('quality')]
deny:
    cargo deny check

[doc('Test every feature of every crate on its own (needs cargo-hack)')]
[group('quality')]
hack: kache
    cargo hack test --workspace --each-feature

[doc('The full gate before a change claims done')]
[group('quality')]
verify: format-check check lint test doc deny
