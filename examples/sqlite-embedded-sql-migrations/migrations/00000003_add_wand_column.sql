-- +kiseri-up
alter table wizard add column wand text;

update wizard set wand = 'Holly and phoenix feather' where first_name = 'Harry';
update wizard set wand = 'Vine and dragon heartstring' where first_name = 'Hermione';

-- +kiseri-down
alter table wizard drop column wand;
