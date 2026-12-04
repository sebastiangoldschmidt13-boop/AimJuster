-- Friends league: each signed-in player's league points for the week, shown only to them and
-- their accepted friends (real players only: no bots, nobody you don't know). Points come from
-- the player's own PC, so this is a friendly table, not a ranked one: rows are capped to what a
-- week of play can earn and can only be written for the current week by their owner.

create table private.league_week (
  user_id uuid not null references auth.users (id) on delete cascade,
  week integer not null,
  level smallint not null default 0,
  points integer not null default 0,
  updated_at timestamptz not null default now(),
  primary key (user_id, week)
);
alter table private.league_week enable row level security;
revoke all on private.league_week from public, anon, authenticated;

-- The week number the app uses (core::training::week_of): (days since 1970-01-01 + 3) / 7,
-- weeks starting on Monday. The app counts days in local time, so a week either side is allowed.
create function private.this_week() returns integer
language sql stable set search_path = '' as $$
  select floor((((now() at time zone 'utc')::date - date '1970-01-01') + 3)::numeric / 7)::integer;
$$;

-- "My points this week" (from the app, after rounds).
create function public.league_report(week integer, level integer, points integer) returns void
language plpgsql security definer set search_path = '' as $$
#variable_conflict use_variable
begin
  if auth.uid() is null then
    raise exception 'sign in first' using errcode = '42501';
  end if;
  if week not between private.this_week() - 1 and private.this_week() + 1 then
    raise exception 'not this week' using errcode = '22023';
  end if;
  if level not between 0 and 5 or points not between 0 and 500000 then
    raise exception 'out of range' using errcode = '22023';
  end if;
  insert into private.league_week (user_id, week, level, points, updated_at)
  values (auth.uid(), week, level, points, now())
  on conflict on constraint league_week_pkey do update set level = excluded.level, points = excluded.points, updated_at = now();
end $$;
revoke all on function public.league_report(integer, integer, integer) from public, anon;
grant execute on function public.league_report(integer, integer, integer) to authenticated;

-- You and your accepted friends for a week, most points first.
create function public.friends_league(week integer)
returns table (id uuid, username text, avatar smallint, avatar_url text, level smallint, points integer, me boolean)
language sql stable security definer set search_path = '' as $$
  with people as (
    select auth.uid() as id
    union
    select case when f.requester = auth.uid() then f.addressee else f.requester end
    from public.friendships f
    where f.accepted and auth.uid() in (f.requester, f.addressee)
  )
  select p.id, p.username::text, p.avatar, p.avatar_url, coalesce(l.level, 0::smallint), coalesce(l.points, 0), p.id = auth.uid()
  from people x
  join public.profiles p on p.id = x.id
  left join private.league_week l on l.user_id = x.id and l.week = friends_league.week
  where auth.uid() is not null
  order by coalesce(l.points, 0) desc, p.username
  limit 51;
$$;
revoke all on function public.friends_league(integer) from public, anon;
grant execute on function public.friends_league(integer) to authenticated;
