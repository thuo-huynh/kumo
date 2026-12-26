-- The feedback board of the website. Nothing here is readable or writable directly: the page calls
-- the five functions in `public`, and the owner edits the tables in the Supabase dashboard.
-- Every name starts with `kumo_`, because the database is shared with another project.
create schema kumo_feedback;
revoke all on schema kumo_feedback from public;

create table kumo_feedback.ideas (
  id bigint generated always as identity primary key,
  title text not null check (char_length(title) between 4 and 120),
  body text not null default '' check (char_length(body) <= 4000),
  kind text not null check (kind in ('feature', 'improve', 'bug')),
  author text not null default '' check (char_length(author) <= 40),
  -- The owner sets these three.
  status text not null default 'open' check (status in ('open', 'planned', 'doing', 'done', 'declined')),
  reply text check (char_length(reply) <= 4000),
  hidden boolean not null default false,
  created_at timestamptz not null default now()
);

-- `voter` is a random id kept by one browser, not a person.
create table kumo_feedback.votes (
  idea_id bigint not null references kumo_feedback.ideas on delete cascade,
  voter uuid not null,
  created_at timestamptz not null default now(),
  primary key (idea_id, voter)
);

create table kumo_feedback.comments (
  id bigint generated always as identity primary key,
  idea_id bigint not null references kumo_feedback.ideas on delete cascade,
  body text not null check (char_length(body) <= 2000 and body ~ '\S'),
  author text not null default '' check (char_length(author) <= 40),
  hidden boolean not null default false,
  created_at timestamptz not null default now()
);
create index comments_idea on kumo_feedback.comments (idea_id);

-- Who wrote lately, to slow down spam. The address is kept only as a salted hash,
-- and the next write clears those older than a day.
create table kumo_feedback.writes (
  who text not null,
  action text not null,
  at timestamptz not null default now()
);
create index writes_who on kumo_feedback.writes (who, action, at);
create index writes_at on kumo_feedback.writes (at);
create table kumo_feedback.salt (value uuid not null default gen_random_uuid());
insert into kumo_feedback.salt default values;

alter table kumo_feedback.ideas enable row level security;
alter table kumo_feedback.votes enable row level security;
alter table kumo_feedback.comments enable row level security;
alter table kumo_feedback.writes enable row level security;
alter table kumo_feedback.salt enable row level security;

/* Counts one write of this visitor, or refuses it with HTTP 429 when there were `most` in the last hour. */
create function kumo_feedback.count_write(p_action text, p_most int) returns void
language plpgsql set search_path = '' as $$
declare
  headers json := nullif(current_setting('request.headers', true), '')::json;
  address text := coalesce(headers ->> 'cf-connecting-ip', trim(split_part(headers ->> 'x-forwarded-for', ',', 1)), '');
  visitor text;
begin
  -- One home has a whole /64 of IPv6 addresses.
  if address like '%:%' and pg_input_is_valid(address, 'inet') then
    address := network(set_masklen(address::inet, 64))::text;
  end if;
  visitor := encode(sha256(convert_to((select value::text from kumo_feedback.salt) || address, 'UTF8')), 'hex');
  perform pg_advisory_xact_lock(hashtextextended(visitor, 0));
  delete from kumo_feedback.writes where at < now() - interval '1 day';
  if (select count(*) from kumo_feedback.writes w
      where w.who = visitor and w.action = p_action and w.at > now() - interval '1 hour') >= p_most then
    raise sqlstate 'PT429' using message = 'Too many writes';
  end if;
  insert into kumo_feedback.writes (who, action) values (visitor, p_action);
end $$;

create function kumo_feedback.need_idea(p_idea bigint) returns void
language plpgsql set search_path = '' as $$
begin
  if not exists (select from kumo_feedback.ideas i where i.id = p_idea and not i.hidden) then
    raise sqlstate 'PT404' using message = 'No such idea';
  end if;
end $$;

create function public.kumo_list_ideas(p_voter uuid)
returns table (id bigint, title text, body text, kind text, author text, status text, reply text,
  created_at timestamptz, votes bigint, voted boolean, comments bigint)
language sql stable security definer set search_path = '' as $$
  select i.id, i.title, i.body, i.kind, i.author, i.status, i.reply, i.created_at,
    (select count(*) from kumo_feedback.votes v where v.idea_id = i.id),
    exists (select from kumo_feedback.votes v where v.idea_id = i.id and v.voter = p_voter),
    (select count(*) from kumo_feedback.comments c where c.idea_id = i.id and not c.hidden)
  from kumo_feedback.ideas i
  where not i.hidden
  order by i.created_at desc, i.id desc
  limit 1000
$$;

create function public.kumo_list_comments(p_idea bigint)
returns table (id bigint, body text, author text, created_at timestamptz)
language sql stable security definer set search_path = '' as $$
  select c.id, c.body, c.author, c.created_at
  from kumo_feedback.comments c join kumo_feedback.ideas i on i.id = c.idea_id
  where c.idea_id = p_idea and not c.hidden and not i.hidden
  order by c.created_at, c.id
  limit 1000
$$;

/* Adds an idea with its author's vote, and gives back its id. */
create function public.kumo_add_idea(p_voter uuid, p_title text, p_body text, p_kind text, p_author text) returns bigint
language plpgsql security definer set search_path = '' as $$
declare made bigint;
begin
  perform kumo_feedback.count_write('idea', 5);
  insert into kumo_feedback.ideas (title, body, kind, author)
  values (trim(regexp_replace(p_title, '\s+', ' ', 'g')), btrim(p_body, E' \t\r\n'), p_kind, trim(p_author))
  returning ideas.id into made;
  insert into kumo_feedback.votes (idea_id, voter) values (made, p_voter);
  return made;
end $$;

/* Votes, or takes the vote back, and gives back how many there are now. */
create function public.kumo_set_vote(p_voter uuid, p_idea bigint, p_on boolean) returns bigint
language plpgsql security definer set search_path = '' as $$
begin
  perform kumo_feedback.need_idea(p_idea);
  perform kumo_feedback.count_write('vote', 60);
  if p_on then
    insert into kumo_feedback.votes (idea_id, voter) values (p_idea, p_voter) on conflict do nothing;
  else
    delete from kumo_feedback.votes v where v.idea_id = p_idea and v.voter = p_voter;
  end if;
  return (select count(*) from kumo_feedback.votes v where v.idea_id = p_idea);
end $$;

create function public.kumo_add_comment(p_idea bigint, p_body text, p_author text) returns bigint
language plpgsql security definer set search_path = '' as $$
declare made bigint;
begin
  perform kumo_feedback.need_idea(p_idea);
  perform kumo_feedback.count_write('comment', 20);
  insert into kumo_feedback.comments (idea_id, body, author) values (p_idea, btrim(p_body, E' \t\r\n'), trim(p_author))
  returning comments.id into made;
  return made;
end $$;

revoke all on function public.kumo_list_ideas, public.kumo_list_comments, public.kumo_add_idea, public.kumo_set_vote, public.kumo_add_comment from public;
grant execute on function public.kumo_list_ideas, public.kumo_list_comments, public.kumo_add_idea, public.kumo_set_vote, public.kumo_add_comment to anon, authenticated;
