-- Profiles you can make your own: an uploaded avatar and banner (pictures or animated GIF/WebP),
-- up to six links, up to five favourite games with hours, the stats you choose to show, and a
-- name change every 30 days. Pictures live in the public "profile-media" bucket, each player
-- writing only to their own folder; the profile may only point at its own folder.

alter table public.profiles
  add column avatar_url text,
  add column banner_url text,
  add column links jsonb not null default '[]'::jsonb,
  add column fav_games jsonb not null default '[]'::jsonb,
  add column showcase jsonb not null default '[]'::jsonb,
  add column username_changed_at timestamptz;

create function private.check_profile() returns trigger
language plpgsql set search_path = '' as $$
declare
  media text := 'https://hshcssiwdpkprootjzzu.supabase.co/storage/v1/object/public/profile-media/' || new.id::text || '/';
  e jsonb;
begin
  if new.avatar_url is not null and (left(new.avatar_url, length(media)) <> media or char_length(new.avatar_url) > 300 or new.avatar_url ~ '\.\.') then
    raise exception 'avatar must be a picture you uploaded' using errcode = '22023';
  end if;
  if new.banner_url is not null and (left(new.banner_url, length(media)) <> media or char_length(new.banner_url) > 300 or new.banner_url ~ '\.\.') then
    raise exception 'banner must be a picture you uploaded' using errcode = '22023';
  end if;
  if jsonb_typeof(new.links) <> 'array' or jsonb_array_length(new.links) > 6 then
    raise exception 'up to 6 links' using errcode = '22023';
  end if;
  for e in select * from jsonb_array_elements(new.links) loop
    if jsonb_typeof(e) <> 'object' or (e ->> 'url') is null or (e ->> 'url') !~ '^https://[A-Za-z0-9.-]+\.[A-Za-z]{2,}(/[^\s"<>]*)?$'
       or char_length(e ->> 'url') > 200 or char_length(coalesce(e ->> 'label', '')) > 24 then
      raise exception 'links must be https addresses (up to 200 characters)' using errcode = '22023';
    end if;
  end loop;
  if jsonb_typeof(new.fav_games) <> 'array' or jsonb_array_length(new.fav_games) > 5 then
    raise exception 'up to 5 favourite games' using errcode = '22023';
  end if;
  for e in select * from jsonb_array_elements(new.fav_games) loop
    if jsonb_typeof(e) <> 'object' or char_length(coalesce(e ->> 'game', '')) not between 1 and 40
       or coalesce((e ->> 'hours')::numeric, 0) not between 0 and 100000 then
      raise exception 'favourite games need a name (40 characters) and hours' using errcode = '22023';
    end if;
  end loop;
  if jsonb_typeof(new.showcase) <> 'array' or jsonb_array_length(new.showcase) > 12 then
    raise exception 'up to 12 showcase items' using errcode = '22023';
  end if;
  for e in select * from jsonb_array_elements(new.showcase) loop
    if jsonb_typeof(e) <> 'string' or char_length(e #>> '{}') > 20 then
      raise exception 'showcase items are short names' using errcode = '22023';
    end if;
  end loop;
  return new;
end $$;
revoke all on function private.check_profile() from public, anon, authenticated;

create trigger profiles_check before insert or update on public.profiles
  for each row execute function private.check_profile();

grant update (avatar_url, banner_url, links, fav_games, showcase) on public.profiles to authenticated;

-- Change your name: same rules as sign-up, not taken, once every 30 days. The name in your
-- account's metadata follows, so the app shows the new one after the next sign-in refresh.
create function public.change_username(new_name text) returns text
language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  last timestamptz;
begin
  if me is null then
    raise exception 'sign in first' using errcode = '42501';
  end if;
  if new_name !~ '^[A-Za-z0-9_]{3,20}$' then
    raise exception 'names are 3 to 20 letters, numbers or _' using errcode = '22023';
  end if;
  select username_changed_at into last from public.profiles where id = me;
  if last is not null and last > now() - interval '30 days' then
    raise exception 'you can change your name again on %', to_char(last + interval '30 days', 'YYYY-MM-DD') using errcode = '22023';
  end if;
  begin
    update public.profiles set username = new_name, username_changed_at = now() where id = me;
  exception when unique_violation then
    raise exception 'that name is taken' using errcode = '22023';
  end;
  update auth.users set raw_user_meta_data = coalesce(raw_user_meta_data, '{}'::jsonb) || jsonb_build_object('username', new_name) where id = me;
  return new_name;
end $$;
revoke all on function public.change_username(text) from public, anon;
grant execute on function public.change_username(text) to authenticated;

-- Moderation: an admin can take down someone's uploaded avatar or banner.
create function public.admin_clear_media(target uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform private.require_admin();
  update public.profiles set avatar_url = null, banner_url = null where id = target;
  delete from storage.objects where bucket_id = 'profile-media' and (storage.foldername(name))[1] = target::text;
end $$;
revoke all on function public.admin_clear_media(uuid) from public, anon;
grant execute on function public.admin_clear_media(uuid) to authenticated;

-- The bucket: public to read (profiles are public), 3 MB per file, pictures only.
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('profile-media', 'profile-media', true, 3145728, array['image/png', 'image/jpeg', 'image/gif', 'image/webp'])
on conflict (id) do nothing;

create policy "players read their own profile media" on storage.objects for select to authenticated
  using (bucket_id = 'profile-media' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "players upload their own profile media" on storage.objects for insert to authenticated
  with check (bucket_id = 'profile-media' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "players replace their own profile media" on storage.objects for update to authenticated
  using (bucket_id = 'profile-media' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "players remove their own profile media" on storage.objects for delete to authenticated
  using (bucket_id = 'profile-media' and (storage.foldername(name))[1] = (select auth.uid())::text);
