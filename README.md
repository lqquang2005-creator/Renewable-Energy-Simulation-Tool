# Energy Sim — Renewable Energy Simulation & Offer Workbench

**Energy Sim** is a local-first renewable energy modeling and customer offer analysis application written in Rust and compiled to both a native desktop binary and WebAssembly (via `egui` / `eframe` + Trunk). It helps energy analysts import customer half-hourly electricity consumption files, audit data quality without mutating raw readings, model independent or bundled renewable offers against historical **VWEM 2022–2025** market prices, and export client-ready summaries alongside full interval-level calculation traces.

- **Pure-Rust Simulation Engine (`sim-core`):** Deterministic half-hourly (`17,520` intervals/year) calculations covering **Rooftop Solar (RTS / Direct Wire)**, **Solar vPPA (CfD)**, and **Wind vPPA (CfD)**.
- **Client-Side Privacy & Sync (`sim-sync`):** Customer `.xlsx` / `.csv` files are parsed and simulated locally; optional cloud workspaces sync privately per analyst to **Supabase** (Auth + Postgres RLS + Private Storage).
- **Single-Codebase Native + Web UI (`sim-web`):** Runs identically as a Linux desktop app (`cargo run -p sim-web`) or static WebAssembly web app deployed to **Vercel**.

---

## Interface Gallery

### 1. Consumption Import, Validation & 48-Slot Daily Profile
Upload or drag-and-drop `.xlsx` / `.csv` files (or load the built-in sample dataset). Auto-detects timestamp and consumption columns, flags gaps/duplicates/leap-year intervals without altering source values, plots the 48 half-hour daily profile (`00:30–24:00`) with Mean/Median and Mon–Sat vs. Sunday overlays, and surfaces midday-dip diagnostics.

![Import and Daily Load Profile (Light Theme)](docs/screenshots/01-import-profile-light.png)

### 2. Master-Detail Offer Workbench & Global Parameters
Configure explicit global assumptions (`26,150 VND/USD` default FX, `2.00 US¢/kWh` DPPA charge, load & tariff inflators) and build multiple independent offers combining **RTS / Direct Wire**, **Solar vPPA**, and **Wind vPPA** legs with fixed VND/kWh, US¢/kWh, or retail-% discount strike pricing.

![Offers and Simulation Parameters Workbench (Light Theme)](docs/screenshots/02-offers-workbench-light.png)

### 3. Executive Results, Load/REC Mix & Multi-Year Charts (Light & Dark Themes)
Compare all modeled offers across the 4-year sum (`2022–2025`) in a clean Bento layout featuring **Load Mix** & **REC Mix** donut charts, annual savings comparison bars, KPI cards (`Cost per REC`, `RE Fulfillment`, `Electricity Cost Change %`), and one-click CSV export.

![Results Overview and Bento Charts (Light Theme)](docs/screenshots/03-results-bento-light.png)

![Results Overview and REC Mix (Dark Theme)](docs/screenshots/04-results-bento-dark.png)

### 4. Analyst Audit Trace & Interval Reconciliation
Inspect run parameters, workbook-reconciled formulas, and all `17,520` intervals per VWEM year with offer pills, year tabs (`2022–2025`), `All / Surplus / Deficit` filters, half-hour slot filtering (`0..47`), pagination, and full trace CSV download.

![Interval-Level Audit Trace (Light Theme)](docs/screenshots/05-audit-trace-light.png)

---

## Core Engineering & Financial Rules

- **Authoritative Formula Reconciliation (`docs/DECISIONS.md`):** Interval formulas and workbook parity are regression-tested in `crates/sim-core/tests/regression_tests.rs`.
- **Non-Destructive Input Validation:** Never fills missing intervals, deletes rows, or drops negative values; duplicate timestamps and non-numeric values block simulation with explicit diagnostics, while irregular gaps and Feb 29 leap-year mismatches emit warnings.
- **No Averaged Ratios in Multi-Year Summaries:** 4-year summary ratios (`Cost per vPPA REC`, `Cost per Total REC`, `Change in Electricity Cost %`) are computed strictly by summing 2022–2025 numerators and denominators first, then dividing.
- **Explicit Units & Currencies:** Quantities carry explicit suffixes (`_kwh`, `_mwp`, `_mw`, `_usd`, `_cents`) and exchange rates remain visible and configurable per run.
- **Strict Customer Data Protection:** `.gitignore` excludes `.env`, `.env.*`, `*.xlsx`, `*.xls`, and customer `*.csv` files outside `assets/` and regression fixtures.

---

## Workspace Architecture

```text
energy-sim/
├── assets/                     # Embedded VWEM 2022–2025, 1 MWp Solar/DW, Wind & TOU retail curves
├── crates/
│   ├── sim-core/               # Pure-Rust calculation engine (zero UI or Wasm dependencies)
│   │   └── src/                #   models.rs, parser.rs, profile.rs, engine.rs, summary.rs
│   ├── sim-sync/               # Cross-platform Supabase Auth, PostgREST, Storage & local cache
│   └── sim-web/                # egui/eframe + Trunk Wasm UI (theme, prefs, shell, 5 workflow views)
│       ├── assets/fonts/       #   Embedded Inter Regular/SemiBold + JetBrains Mono
│       ├── Trunk.toml          #   Trunk Wasm build target & dist config
│       └── src/views/          #   projects_view, import_view, offers_view, results_view, audit_view
├── docs/                       # SPEC.md, DECISIONS.md, PROGRESS.md, and UI screenshots
├── supabase/migrations/        # Postgres schema, RLS policies (owner_id = auth.uid()), Storage & grants
├── .github/workflows/          # Automated test + Wasm release build + Vercel production deploy
├── vercel.json                 # Wasm/JS immutable caching & Content-Type headers
└── .env.example                # Public Supabase client configuration template
```

---

## Quick Start

### Prerequisites
- Rust toolchain (`rustup`):
  ```bash
  rustup target add wasm32-unknown-unknown
  cargo install trunk --locked
  ```
- *(Optional on Linux for optimized Wasm builds)* `binaryen` (`wasm-opt`).

### 1. Run Native Desktop App
```bash
cargo run -p sim-web
```

### 2. Run Locally in Browser (WebAssembly)
```bash
trunk serve --config crates/sim-web/Trunk.toml
```

### 3. Build Release Wasm Bundle
```bash
trunk build --config crates/sim-web/Trunk.toml --release
```
Output is generated in `crates/sim-web/dist/`.

### 4. Run Automated Tests
```bash
cargo test --workspace --locked
```
Covers `sim-core` regression/validation tests, `sim-sync` unit tests, and `sim-web` component, preference, and headless multi-tab render tests.

### 5. Optional: Enable Supabase Cloud Workspace
Copy `.env.example` to `.env` and fill in your Supabase project details (public anon key only — never commit `.env` or expose `service_role`):
```bash
cp .env.example .env
```
```dotenv
SUPABASE_URL=https://your-project-ref.supabase.co
SUPABASE_ANON_KEY=your-public-anon-key
```
Apply the SQL migrations in `supabase/migrations/` (`0001_schema.sql` through `0004_grants.sql`) in order on your Supabase project. Without `.env`, the app automatically opens directly in offline local simulation mode (`Import & Profile`).

---

## Automated Deployment (GitHub Actions -> Vercel)

Pushing to `main` or `master` runs [deploy-vercel.yml](.github/workflows/deploy-vercel.yml), which verifies workspace tests, compiles the optimized Wasm bundle via Trunk, attaches [vercel.json](vercel.json), and deploys `crates/sim-web/dist/` to Vercel.

Configure these **Repository Secrets** in GitHub (**Settings -> Secrets and variables -> Actions**):
- `SUPABASE_URL`
- `SUPABASE_ANON_KEY`
- `VERCEL_TOKEN`
- `VERCEL_ORG_ID`
- `VERCEL_PROJECT_ID`

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `1` – `5` | Switch between `Projects`, `Import & Profile`, `Offers & Params`, `Results & Export`, and `Audit Trace` |
| `Ctrl + B` | Collapse / expand left navigation sidebar |
| `Ctrl + Enter` | Run 2022–2025 simulation across all configured offers |
| `?` or `F1` | Toggle keyboard shortcuts overlay |
| `Esc` | Close active dialog modal |
