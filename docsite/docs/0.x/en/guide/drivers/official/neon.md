---
title: Neon
description: Connect Kiseri to the direct and the pooled endpoint of a Neon database, with TLS built in, and run migrations on the direct one.
---

# Neon

Neon is hosted Postgres, so Kiseri has no crate for it: `kiseri-postgres` runs on Neon, and its `neon` feature sets up what a Neon host needs. The rest of the [Postgres driver](/guide/drivers/official/postgres) page applies here too.

## Install {#install}

```toml title="Cargo.toml"
[dependencies]
kiseri = "0.8"
kiseri-postgres = { version = "0.8", features = ["neon"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

The `neon` feature is off by default. It turns on `tls` and adds a connector on `rustls` with Mozilla's root certificates, so you do not bring one of your own.

## Connect {#connect}

Pass the connection string that Neon gives you, as it is:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect(
    "postgres://hermione:crookshanks@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)?;
let db = Kiseri::new(PostgresDialect::new(driver));
let rows = sql::raw("select 'Hedwig' as owl").execute(&db).await?;
println!("{}", rows[0].get::<String>("owl")?);
```

```text
Hedwig
```

With the feature on, the driver recognizes a host under `neon.tech` by its name:

- **TLS is always on.** The driver checks the server's certificate against the Mozilla roots and the host name, whatever `sslmode` says, and never sends anything in the clear. `channel_binding=require` works. A connector you pass to `tls` takes the place of the built-in one.
- **A pooled endpoint gets the [pooler setting](/guide/drivers/official/postgres#transaction-pooler).** That is a host whose first part ends in `-pooler`.

A Neon database behind a host name of your own is not recognized. Give the builder a [TLS connector](/guide/drivers/official/postgres#tls) there, and call `transaction_pooler(true)` for a pooled endpoint.

## Which endpoint {#endpoints}

| Endpoint | Host | Use it for |
| --- | --- | --- |
| Pooled | `ep-owl-pooler.eu-central-1.aws.neon.tech` | An application with many connections, or many short-lived processes |
| Direct | `ep-owl.eu-central-1.aws.neon.tech` | Migrations, and work that keeps state in the session: a temporary table, a `set`, or an advisory lock |

The pooled endpoint is PgBouncer in transaction mode, which gives a server connection to another client after each transaction. [Behind a transaction pooler](/guide/drivers/official/postgres#transaction-pooler) says what that changes for queries, cancellation, and schema changes.

## Migrations {#migrations}

Run migrations on the direct endpoint. The migrator holds a lock in its database session, and a pooled connection has no session of its own:

```rust
use kiseri::Kiseri;
use kiseri::migration::{Migration, Migrator};
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let direct = PostgresDriver::connect(
    "postgres://hermione:crookshanks@ep-owl.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)?;
let db = Kiseri::new(PostgresDialect::new(direct));
let owl = Migration::sql(
    "00000001_create_owl_table.sql",
    "-- +kiseri-up\ncreate table owl (id int4 primary key, name text not null);\n",
);
let applied = Migrator::new(&db, [owl]).migrate_to_latest().await?;
println!("{} migration ran", applied.len());
```

```text
1 migration ran
```

On the pooled endpoint every `Migrator` operation except `status` fails with `MigrationError::NoSession` before it connects. The `kiseri` command refuses a pooled URL the same way, and `migration:fresh` and `database:reset` do so before they drop anything. Pass the direct URL instead, here from a variable of your own:

```sh
kiseri --database-url "$DATABASE_URL_UNPOOLED" migration:run
```

## A suspended compute {#suspended-compute}

Neon suspends a compute that nobody uses, and the next connection wakes it. That first connection takes longer: in one measurement `kiseri sql` needed 4.3 seconds on a suspended compute and 0.6 seconds on a running one. The driver gives up on a connection attempt after 5 seconds by default, so allow more time if your compute suspends:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder(
    "postgres://hermione:crookshanks@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts?sslmode=require&channel_binding=require",
)
.runtime(TokioRuntime::new())
.connect_timeout(Duration::from_secs(15))
.build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

The `kiseri` command keeps the 5-second limit. Run the command again when the first attempt times out.

## Limits {#limits}

- **Kiseri reaches Neon over TCP only.** It does not use Neon's HTTP or WebSocket interface, so it does not run on an edge runtime that has no TCP sockets.
- **The tests against Neon run by hand.** They cover both endpoints: queries, transactions, streams, cancellation, migrations, and the certificate check. CI runs the Postgres suite through PgBouncer in transaction mode instead.
