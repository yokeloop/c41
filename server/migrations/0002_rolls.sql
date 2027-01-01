-- Rolls and their photos. Everything a person loads hangs on users, so a deleted account takes it along.
alter table users add column room_bytes bigint not null default 10737418240;

create table rolls (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users on delete cascade,
  name text not null,
  created_at timestamptz not null default now()
);
create index rolls_user on rolls (user_id, created_at desc);

-- `key` is the browser's own mark of a file (name, size, time): loading goes on by it after a break.
create table uploads (
  id uuid primary key default gen_random_uuid(),
  roll_id uuid not null references rolls on delete cascade,
  key text not null,
  name text not null,
  size bigint not null,
  received bigint not null default 0,
  touched_at timestamptz not null default now(),
  unique (roll_id, key)
);

create table photos (
  id uuid primary key default gen_random_uuid(),
  roll_id uuid not null references rolls on delete cascade,
  key text not null,
  name text not null,
  size bigint not null,
  sha256 bytea not null,
  width integer not null,
  height integer not null,
  -- as the camera's clock said, no time zone
  taken_at timestamp,
  keep boolean not null default true,
  created_at timestamptz not null default now(),
  unique (roll_id, sha256)
);
