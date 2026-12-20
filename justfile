#!/usr/bin/env -S just --justfile

set dotenv-load

# Cargo runs through kache (github.com/kunobi-ninja/kache) unless KACHE is false, 0, or no.
kache_off := if lowercase(env("KACHE", "true")) =~ '^(false|0|no)$' { "1" } else { "" }
# An empty RUSTC_WRAPPER also overrides `build.rustc-wrapper` from a user-level ~/.cargo/config.toml.
export RUSTC_WRAPPER := if kache_off == "1" { "" } else { "kache" }
# Makes any kache shim a user-level config still reaches (`HOST_CC = "kache cc"`) pass straight through.
export KACHE_DISABLED := if kache_off == "1" { "1" } else { env("KACHE_DISABLED", "") }

[private]
default:
    @just --list --unsorted

[private]
kache:
    @[ -z "$RUSTC_WRAPPER" ] || command -v kache >/dev/null || { echo 'error: kache is not installed. Install it with `cargo install kache --locked`, or run `KACHE=false just ...` for plain cargo.' >&2; exit 1; }

# ── development ─────────────────────────────────────────────────────────────

[doc('Run the CLI: `just run --version`')]
[group('development')]
[no-exit-message]
[positional-arguments]
run *args: kache
    @cargo run -q -p kiseri-cli -- "$@"

[doc('Build the CLI with the release archive profile')]
[group('development')]
build *args: kache
    cargo build -p kiseri-cli --features turso,libsql --profile dist {{ args }}
    @ls -lh target/dist/kiseri | awk '{print "    Output " $5 " " $NF}'

[doc('Install the CLI into ~/.cargo/bin from this checkout')]
[group('development')]
install: kache
    cargo install --path crates/kiseri-cli --features turso,libsql --locked --profile dist

[doc('Show kache hit rate, time saved, and cache size')]
[group('development')]
cache-stats:
    @kache stats

[doc('Explain why the latest build missed the cache')]
[group('development')]
cache-explain *args:
    @kache explain {{ args }}

# ── container ───────────────────────────────────────────────────────────────

[doc('Start the test databases (Postgres)')]
[group('container')]
compose-up:
    @docker compose up --detach --remove-orphans --wait

[doc('Stop the test databases')]
[group('container')]
compose-down:
    @docker compose down --remove-orphans

[doc('Open psql on the test database')]
[group('container')]
[no-exit-message]
compose-psql db="kiseri_test":
    @docker compose exec pgsql psql -U kiseri -d {{ db }}

[doc('Follow the container logs')]
[group('container')]
compose-logs *services:
    @docker compose logs --follow {{ services }}

[confirm("Delete the test database volumes?")]
[doc('Stop the test databases and delete their volumes')]
[group('container')]
compose-cleanup:
    @docker compose down --remove-orphans --volumes

[doc('Build the Kiseri CLI image')]
[group('container')]
docker-build tag="kiseri:dev":
    docker build -f packaging/docker/Dockerfile -t {{ tag }} .

[doc('Run the Kiseri CLI image against the current directory')]
[group('container')]
docker-run tag="kiseri:dev" *args:
    docker run --rm -it -v "$PWD:/work" -e DATABASE_URL {{ tag }} {{ args }}

# ── docsite ─────────────────────────────────────────────────────────────────

[doc('Serve the docsite with live reload (installs dependencies first)')]
[group('docsite')]
docsite-dev:
    cd docsite && pnpm install --frozen-lockfile && pnpm dev

[doc('Build the docsite into docsite/doc_build')]
[group('docsite')]
docsite-build:
    cd docsite && pnpm install --frozen-lockfile && pnpm build

# ── quality ─────────────────────────────────────────────────────────────────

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
    cargo test -p kiseri-postgres -p kiseri-cli --all-features {{ args }} -- --include-ignored --skip against_mysql

[doc('MySQL integration tests against MYSQL_URL (see .env.example; the user may create and drop databases): the conformance suite, the driver tests, and the CLI')]
[group('quality')]
test-mysql *args: kache
    @[ -n "${MYSQL_URL:-}" ] || { echo 'error: set MYSQL_URL (see .env.example)' >&2; exit 1; }
    cargo test -p kiseri-mysql --all-features {{ args }} -- --include-ignored
    cargo test -p kiseri-cli --all-features --test mysql {{ args }} -- --include-ignored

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
