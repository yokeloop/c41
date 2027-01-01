-- made from a RAW; and whether its other half, the JPEG the phone wrote next to it, has come already
alter table photos add column raw boolean not null default false, add column paired boolean not null default false;
update photos set raw = true where name ilike '%.dng';
