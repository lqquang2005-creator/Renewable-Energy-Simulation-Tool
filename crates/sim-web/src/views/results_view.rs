use egui::Color32;
use egui_plot::{Bar, BarChart, Legend, Plot};
use sim_core::models::OfferSimulationResult;

use crate::state::{build_client_export_csv, download_csv, AppTab, EnergySimApp};
use crate::theme::{
    card_frame, kpi_card, primary_button, ACCENT_BLUE, PRIMARY, TEXT_MUTED, TEXT_PRIMARY,
};

pub fn render_results_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    if app.results.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new("No simulation results yet.")
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(
                egui::RichText::new(
                    "Configure at least one offer in Step 2 and click 'Run 2022–2025 Simulation'.",
                )
                .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            if primary_button(ui, "Go to Offers & Params").clicked() {
                app.active_tab = AppTab::OffersParams;
            }
        });
        return;
    }

    // 1. Multi-Offer Comparison Summary Table
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Multi-Offer Comparison (4-Year Sum, 2022–2025)")
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "Export Selected CSV").clicked() {
                    let selected: Vec<&OfferSimulationResult> = app
                        .results
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| {
                            app.offer_drafts
                                .get(*i)
                                .map(|d| d.selected_for_export)
                                .unwrap_or(true)
                        })
                        .map(|(_, r)| r)
                        .collect();
                    let csv = build_client_export_csv(&selected);
                    download_csv("energy_sim_client_offers.csv", &csv);
                }
                if app.session.is_some()
                    && app.selected_site_id.is_some()
                    && app.loaded_dataset_id.is_some()
                {
                    ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                        if ui.button("Save Run Snapshots to Cloud").clicked() {
                            app.save_results_to_cloud(ctx);
                        }
                    });
                }
            });
        });

        if let Some((is_err, msg)) = &app.sync_status {
            ui.add_space(6.0);
            let (bg, fg) = if *is_err {
                (crate::theme::ERROR_BG, crate::theme::ERROR_TEXT)
            } else {
                (crate::theme::SUCCESS_BG, crate::theme::SUCCESS_TEXT)
            };
            crate::theme::banner_frame(bg, fg).show(ui, |ui| {
                ui.label(egui::RichText::new(msg).color(fg));
            });
        }

        ui.add_space(10.0);
        egui::ScrollArea::horizontal()
            .id_salt("comparison_table_scroll")
            .show(ui, |ui| {
                egui::Grid::new("comparison_grid")
                    .striped(true)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Export").strong());
                        ui.label(egui::RichText::new("Offer").strong());
                        ui.label(egui::RichText::new("Total Savings (USD)").strong());
                        ui.label(egui::RichText::new("vPPA Savings (USD)").strong());
                        ui.label(egui::RichText::new("Total RECs").strong());
                        ui.label(egui::RichText::new("RE Fulfillment").strong());
                        ui.label(egui::RichText::new("Cost / vPPA REC").strong());
                        ui.label(egui::RichText::new("Cost / Total REC").strong());
                        ui.label(egui::RichText::new("Cost Change %").strong());
                        ui.end_row();

                        for (idx, res) in app.results.iter().enumerate() {
                            if let Some(draft) = app.offer_drafts.get_mut(idx) {
                                ui.checkbox(&mut draft.selected_for_export, "");
                            } else {
                                ui.label("-");
                            }
                            if ui
                                .selectable_label(app.selected_result_idx == idx, &res.offer_name)
                                .clicked()
                            {
                                app.selected_result_idx = idx;
                            }
                            let s = &res.summary;
                            ui.label(fmt_usd(s.total_savings_usd));
                            ui.label(fmt_usd(s.vppa_savings_usd));
                            ui.label(format!("{:.1}", s.total_recs));
                            ui.label(format!("{:.1}%", s.total_fulfillment_pct * 100.0));
                            ui.label(fmt_opt_usd_rec(s.cost_per_vppa_rec_usd));
                            ui.label(fmt_opt_usd_rec(s.cost_per_total_rec_usd));
                            ui.label(fmt_opt_pct(s.change_in_total_electricity_cost_pct));
                            ui.end_row();
                        }
                    });
            });
    });

    ui.add_space(14.0);

    // 2. Per-Offer Annual Detail & Chart
    let idx = app.selected_result_idx.min(app.results.len() - 1);
    let res = &app.results[idx];

    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Offer Detail: {}", res.offer_name))
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (i, r) in app.results.iter().enumerate() {
                    if ui
                        .selectable_label(app.selected_result_idx == i, &r.offer_name)
                        .clicked()
                    {
                        app.selected_result_idx = i;
                    }
                }
            });
        });

        ui.add_space(10.0);
        let s = &res.summary;
        ui.horizontal_wrapped(|ui| {
            kpi_card(
                ui,
                "4-Year Total Savings",
                &fmt_usd(s.total_savings_usd),
                &format!("vPPA: {}", fmt_usd(s.vppa_savings_usd)),
            );
            kpi_card(
                ui,
                "RE Fulfillment",
                &format!("{:.1}%", s.total_fulfillment_pct * 100.0),
                &format!("{:.0} Total RECs", s.total_recs),
            );
            kpi_card(
                ui,
                "Cost per Total REC",
                &fmt_opt_usd_rec(s.cost_per_total_rec_usd),
                &format!("vPPA-only: {}", fmt_opt_usd_rec(s.cost_per_vppa_rec_usd)),
            );
            kpi_card(
                ui,
                "Electricity Cost Change",
                &fmt_opt_pct(s.change_in_total_electricity_cost_pct),
                "Negative = cost reduction",
            );
        });

        ui.add_space(14.0);

        // Annual 2022-2025 + 4-Year Sum table
        egui::ScrollArea::horizontal()
            .id_salt("annual_detail_scroll")
            .show(ui, |ui| {
                egui::Grid::new("annual_detail_grid")
                    .striped(true)
                    .spacing([20.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Metric").strong());
                        ui.label(egui::RichText::new("Unit").strong());
                        ui.label(egui::RichText::new("2022").strong());
                        ui.label(egui::RichText::new("2023").strong());
                        ui.label(egui::RichText::new("2024").strong());
                        ui.label(egui::RichText::new("2025").strong());
                        ui.label(egui::RichText::new("4-Year Sum").strong());
                        ui.end_row();

                        let a = &res.annual;
                        render_metric_row(
                            ui,
                            "Savings (vPPA)",
                            "USD",
                            [
                                fmt_usd(a[0].vppa_savings_usd),
                                fmt_usd(a[1].vppa_savings_usd),
                                fmt_usd(a[2].vppa_savings_usd),
                                fmt_usd(a[3].vppa_savings_usd),
                                fmt_usd(s.vppa_savings_usd),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Savings (RTS / Direct Wire)",
                            "USD",
                            [
                                fmt_usd(a[0].rts_savings_usd),
                                fmt_usd(a[1].rts_savings_usd),
                                fmt_usd(a[2].rts_savings_usd),
                                fmt_usd(a[3].rts_savings_usd),
                                fmt_usd(s.rts_savings_usd),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Total Savings",
                            "USD",
                            [
                                fmt_usd(a[0].total_savings_usd),
                                fmt_usd(a[1].total_savings_usd),
                                fmt_usd(a[2].total_savings_usd),
                                fmt_usd(a[3].total_savings_usd),
                                fmt_usd(s.total_savings_usd),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Fulfillment (RE %)",
                            "%",
                            [
                                format!("{:.1}%", a[0].total_fulfillment_pct * 100.0),
                                format!("{:.1}%", a[1].total_fulfillment_pct * 100.0),
                                format!("{:.1}%", a[2].total_fulfillment_pct * 100.0),
                                format!("{:.1}%", a[3].total_fulfillment_pct * 100.0),
                                format!("{:.1}%", s.total_fulfillment_pct * 100.0),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Consumption Matching",
                            "%",
                            [
                                format!("{:.1}%", a[0].matching_pct * 100.0),
                                format!("{:.1}%", a[1].matching_pct * 100.0),
                                format!("{:.1}%", a[2].matching_pct * 100.0),
                                format!("{:.1}%", a[3].matching_pct * 100.0),
                                format!("{:.1}%", s.matching_pct * 100.0),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Cost per vPPA REC",
                            "USD/REC",
                            [
                                fmt_opt_usd_rec(a[0].cost_per_vppa_rec_usd),
                                fmt_opt_usd_rec(a[1].cost_per_vppa_rec_usd),
                                fmt_opt_usd_rec(a[2].cost_per_vppa_rec_usd),
                                fmt_opt_usd_rec(a[3].cost_per_vppa_rec_usd),
                                fmt_opt_usd_rec(s.cost_per_vppa_rec_usd),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Cost per Total REC",
                            "USD/REC",
                            [
                                fmt_opt_usd_rec(a[0].cost_per_total_rec_usd),
                                fmt_opt_usd_rec(a[1].cost_per_total_rec_usd),
                                fmt_opt_usd_rec(a[2].cost_per_total_rec_usd),
                                fmt_opt_usd_rec(a[3].cost_per_total_rec_usd),
                                fmt_opt_usd_rec(s.cost_per_total_rec_usd),
                            ],
                        );
                        render_metric_row(
                            ui,
                            "Change in Electricity Cost",
                            "%",
                            [
                                fmt_opt_pct(a[0].change_in_total_electricity_cost_pct),
                                fmt_opt_pct(a[1].change_in_total_electricity_cost_pct),
                                fmt_opt_pct(a[2].change_in_total_electricity_cost_pct),
                                fmt_opt_pct(a[3].change_in_total_electricity_cost_pct),
                                fmt_opt_pct(s.change_in_total_electricity_cost_pct),
                            ],
                        );
                    });
            });

        ui.add_space(14.0);

        // Bar chart of Annual Savings (2022-2025)
        let vppa_bars: Vec<Bar> = res
            .annual
            .iter()
            .enumerate()
            .map(|(i, a)| Bar::new(i as f64 - 0.16, a.vppa_savings_usd).width(0.3).name("vPPA Savings"))
            .collect();
        let total_bars: Vec<Bar> = res
            .annual
            .iter()
            .enumerate()
            .map(|(i, a)| Bar::new(i as f64 + 0.16, a.total_savings_usd).width(0.3).name("Total Savings"))
            .collect();

        Plot::new("annual_savings_chart")
            .height(220.0)
            .legend(Legend::default())
            .x_axis_label("VWEM Year (0=2022, 1=2023, 2=2024, 3=2025)")
            .y_axis_label("Annual Savings (USD)")
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(BarChart::new(vppa_bars).name("vPPA Savings").color(ACCENT_BLUE));
                plot_ui.bar_chart(BarChart::new(total_bars).name("Total Savings").color(PRIMARY));
            });
    });

    let _ = Color32::WHITE;
}

fn render_metric_row(ui: &mut egui::Ui, metric: &str, unit: &str, vals: [String; 5]) {
    ui.label(egui::RichText::new(metric).strong());
    ui.label(egui::RichText::new(unit).color(TEXT_MUTED));
    for v in vals {
        ui.label(v);
    }
    ui.end_row();
}

fn fmt_usd(v: f64) -> String {
    format!("${v:.0}")
}

fn fmt_opt_usd_rec(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("${x:.2}"),
        None => "-".to_string(),
    }
}

fn fmt_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{:.2}%", x * 100.0),
        None => "-".to_string(),
    }
}
