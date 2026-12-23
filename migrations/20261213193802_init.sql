create type task_status as enum ('active', 'dotted', 'completed', 'deleted');

create table users (
  id uuid primary key default gen_random_uuid(),
  username text not null unique,
  password_hash text not null,
  created_at timestamptz not null default now()
);

create table sessions (
  token_hash bytea primary key,
  user_id uuid not null references users(id) on delete cascade,
  expires_at timestamptz not null
);

create table tasks (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  text text not null,
  status task_status not null default 'active',
  position integer not null,
  parent_id uuid references tasks(id),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  dotted_at timestamptz,
  completed_at timestamptz
);

create index tasks_list on tasks (user_id, status, created_at desc);
