-- The edit of a photo and its history; developing, the finished prints, and what goes out.
alter table photos add column edit jsonb, add column rev integer not null default 0, add column since timestamptz;

create table steps (
  photo_id uuid not null references photos on delete cascade,
  n integer not null,
  label text not null,
  edit jsonb not null,
  at timestamptz not null default now(),
  primary key (photo_id, n)
);

-- A print belongs to the photo and to the very edit it was made with (`mark`): a later version takes it again.
create table prints (
  id uuid primary key default gen_random_uuid(),
  photo_id uuid not null references photos on delete cascade,
  mark text not null,
  edit jsonb,
  state text not null default 'wait' check (state in ('wait', 'done', 'bad')),
  width integer not null default 0,
  height integer not null default 0,
  size bigint not null default 0,
  crc bigint not null default 0,
  created_at timestamptz not null default now(),
  unique (photo_id, mark)
);
create index prints_wait on prints (created_at) where state = 'wait';

create table versions (
  id uuid primary key default gen_random_uuid(),
  roll_id uuid not null references rolls on delete cascade,
  n integer not null,
  created_at timestamptz not null default now(),
  done_at timestamptz,
  unique (roll_id, n)
);
create table version_prints (
  version_id uuid not null references versions on delete cascade,
  print_id uuid not null references prints on delete cascade,
  pos integer not null,
  name text not null,
  primary key (version_id, print_id)
);
create index version_prints_print on version_prints (print_id);

-- Addresses that open without the cookie, for a program that downloads by itself (Telegram does).
create table links (
  key_hash bytea primary key,
  user_id uuid not null references users on delete cascade,
  name text not null,
  prints uuid[] not null,
  zip boolean not null,
  expires_at timestamptz not null
);

-- What the bot has to do: photos that came into the chat, photos that go there.
create table chats (
  id bigserial primary key,
  user_id uuid not null references users on delete cascade,
  chat bigint not null,
  way text not null check (way in ('in', 'out')),
  what jsonb not null,
  state text not null default 'wait' check (state in ('wait', 'done', 'bad')),
  error text,
  roll_id uuid references rolls on delete set null,
  at timestamptz not null default now(),
  told boolean not null default false
);
create index chats_wait on chats (id) where state = 'wait';
-- Telegram repeats an update it got no answer to: the same file comes in once
create unique index chats_once on chats ((what ->> 'once')) where way = 'in';

-- Signing in outside Telegram: the page shows a number, the bot asks for it.
create table doors (
  key_hash bytea primary key,
  ask text not null unique,
  number integer not null,
  user_id uuid references users on delete cascade,
  tries integer not null default 0,
  expires_at timestamptz not null
);
