-- A SQL file can sit next to Rust files in the same folder.
-- +kiseri Up
create table wizard (
    id integer primary key,
    first_name text not null,
    last_name text not null,
    house_id integer references house (id)
);

insert into wizard (first_name, last_name, house_id) values
    ('Harry', 'Potter', 1),
    ('Hermione', 'Granger', 1),
    ('Luna', 'Lovegood', 4);

-- +kiseri Down
drop table wizard;
