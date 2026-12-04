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
- [x] Modernize `sim-web` Shell & Theme (`crates/sim-web`: Light/Dark/System theme tokens, embedded Inter + JetBrains Mono + Phosphor icons, collapsible left sidebar + context header, `<900px` responsive layout, hairline `TableBuilder` tables, toggle switches & unit-labeled numeric inputs)
- [x] UI Phase 2 — Deep View Redesign (`crates/sim-web`: Split-Pane + drag-and-drop upload in `import_view`, Master-Detail Offer Workbench in `offers_view`, Bento 50/50 + `Load Mix`/`REC Mix` Donut chart in `results_view`, Offer pills + status segmented filter + pagination in `audit_view`)
- [x] UI Phase 3 — UX & Wasm Optimization (`crates/sim-web` & `Cargo.toml`: `00:30–24:00` & `2022–2025` plot axis formatters/tooltips + `.allow_scroll(false)`, global keyboard shortcuts `1–5`/`Ctrl+B`/`Ctrl+Enter`/`?` + Shortcuts modal, skeleton loaders, Dataset status filter & Audit slot filter, `[profile.release]` Wasm size optimization)
- [x] Fixed `handle_keyboard_shortcuts` Frame-1 `ContextImpl` `RwLock` deadlock in `crates/sim-web/src/views/shell.rs`, added headless `egui::Context::run` smoke tests across all tabs, and verified native Wayland launch + Wasm release build
- [x] Refined `sim-web` UI after Phase 3 review: separated internal Login Gate (`Sign In` / `Work Offline`) before entering workspace & `Projects`, removed `"Signed out."` status banner, removed `"(DI)"` labels, hid empty profile preview until import then centered below, made `Validation` details collapsible on click, switched 48-slot consumption profile to non-negative `BarChart` (`00:00–24:00`, `Y >= 0`), locked profile aggregation to All-Days with `Mean` / `Median`, aligned table header/row hairlines via `.clip(true)` + `hairline_table_scope`, and increased `Annual Savings` chart height & bar headroom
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
