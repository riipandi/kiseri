-- +kiseri-up
create table wizard (
    id integer primary key,
    first_name text not null,
    last_name text not null,
    house_id integer references house (id)
);

-- +kiseri-down
drop table wizard;
