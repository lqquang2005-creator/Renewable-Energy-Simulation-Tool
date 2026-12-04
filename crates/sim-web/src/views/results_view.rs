use egui::{Align, Color32, Layout, Sense, Stroke};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular;
use egui_plot::{Bar, BarChart, Legend, Plot};

use crate::components::{
    badge, card_frame, format_compact_usd, format_grouped_f64, format_usd_grouped,
    format_year_tick, hairline_table_scope, kpi_card, primary_button, render_donut_with_legend,
    secondary_button, segmented_pills, table_cell, table_header_cell, table_mono_cell,
    table_text_cell, year_grid_spacer, DonutSegment,
};
use crate::state::{AppTab, DonutMode, EnergySimApp};
use crate::theme::{palette, semibold_font};
use crate::views::shell::is_narrow_viewport;

pub fn render_results_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let p = palette(ui);
    let narrow = is_narrow_viewport(ctx);

    if app.results.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("No simulation results yet.")
                    .font(semibold_font(16.0))
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Configure at least one offer in Offers & Params and click 'Run 2022–2025 Simulation'.",
                )
                .color(p.text_muted),
            );
            ui.add_space(10.0);
            if primary_button(ui, "Go to Offers & Params").clicked() {
                app.active_tab = AppTab::OffersParams;
            }
        });
        return;
    }

    // 1. Multi-Offer Comparison Summary Table
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Multi-Offer Comparison (4-Year Sum, 2022–2025)")
                    .font(semibold_font(16.0))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(
                    ui,
                    &format!("{} Export Selected CSV", regular::DOWNLOAD_SIMPLE),
                )
                .clicked()
                {
                    app.export_selected_results_csv();
                }
                if app.session.is_some()
                    && app.selected_site_id.is_some()
                    && app.loaded_dataset_id.is_some()
                {
                    ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                        if secondary_button(ui, "Save Run Snapshots to Cloud").clicked() {
                            app.save_results_to_cloud(ctx);
                        }
                    });
                }
            });
        });

        ui.add_space(12.0);
        egui::ScrollArea::horizontal()
            .id_salt("comparison_table_scroll")
            .show(ui, |ui| {
                hairline_table_scope(ui, |ui| {
                    TableBuilder::new(ui)
                        .id_salt("comparison_hairline_table")
                        .striped(false)
                        .vscroll(false)
                        .sense(Sense::hover())
                        .column(Column::exact(58.0))
                        .column(Column::initial(210.0).at_least(160.0).clip(true))
                        .column(Column::exact(126.0))
                        .column(Column::exact(126.0))
                        .column(Column::exact(105.0))
                        .column(Column::exact(108.0))
                        .column(Column::exact(118.0))
                        .column(Column::exact(118.0))
                        .column(Column::exact(108.0))
                        .header(30.0, |mut header| {
                            table_header_cell(&mut header, "Export", false);
                            table_header_cell(&mut header, "Offer", false);
                            table_header_cell(&mut header, "Total Savings", true);
                            table_header_cell(&mut header, "vPPA Savings", true);
                            table_header_cell(&mut header, "Total RECs", true);
                            table_header_cell(&mut header, "RE %", true);
                            table_header_cell(&mut header, "Cost / vPPA REC", true);
                            table_header_cell(&mut header, "Cost / Total REC", true);
                            table_header_cell(&mut header, "Cost Change", true);
                        })
                        .body(|mut body| {
                            for (idx, res) in app.results.iter().enumerate() {
                                let is_selected = app.selected_result_idx == idx;
                                body.row(34.0, |mut row| {
                                    row.set_selected(false);
                                    table_cell(&mut row, false, |ui| {
                                        if let Some(draft) = app.offer_drafts.get_mut(idx) {
                                            ui.checkbox(&mut draft.selected_for_export, "");
                                        } else {
                                            ui.label("-");
                                        }
                                    });
                                    table_cell(&mut row, false, |ui| {
                                        let color = if is_selected { p.primary } else { p.text_primary };
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    egui::RichText::new(&res.offer_name)
                                                        .font(semibold_font(13.0))
                                                        .color(color),
                                                )
                                                .sense(Sense::click())
                                                .truncate(),
                                            )
                                            .clicked()
                                        {
                                            app.selected_result_idx = idx;
                                        }
                                    });

                                    let s = &res.summary;
                                    let sav_color = if s.total_savings_usd >= 0.0 {
                                        p.success_fg
                                    } else {
                                        p.error_fg
                                    };
                                    table_mono_cell(
                                        &mut row,
                                        &format_usd_grouped(s.total_savings_usd),
                                        sav_color,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &format_usd_grouped(s.vppa_savings_usd),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &format_grouped_f64(s.total_recs, 1),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &format!("{:.1}%", s.total_fulfillment_pct * 100.0),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &fmt_opt_usd_rec(s.cost_per_vppa_rec_usd),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &fmt_opt_usd_rec(s.cost_per_total_rec_usd),
                                        p.text_primary,
                                    );
                                    let chg_color = match s.change_in_total_electricity_cost_pct {
                                        Some(c) if c < 0.0 => p.success_fg,
                                        Some(c) if c > 0.0 => p.warning_fg,
                                        _ => p.text_muted,
                                    };
                                    table_mono_cell(
                                        &mut row,
                                        &fmt_opt_pct(s.change_in_total_electricity_cost_pct),
                                        chg_color,
                                    );
                                });
                            }
                        });
                });
            });
    });

    ui.add_space(14.0);

    // Extract lightweight scalars for selected offer without cloning interval vectors
    let idx = app.selected_result_idx.min(app.results.len() - 1);
    let offer_name = app.results[idx].offer_name.clone();
    let s = app.results[idx].summary.clone();
    let annual_savings: [(f64, f64); 4] = [
        (app.results[idx].annual[0].vppa_savings_usd, app.results[idx].annual[0].total_savings_usd),
        (app.results[idx].annual[1].vppa_savings_usd, app.results[idx].annual[1].total_savings_usd),
        (app.results[idx].annual[2].vppa_savings_usd, app.results[idx].annual[2].total_savings_usd),
        (app.results[idx].annual[3].vppa_savings_usd, app.results[idx].annual[3].total_savings_usd),
    ];
    let metric_rows = build_annual_metric_rows(&app.results[idx]);

    // 2. Offer Switcher & 4 Bento KPI Cards
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(format!("Offer Overview: {offer_name}"))
                .font(semibold_font(16.0))
                .color(p.text_primary),
        );
        if app.results.len() > 1 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut chosen = app.selected_result_idx;
                let items: Vec<(usize, &str)> = app
                    .results
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (i, r.offer_name.as_str()))
                    .collect();
                if segmented_pills(ui, &mut chosen, &items) {
                    app.selected_result_idx = chosen;
                }
            });
        }
    });

    ui.add_space(10.0);
    let sav_fg = if s.total_savings_usd >= 0.0 {
        p.success_fg
    } else {
        p.error_fg
    };
    let sav_bg = if s.total_savings_usd >= 0.0 {
        p.success_bg
    } else {
        p.error_bg
    };
    let chg_fg = match s.change_in_total_electricity_cost_pct {
        Some(c) if c < 0.0 => p.success_fg,
        Some(c) if c > 0.0 => p.warning_fg,
        _ => p.text_muted,
    };
    let chg_bg = match s.change_in_total_electricity_cost_pct {
        Some(c) if c < 0.0 => p.success_bg,
        Some(c) if c > 0.0 => p.warning_bg,
        _ => p.bg_subtle,
    };

    ui.horizontal_wrapped(|ui| {
        kpi_card(
            ui,
            regular::CURRENCY_DOLLAR,
            sav_fg,
            sav_bg,
            "4-Year Total Savings",
            &format_usd_grouped(s.total_savings_usd),
            &format!("vPPA: {}", format_usd_grouped(s.vppa_savings_usd)),
        );
        kpi_card(
            ui,
            regular::LEAF,
            p.primary,
            p.primary_soft,
            "RE Fulfillment",
            &format!("{:.1}%", s.total_fulfillment_pct * 100.0),
            &format!("{} Total RECs", format_grouped_f64(s.total_recs, 0)),
        );
        kpi_card(
            ui,
            regular::LIGHTNING,
            p.accent_blue,
            p.bg_subtle,
            "Cost per Total REC",
            &fmt_opt_usd_rec(s.cost_per_total_rec_usd),
            &format!("vPPA-only: {}", fmt_opt_usd_rec(s.cost_per_vppa_rec_usd)),
        );
        kpi_card(
            ui,
            regular::PERCENT,
            chg_fg,
            chg_bg,
            "Electricity Cost Change",
            &fmt_opt_pct(s.change_in_total_electricity_cost_pct),
            "Negative = cost reduction",
        );
    });

    ui.add_space(14.0);

    // 3. Bento 50/50 Visual Row (Portfolio Donut Card + Annual Savings Bar Chart Card)
    if narrow {
        render_donut_bento_card(ui, app, &s);
        ui.add_space(14.0);
        render_savings_chart_bento_card(ui, &s, &annual_savings, 250.0);
    } else {
        let total_w = ui.available_width();
        let half_w = ((total_w - 14.0) * 0.5).max(320.0);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(half_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(half_w);
                    render_donut_bento_card(ui, app, &s);
                },
            );
            ui.add_space(14.0);
            ui.allocate_ui_with_layout(
                egui::vec2(half_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(half_w);
                    render_savings_chart_bento_card(ui, &s, &annual_savings, 320.0);
                },
            );
        });
    }

    ui.add_space(14.0);

    // 4. Annual 2022-2025 + 4-Year Sum Breakdown Table
    card_frame(p).show(ui, |ui| {
        ui.label(
            egui::RichText::new("Annual Breakdown & 4-Year Summary")
                .font(semibold_font(15.5))
                .color(p.text_primary),
        );
        ui.add_space(10.0);

        egui::ScrollArea::horizontal()
            .id_salt("annual_detail_scroll")
            .show(ui, |ui| {
                hairline_table_scope(ui, |ui| {
                    TableBuilder::new(ui)
                        .id_salt("annual_detail_hairline_table")
                        .striped(false)
                        .vscroll(false)
                        .sense(Sense::hover())
                        .column(Column::initial(220.0).at_least(180.0).clip(true))
                        .column(Column::exact(84.0))
                        .column(Column::exact(115.0))
                        .column(Column::exact(115.0))
                        .column(Column::exact(115.0))
                        .column(Column::exact(115.0))
                        .column(Column::exact(126.0))
                        .header(30.0, |mut header| {
                            table_header_cell(&mut header, "Metric", false);
                            table_header_cell(&mut header, "Unit", false);
                            table_header_cell(&mut header, "2022", true);
                            table_header_cell(&mut header, "2023", true);
                            table_header_cell(&mut header, "2024", true);
                            table_header_cell(&mut header, "2025", true);
                            table_header_cell(&mut header, "4-Year Sum", true);
                        })
                        .body(|mut body| {
                            for (metric, unit, vals) in &metric_rows {
                                let is_highlight = *metric == "Total Savings";
                                body.row(32.0, |mut row| {
                                    table_text_cell(&mut row, metric, is_highlight, p.text_primary);
                                    table_text_cell(&mut row, unit, false, p.text_muted);
                                    for (col_i, v) in vals.iter().enumerate() {
                                        let color = if col_i == 4 && is_highlight {
                                            p.primary
                                        } else {
                                            p.text_primary
                                        };
                                        table_mono_cell(&mut row, v, color);
                                    }
                                });
                            }
                        });
                });
            });
    });
}

fn render_donut_bento_card(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    s: &sim_core::models::FourYearSummary,
) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.set_min_height(312.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Energy & REC Mix")
                    .font(semibold_font(15.5))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                segmented_pills(
                    ui,
                    &mut app.results_donut_mode,
                    &[
                        (DonutMode::LoadMix, "Load Mix"),
                        (DonutMode::RecMix, "REC Mix"),
                    ],
                );
            });
        });

        ui.add_space(12.0);
        match app.results_donut_mode {
            DonutMode::LoadMix => {
                let dw_mwh = (s.gross_consumption_kwh - s.net_consumption_kwh).max(0.0) / 1000.0;
                let vppa_mwh = s.matched_kwh.min(s.net_consumption_kwh).max(0.0) / 1000.0;
                let grid_mwh = (s.net_consumption_kwh - s.matched_kwh).max(0.0) / 1000.0;
                let gross_mwh = s.gross_consumption_kwh.max(0.0) / 1000.0;

                let segments = [
                    DonutSegment {
                        label: "RTS / Direct Wire",
                        value: dw_mwh,
                        formatted_value: format!("{} MWh", format_grouped_f64(dw_mwh, 0)),
                        color: p.primary,
                    },
                    DonutSegment {
                        label: "vPPA Matched",
                        value: vppa_mwh,
                        formatted_value: format!("{} MWh", format_grouped_f64(vppa_mwh, 0)),
                        color: p.accent_blue,
                    },
                    DonutSegment {
                        label: "Residual Grid",
                        value: grid_mwh,
                        formatted_value: format!("{} MWh", format_grouped_f64(grid_mwh, 0)),
                        color: p.border_strong,
                    },
                ];
                render_donut_with_legend(
                    ui,
                    "Gross Load",
                    &format!("{} MWh", format_grouped_f64(gross_mwh, 0)),
                    &segments,
                );
            }
            DonutMode::RecMix => {
                let dw_recs = s.dw_recs.max(0.0);
                let matched_recs = (s.matched_kwh / 1000.0).min(s.vppa_recs).max(0.0);
                let surplus_recs = (s.vppa_recs - matched_recs).max(0.0);

                let segments = [
                    DonutSegment {
                        label: "RTS / Direct Wire RECs",
                        value: dw_recs,
                        formatted_value: format_grouped_f64(dw_recs, 0),
                        color: p.primary,
                    },
                    DonutSegment {
                        label: "vPPA Matched RECs",
                        value: matched_recs,
                        formatted_value: format_grouped_f64(matched_recs, 0),
                        color: p.accent_blue,
                    },
                    DonutSegment {
                        label: "vPPA Surplus RECs",
                        value: surplus_recs,
                        formatted_value: format_grouped_f64(surplus_recs, 0),
                        color: p.accent_amber,
                    },
                ];
                render_donut_with_legend(
                    ui,
                    "Total RECs",
                    &format_grouped_f64(s.total_recs, 0),
                    &segments,
                );
            }
        }
    });
}

fn render_savings_chart_bento_card(
    ui: &mut egui::Ui,
    s: &sim_core::models::FourYearSummary,
    annual_savings: &[(f64, f64); 4],
    chart_h: f32,
) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Annual Savings (2022–2025)")
                    .font(semibold_font(15.5))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                badge(
                    ui,
                    &format!("Matching: {:.1}%", s.matching_pct * 100.0),
                    p.primary_soft,
                    p.primary,
                );
            });
        });
        ui.add_space(10.0);

        let mut min_y = 0.0_f64;
        let mut max_y = 0.0_f64;
        for &(vppa, total) in annual_savings {
            min_y = min_y.min(vppa).min(total);
            max_y = max_y.max(vppa).max(total);
        }
        let y_top = if max_y > 0.0 {
            max_y * 1.28
        } else if min_y < 0.0 {
            (-min_y * 0.18).max(1.0)
        } else {
            100.0
        };
        let y_bot = if min_y < 0.0 { min_y * 1.15 } else { 0.0 };

        let vppa_fill = Color32::from_rgba_unmultiplied(
            p.accent_blue.r(),
            p.accent_blue.g(),
            p.accent_blue.b(),
            190,
        );
        let total_fill =
            Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), 215);

        let vppa_bars: Vec<Bar> = annual_savings
            .iter()
            .enumerate()
            .map(|(i, (vppa, _))| {
                Bar::new(i as f64 - 0.16, *vppa)
                    .width(0.28)
                    .fill(vppa_fill)
                    .stroke(Stroke::new(1.0_f32, p.accent_blue))
                    .name("vPPA Savings")
            })
            .collect();
        let total_bars: Vec<Bar> = annual_savings
            .iter()
            .enumerate()
            .map(|(i, (_, total))| {
                Bar::new(i as f64 + 0.16, *total)
                    .width(0.28)
                    .fill(total_fill)
                    .stroke(Stroke::new(1.0_f32, p.primary))
                    .name("Total Savings")
            })
            .collect();

        Plot::new("annual_savings_chart")
            .height(chart_h)
            .allow_scroll(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_boxed_zoom(false)
            .set_margin_fraction(egui::Vec2::new(0.06, 0.0))
            .include_x(-0.5)
            .include_x(3.5)
            .include_y(y_bot)
            .include_y(y_top)
            .legend(Legend::default())
            .x_grid_spacer(year_grid_spacer)
            .x_axis_formatter(|mark, _| format_year_tick(mark.value))
            .y_axis_formatter(|mark, _| format_compact_usd(mark.value))
            .label_formatter(|name, val| {
                let yr = format_year_tick(val.x.round());
                if yr.is_empty() {
                    format!("{name}\n{}", format_usd_grouped(val.y))
                } else {
                    format!("{name} ({yr})\n{}", format_usd_grouped(val.y))
                }
            })
            .x_axis_label("VWEM Year (2022–2025)")
            .y_axis_label("Annual Savings (USD)")
            .show(ui, |plot_ui| {
                let fmt_bar = |label: &'static str| {
                    Box::new(move |bar: &Bar, _: &BarChart| {
                        let yr = format_year_tick(bar.argument.round());
                        if yr.is_empty() {
                            format!("{label}\n{}", format_usd_grouped(bar.value))
                        } else {
                            format!("{label} ({yr})\n{}", format_usd_grouped(bar.value))
                        }
                    })
                };
                plot_ui.bar_chart(
                    BarChart::new(vppa_bars)
                        .name("vPPA Savings")
                        .color(p.accent_blue)
                        .element_formatter(fmt_bar("vPPA Savings")),
                );
                plot_ui.bar_chart(
                    BarChart::new(total_bars)
                        .name("Total Savings")
                        .color(p.primary)
                        .element_formatter(fmt_bar("Total Savings")),
                );
            });
    });
}

fn build_annual_metric_rows(
    res: &sim_core::models::OfferSimulationResult,
) -> [(&'static str, &'static str, [String; 5]); 8] {
    let a = &res.annual;
    let s = &res.summary;
    [
        (
            "Savings (vPPA)",
            "USD",
            [
                format_usd_grouped(a[0].vppa_savings_usd),
                format_usd_grouped(a[1].vppa_savings_usd),
                format_usd_grouped(a[2].vppa_savings_usd),
                format_usd_grouped(a[3].vppa_savings_usd),
                format_usd_grouped(s.vppa_savings_usd),
            ],
        ),
        (
            "Savings (RTS / Direct Wire)",
            "USD",
            [
                format_usd_grouped(a[0].rts_savings_usd),
                format_usd_grouped(a[1].rts_savings_usd),
                format_usd_grouped(a[2].rts_savings_usd),
                format_usd_grouped(a[3].rts_savings_usd),
                format_usd_grouped(s.rts_savings_usd),
            ],
        ),
        (
            "Total Savings",
            "USD",
            [
                format_usd_grouped(a[0].total_savings_usd),
                format_usd_grouped(a[1].total_savings_usd),
                format_usd_grouped(a[2].total_savings_usd),
                format_usd_grouped(a[3].total_savings_usd),
                format_usd_grouped(s.total_savings_usd),
            ],
        ),
        (
            "Fulfillment (RE %)",
            "%",
            [
                format!("{:.1}%", a[0].total_fulfillment_pct * 100.0),
                format!("{:.1}%", a[1].total_fulfillment_pct * 100.0),
                format!("{:.1}%", a[2].total_fulfillment_pct * 100.0),
                format!("{:.1}%", a[3].total_fulfillment_pct * 100.0),
                format!("{:.1}%", s.total_fulfillment_pct * 100.0),
            ],
        ),
        (
            "Consumption Matching",
            "%",
            [
                format!("{:.1}%", a[0].matching_pct * 100.0),
                format!("{:.1}%", a[1].matching_pct * 100.0),
                format!("{:.1}%", a[2].matching_pct * 100.0),
                format!("{:.1}%", a[3].matching_pct * 100.0),
                format!("{:.1}%", s.matching_pct * 100.0),
            ],
        ),
        (
            "Cost per vPPA REC",
            "USD/REC",
            [
                fmt_opt_usd_rec(a[0].cost_per_vppa_rec_usd),
                fmt_opt_usd_rec(a[1].cost_per_vppa_rec_usd),
                fmt_opt_usd_rec(a[2].cost_per_vppa_rec_usd),
                fmt_opt_usd_rec(a[3].cost_per_vppa_rec_usd),
                fmt_opt_usd_rec(s.cost_per_vppa_rec_usd),
            ],
        ),
        (
            "Cost per Total REC",
            "USD/REC",
            [
                fmt_opt_usd_rec(a[0].cost_per_total_rec_usd),
                fmt_opt_usd_rec(a[1].cost_per_total_rec_usd),
                fmt_opt_usd_rec(a[2].cost_per_total_rec_usd),
                fmt_opt_usd_rec(a[3].cost_per_total_rec_usd),
                fmt_opt_usd_rec(s.cost_per_total_rec_usd),
            ],
        ),
        (
            "Change in Electricity Cost",
            "%",
            [
                fmt_opt_pct(a[0].change_in_total_electricity_cost_pct),
                fmt_opt_pct(a[1].change_in_total_electricity_cost_pct),
                fmt_opt_pct(a[2].change_in_total_electricity_cost_pct),
                fmt_opt_pct(a[3].change_in_total_electricity_cost_pct),
                fmt_opt_pct(s.change_in_total_electricity_cost_pct),
            ],
        ),
    ]
}

fn fmt_opt_usd_rec(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("${}", format_grouped_f64(x, 2)),
        None => "-".to_string(),
    }
}

fn fmt_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{:.2}%", x * 100.0),
        None => "-".to_string(),
    }
}
