# Filtering and sorting

Filtering with `and_where` (comparisons, `in`, `like`, `is null`, and `or` groups), sorting with `order_by`, paging with `limit` and `offset`, and reading one row with `execute_take_first` and `execute_take_first_or_throw`. Each query prints the names it matched. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-filtering-and-sorting
```

Output (shortened):

```text
select "first_name", "year" from "wizard" where "year" >= ?
year >= 5: ["Cedric", "Harry", "Hermione", "Ron"]
year 5 and a last name with an o: ["Harry"]
in a list: ["Harry", "Cedric"]
no wand: ["Luna"]
by year, newest first: ["Cedric", "Harry", "Hermione", "Ron", "Luna"]
page 2: ["Ron", "Luna"]
take first or throw: no row, as an error
```
