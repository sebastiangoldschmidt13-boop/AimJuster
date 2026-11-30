-- AimJuster online (Supabase project "AimJuster", ref hshcssiwdpkprootjzzu, eu-central-1).
-- Profiles, friends, blocks, scores, leaderboards, profile views, groups/teams and chat.
--
-- Security model:
--   * Every table has row level security. Anyone can read profiles, scores and leaderboards;
--     everything else is visible only to the people it belongs to.
--   * Players can never write scores. Only the server (an Edge Function with the service role)
--     inserts a score, after it has rebuilt the round from its seed and the recorded input and
--     checked it. Round tickets are server-only too.
--   * Players may change only their own bio, avatar, banner and background (column grants);
--     counters such as profile views and training time are changed by server functions.
--   * Chat only between accepted friends or members of a group, never to or from someone who
--     blocked you, at most 5 messages per 10 seconds, 500 characters each. Reports are kept.
--   * Passwords live only in Supabase Auth.

create extension if not exists citext with schema extensions;

-- ------------------------------------------------------------------ profiles

create table public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  username extensions.citext not null unique check (username::text ~ '^[A-Za-z0-9_]{3,20}$'),
  bio text not null default '' check (char_length(bio) <= 160),
  avatar smallint not null default 0 check (avatar between 0 and 63),
  banner smallint not null default 0 check (banner between 0 and 63),
  background smallint not null default 0 check (background between 0 and 63),
  training_seconds bigint not null default 0 check (training_seconds >= 0),
  profile_views bigint not null default 0 check (profile_views >= 0),
  created_at timestamptz not null default now()
);
alter table public.profiles enable row level security;

create policy "profiles are public" on public.profiles
  for select to anon, authenticated using (true);
create policy "players edit their own profile" on public.profiles
  for update to authenticated
  using ((select auth.uid()) = id) with check ((select auth.uid()) = id);

revoke insert, update, delete on public.profiles from anon, authenticated;
grant update (bio, avatar, banner, background) on public.profiles to authenticated;

-- A profile is made with the account; the username comes from the sign-up form (metadata) and
-- must pass the check above, or the sign-up fails (so every account has a valid, unique name).
create function public.handle_new_user() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.profiles (id, username) values (new.id, new.raw_user_meta_data ->> 'username');
  return new;
end $$;
revoke execute on function public.handle_new_user() from public, anon, authenticated;

create trigger on_auth_user_created after insert on auth.users
  for each row execute function public.handle_new_user();

-- ------------------------------------------------------------------ blocks and friends

create table public.blocks (
  blocker uuid not null references public.profiles (id) on delete cascade,
  blocked uuid not null references public.profiles (id) on delete cascade,
  created_at timestamptz not null default now(),
  primary key (blocker, blocked),
  check (blocker <> blocked)
);
create index blocks_blocked_idx on public.blocks (blocked);
alter table public.blocks enable row level security;
create policy "see your blocks" on public.blocks for select to authenticated using (blocker = (select auth.uid()));
create policy "block someone" on public.blocks for insert to authenticated with check (blocker = (select auth.uid()));
create policy "unblock someone" on public.blocks for delete to authenticated using (blocker = (select auth.uid()));

create table public.friendships (
  requester uuid not null references public.profiles (id) on delete cascade,
  addressee uuid not null references public.profiles (id) on delete cascade,
  accepted boolean not null default false,
  created_at timestamptz not null default now(),
  primary key (requester, addressee),
  check (requester <> addressee)
);
-- One friendship per pair, whoever asked.
create unique index friendships_pair_idx on public.friendships (least(requester, addressee), greatest(requester, addressee));
create index friendships_addressee_idx on public.friendships (addressee);
alter table public.friendships enable row level security;

-- Helpers for the policies. They only answer about the signed-in player and one other person,
-- so nobody can ask whether two strangers are friends or blocked each other.
create function public.blocked_with(other uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.blocks
    where (blocker = (select auth.uid()) and blocked = other) or (blocker = other and blocked = (select auth.uid()))
  );
$$;

create function public.friends_with(other uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.friendships
    where accepted and ((requester = (select auth.uid()) and addressee = other) or (requester = other and addressee = (select auth.uid())))
  );
$$;
revoke execute on function public.blocked_with(uuid), public.friends_with(uuid) from public, anon;
grant execute on function public.blocked_with(uuid), public.friends_with(uuid) to authenticated;

create policy "see your friendships" on public.friendships
  for select to authenticated using ((select auth.uid()) in (requester, addressee));
create policy "send a friend request" on public.friendships
  for insert to authenticated
  with check (requester = (select auth.uid()) and not accepted and not public.blocked_with(addressee));
create policy "accept a request sent to you" on public.friendships
  for update to authenticated using (addressee = (select auth.uid())) with check (addressee = (select auth.uid()));
create policy "remove a friend or a request" on public.friendships
  for delete to authenticated using ((select auth.uid()) in (requester, addressee));
revoke update on public.friendships from anon, authenticated;
grant update (accepted) on public.friendships to authenticated;

-- ------------------------------------------------------------------ scores (server writes only)

create table public.round_tickets (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  scenario text not null check (char_length(scenario) <= 64),
  seed bigint not null,
  issued_at timestamptz not null default now(),
  used_at timestamptz
);
create index round_tickets_user_idx on public.round_tickets (user_id, issued_at desc);
alter table public.round_tickets enable row level security;
-- No policies: only the server (service role) reads and writes tickets.

create table public.scores (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  round_id uuid not null unique references public.round_tickets (id) on delete cascade,
  scenario text not null check (char_length(scenario) <= 64),
  score real not null check (score >= 0 and score <= 1000),
  stars smallint not null check (stars between 0 and 3),
  accuracy real check (accuracy between 0 and 1),
  time_to_hit real check (time_to_hit >= 0),
  overshoot real check (overshoot between 0 and 1),
  undershoot real check (undershoot between 0 and 1),
  on_target real check (on_target between 0 and 1),
  created_at timestamptz not null default now()
);
create index scores_board_idx on public.scores (scenario, created_at, score desc);
create index scores_user_idx on public.scores (user_id, created_at desc);
alter table public.scores enable row level security;
create policy "scores are public" on public.scores for select to anon, authenticated using (true);
revoke insert, update, delete on public.scores from anon, authenticated;

-- Best score per player for one exercise: today, this week, this month or all time.
create function public.leaderboard(p_scenario text, p_period text default 'all', p_limit int default 50)
returns table (place bigint, user_id uuid, username text, score real, stars smallint, accuracy real, created_at timestamptz)
language sql stable security invoker set search_path = '' as $$
  with best as (
    select distinct on (s.user_id) s.user_id, s.score, s.stars, s.accuracy, s.created_at
    from public.scores s
    where s.scenario = p_scenario
      and s.created_at >= case p_period
        when 'today' then date_trunc('day', now())
        when 'week' then date_trunc('week', now())
        when 'month' then date_trunc('month', now())
        else '-infinity'::timestamptz end
    order by s.user_id, s.score desc
  )
  select rank() over (order by b.score desc), b.user_id, p.username::text, b.score, b.stars, b.accuracy, b.created_at
  from best b join public.profiles p on p.id = b.user_id
  order by b.score desc
  limit least(greatest(p_limit, 1), 100);
$$;

-- ------------------------------------------------------------------ profile views

create table public.profile_view_log (
  viewer uuid not null references public.profiles (id) on delete cascade,
  target uuid not null references public.profiles (id) on delete cascade,
  day date not null default current_date,
  primary key (viewer, target, day)
);
create index profile_view_log_target_idx on public.profile_view_log (target);
alter table public.profile_view_log enable row level security;
-- No policies: written only by view_profile below.

-- Counts a view at most once per viewer, profile and day; your own views don't count.
create function public.view_profile(p_target uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null or (select auth.uid()) = p_target then
    return;
  end if;
  insert into public.profile_view_log (viewer, target) values ((select auth.uid()), p_target) on conflict do nothing;
  if found then
    update public.profiles set profile_views = profile_views + 1 where id = p_target;
  end if;
end $$;
revoke execute on function public.view_profile(uuid) from public, anon;
grant execute on function public.view_profile(uuid) to authenticated;

-- ------------------------------------------------------------------ groups, teams and chat

create table public.groups (
  id uuid primary key default gen_random_uuid(),
  name text not null check (char_length(name) between 1 and 32),
  owner uuid not null references public.profiles (id) on delete cascade,
  is_team boolean not null default false,
  created_at timestamptz not null default now()
);
create index groups_owner_idx on public.groups (owner);
alter table public.groups enable row level security;

create table public.group_members (
  group_id uuid not null references public.groups (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  role text not null default 'member' check (role in ('owner', 'member')),
  joined_at timestamptz not null default now(),
  primary key (group_id, user_id)
);
create index group_members_user_idx on public.group_members (user_id);
alter table public.group_members enable row level security;

create function public.is_member(g uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.group_members where group_id = g and user_id = (select auth.uid()));
$$;

create function public.is_group_owner(g uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.groups where id = g and owner = (select auth.uid()));
$$;
revoke execute on function public.is_member(uuid), public.is_group_owner(uuid) from public, anon;
grant execute on function public.is_member(uuid), public.is_group_owner(uuid) to authenticated;

create policy "members see their groups" on public.groups for select to authenticated using (public.is_member(id) or owner = (select auth.uid()));
create policy "create a group" on public.groups for insert to authenticated with check (owner = (select auth.uid()));
create policy "owner renames a group" on public.groups for update to authenticated using (owner = (select auth.uid())) with check (owner = (select auth.uid()));
create policy "owner deletes a group" on public.groups for delete to authenticated using (owner = (select auth.uid()));
revoke update on public.groups from anon, authenticated;
grant update (name, is_team) on public.groups to authenticated;

-- The owner becomes the first member.
create function public.add_group_owner() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.group_members (group_id, user_id, role) values (new.id, new.owner, 'owner');
  return new;
end $$;
revoke execute on function public.add_group_owner() from public, anon, authenticated;
create trigger on_group_created after insert on public.groups
  for each row execute function public.add_group_owner();

create policy "members see each other" on public.group_members for select to authenticated using (public.is_member(group_id));
-- The owner adds friends (never someone who blocked them).
create policy "owner adds a friend" on public.group_members for insert to authenticated
  with check (public.is_group_owner(group_id) and role = 'member'
              and public.friends_with(user_id)
              and not public.blocked_with(user_id));
create policy "leave, or owner removes" on public.group_members for delete to authenticated
  using (user_id = (select auth.uid()) or public.is_group_owner(group_id));
revoke update on public.group_members from anon, authenticated;

create table public.messages (
  id bigint generated always as identity primary key,
  group_id uuid references public.groups (id) on delete cascade,
  recipient uuid references public.profiles (id) on delete cascade,
  sender uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  body text not null check (char_length(body) between 1 and 500),
  created_at timestamptz not null default now(),
  check ((group_id is null) <> (recipient is null))
);
create index messages_group_idx on public.messages (group_id, created_at desc);
create index messages_direct_idx on public.messages (recipient, sender, created_at desc);
create index messages_sender_idx on public.messages (sender, created_at desc);
alter table public.messages enable row level security;

create policy "read your chats" on public.messages for select to authenticated
  using (sender = (select auth.uid()) or recipient = (select auth.uid()) or (group_id is not null and public.is_member(group_id)));
create policy "write to a friend or your group" on public.messages for insert to authenticated
  with check (
    sender = (select auth.uid()) and (
      (recipient is not null and public.friends_with(recipient) and not public.blocked_with(recipient))
      or (group_id is not null and public.is_member(group_id))
    )
  );
create policy "delete your own message" on public.messages for delete to authenticated using (sender = (select auth.uid()));
revoke update on public.messages from anon, authenticated;

-- At most 5 messages in 10 seconds per player.
create function public.message_rate_limit() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if (select count(*) from public.messages where sender = new.sender and created_at > now() - interval '10 seconds') >= 5 then
    raise exception 'Slow down: at most 5 messages in 10 seconds' using errcode = 'P0001';
  end if;
  return new;
end $$;
revoke execute on function public.message_rate_limit() from public, anon, authenticated;
create trigger messages_rate_limit before insert on public.messages
  for each row execute function public.message_rate_limit();

create table public.reports (
  id bigint generated always as identity primary key,
  reporter uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  target_user uuid not null references public.profiles (id) on delete cascade,
  message_id bigint references public.messages (id) on delete set null,
  reason text not null check (char_length(reason) between 1 and 300),
  created_at timestamptz not null default now()
);
create index reports_target_idx on public.reports (target_user);
create index reports_reporter_idx on public.reports (reporter);
alter table public.reports enable row level security;
create policy "report someone" on public.reports for insert to authenticated with check (reporter = (select auth.uid()));
create policy "see your reports" on public.reports for select to authenticated using (reporter = (select auth.uid()));
