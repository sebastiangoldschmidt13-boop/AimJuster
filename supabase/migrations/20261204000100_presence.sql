-- Online status for friends: the app says "I'm here" about once a minute (heartbeat). Only your
-- friends ever see whether you're online, and nobody sees it while you're set to invisible
-- (then you look offline). Plus two helpers for the Friends page: your friends and requests with
-- who's online, and finding players by name (people who blocked you don't show up).

create table private.presence (
  user_id uuid primary key references auth.users (id) on delete cascade,
  last_seen timestamptz not null default now(),
  visible boolean not null default true
);
alter table private.presence enable row level security;
revoke all on private.presence from public, anon, authenticated;

-- "I'm here" (visible = false: invisible, you look offline to everyone).
create function public.heartbeat(visible boolean default true) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if auth.uid() is null then
    raise exception 'sign in first' using errcode = '42501';
  end if;
  insert into private.presence (user_id, last_seen, visible) values (auth.uid(), now(), coalesce(visible, true))
  on conflict (user_id) do update set last_seen = now(), visible = coalesce(excluded.visible, true);
end $$;
revoke all on function public.heartbeat(boolean) from public, anon;
grant execute on function public.heartbeat(boolean) to authenticated;

-- Your friends and friend requests, with who's online (only for accepted friends who are
-- visible and were here in the last 2 minutes).
create function public.my_friends()
returns table (id uuid, username text, avatar smallint, avatar_url text, state text, online boolean, last_seen timestamptz, since timestamptz)
language sql stable security definer set search_path = '' as $$
  select o.id, p.username::text, p.avatar, p.avatar_url,
         case when f.accepted then 'friend' when f.requester = auth.uid() then 'sent' else 'received' end,
         coalesce(f.accepted and pr.visible and pr.last_seen > now() - interval '2 minutes', false),
         case when f.accepted and pr.visible then pr.last_seen end,
         f.created_at
  from public.friendships f
  cross join lateral (select case when f.requester = auth.uid() then f.addressee else f.requester end as id) o
  join public.profiles p on p.id = o.id
  left join private.presence pr on pr.user_id = o.id
  where auth.uid() in (f.requester, f.addressee)
  order by f.accepted desc, p.username;
$$;
revoke all on function public.my_friends() from public, anon;
grant execute on function public.my_friends() to authenticated;

-- Find players by name (starts with what you typed; not you, not people who blocked you).
create function public.find_players(q text)
returns table (id uuid, username text, avatar smallint, avatar_url text)
language sql stable security definer set search_path = '' as $$
  select p.id, p.username::text, p.avatar, p.avatar_url
  from public.profiles p
  where char_length(trim(q)) between 2 and 20
    and p.username::text ilike replace(replace(replace(trim(q), '\', '\\'), '%', '\%'), '_', '\_') || '%'
    and p.id <> auth.uid()
    and not exists (select 1 from public.blocks b where b.blocker = p.id and b.blocked = auth.uid())
  order by char_length(p.username::text), p.username
  limit 10;
$$;
revoke all on function public.find_players(text) from public, anon;
grant execute on function public.find_players(text) to authenticated;
