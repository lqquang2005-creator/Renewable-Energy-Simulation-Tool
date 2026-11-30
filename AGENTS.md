# AGENTS.md — Energy Simulation Tool (`energy-sim`)

## 1. Project Overview
Local-first renewable energy simulation & customer offer tool (Rust + WebAssembly, deployable to Vercel).
Read `docs/SPEC.md` (if present) for requirements and `docs/DECISIONS.md` / `docs/PROGRESS.md` for confirmed formulas and current status.

## 2. Architecture
- `crates/sim-core/`: **Pure Rust** domain & calculation engine. Zero UI, browser, or Wasm dependencies. Must compile and pass `cargo test` natively.
  - `models.rs` — Domain structs (`Offer`, `OperatingAssumptions`, `VwemSeries`, `OutputMetrics`)
  - `parser.rs` — XLSX/CSV import, column mapping, validation (never mutate source data)
  - `profile.rs` — 48 half-hour daily load profile & midday dip warning
  - `engine.rs` — RTS/Direct Wire, Solar vPPA, Wind vPPA, CfD calculations (VWEM 2022–2025)
  - `summary.rs` — 4-year summary aggregation & ratios
- `crates/sim-web/`: **Frontend UI (Wasm)** built with Trunk. Calls `sim-core` only; no business formulas here.
- `assets/`: Read-only VWEM 2022–2025 datasets and 1 MWp base production curves.

## 3. Non-Negotiable Rules
1. **Workbook is authoritative:** Never guess or invent unresolved business formulas (see `docs/DECISIONS.md` and `docs/SPEC.md` Section 16). Ask or flag instead.
2. **Never silently clean input data:** Do not fill missing intervals, drop rows, or remove negative values. Flag issues as warnings/errors only.
3. **Explicit units & currency:** Always name variables with units (`_kwh`, `_mwp`, `_vnd`, `_usd`). Never hard-code exchange rates invisibly.
4. **No averaging ratios:** For 4-year summaries, sum numerators and denominators first, then divide. Never average annual percentages or `Cost per REC`.
5. **Protect customer data:** Process uploaded files client-side; only persist raw files and project records in the authenticated analyst's private Supabase project/Storage protected by RLS (`owner_id = auth.uid()`). Never log or transmit customer files to third parties or commit them to Git.
6. **Verify after edits:** Run `cargo test -p sim-core` after any core logic change.

## 4. Workflow & Context Hygiene
- Keep this file concise. Record resolved formulas in `docs/DECISIONS.md` and update `docs/PROGRESS.md` at the end of each task.
- Prefer one focused task per conversation.
