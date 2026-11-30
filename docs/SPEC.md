# Application Specification — Technical Version for an AI Coding Agent

**Status:** Initial requirements specification. Treat the existing simulation workbook as the authority for current business formulas. Do not invent unresolved rules.

## 1. Purpose
Build a local/personal-use application to import a user-prepared electricity-consumption file, visualize a daily load profile, configure independent renewable-energy offers, simulate each offer against VWEM datasets for 2022–2025, and export an auditable customer-facing output.

## 2. User and boundaries
- Primary user: one energy data analyst; user is not a programmer.
- Prefer a simple local-first interface. Keep customer data local where practical.
- This is decision support. A human reviews assumptions and outputs before sending to a customer.
- Out of scope: raw-data cleaning, automatic factory contact, satellite verification of RTS, automatic customer emailing, and silent edits to source curves or VWEM data.

## 3. Main workflow
1. Upload `.xlsx` or `.csv`.
2. Map timestamp and `consumption` columns if auto-detection is ambiguous.
3. Validate without modifying source values.
4. Show a daily profile with 48 half-hour slots.
5. Collect operating days/year, shift count (1/2/3), lunch pattern, and existing RTS status (`yes`, `no`, `unknown`).
6. Show an RTS warning if the daily profile has a midday dip; do not automatically conclude RTS exists.
7. Create one or more independent offers, each containing any subset of RTS, Solar vPPA, and Wind vPPA.
8. Collect project sizes and applicable prices/strike prices.
9. Run all VWEM years 2022, 2023, 2024, 2025 in one run.
10. Show annual results and four-year summary; preview and export output.

## 4. Input data contract
Required logical columns:
- `timestamp`: date/time at 30-minute intervals.
- `consumption`: numeric value in the source model's required unit.

Optional columns (date/month/hour/day-of-week/etc.) are metadata unless a confirmed workbook formula requires them.

Expected normal-year size: `365 * 24 * 2 = 17,520` half-hour intervals. There are 48 slots per day.

Rules:
- Recognize `consumption` case-insensitively after trimming whitespace.
- Detect timestamp columns using common datetime formats; ask the user if multiple candidates exist.
- Do not fill missing readings, delete rows, remove negative values, or infer data.
- Flag duplicate timestamps, missing intervals, irregular intervals, nonnumeric values, unexpected row counts, and unclear units.
- Do not assume all years contain 17,520 intervals; leap-year and timestamp policies require confirmation.
- Preserve source values and report the uploaded filename plus validation results.
- Do not infer units solely from a column name.

## 5. Daily profile
- Horizontal axis: 48 half-hour-of-day slots.
- Vertical axis: consumption.
- The chart informs human interpretation; it must not automatically assign shift times.
- Confirm aggregation method (e.g., mean/median across days; weekday-only vs all days) before hard-coding it.
- A pronounced midday dip triggers a warning that RTS may reduce grid-metered consumption during solar hours. This is a warning, not a classification.

## 6. Operating assumptions
Collect:
- `operating_days_per_year`: integer.
- `shift_count`: enum `1 | 2 | 3`.
- `lunch_pattern`: enum `no_significant_change | significant_change`.
- `existing_rts_status`: enum `yes | no | unknown`.

Weekly schedules and special operating patterns may need separate user confirmation. Do not infer them from operating days/year alone without approval.

## 7. Offer model
Every offer is independent and can contain RTS only, Solar vPPA only, Wind vPPA only, or any combination.

### 7.1 RTS / Direct Wire
Confirmed concept:
- RTS offsets load directly behind the meter.
- Remaining load is purchased from EVN at applicable retail assumptions.
- Shared base Direct Wire production curve represents 1 MWp.
- Scale linearly: `scaled_dw_production = base_dw_production_1_mwp * rts_project_size_mwp`.

Must verify in workbook:
- units and interval alignment;
- whether production is clipped at consumption;
- how export, if any, is handled;
- exact interval-level savings formula.

### 7.2 Solar vPPA
Confirmed concept:
- Settlement is separate under the existing CfD logic.
- It is not a direct subtraction from meter consumption.
- User enters project size and customer-specific strike price.
- Reuse shared base Solar production curve and scale by project size.
- Preserve workbook CfD logic, including VWEM series, units, sign convention, and time alignment.

### 7.3 Wind vPPA
Confirmed concept:
- Settlement is separate under the existing CfD logic.
- User enters project size and applicable strike price.
- Reuse shared base Wind production curve and scale by project size.
- Preserve workbook's existing CfD formula and timestamp alignment.

## 8. VWEM multi-year behavior
- Model has historical VWEM datasets for 2022, 2023, 2024, 2025.
- Treat them as maintained inputs; do not ask the user to swap them manually for each run.
- Keep prepared customer consumption and applicable base production curves fixed across the four runs, as confirmed by the user.
- Replace only the VWEM series with the matching year and calculate each year's results.
- Return four annual result sets and a four-year summary.
- Never average the four VWEM years into one representative year.
- Do not overwrite source VWEM data.
- Missing/invalid VWEM intervals must trigger a clear error or warning, not fabricated values.

## 9. Prices and currency
- Exchange rate discussed for the current workflow: `1 USD = 26,150 VND`.
- Make the exchange rate explicit/configurable; do not hard-code it invisibly.
- User enters customer-specific strike prices and other applicable prices.
- Display units and currency clearly. Do not treat illustrative prices mentioned in discussion as universal defaults.
- Confirm whether retail price is entered directly, derived from tariff/bill data, or calculated by existing workbook logic.

## 10. Savings and output metrics

### 10.1 Baseline and combined offer
- Baseline represents customer electricity cost before solutions.
- RTS reduces grid purchases directly.
- vPPA settlements are calculated separately under CfD logic.
- Avoid double-counting RTS savings and vPPA settlements.
- Remaining consumption after RTS remains purchased from EVN under applicable retail assumptions.
- Preserve the existing workbook's order of operations and tariff logic after formula reconciliation.

### 10.2 Change in electricity cost
Confirmed formula:
`change_in_electricity_cost = - savings / retail_cost_before_solutions`

Example: baseline cost USD 100,000 and savings USD 18,000 gives `-18%`, meaning electricity cost decreases by 18%.

For a multi-year summary, use:
`change_sum = - sum(annual_savings) / sum(annual_baseline_retail_cost)`
when baseline costs differ by year. Do not assume `4 * one_year_baseline` unless the workbook explicitly intends that assumption.

### 10.3 Cost per REC
Formulas identified in the workbook discussion:
- `cost_per_vppa_rec = - vppa_savings / vppa_recs`
- `cost_per_total_rec = - (vppa_savings + direct_wire_savings) / (vppa_recs + direct_wire_recs)`

Workbook-specific cell equivalents mentioned:
- `=-M2/M4`
- `=-(M2+D8)/(M4+D10/1000)`

Replace cell references with named variables in code. Confirm cell mappings before implementation. The unit convention discussed is `1 REC = 1,000 kWh`; verify the units of each source variable before conversion.

Four-year summary:
`cost_per_rec_sum = - total_applicable_savings / total_applicable_recs`

Do not sum annual ratios. Confirm whether output includes vPPA-only Cost per REC, total-portfolio Cost per REC, or both.

### 10.4 Summary aggregation
- Sum additive monetary values when appropriate.
- Recalculate ratios/percentages from aggregate numerators and denominators.
- Do not sum annual percentages or annual unit costs.
- Keep annual 2022–2025 values visible next to the summary.
- Define an aggregation rule for every output row.

## 11. Client-facing output
- Follow the user's sample output structure.
- Show solution savings by year 2022–2025 and a four-year summary.
- Include agreed indicators such as Cost per REC and Change in electricity cost.
- Show currencies, units, percentage signs, and sign conventions explicitly.
- Preview before export.
- Keep technical warnings/audit details in an analyst-only section unless approved for the customer-facing view.
- Do not claim full formula parity until every output row is mapped and regression-tested.

## 12. Validation and auditability
- Validate required fields, timestamps, units, project sizes, strike prices, and time alignment.
- Flag missing/duplicate/irregular intervals; do not silently repair.
- Record assumptions, source filename, model/config version, VWEM year, warning list, and run time.
- Provide a calculation detail view for formula tracing.
- Never overwrite the original input file or source VWEM/production curves.

## 13. Suggested architecture (implementation suggestion)
A beginner-friendly local app can use:
- UI: Streamlit or comparable local web UI.
- Data: Python + pandas.
- Excel I/O: openpyxl/pandas.
- Charts: Plotly or equivalent.
- Model inputs: versioned local files for VWEM and base production curves.
- Tests: unit tests for formulas and regression tests against known workbook results.

Separate modules for input validation, profile chart, offer configuration, simulation engine, summary aggregation, export, and audit log. Do not build cloud hosting, multi-user authentication, or a database unless later required.

## 14. MVP checklist
1. Import prepared XLSX/CSV.
2. Map timestamp and consumption columns.
3. Validate without changing source data.
4. Plot 48-slot profile.
5. Collect operating assumptions and RTS status.
6. Configure independent offers and solution sizes.
7. Scale shared production curves.
8. Run VWEM 2022–2025 in one execution.
9. Show annual outputs and four-year summary.
10. Export client-facing output.
11. Provide audit/calculation trace.
12. Regression-test against the existing workbook.

## 15. Acceptance criteria
- Valid 17,520-row half-hourly file loads successfully.
- Daily chart shows 48 slots.
- No silent filling/deleting of source readings.
- User can select RTS `yes`, `no`, or `unknown`.
- Midday dip can trigger a warning but does not automatically classify RTS.
- Offers can contain any combination of the three solutions.
- Project size scales the corresponding base curve.
- One run calculates all four VWEM years with consumption/production curves held fixed as specified.
- Output includes four annual results and four-year summary.
- Change in electricity cost uses the confirmed negative ratio.
- Cost per REC uses verified REC definitions and aggregate-ratio logic.
- Results match the workbook within an agreed tolerance for regression cases.
- User can preview before exporting.

## 16. Open questions — do not guess
1. Formula/cell mapping for every row in the client-facing output.
2. Exact REC definitions, denominator, units, and sign convention.
3. Exact units and resolution of production curves and VWEM series.
4. Whether Direct Wire production is capped at consumption or export is modeled.
5. Mapping of historical VWEM timestamps to customer timestamps.
6. Exact calendar alignment when reusing consumption/production profiles across years.
7. How retail electricity cost is calculated and whether it varies by year.
8. Whether exchange rate is fixed or editable per run.
9. Leap-year, timezone, missing-interval, and duplicate-interval policy.
10. Exact output template and export format.
11. Whether REC output should show vPPA-only, total portfolio, or both.
12. Treatment of taxes, fees, grid charges, or other bill components.

## 17. Required procedure for the coding agent
Before implementing calculation formulas:
1. Inspect the source workbook, sheets, formulas, named ranges, and source data.
2. Map every output row to its workbook formula.
3. Replace cell references with named variables and document units.
4. Create regression cases from existing offers and annual outputs.
5. Implement and unit-test formula functions.
6. Compare application results with workbook results for 2022–2025.
7. Flag unresolved formulas instead of guessing.
8. Build the final customer-facing export only after formula parity is demonstrated.

**Source workbook remains authoritative for existing calculations unless the user approves a business-rule change.**
