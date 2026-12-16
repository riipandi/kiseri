# Typed queries

Querying through table and column handles from `#[derive(Table)]`: a filter that checks the value's type at compile time, a join over handles, rows read into the same structs, and inserts and updates through the generated `New<Name>` and `<Name>Patch` structs. The derive needs the `macros` feature of `kiseri`, which this crate enables. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-typed-queries
```

Output:

```text
#2 Draco Malfoy: year 5, house Some(2)
#1 Harry Potter: year 5, house Some(1)
house 1: Gryffindor (founder Some("Godric Gryffindor"))
house 2: Slytherin (founder Some("Salazar Slytherin"))
Draco is in Slytherin
Harry is in Gryffindor
Hermione is in Gryffindor
Hermione's year came from the column default: 1
Harry is now in year 6
1 wizard in Slytherin
["id", "first_name", "last_name", "house_id", "year"]
```
