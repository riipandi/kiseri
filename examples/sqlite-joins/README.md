# Joins

Joining houses and wizards: table and column aliases, `inner_join`, `left_join`, a join with a filter, `select_all_from`, and grouping with `group_by` and `having`. Compare the inner and left join output to see which rows each keeps. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-joins
```

Output (shortened):

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" order by "w"."id"
inner join:
  Harry -> Gryffindor
  Hermione -> Gryffindor
  Draco -> Slytherin
left join:
  Harry -> Some("Gryffindor")
  Hermione -> Some("Gryffindor")
  Draco -> Some("Slytherin")
  Tom -> None
houses with no wizard: Ravenclaw
```
