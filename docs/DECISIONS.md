# Decisions & Formula Reconciliation (`docs/DECISIONS.md`)

> Record confirmed answers from the authoritative Excel workbook and design alignment here before implementing formulas in `crates/sim-core`.

## Confirmed Design & UX Decisions
- **UI Framework (`crates/sim-web`):** `egui` / `eframe` (pure Rust immediate-mode UI compiled to Wasm via Trunk).
- **Exchange Rate Policy:** Default `1 USD = 26,150 VND`, editable per simulation run, and recorded in the audit log.
- **REC Output Scope:** Display both vPPA-only `Cost per REC` and total-portfolio (`vPPA + Direct Wire`) `Cost per REC` side-by-side when RTS/Direct Wire is part of the offer.
- **Daily Load Profile (48 slots):** Default to mean across all days, with UI toggles for mean/median and all-days vs weekday/weekend overlay.
- **Data Quality & Leap-Year Policy:** Block simulation on duplicate timestamps, missing timestamps, or non-numeric consumption values; warn on irregular/missing intervals without modifying source data; align 2024 leap-year Feb 29 against workbook rules (to be verified in workbook).
- **Multi-Offer Workflow:** Configure multiple independent offers in one session, show a side-by-side comparison summary table + per-offer 2022–2025 detail tabs, and let the analyst select which offer(s) to export.
- **Audit / Calculation Trace View:** Analyst-only tab showing run metadata (filename, warnings, exchange rate, assumptions), formula definitions, intermediate annual totals, and a downloadable/inspectable sample of interval-level calculations.

## Confirmed Business Formulas (Reconciled from `DI - solar vPPA.xlsx` & `Terumo - 2MW - vPPA Wind.xlsx`)

### 1. Interval-Level Simulation (`17,520` half-hour intervals/year, currency: USD & US cents/kWh)
- **Gross Consumption (`kWh`):** `gross_kwh = raw_consumption_kwh * consumption_inflator` (default `1.0`).
- **RTS / Direct Wire Production (`kWh`):** `dw_kwh = base_dw_1mwp_kwh * dw_size_mwp`.
- **Net Consumption (`kWh`):** `net_kwh = max(0.0, gross_kwh - dw_kwh)` (no grid export modeled).
- **vPPA Production (`kWh`):**
  - *Solar vPPA:* `vppa_kwh = base_solar_1mwp_kwh * solar_size_mwp` (reuses 1 MWp solar curve).
  - *Wind vPPA:* `vppa_kwh = power_curve_lookup(round(windspeed_ms)) * wind_size_mw / 2.0` (divide by 2 for 30-min interval).
- **Surplus / Deficit:** `surplus_kwh = vppa_kwh - net_kwh`:
  - `Surplus` if `vppa_kwh > net_kwh`
  - `Deficit` if `vppa_kwh < net_kwh`
  - `Adequate` if `vppa_kwh == net_kwh`
- **CfD (`US cents/kWh`):** `cfd_cents = strike_price_cents - vwem_cents` (where `strike_price_cents = strike_price_vnd / exchange_rate * 100.0`, or derived via `% discount` from retail tariff).
- **DPPA Charge:** `2.0 US cents/kWh` (configurable).
- **DPPA Customer Cost (`USD` per interval):**
  - *If `Surplus` (`vppa_kwh > net_kwh`):*
    `cost_dppa_usd = (net_kwh * vwem_cents + net_kwh * dppa_charge_cents + net_kwh * cfd_cents + surplus_kwh * cfd_cents) / 100.0`
    *(Note: `net_kwh * cfd_cents + surplus_kwh * cfd_cents == vppa_kwh * cfd_cents`)*
  - *If `Deficit` or `Adequate` (`vppa_kwh <= net_kwh`):*
    `cost_dppa_usd = (vppa_kwh * vwem_cents + vppa_kwh * dppa_charge_cents + vppa_kwh * cfd_cents + (net_kwh - vppa_kwh) * retail_cents) / 100.0`
- **Retail Baseline Costs (`USD` per interval):**
  - `net_retail_cost_usd = net_kwh * retail_cents / 100.0`
  - `gross_retail_cost_usd = gross_kwh * retail_cents / 100.0`
- **Savings (`USD` per interval):**
  - `vppa_savings_usd = net_retail_cost_usd - cost_dppa_usd`
  - `rts_savings_usd = dw_kwh * (retail_cents - rts_tariff_cents) / 100.0` (with optional manual annual override for existing RTS when tariff is unknown).
  - `total_savings_usd = vppa_savings_usd + rts_savings_usd`
- **Consumption Matching (`kWh`):** `matched_kwh = min(net_kwh, vppa_kwh)`; `matching_pct = sum(matched_kwh) / sum(vppa_kwh)`.

### 2. Annual & 4-Year Summary Metrics (No Averaging Ratios!)
- **RECs (`1 REC = 1,000 kWh`):**
  - `vppa_recs = sum(vppa_kwh) / 1000.0`
  - `dw_recs = sum(dw_kwh) / 1000.0`
- **Fulfillment (`RE %`):** `sum(vppa_kwh + dw_kwh) / sum(gross_kwh)` (and separate `vppa_fulfillment` / `dw_fulfillment`).
- **Cost per REC (`USD/REC`):**
  - `cost_per_vppa_rec = -sum(vppa_savings_usd) / sum(vppa_recs)`
  - `cost_per_total_rec = -sum(total_savings_usd) / sum(vppa_recs + dw_recs)`
  - *4-Year Sum:* `-sum_4yr(savings) / sum_4yr(recs)` (replaces workbook `AVERAGE(2022:2025)`).
- **Change in Electricity Cost (`%`):**
  - *Total portfolio (RTS + vPPA):* `-sum(total_savings_usd) / sum(gross_retail_cost_usd)` (uses Gross Baseline before any solution).
  - *vPPA-only vs Net Baseline (optional secondary metric):* `-sum(vppa_savings_usd) / sum(net_retail_cost_usd)`.
  - *4-Year Sum:* `-sum_4yr(savings) / sum_4yr(baseline_cost)` (replaces workbook `AVERAGE(2022:2025)`).

## Open Questions (Spec Section 16 — Status)
1. **Output row formula/cell mapping:** _Resolved above (mapped from `Half-hourly Analysis`, `Wind vPPA`, `Sensitivity`, and PPTX offers)_
2. **Exact REC definitions, denominator, units, sign convention:** _Resolved (`1 REC = 1,000 kWh`, negative USD/REC for savings)_
3. **Production curves & VWEM series units and resolution:** _Resolved (30-min, 17,520 rows/yr; VWEM in US cents/kWh; DW/Solar in kWh per 1 MWp; Wind via m/s + power curve / 2)_
4. **Direct Wire production capping / export handling:** _Resolved (`net_kwh = max(0, gross_kwh - dw_kwh)`, no export modeled)_
5. **Mapping historical VWEM timestamps to customer timestamps:** _Resolved (17,520 positional 30-min intervals per year)_
6. **Calendar alignment across 2022–2025 (including leap year 2024):** _Resolved in datasets (17,520 rows/yr); warn on customer file leap-year mismatch_
7. **Retail electricity cost calculation:** _Resolved (48-slot TOU table: Weekday vs Sunday, scaled by configurable `retail_price_inflator`, default `1.0`)_
8. **Exchange rate policy:** _Confirmed: Default `1 USD = 26,150 VND`, editable per run_
9. **Missing-interval, duplicate-interval, timezone policy:** _Confirmed validation behavior (block duplicates/non-numeric, warn irregular/missing)_
10. **Client-facing output template & export format:** _Mapped from `Terumo 2.6 MW - vPPA Wind.pptx` & `DI - Offer - new Consumption.pptx` (annual 2022–2025 + 4-year Sum table)_
11. **REC output scope:** _Confirmed: Both vPPA-only and total-portfolio when RTS is present_
12. **Taxes, fees, grid charges treatment:** _Included via `DPPA Charge` (`2 US cents/kWh`, configurable); no separate VAT modeled in workbook_

## Confirmed Persistence & Multi-Year Consumption Rules (Supabase Cloud DB Design)

> Confirmed design for multi-device persistence (Linux Desktop App + Vercel Web App) via **Supabase Cloud** for a single analyst. Computation continues to run 100% client-side in `sim-core`; raw customer files and metadata are stored privately per user in Supabase Cloud protected by Auth + Row Level Security (RLS).

### 1. Core Principles & Confirmed Business Rules
- **Deployment & Sync Scope:** **Supabase Cloud** (Postgres + Private Storage + Auth) shared between the Linux desktop app and the Vercel web app for **1 analyst** (`owner_id = auth.uid()`). Standard datasets (`VWEM 2022–2025`, 1 MWp Solar/DW, Wind curves, TOU retail tariff) remain embedded in `assets/`, while DB records store `vwem_bundle_version` (e.g., `vwem_2022_2025_v1`).
- **Hierarchy (`1 Customer -> N Sites -> N Offers`):** Each `Offer` belongs to exactly **1 `Site` (factory/meter)**. Multi-site aggregation into a single vPPA is out of scope.
- **Immutable Versioning (No Overwrite):** Historical consumption files (e.g., `2025`) are never updated or deleted when a newer year's file (e.g., `2026`) is uploaded. Every upload creates a new `ConsumptionDataset` snapshot; raw `.xlsx`/`.csv` files are stored in a private Supabase Storage bucket (`consumption-files`) rather than inserting 17,520 interval rows into Postgres.
- **Single Active Baseline per Site:** A `Site` has at most **1 `Active` baseline** `ConsumptionDataset` at any time. Activating a new baseline (e.g., `2026`) automatically transitions the prior active baseline (e.g., `2025`) to `Archived` (read-only). Other non-active versions use `Draft` (e.g., incomplete/what-if) or `Superseded` (replaced by a corrected upload via `supersedes_dataset_id` + `change_reason`).
- **Incomplete File Handling (`< 17,520` rows):** Uploading a file with fewer than `17,520` intervals is **allowed with a warning** (`UNEXPECTED_ROW_COUNT`) without silently filling or interpolating missing values. However, files with `row_count != 17,520` or blocking validation errors **cannot be set to `active`** — they may only be saved as `draft` or `archived` for profile inspection / record keeping (`engine::simulate_offer` continues to block simulation when `< 17,520`).
- **Period-Specific Factory Context (`ConsumptionDataset` vs `Site`):** Attributes that change alongside a new load dataset — `OperatingAssumptions` (`operating_days_per_year`, `shift_count`, `lunch_pattern`, `existing_rts_status`), retail tariff/price baseline context, `ColumnMapping`, and 48-slot preview profile (`daily_profile_48_json`) — are stored on `ConsumptionDataset` rather than overwritten on `Site`.
- **Offer Reuse & Frozen Runs (`Option A`):** Existing `Offer` definitions remain reusable across dataset versions.
  - Existing `SimulationRun` records stay permanently linked to their original `(site_id, offer_id, consumption_dataset_id)` with frozen inputs (`SimulationParams`, including `consumption_inflator`) and outputs so prior customer quotes remain reproducible.
  - `annual_results_json` in `simulation_runs` stores only the 4 annual aggregate metrics (omitting the 17,520-row `intervals` trace, which is recomputed locally on demand from the cached/Storage source file).
  - When a new baseline (`2026`) becomes `Active`, the analyst can trigger **"Re-run on new baseline"** under the same `Offer` to create a new `SimulationRun` linked to `2026`, enabling direct side-by-side comparison (`2025` vs `2026` for the same Offer).

### 2. Logical Entity Model (Supabase Postgres + Storage Schema)
- **`customers`**: `id`, `owner_id`, `name`, `notes`, `created_at`, `updated_at`
- **`sites`**: `id`, `customer_id`, `owner_id`, `name`, `location`, `created_at`, `updated_at`
- **`consumption_datasets`**: `id`, `site_id`, `owner_id`, `version_no`, `label`, `data_year`, `period_start`, `period_end`, `source_filename`, `storage_path`, `file_hash_sha256`, `row_count`, `status` (`active` | `archived` | `draft` | `superseded`), `supersedes_dataset_id`, `change_reason`, `column_mapping_json`, `validation_report_json`, `daily_profile_48_json`, `operating_assumptions_json`, `tariff_context_json`, `uploaded_at`, `updated_at`
  - Enforce uniqueness: at most one row with `status = 'active'` per `site_id`.
  - Enforce completeness for active baseline: `status = 'active'` requires `row_count = 17520` and `validation_report_json->>'is_blocking' = 'false'`.
- **Supabase Storage (`consumption-files`, private bucket):** stores raw `.xlsx`/`.csv` files at `{owner_id}/{site_id}/{file_hash_sha256}_{source_filename}` (with local disk cache on Linux).
- **`offers`**: `id`, `site_id`, `owner_id`, `name`, `rts_config_json`, `solar_vppa_config_json`, `wind_vppa_config_json`, `version`, `created_at`, `updated_at`
- **`simulation_runs`**: `id`, `site_id`, `offer_id`, `consumption_dataset_id`, `owner_id`, `vwem_bundle_version`, `simulation_params_json` (`exchange_rate_vnd_per_usd`, `dppa_charge_cents`, `consumption_inflator`, `retail_price_inflator`, `wind_location_inflator`), `annual_results_json` (without `intervals`), `four_year_summary_json`, `warnings_json`, `run_at`
  - Enforce composite FKs `(site_id, offer_id)` and `(site_id, consumption_dataset_id)` so a run cannot mix offers and datasets across different sites.

### 3. Upload Workflow When a New Year File (e.g., `2026`) Arrives
1. **Ingest & Deduplicate:** Compute `file_hash_sha256`; warn if the exact file already exists for the site. Run `parser` validation without mutating source values; warn if `row_count != 17,520`, leap-year Feb 29, or missing/irregular intervals.
2. **Diff Against Current Active Baseline (`2025`):** Compare date range, total consumption (`kWh` delta %), and 48-slot daily load shape (`daily_profile_48_json`, e.g., shift changes or new/removed midday dip).
3. **Explicit Analyst Choice:** Prompt the analyst to either *(a)* save as new `Active` baseline (only if `row_count == 17,520` and non-blocking, archiving `2025` and confirming updated `OperatingAssumptions` / tariff context), *(b)* save as `Draft` scenario, or *(c)* upload a corrected file (`supersedes_dataset_id`) and transition the erroneous prior upload to `Superseded` with `change_reason`.
4. **Offer Impact & Re-run:** Flag older `SimulationRun`s as computed on an archived baseline (`2025`), and offer a one-click **"Re-run Offers on `2026` Baseline"** action that creates new `SimulationRun` rows without touching `2025` history.
