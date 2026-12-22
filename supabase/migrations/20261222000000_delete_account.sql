-- "Delete my account" in the app, and a repair.
--
-- Supabase refuses `delete from storage.objects` in SQL (files must go through the Storage API, or
-- they stay behind in the bucket). private.delete_chat_media did exactly that after every account
-- deletion, so deleting any account failed, and so did admin_clear_media.
--
-- Now: the app removes the player's own files through the Storage API, then calls
-- delete_my_account(), which refuses while files are left. Everything else (profile, friends,
-- messages, scores, groups, reports) goes with the account through its foreign keys.

drop trigger if exists delete_chat_media on auth.users;
drop function if exists private.delete_chat_media();

-- Deleting files through the API also needs to see them.
create policy "chat media: see your own files" on storage.objects for select to authenticated
  using (bucket_id = 'chat-media' and (storage.foldername(name))[1] = (select auth.uid())::text);

create function public.delete_my_account() returns void
language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
begin
  if me is null then
    raise exception 'sign in first' using errcode = '42501';
  end if;
  if exists (select 1 from storage.objects
             where bucket_id in ('chat-media', 'profile-media') and (storage.foldername(name))[1] = me::text) then
    raise exception 'some of your pictures are still there: try again' using errcode = '55000';
  end if;
  delete from auth.users where id = me;
end $$;
revoke all on function public.delete_my_account() from public, anon;
grant execute on function public.delete_my_account() to authenticated;

-- Moderation: taking down an avatar or banner clears it from the profile at once. The file itself
-- is removed in the dashboard (Storage, profile-media, the player's folder).
create or replace function public.admin_clear_media(target uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform private.require_admin();
  update public.profiles set avatar_url = null, banner_url = null where id = target;
end $$;
revoke all on function public.admin_clear_media(uuid) from public, anon;
grant execute on function public.admin_clear_media(uuid) to authenticated;
