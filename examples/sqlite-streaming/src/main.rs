//! Reading a large result a chunk at a time with `stream` and `stream_as`, so the rows are never all
//! in memory, and stopping early.
//!
//! Run it with `cargo run -p example-sqlite-streaming`.

use std::future::poll_fn;
use std::pin::Pin;

use futures_core::Stream;
use kiseri::{FromRow, Kiseri, Value};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

#[derive(Debug, FromRow)]
struct Spell {
    id: i64,
    name: String,
}

// `kiseri` returns a `futures_core::Stream` and leaves reading it to you. Add `futures-util` for
// `StreamExt::next`; this example polls by hand so it needs no extra crate.
async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    poll_fn(|cx| Pin::new(&mut *stream).poll_next(cx)).await
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("spell")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .execute()
        .await?;
    // One transaction for the whole batch; 500 rows are 500 inserts.
    db.transaction()
        .execute(async |trx| {
            for number in 1..=500 {
                trx.insert_into("spell")
                    .values([("name", Value::from(format!("Charm {number}")))])
                    .execute_result()
                    .await?;
            }
            Ok::<_, kiseri::Error>(())
        })
        .await?;

    // The second argument is how many rows the driver reads per round trip. The stream holds the
    // connection until it ends or is dropped.
    let mut rows = Box::pin(
        db.select_from("spell")
            .select(["id", "name"])
            .order_by("id")
            .stream(100),
    );
    let (mut count, mut last) = (0, String::new());
    while let Some(row) = next(&mut rows).await {
        let row = row?;
        count += 1;
        last = row.get("name")?;
    }
    println!("streamed {count} rows, the last one is {last}");

    // `stream_as` decodes each row into a type. Stop whenever you have enough: dropping the stream
    // cancels the rest of the query. It must really be dropped, which is why it is boxed here and
    // not a borrowed `pin!`.
    let mut spells = Box::pin(
        db.select_from("spell")
            .select(["id", "name"])
            .order_by("id")
            .stream_as::<Spell>(10),
    );
    while let Some(spell) = next(&mut spells).await {
        let spell = spell?;
        if spell.id > 3 {
            break;
        }
        println!("{}: {}", spell.id, spell.name);
    }
    drop(spells);

    // The connection is free again, so the next query does not wait.
    let remaining = db
        .select_from("spell")
        .select(["id"])
        .and_where("id", ">", 495)
        .execute()
        .await?;
    println!("{} rows with id above 495", remaining.len());
    Ok(())
}
