-- 0004_grants.sql
-- Explicit Postgres schema/table/function privileges for the `authenticated` role.
-- Required on Supabase projects where default privileges in `public` do not auto-grant to `authenticated`.
-- Access remains strictly scoped to each user's rows via RLS policies in 0002_rls.sql.

GRANT USAGE ON SCHEMA public TO authenticated;

GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE
    public.customers,
    public.sites,
    public.consumption_datasets,
    public.offers
TO authenticated;

GRANT SELECT, INSERT, DELETE ON TABLE
    public.simulation_runs
TO authenticated;

GRANT EXECUTE ON FUNCTION public.activate_consumption_dataset(uuid) TO authenticated;
