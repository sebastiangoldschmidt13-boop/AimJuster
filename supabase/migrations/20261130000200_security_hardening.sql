-- Security review fixes (2026-11-30).
--
-- 1. created_at is always the server's clock. Before, a player could insert a message with an old
--    created_at and so slip past the "5 messages in 10 seconds" limit; the same field also orders
--    friend requests, groups, blocks and reports.
-- 2. A report keeps a copy of the reported message, so deleting the message doesn't remove the
--    evidence.
-- 3. Usernames that pretend to be staff or the app are refused at sign-up.

create function private.stamp_created_at() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.created_at := now();
  return new;
end $$;
revoke execute on function private.stamp_created_at() from public, anon, authenticated;

-- "a_" so it runs before the rate-limit trigger (same-event triggers fire in name order).
create trigger a_stamp_created_at before insert on public.messages for each row execute function private.stamp_created_at();
create trigger a_stamp_created_at before insert on public.friendships for each row execute function private.stamp_created_at();
create trigger a_stamp_created_at before insert on public.groups for each row execute function private.stamp_created_at();
create trigger a_stamp_created_at before insert on public.blocks for each row execute function private.stamp_created_at();
create trigger a_stamp_created_at before insert on public.reports for each row execute function private.stamp_created_at();
create trigger a_stamp_created_at before insert on public.scores for each row execute function private.stamp_created_at();

-- Reports: keep the reported message's text. Only a message the reporter could read is copied.
alter table public.reports add column message_body text check (char_length(message_body) <= 500);

create function private.snapshot_report() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  new.message_body := null;
  if new.message_id is not null then
    select m.body into new.message_body from public.messages m
      where m.id = new.message_id
        and (m.recipient = new.reporter or m.sender = new.reporter
             or (m.group_id is not null and exists (
               select 1 from public.group_members g where g.group_id = m.group_id and g.user_id = new.reporter)));
    if new.message_body is null then
      raise exception 'You can only report a message you can see' using errcode = 'P0001';
    end if;
  end if;
  return new;
end $$;
revoke execute on function private.snapshot_report() from public, anon, authenticated;
create trigger b_snapshot_report before insert on public.reports for each row execute function private.snapshot_report();

-- Reserved usernames (case doesn't matter; citext).
alter table public.profiles add constraint username_not_reserved check (
  lower(username::text) !~ '^(admin|administrator|mod|moderator|staff|support|official|system|root|aimjuster|aimjuster_team|anthropic|claude|null|undefined|everyone|here)$'
);
