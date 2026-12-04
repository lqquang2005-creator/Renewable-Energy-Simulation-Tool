use egui::{Align, Layout, Sense};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular;
use sim_core::models::IntervalStatus;

use crate::components::{
    badge, card_frame, empty_state_card, format_grouped_f64, format_grouped_usize,
    ghost_icon_button, hairline_table_scope, primary_button, secondary_button, segmented_pills,
    subtle_card_frame, table_cell, table_header_cell, table_mono_cell,
};
use crate::state::{AppTab, AuditStatusFilter, EnergySimApp};
use crate::theme::{mono_font, palette, semibold_font};
use crate::views::shell::is_narrow_viewport;

pub fn render_audit_view(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    let p = palette(ui);
    let narrow = is_narrow_viewport(ui.ctx());

    if app.results.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Analyst Audit & Calculation Trace")
                    .font(semibold_font(16.0))
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Run a simulation first to inspect run metadata, formulas, and interval-level trace.",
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

    if app.selected_result_idx >= app.results.len() {
        app.selected_result_idx = app.results.len() - 1;
    }

    // 1. Run Metadata & Formula Definitions
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Run Metadata & Confirmed Formulas (Analyst View)")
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
                        app.audit_page = 0;
                    }
                });
            }
        });
        ui.add_space(10.0);

        if narrow {
            render_metadata_block(ui, app);
            ui.add_space(10.0);
            render_formula_block(ui);
        } else {
            ui.columns(2, |cols| {
                render_metadata_block(&mut cols[0], app);
                render_formula_block(&mut cols[1]);
            });
        }
    });

    ui.add_space(14.0);

    // 2. Interval-Level Trace Table
    let offer_idx = app.selected_result_idx.min(app.results.len() - 1);
    let year_idx = app.audit_year_idx.min(3);
    let res = &app.results[offer_idx];
    let annual = &res.annual[year_idx];

    let mut trigger_export = false;
    card_frame(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Interval-Level Calculation Trace — {} ({})",
                    res.offer_name, annual.year
                ))
                .font(semibold_font(15.5))
                .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_button(
                    ui,
                    &format!("{} Download Full CSV", regular::DOWNLOAD_SIMPLE),
                )
                .clicked()
                {
                    trigger_export = true;
                }
            });
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let mut yr_sel = app.audit_year_idx;
            if segmented_pills(
                ui,
                &mut yr_sel,
                &[(0, "2022"), (1, "2023"), (2, "2024"), (3, "2025")],
            ) {
                app.audit_year_idx = yr_sel;
                app.audit_page = 0;
            }
            ui.add_space(6.0);
            let mut status_sel = app.audit_status_filter;
            if segmented_pills(
                ui,
                &mut status_sel,
                &[
                    (AuditStatusFilter::All, "All"),
                    (AuditStatusFilter::Surplus, "Surplus"),
                    (AuditStatusFilter::Deficit, "Deficit"),
                ],
            ) {
                app.audit_status_filter = status_sel;
                app.audit_page = 0;
            }
            ui.add_space(6.0);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut app.audit_slot_filter)
                        .hint_text("Slot 0..47")
                        .desired_width(76.0),
                )
                .changed()
            {
                app.audit_page = 0;
            }
            if !app.audit_slot_filter.is_empty()
                && ghost_icon_button(ui, regular::X, "Clear slot filter").clicked()
            {
                app.audit_slot_filter.clear();
                app.audit_page = 0;
            }
        });

        ui.add_space(10.0);

        let slot_filter = app.audit_slot_filter.trim().parse::<usize>().ok();
        let filtered: Vec<_> = annual
            .intervals
            .iter()
            .filter(|r| {
                let status_ok = match app.audit_status_filter {
                    AuditStatusFilter::All => true,
                    AuditStatusFilter::Surplus => r.status == IntervalStatus::Surplus,
                    AuditStatusFilter::Deficit => r.status == IntervalStatus::Deficit,
                };
                let slot_ok = slot_filter.map(|s| r.slot_idx == s).unwrap_or(true);
                status_ok && slot_ok
            })
            .collect();

        let page_size = 50;
        let total_pages = filtered.len().div_ceil(page_size).max(1);
        if app.audit_page >= total_pages {
            app.audit_page = total_pages - 1;
        }
        let start = app.audit_page * page_size;
        let end = (start + page_size).min(filtered.len());

        if filtered.is_empty() {
            empty_state_card(
                ui,
                regular::FUNNEL,
                "No matching intervals",
                "Adjust the status pill or slot (0–47) filter to inspect calculation records.",
            );
        } else {
            egui::ScrollArea::horizontal()
                .id_salt("audit_intervals_scroll")
                .show(ui, |ui| {
                    hairline_table_scope(ui, |ui| {
                        TableBuilder::new(ui)
                            .id_salt("audit_hairline_table")
                            .striped(false)
                            .max_scroll_height(460.0)
                            .sense(Sense::hover())
                            .column(Column::exact(64.0))
                            .column(Column::exact(52.0))
                            .column(Column::exact(92.0))
                            .column(Column::exact(84.0))
                            .column(Column::exact(88.0))
                            .column(Column::exact(96.0))
                            .column(Column::exact(96.0))
                            .column(Column::exact(74.0))
                            .column(Column::exact(74.0))
                            .column(Column::exact(74.0))
                            .column(Column::exact(74.0))
                            .column(Column::exact(84.0))
                            .column(Column::exact(100.0))
                            .header(30.0, |mut header| {
                                table_header_cell(&mut header, "Idx", true);
                                table_header_cell(&mut header, "Slot", true);
                                table_header_cell(&mut header, "Gross kWh", true);
                                table_header_cell(&mut header, "DW kWh", true);
                                table_header_cell(&mut header, "Net kWh", true);
                                table_header_cell(&mut header, "vPPA kWh", true);
                                table_header_cell(&mut header, "Status", false);
                                table_header_cell(&mut header, "VWEM c", true);
                                table_header_cell(&mut header, "Strike c", true);
                                table_header_cell(&mut header, "CfD c", true);
                                table_header_cell(&mut header, "Retail c", true);
                                table_header_cell(&mut header, "DPPA $", true);
                                table_header_cell(&mut header, "vPPA Sav $", true);
                            })
                            .body(|mut body| {
                                for r in &filtered[start..end] {
                                    body.row(30.0, |mut row| {
                                        table_mono_cell(&mut row, &format!("{}", r.interval_idx), p.text_muted);
                                        table_mono_cell(&mut row, &format!("{}", r.slot_idx), p.text_muted);
                                        table_mono_cell(&mut row, &format_grouped_f64(r.gross_kwh, 1), p.text_primary);
                                        table_mono_cell(&mut row, &format_grouped_f64(r.dw_kwh, 1), p.text_primary);
                                        table_mono_cell(&mut row, &format_grouped_f64(r.net_kwh, 1), p.text_primary);
                                        table_mono_cell(&mut row, &format_grouped_f64(r.vppa_kwh, 1), p.text_primary);

                                        table_cell(&mut row, false, |ui| {
                                            let (txt, bg, fg) = match r.status {
                                                IntervalStatus::Surplus => ("Surplus", p.success_bg, p.success_fg),
                                                IntervalStatus::Deficit => ("Deficit", p.warning_bg, p.warning_fg),
                                                IntervalStatus::Adequate => ("Adequate", p.primary_soft, p.primary),
                                            };
                                            badge(ui, txt, bg, fg);
                                        });

                                        table_mono_cell(&mut row, &format!("{:.2}", r.vwem_cents), p.text_primary);
                                        table_mono_cell(&mut row, &format!("{:.2}", r.strike_cents), p.text_primary);
                                        table_mono_cell(&mut row, &format!("{:.2}", r.cfd_cents), p.text_primary);
                                        table_mono_cell(&mut row, &format!("{:.2}", r.retail_cents), p.text_primary);
                                        table_mono_cell(&mut row, &format!("{:.2}", r.cost_dppa_usd), p.text_primary);
                                        let sav_color = if r.vppa_savings_usd >= 0.0 {
                                            p.success_fg
                                        } else {
                                            p.error_fg
                                        };
                                        table_mono_cell(&mut row, &format!("{:.2}", r.vppa_savings_usd), sav_color);
                                    });
                                }
                            });
                    });
                });
        }

        ui.add_space(10.0);
        // Clean bottom pagination bar matching collection_page.png
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(app.audit_page > 0, |ui| {
                if secondary_button(ui, "First").clicked() {
                    app.audit_page = 0;
                }
                if secondary_button(ui, &format!("{} Prev", regular::CARET_LEFT)).clicked() {
                    app.audit_page -= 1;
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "Page {} of {}   •   {} intervals",
                    app.audit_page + 1,
                    total_pages,
                    format_grouped_usize(filtered.len())
                ))
                .font(mono_font(12.5))
                .color(p.text_muted),
            );
            ui.add_enabled_ui(app.audit_page + 1 < total_pages, |ui| {
                if secondary_button(ui, &format!("Next {}", regular::CARET_RIGHT)).clicked() {
                    app.audit_page += 1;
                }
                if secondary_button(ui, "Last").clicked() {
                    app.audit_page = total_pages - 1;
                }
            });
        });
    });

    if trigger_export {
        app.export_active_audit_csv();
    }
}

fn render_metadata_block(ui: &mut egui::Ui, app: &EnergySimApp) {
    let p = palette(ui);
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new("Run Parameters")
                .font(semibold_font(13.5))
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!(
                "Uploaded File: {}",
                app.uploaded_filename.as_deref().unwrap_or("-")
            ))
            .size(13.0)
            .color(p.text_primary),
        );
        ui.label(
            egui::RichText::new(format!(
                "Exchange Rate: {} VND/USD",
                format_grouped_f64(app.sim_params.exchange_rate_vnd_per_usd, 0)
            ))
            .font(mono_font(12.5))
            .color(p.text_muted),
        );
        ui.label(
            egui::RichText::new(format!(
                "DPPA Charge: {:.2} US cents/kWh",
                app.sim_params.dppa_charge_cents
            ))
            .font(mono_font(12.5))
            .color(p.text_muted),
        );
        ui.label(
            egui::RichText::new(format!(
                "Inflators: Cons={:.2}x  Retail={:.2}x  Wind={:.2}x",
                app.sim_params.consumption_inflator,
                app.sim_params.retail_price_inflator,
                app.sim_params.wind_location_inflator
            ))
            .font(mono_font(12.5))
            .color(p.text_muted),
        );
    });
}

fn render_formula_block(ui: &mut egui::Ui) {
    let p = palette(ui);
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new("Confirmed Formulas")
                .font(semibold_font(13.5))
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        for line in [
            "net_kwh = max(0, gross_kwh - dw_kwh)",
            "cfd_cents = strike_cents - vwem_cents",
            "Cost/REC (4-Yr) = -sum(savings) / sum(RECs)",
            "Cost Change % = -sum(total_savings) / sum(gross_retail_cost)",
        ] {
            ui.label(
                egui::RichText::new(line)
                    .font(mono_font(12.0))
                    .color(p.text_muted),
            );
        }
    });
}
