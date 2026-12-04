-- Pictures and short videos in chat: the app uploads them to the public "chat-media" bucket (each
-- player writes only into their own folder, under a random name nobody can guess) and sends the
-- address as the message. Pictures up to 8 MB and videos up to 25 MB (the bucket's cap; the app
-- checks the smaller picture limit before uploading). Deleting an account deletes its files.

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('chat-media', 'chat-media', true, 26214400,
        array['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'video/mp4', 'video/webm', 'video/quicktime'])
on conflict (id) do update set public = excluded.public, file_size_limit = excluded.file_size_limit,
  allowed_mime_types = excluded.allowed_mime_types;

create policy "chat media: upload into your own folder" on storage.objects for insert to authenticated
  with check (bucket_id = 'chat-media' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "chat media: delete your own files" on storage.objects for delete to authenticated
  using (bucket_id = 'chat-media' and (storage.foldername(name))[1] = (select auth.uid())::text);

-- An account's chat files go with it.
create function private.delete_chat_media() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  delete from storage.objects where bucket_id = 'chat-media' and (storage.foldername(name))[1] = old.id::text;
  return old;
end $$;
create trigger delete_chat_media after delete on auth.users for each row execute function private.delete_chat_media();
