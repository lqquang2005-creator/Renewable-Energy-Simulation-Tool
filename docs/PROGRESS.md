# Project Progress — `energy-sim`

## Current Phase
- [x] Project structure & Cargo workspace initialized
- [x] Copy/save `SPEC.md` into `docs/SPEC.md`
- [x] Install Rust toolchain (`rustup`, `wasm32-unknown-unknown`, `trunk`)
- [x] Resolve Section 16 open questions from source workbook -> `docs/DECISIONS.md`
- [x] Extract authoritative datasets (VWEM 2022–2025, Solar/DW 1 MWp, Wind speed & power curve, TOU retail tariff) into `assets/`
- [x] Implement `sim-core` (`models`, `parser`, `profile`, `engine`, `summary`) + regression tests
- [x] Implement `sim-web` (`egui`/`eframe` + Trunk Wasm UI) connected to `sim-core`
- [x] Design & create Supabase Cloud DB migrations (`supabase/migrations/0001_schema.sql`, `0002_rls.sql`, `0003_storage.sql`) and align `docs/DECISIONS.md` / `AGENTS.md`
- [x] Apply migrations to Supabase Cloud project & implement `crates/sim-sync` (Auth, PostgREST, Storage, Linux cache + native/Wasm checks)
- [x] Integrate `sim-sync` into `sim-web` (`egui`/`eframe` Linux App + Web Wasm) with login, project/site/dataset browser, and offer/run sync
- [x] Prepare Web release & CI/CD deployment (`Trunk.toml`, `vercel.json`, `.github/workflows/deploy-vercel.yml`, `.gitignore` CSV exceptions, verified `trunk build --release`)
- [ ] Push repository to GitHub, configure GitHub Secrets (`SUPABASE_*`, `VERCEL_*`), and trigger first automated Vercel production deploy

## MVP Checklist (from Spec Section 14)
1. [x] Import prepared XLSX/CSV (`sim-core::parser` + UI)
2. [x] Map timestamp and consumption columns (`sim-core::parser::detect_columns` + UI)
3. [x] Validate without changing source data (`sim-core::parser::parse_and_validate` + UI)
4. [x] Plot 48-slot daily load profile (`sim-core::profile` + `egui_plot` UI)
5. [x] Collect operating assumptions and RTS status (`yes` / `no` / `unknown`)
6. [x] Configure independent offers (RTS, Solar vPPA, Wind vPPA) & project sizes
7. [x] Scale shared 1 MWp production curves (`sim-core::engine`)
8. [x] Run VWEM 2022–2025 in one execution (`sim-core::engine::simulate_offer`)
9. [x] Show annual outputs and four-year summary (`sim-core::summary` + comparison & detail views)
10. [x] Preview and export client-facing output (CSV export for selected offers)
11. [x] Provide audit / calculation trace view (`sim-web` Audit Trace tab + full interval CSV export)
12. [x] Regression-test against the existing workbook (`DI - solar vPPA.xlsx` & `Terumo - 2MW - vPPA Wind.xlsx`)

## Post-MVP Planning & Architecture Notes
- [x] Finalized business rules & local-first DB schema blueprint for multi-year consumption updates (`Customer -> Site -> ConsumptionDataset -> Offer -> SimulationRun`) in `docs/DECISIONS.md`.
