-- +kiseri Up
create table house (
    id integer primary key,
    name text not null unique,
    founder text
);
insert into house (name, founder) values ('Gryffindor', 'Godric Gryffindor'), ('Ravenclaw', 'Rowena Ravenclaw');

-- +kiseri Down
drop table house;
