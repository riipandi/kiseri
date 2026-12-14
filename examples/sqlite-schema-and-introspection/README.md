# Schema and introspection

Changing a database's structure and reading it back: `create_table` with constraints, `alter_table`, indexes, `drop_table`, and `introspection().get_tables()`. The program prints the tables after each step. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-schema-and-introspection
```

Output (shortened):

```text
--- created
house (view: false)
  id INTEGER nullable=true default=false
  name TEXT nullable=false default=false
wizard (view: false)
  id INTEGER nullable=true default=false
  first_name TEXT nullable=false default=false
  last_name TEXT nullable=false default=false
  house_id INTEGER nullable=true default=false
  wand TEXT nullable=true default=true
--- altered
  ...
--- create unique index "student_house_idx" on "student" ("house_id") where "house_id" is not null
--- dropped
house (view: false)
  id INTEGER nullable=true default=false
  name TEXT nullable=false default=false
```
