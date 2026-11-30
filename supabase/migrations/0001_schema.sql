-- 0001_schema.sql
-- Supabase Postgres schema for energy-sim (Single-Analyst Cloud Persistence)
-- Aligns with docs/DECISIONS.md and crates/sim-core/src/models.rs

-- Helper trigger function to keep updated_at current on row updates
CREATE OR REPLACE FUNCTION public.set_updated_at()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

-- 1. Customers
CREATE TABLE IF NOT EXISTS public.customers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id uuid NOT NULL DEFAULT auth.uid() REFERENCES auth.users(id) ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(trim(name)) > 0),
    notes text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_customers_owner_id ON public.customers (owner_id);

CREATE TRIGGER trg_customers_updated_at
    BEFORE UPDATE ON public.customers
    FOR EACH ROW
    EXECUTE FUNCTION public.set_updated_at();

-- 2. Sites (1 Customer -> N Sites; each Offer belongs to 1 Site)
CREATE TABLE IF NOT EXISTS public.sites (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    customer_id uuid NOT NULL REFERENCES public.customers(id) ON DELETE CASCADE,
    owner_id uuid NOT NULL DEFAULT auth.uid() REFERENCES auth.users(id) ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(trim(name)) > 0),
    location text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_sites_customer_id ON public.sites (customer_id);
CREATE INDEX IF NOT EXISTS idx_sites_owner_id ON public.sites (owner_id);

CREATE TRIGGER trg_sites_updated_at
    BEFORE UPDATE ON public.sites
    FOR EACH ROW
    EXECUTE FUNCTION public.set_updated_at();

-- 3. Consumption Datasets (Immutable versioned uploads; raw files live in Storage)
CREATE TABLE IF NOT EXISTS public.consumption_datasets (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    site_id uuid NOT NULL REFERENCES public.sites(id) ON DELETE CASCADE,
    owner_id uuid NOT NULL DEFAULT auth.uid() REFERENCES auth.users(id) ON DELETE CASCADE,
    version_no integer NOT NULL CHECK (version_no >= 1),
    label text NOT NULL DEFAULT '',
    data_year smallint,
    period_start date,
    period_end date,
    source_filename text NOT NULL CHECK (char_length(trim(source_filename)) > 0),
    storage_path text NOT NULL CHECK (char_length(trim(storage_path)) > 0),
    file_hash_sha256 text NOT NULL CHECK (file_hash_sha256 ~ '^[0-9a-f]{64}$'),
    row_count integer NOT NULL CHECK (row_count >= 0),
    status text NOT NULL CHECK (status IN ('active', 'archived', 'draft', 'superseded')),
    supersedes_dataset_id uuid REFERENCES public.consumption_datasets(id) ON DELETE SET NULL,
    change_reason text,
    column_mapping_json jsonb NOT NULL,
    validation_report_json jsonb NOT NULL,
    daily_profile_48_json jsonb NOT NULL,
    operating_assumptions_json jsonb NOT NULL,
    tariff_context_json jsonb,
    uploaded_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT uq_consumption_datasets_site_version UNIQUE (site_id, version_no),
    CONSTRAINT uq_consumption_datasets_site_id UNIQUE (site_id, id),
    CONSTRAINT chk_consumption_datasets_no_self_supersede CHECK (supersedes_dataset_id IS DISTINCT FROM id),
    CONSTRAINT chk_consumption_datasets_period_order CHECK (
        period_end IS NULL OR period_start IS NULL OR period_end >= period_start
    ),
    CONSTRAINT chk_consumption_datasets_profile_48 CHECK (
        jsonb_typeof(daily_profile_48_json) = 'array'
        AND jsonb_array_length(daily_profile_48_json) = 48
    ),
    -- Incomplete (< 17,520 rows) or blocking datasets cannot be set to active baseline
    CONSTRAINT chk_consumption_datasets_active_complete CHECK (
        status <> 'active'
        OR (
            row_count = 17520
            AND COALESCE((validation_report_json->>'is_blocking')::boolean, true) = false
        )
    )
);

CREATE INDEX IF NOT EXISTS idx_consumption_datasets_site_id
    ON public.consumption_datasets (site_id);
CREATE INDEX IF NOT EXISTS idx_consumption_datasets_owner_id
    ON public.consumption_datasets (owner_id);
CREATE INDEX IF NOT EXISTS idx_consumption_datasets_site_sha256
    ON public.consumption_datasets (site_id, file_hash_sha256);

-- Enforce at most 1 active baseline dataset per site
CREATE UNIQUE INDEX IF NOT EXISTS uq_consumption_datasets_one_active_per_site
    ON public.consumption_datasets (site_id)
    WHERE status = 'active';

CREATE TRIGGER trg_consumption_datasets_updated_at
    BEFORE UPDATE ON public.consumption_datasets
    FOR EACH ROW
    EXECUTE FUNCTION public.set_updated_at();

-- 4. Offers (Reusable across dataset versions for the same Site)
CREATE TABLE IF NOT EXISTS public.offers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    site_id uuid NOT NULL REFERENCES public.sites(id) ON DELETE CASCADE,
    owner_id uuid NOT NULL DEFAULT auth.uid() REFERENCES auth.users(id) ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(trim(name)) > 0),
    rts_config_json jsonb,
    solar_vppa_config_json jsonb,
    wind_vppa_config_json jsonb,
    version integer NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT uq_offers_site_id UNIQUE (site_id, id)
);

CREATE INDEX IF NOT EXISTS idx_offers_site_id ON public.offers (site_id);
CREATE INDEX IF NOT EXISTS idx_offers_owner_id ON public.offers (owner_id);

CREATE TRIGGER trg_offers_updated_at
    BEFORE UPDATE ON public.offers
    FOR EACH ROW
    EXECUTE FUNCTION public.set_updated_at();

-- 5. Simulation Runs (Frozen historical snapshots; omit 17,520-row intervals)
CREATE TABLE IF NOT EXISTS public.simulation_runs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    site_id uuid NOT NULL REFERENCES public.sites(id) ON DELETE CASCADE,
    offer_id uuid NOT NULL,
    consumption_dataset_id uuid NOT NULL,
    owner_id uuid NOT NULL DEFAULT auth.uid() REFERENCES auth.users(id) ON DELETE CASCADE,
    vwem_bundle_version text NOT NULL CHECK (char_length(trim(vwem_bundle_version)) > 0),
    simulation_params_json jsonb NOT NULL,
    annual_results_json jsonb NOT NULL,
    four_year_summary_json jsonb NOT NULL,
    warnings_json jsonb NOT NULL DEFAULT '[]'::jsonb,
    run_at timestamptz NOT NULL DEFAULT now(),

    -- Ensure offer and dataset always belong to the exact same site
    CONSTRAINT fk_simulation_runs_offer_same_site
        FOREIGN KEY (site_id, offer_id)
        REFERENCES public.offers(site_id, id)
        ON DELETE CASCADE,
    CONSTRAINT fk_simulation_runs_dataset_same_site
        FOREIGN KEY (site_id, consumption_dataset_id)
        REFERENCES public.consumption_datasets(site_id, id)
        ON DELETE RESTRICT,
    CONSTRAINT chk_simulation_runs_annual_4_years CHECK (
        jsonb_typeof(annual_results_json) = 'array'
        AND jsonb_array_length(annual_results_json) = 4
    )
);

CREATE INDEX IF NOT EXISTS idx_simulation_runs_offer_id
    ON public.simulation_runs (offer_id, run_at DESC);
CREATE INDEX IF NOT EXISTS idx_simulation_runs_dataset_id
    ON public.simulation_runs (consumption_dataset_id);
CREATE INDEX IF NOT EXISTS idx_simulation_runs_owner_id
    ON public.simulation_runs (owner_id);

-- Atomic helper RPC to promote a validated 17,520-row dataset to active baseline
-- and archive the previous active baseline on the same site.
CREATE OR REPLACE FUNCTION public.activate_consumption_dataset(p_dataset_id uuid)
RETURNS public.consumption_datasets
LANGUAGE plpgsql
SECURITY INVOKER
AS $$
DECLARE
    v_target public.consumption_datasets;
BEGIN
    SELECT * INTO v_target
    FROM public.consumption_datasets
    WHERE id = p_dataset_id
    FOR UPDATE;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Dataset % not found or not accessible', p_dataset_id;
    END IF;

    IF v_target.row_count <> 17520
       OR COALESCE((v_target.validation_report_json->>'is_blocking')::boolean, true) THEN
        RAISE EXCEPTION 'Only complete (17,520 rows) non-blocking datasets can become active baseline';
    END IF;

    UPDATE public.consumption_datasets
    SET status = 'archived'
    WHERE site_id = v_target.site_id
      AND status = 'active'
      AND id <> p_dataset_id;

    UPDATE public.consumption_datasets
    SET status = 'active'
    WHERE id = p_dataset_id
    RETURNING * INTO v_target;

    RETURN v_target;
END;
$$;
