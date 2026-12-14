-- +kiseri-up
create table house (
    id integer primary key,
    name text not null unique
);

insert into house (name) values ('Gryffindor'), ('Slytherin'), ('Hufflepuff'), ('Ravenclaw');

-- +kiseri-down
drop table house;
