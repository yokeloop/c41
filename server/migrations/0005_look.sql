-- the look of a roll: what every photo without settings of its own wears
alter table rolls add column look jsonb, add column look_since timestamptz;
-- a photo whose settings were made for it; its turn and crop do not count
alter table photos add column own boolean not null default false;
update photos set own = true where edit is not null and exists (select 1 from jsonb_each(edit - '{turn,angle,crop,scale}'::text[]) where value not in ('0', 'null', '{}'));
