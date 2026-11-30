-- The policy helpers move to a schema the Data API doesn't expose, so they can't be called as
-- /rest/v1/rpc/... endpoints (Supabase advisor 0029). Policies keep working: they refer to the
-- functions themselves, not their names. view_profile stays public on purpose (the app calls it).

create schema if not exists private;
revoke all on schema private from public, anon;
grant usage on schema private to authenticated;

alter function public.blocked_with(uuid) set schema private;
alter function public.friends_with(uuid) set schema private;
alter function public.is_member(uuid) set schema private;
alter function public.is_group_owner(uuid) set schema private;

-- Reports point at a message; index it so deleting messages stays fast.
create index reports_message_idx on public.reports (message_id);
