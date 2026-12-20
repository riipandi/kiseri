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
