-- สคีมาฐานข้อมูลสำหรับแอปพลิเคชัน "หุ่นดี" (Supabase PostgreSQL + RLS)

create table if not exists public.hoondee_profiles (
  user_id uuid primary key references auth.users(id) on delete cascade,
  display_name text not null default '',
  gender text not null check (gender in ('male', 'female')),
  age_years smallint not null check (age_years between 12 and 120),
  height_cm numeric(5,2) not null,
  start_weight_kg numeric(5,2) not null,
  current_weight_kg numeric(5,2) not null,
  target_weight_kg numeric(5,2) not null,
  waist_cm numeric(5,2),
  activity_level text not null,
  daily_calorie_target integer not null,
  protein_target_g integer not null,
  carbs_target_g integer not null,
  fat_target_g integer not null,
  water_target_glasses smallint not null default 8,
  if_protocol text not null default '16:8',
  if_enabled boolean not null default true,
  if_started_at timestamptz,
  streak_freeze_left smallint not null default 2,
  updated_at timestamptz not null default now()
);

create table if not exists public.hoondee_meal_entries (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  client_entry_id text not null,
  logged_date date not null,
  meal_slot text not null,
  title text not null,
  portion_label text not null default '',
  calories integer not null,
  protein_g numeric(6,1) not null default 0,
  carbs_g numeric(6,1) not null default 0,
  fat_g numeric(6,1) not null default 0,
  sodium_mg integer not null default 0,
  sugar_g numeric(6,1) not null default 0,
  source_kind text not null default 'manual',
  items_breakdown jsonb not null default '[]'::jsonb,
  created_at timestamptz not null default now(),
  unique (user_id, client_entry_id)
);

create index if not exists hoondee_meal_entries_user_date_idx
  on public.hoondee_meal_entries (user_id, logged_date desc);

create table if not exists public.hoondee_daily_metrics (
  user_id uuid not null references auth.users(id) on delete cascade,
  metric_date date not null,
  water_glasses smallint not null default 0,
  weight_kg numeric(5,2),
  waist_cm numeric(5,2),
  clothes_fit text,
  hunger_level smallint,
  mood_note text,
  fasting_hours numeric(4,1),
  updated_at timestamptz not null default now(),
  primary key (user_id, metric_date)
);

create table if not exists public.hoondee_meal_favorites (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  client_fav_id text not null,
  title text not null,
  portion_label text not null default '',
  calories integer not null,
  protein_g numeric(6,1) not null default 0,
  carbs_g numeric(6,1) not null default 0,
  fat_g numeric(6,1) not null default 0,
  sodium_mg integer not null default 0,
  sugar_g numeric(6,1) not null default 0,
  created_at timestamptz not null default now(),
  unique (user_id, client_fav_id)
);

create index if not exists hoondee_meal_favorites_user_idx
  on public.hoondee_meal_favorites (user_id, created_at desc);

alter table public.hoondee_profiles enable row level security;
alter table public.hoondee_meal_entries enable row level security;
alter table public.hoondee_daily_metrics enable row level security;
alter table public.hoondee_meal_favorites enable row level security;

grant usage on schema public to authenticated;
grant select, insert, update, delete on
  public.hoondee_profiles,
  public.hoondee_meal_entries,
  public.hoondee_daily_metrics,
  public.hoondee_meal_favorites
to authenticated;

revoke all on
  public.hoondee_profiles,
  public.hoondee_meal_entries,
  public.hoondee_daily_metrics,
  public.hoondee_meal_favorites
from anon;

drop policy if exists hoondee_profiles_select on public.hoondee_profiles;
create policy hoondee_profiles_select on public.hoondee_profiles
  for select to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_profiles_insert on public.hoondee_profiles;
create policy hoondee_profiles_insert on public.hoondee_profiles
  for insert to authenticated with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_profiles_update on public.hoondee_profiles;
create policy hoondee_profiles_update on public.hoondee_profiles
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_profiles_delete on public.hoondee_profiles;
create policy hoondee_profiles_delete on public.hoondee_profiles
  for delete to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_meals_select on public.hoondee_meal_entries;
create policy hoondee_meals_select on public.hoondee_meal_entries
  for select to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_meals_insert on public.hoondee_meal_entries;
create policy hoondee_meals_insert on public.hoondee_meal_entries
  for insert to authenticated with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_meals_update on public.hoondee_meal_entries;
create policy hoondee_meals_update on public.hoondee_meal_entries
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_meals_delete on public.hoondee_meal_entries;
create policy hoondee_meals_delete on public.hoondee_meal_entries
  for delete to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_metrics_select on public.hoondee_daily_metrics;
create policy hoondee_metrics_select on public.hoondee_daily_metrics
  for select to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_metrics_insert on public.hoondee_daily_metrics;
create policy hoondee_metrics_insert on public.hoondee_daily_metrics
  for insert to authenticated with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_metrics_update on public.hoondee_daily_metrics;
create policy hoondee_metrics_update on public.hoondee_daily_metrics
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_metrics_delete on public.hoondee_daily_metrics;
create policy hoondee_metrics_delete on public.hoondee_daily_metrics
  for delete to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_favs_select on public.hoondee_meal_favorites;
create policy hoondee_favs_select on public.hoondee_meal_favorites
  for select to authenticated using ((select auth.uid()) = user_id);

drop policy if exists hoondee_favs_insert on public.hoondee_meal_favorites;
create policy hoondee_favs_insert on public.hoondee_meal_favorites
  for insert to authenticated with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_favs_update on public.hoondee_meal_favorites;
create policy hoondee_favs_update on public.hoondee_meal_favorites
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

drop policy if exists hoondee_favs_delete on public.hoondee_meal_favorites;
create policy hoondee_favs_delete on public.hoondee_meal_favorites
  for delete to authenticated using ((select auth.uid()) = user_id);
