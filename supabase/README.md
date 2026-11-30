# Supabase Database Setup (`energy-sim`)

## Files
- `migrations/0001_schema.sql` — 5 Postgres tables (`customers`, `sites`, `consumption_datasets`, `offers`, `simulation_runs`), constraints, indexes, `updated_at` triggers, and `activate_consumption_dataset(uuid)` RPC.
- `migrations/0002_rls.sql` — Row Level Security (`owner_id = auth.uid()`), ownership checks across foreign keys, and immutable `simulation_runs`.
- `migrations/0003_storage.sql` — Private Storage bucket `consumption-files` (50 MB limit) and per-user folder RLS (`{owner_id}/{site_id}/{sha256}_{filename}`).
- `migrations/0004_grants.sql` — Explicit `GRANT` privileges on `public` tables and `activate_consumption_dataset` RPC for `authenticated`.

## How to Apply

### Option A: Supabase Dashboard (SQL Editor)
1. Create a new project on [Supabase](https://supabase.com).
2. Open **SQL Editor** and run the 4 migration files **in order**:
   1. `supabase/migrations/0001_schema.sql`
   2. `supabase/migrations/0002_rls.sql`
   3. `supabase/migrations/0003_storage.sql`
   4. `supabase/migrations/0004_grants.sql`
3. In **Authentication → Providers**, keep **Email** enabled and create your analyst user account in **Authentication → Users**.
4. Copy **Project URL** and **anon public key** from **Project Settings → API** into a local `.env` file (based on `.env.example`; never commit `.env`).

### Option B: Supabase CLI
```bash
supabase link --project-ref <your-project-ref>
supabase db push
```
