-- 0002_rls.sql
-- Row Level Security (RLS) policies for single-analyst isolation (owner_id = auth.uid()).

ALTER TABLE public.customers ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.sites ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.consumption_datasets ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.offers ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.simulation_runs ENABLE ROW LEVEL SECURITY;

-- 1. customers
CREATE POLICY customers_select_own ON public.customers
    FOR SELECT USING (owner_id = (SELECT auth.uid()));

CREATE POLICY customers_insert_own ON public.customers
    FOR INSERT WITH CHECK (owner_id = (SELECT auth.uid()));

CREATE POLICY customers_update_own ON public.customers
    FOR UPDATE
    USING (owner_id = (SELECT auth.uid()))
    WITH CHECK (owner_id = (SELECT auth.uid()));

CREATE POLICY customers_delete_own ON public.customers
    FOR DELETE USING (owner_id = (SELECT auth.uid()));

-- 2. sites (must reference a customer owned by the caller)
CREATE POLICY sites_select_own ON public.sites
    FOR SELECT USING (owner_id = (SELECT auth.uid()));

CREATE POLICY sites_insert_own ON public.sites
    FOR INSERT WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.customers c
            WHERE c.id = customer_id AND c.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY sites_update_own ON public.sites
    FOR UPDATE
    USING (owner_id = (SELECT auth.uid()))
    WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.customers c
            WHERE c.id = customer_id AND c.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY sites_delete_own ON public.sites
    FOR DELETE USING (owner_id = (SELECT auth.uid()));

-- 3. consumption_datasets (must reference a site owned by the caller)
CREATE POLICY datasets_select_own ON public.consumption_datasets
    FOR SELECT USING (owner_id = (SELECT auth.uid()));

CREATE POLICY datasets_insert_own ON public.consumption_datasets
    FOR INSERT WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.sites s
            WHERE s.id = site_id AND s.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY datasets_update_own ON public.consumption_datasets
    FOR UPDATE
    USING (owner_id = (SELECT auth.uid()))
    WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.sites s
            WHERE s.id = site_id AND s.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY datasets_delete_own ON public.consumption_datasets
    FOR DELETE USING (owner_id = (SELECT auth.uid()));

-- 4. offers (must reference a site owned by the caller)
CREATE POLICY offers_select_own ON public.offers
    FOR SELECT USING (owner_id = (SELECT auth.uid()));

CREATE POLICY offers_insert_own ON public.offers
    FOR INSERT WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.sites s
            WHERE s.id = site_id AND s.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY offers_update_own ON public.offers
    FOR UPDATE
    USING (owner_id = (SELECT auth.uid()))
    WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.sites s
            WHERE s.id = site_id AND s.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY offers_delete_own ON public.offers
    FOR DELETE USING (owner_id = (SELECT auth.uid()));

-- 5. simulation_runs (immutable: no UPDATE policy)
CREATE POLICY runs_select_own ON public.simulation_runs
    FOR SELECT USING (owner_id = (SELECT auth.uid()));

CREATE POLICY runs_insert_own ON public.simulation_runs
    FOR INSERT WITH CHECK (
        owner_id = (SELECT auth.uid())
        AND EXISTS (
            SELECT 1 FROM public.sites s
            WHERE s.id = site_id AND s.owner_id = (SELECT auth.uid())
        )
    );

CREATE POLICY runs_delete_own ON public.simulation_runs
    FOR DELETE USING (owner_id = (SELECT auth.uid()));
