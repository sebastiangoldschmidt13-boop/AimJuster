-- Owner tools: an admin list kept out of the Data API, and admin_* functions that each check the
-- caller is on it before doing anything. Who is admin is data (a row added by hand with SQL), never
-- in this public file. Passwords are not readable by anyone: Supabase keeps only a one-way hash.

create table private.admins (
  user_id uuid primary key references auth.users (id) on delete cascade,
  added_at timestamptz not null default now()
);
alter table private.admins enable row level security;
revoke all on private.admins from public, anon, authenticated;

create function private.is_admin() returns boolean
language sql stable security definer set search_path = ''
as $$ select exists (select 1 from private.admins a where a.user_id = auth.uid()) $$;
revoke all on function private.is_admin() from public, anon;
grant execute on function private.is_admin() to authenticated;

create function private.require_admin() returns void
language plpgsql stable security definer set search_path = ''
as $$
begin
  if not private.is_admin() then
    raise exception 'admins only' using errcode = '42501';
  end if;
end $$;
revoke all on function private.require_admin() from public, anon;
grant execute on function private.require_admin() to authenticated;

-- Am I an admin? (false for everyone else; lets a tool show a clear message.)
create function public.admin_check() returns boolean
language sql stable security definer set search_path = ''
as $$ select private.is_admin() $$;

-- Numbers for the overview: users, sign-ups, activity, rounds, social, reports, sign-ups per day.
create function public.admin_overview() returns jsonb
language plpgsql stable security definer set search_path = ''
as $$
declare r jsonb;
begin
  perform private.require_admin();
  select jsonb_build_object(
    'users', (select count(*) from auth.users),
    'confirmed', (select count(*) from auth.users where email_confirmed_at is not null),
    'new_24h', (select count(*) from auth.users where created_at > now() - interval '24 hours'),
    'new_7d', (select count(*) from auth.users where created_at > now() - interval '7 days'),
    'new_30d', (select count(*) from auth.users where created_at > now() - interval '30 days'),
    'active_24h', (select count(*) from auth.users where last_sign_in_at > now() - interval '24 hours'
                     or id in (select s.user_id from auth.sessions s where coalesce(s.refreshed_at, s.updated_at::timestamp) > (now() - interval '24 hours')::timestamp)),
    'active_7d', (select count(*) from auth.users where last_sign_in_at > now() - interval '7 days'
                     or id in (select s.user_id from auth.sessions s where coalesce(s.refreshed_at, s.updated_at::timestamp) > (now() - interval '7 days')::timestamp)),
    'banned', (select count(*) from auth.users where banned_until > now()),
    'sessions', (select count(*) from auth.sessions),
    'rounds', (select count(*) from public.scores),
    'rounds_24h', (select count(*) from public.scores where created_at > now() - interval '24 hours'),
    'training_hours', (select coalesce(sum(training_seconds), 0) / 3600.0 from public.profiles),
    'friendships', (select count(*) from public.friendships),
    'groups', (select count(*) from public.groups),
    'messages', (select count(*) from public.messages),
    'reports', (select count(*) from public.reports),
    'signups_by_day', (
      select coalesce(jsonb_agg(jsonb_build_object('day', d::date, 'n', n) order by d), '[]'::jsonb)
      from (
        select g.d, (select count(*) from auth.users u where u.created_at >= g.d and u.created_at < g.d + interval '1 day') n
        from generate_series(date_trunc('day', now()) - interval '29 days', date_trunc('day', now()), interval '1 day') g(d)
      ) x)
  ) into r;
  return r;
end $$;

-- Every account: name, email, when made, last sign-in, last seen, sessions, ban, rounds.
create function public.admin_users(search text default '')
returns table (id uuid, username text, email text, created_at timestamptz, last_sign_in_at timestamptz,
               last_seen timestamptz, sessions bigint, confirmed boolean, banned_until timestamptz,
               is_admin boolean, rounds bigint, training_seconds bigint)
language plpgsql stable security definer set search_path = ''
as $$
begin
  perform private.require_admin();
  return query
  select u.id, p.username::text, u.email::text, u.created_at, u.last_sign_in_at,
         (select max(coalesce(s.refreshed_at, s.updated_at::timestamp))::timestamptz from auth.sessions s where s.user_id = u.id),
         (select count(*) from auth.sessions s where s.user_id = u.id),
         u.email_confirmed_at is not null, u.banned_until,
         exists (select 1 from private.admins a where a.user_id = u.id),
         (select count(*) from public.scores sc where sc.user_id = u.id),
         coalesce(p.training_seconds, 0)
  from auth.users u left join public.profiles p on p.id = u.id
  where coalesce(search, '') = ''
     or p.username::text ilike '%' || search || '%'
     or u.email::text ilike '%' || search || '%'
  order by u.created_at desc
  limit 1000;
end $$;

-- Sign a player out everywhere: their saved sign-ins stop working at once (an access token
-- already handed out still works until it expires, at most an hour).
create function public.admin_sign_out(target uuid) returns integer
language plpgsql security definer set search_path = ''
as $$
declare n integer;
begin
  perform private.require_admin();
  delete from auth.sessions where user_id = target;
  get diagnostics n = row_count;
  return n;
end $$;

-- Time out (hours > 0) or lift it (hours <= 0). A time-out also signs them out. Admins can't be
-- timed out, so you can't lock yourself out.
create function public.admin_set_ban(target uuid, hours integer) returns timestamptz
language plpgsql security definer set search_path = ''
as $$
declare t timestamptz;
begin
  perform private.require_admin();
  if exists (select 1 from private.admins a where a.user_id = target) then
    raise exception 'admins can''t be timed out' using errcode = '42501';
  end if;
  t := case when hours > 0 then now() + make_interval(hours => least(hours, 876000)) else null end;
  update auth.users set banned_until = t where id = target;
  if not found then
    raise exception 'no such account' using errcode = 'P0002';
  end if;
  if t is not null then
    delete from auth.sessions where user_id = target;
  end if;
  return t;
end $$;

-- Reports from players, newest first, with who reported whom.
create function public.admin_reports()
returns table (id bigint, created_at timestamptz, reporter text, target text, target_id uuid, reason text, message_body text)
language plpgsql stable security definer set search_path = ''
as $$
begin
  perform private.require_admin();
  return query
  select r.id, r.created_at, pr.username::text, pt.username::text, r.target_user, r.reason, r.message_body
  from public.reports r
  left join public.profiles pr on pr.id = r.reporter
  left join public.profiles pt on pt.id = r.target_user
  order by r.created_at desc
  limit 500;
end $$;

-- Close a report once it's handled.
create function public.admin_close_report(report bigint) returns void
language plpgsql security definer set search_path = ''
as $$
begin
  perform private.require_admin();
  delete from public.reports where id = report;
end $$;

do $$
declare f text;
begin
  foreach f in array array['admin_check()', 'admin_overview()', 'admin_users(text)', 'admin_sign_out(uuid)',
                           'admin_set_ban(uuid, integer)', 'admin_reports()', 'admin_close_report(bigint)'] loop
    execute format('revoke all on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;
