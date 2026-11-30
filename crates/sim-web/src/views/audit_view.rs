use sim_core::models::IntervalStatus;

use crate::state::{build_interval_trace_csv, download_csv, AppTab, EnergySimApp};
use crate::theme::{card_frame, primary_button, TEXT_MUTED, TEXT_PRIMARY};

pub fn render_audit_view(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    if app.results.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new("Analyst Audit & Calculation Trace")
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(
                egui::RichText::new("Run a simulation first to inspect run metadata, formulas, and interval-level trace.")
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            if primary_button(ui, "Go to Offers & Params").clicked() {
                app.active_tab = AppTab::OffersParams;
            }
        });
        return;
    }

    let offer_idx = app.selected_result_idx.min(app.results.len() - 1);
    let res = &app.results[offer_idx];
    let year_idx = app.audit_year_idx.min(3);
    let annual = &res.annual[year_idx];

    // 1. Run Metadata & Formula Definitions
    card_frame().show(ui, |ui| {
        ui.label(
            egui::RichText::new("Run Metadata & Confirmed Formulas (Analyst View)")
                .size(16.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            cols[0].label(format!(
                "Uploaded File: {}",
                app.uploaded_filename.as_deref().unwrap_or("-")
            ));
            cols[0].label(format!(
                "Exchange Rate: {:.0} VND/USD",
                app.sim_params.exchange_rate_vnd_per_usd
            ));
            cols[0].label(format!(
                "DPPA Charge: {:.2} US cents/kWh",
                app.sim_params.dppa_charge_cents
            ));
            cols[0].label(format!(
                "Inflators: Cons={:.2}, Retail={:.2}, Wind={:.2}",
                app.sim_params.consumption_inflator,
                app.sim_params.retail_price_inflator,
                app.sim_params.wind_location_inflator
            ));

            cols[1].label(
                egui::RichText::new("Key Formulas:")
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            cols[1].label("• net_kwh = max(0, gross_kwh - dw_kwh)");
            cols[1].label("• cfd_cents = strike_cents - vwem_cents");
            cols[1].label("• Cost/REC (4-Yr) = -sum(savings) / sum(RECs)");
            cols[1].label("• Cost Change % = -sum(total_savings) / sum(gross_retail_cost)");
        });
    });

    ui.add_space(14.0);

    // 2. Interval-Level Trace Table
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Interval-Level Calculation Trace — {} ({})",
                    res.offer_name, annual.year
                ))
                .size(15.0)
                .strong()
                .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "Download Full Interval CSV").clicked() {
                    let csv = build_interval_trace_csv(res, year_idx);
                    download_csv(
                        &format!("audit_trace_{}_{}.csv", res.offer_id, annual.year),
                        &csv,
                    );
                }
                ui.checkbox(&mut app.audit_filter_surplus_only, "Surplus only");
                for (yi, yr) in [2022, 2023, 2024, 2025].iter().enumerate() {
                    if ui
                        .selectable_label(app.audit_year_idx == yi, format!("{yr}"))
                        .clicked()
                    {
                        app.audit_year_idx = yi;
                        app.audit_page = 0;
                    }
                }
            });
        });

        ui.add_space(8.0);

        let filtered: Vec<_> = annual
            .intervals
            .iter()
            .filter(|r| !app.audit_filter_surplus_only || r.status == IntervalStatus::Surplus)
            .collect();

        let page_size = 50;
        let total_pages = filtered.len().div_ceil(page_size).max(1);
        if app.audit_page >= total_pages {
            app.audit_page = total_pages - 1;
        }
        let start = app.audit_page * page_size;
        let end = (start + page_size).min(filtered.len());

        ui.horizontal(|ui| {
            if ui.button("<- Prev").clicked() && app.audit_page > 0 {
                app.audit_page -= 1;
            }
            ui.label(format!(
                "Page {} / {} ({} intervals)",
                app.audit_page + 1,
                total_pages,
                filtered.len()
            ));
            if ui.button("Next ->").clicked() && app.audit_page + 1 < total_pages {
                app.audit_page += 1;
            }
        });

        ui.add_space(6.0);
        egui::ScrollArea::horizontal()
            .id_salt("audit_intervals_scroll")
            .show(ui, |ui| {
                egui::Grid::new("audit_intervals_grid")
                    .striped(true)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for h in [
                            "Idx",
                            "Slot",
                            "Gross kWh",
                            "DW kWh",
                            "Net kWh",
                            "vPPA kWh",
                            "Status",
                            "VWEM c",
                            "Strike c",
                            "CfD c",
                            "Retail c",
                            "DPPA $",
                            "vPPA Sav $",
                        ] {
                            ui.label(egui::RichText::new(h).strong().size(12.0));
                        }
                        ui.end_row();

                        for r in &filtered[start..end] {
                            ui.label(format!("{}", r.interval_idx));
                            ui.label(format!("{}", r.slot_idx));
                            ui.label(format!("{:.1}", r.gross_kwh));
                            ui.label(format!("{:.1}", r.dw_kwh));
                            ui.label(format!("{:.1}", r.net_kwh));
                            ui.label(format!("{:.1}", r.vppa_kwh));
                            ui.label(format!("{:?}", r.status));
                            ui.label(format!("{:.2}", r.vwem_cents));
                            ui.label(format!("{:.2}", r.strike_cents));
                            ui.label(format!("{:.2}", r.cfd_cents));
                            ui.label(format!("{:.2}", r.retail_cents));
                            ui.label(format!("{:.2}", r.cost_dppa_usd));
                            ui.label(format!("{:.2}", r.vppa_savings_usd));
                            ui.end_row();
                        }
                    });
            });
    });
}
