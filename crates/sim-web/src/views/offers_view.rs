use egui::{Align, CornerRadius, Frame, Layout, Margin, Sense, Stroke};
use egui_phosphor::regular;
use sim_core::models::SimulationParams;

use crate::components::{
    badge, banner_frame, card_frame, format_grouped_f64, ghost_icon_button, keycap_badge,
    numeric_input_with_unit, primary_button, secondary_button, segmented_pills, subtle_card_frame,
    toggle_switch,
};
use crate::state::{EnergySimApp, OfferDraft, StrikeModeUi};
use crate::theme::{mono_font, palette, semibold_font};
use crate::views::shell::is_narrow_viewport;

pub fn render_offers_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let p = palette(ui);
    let narrow = is_narrow_viewport(ctx);

    // 1. Global Simulation Parameters Card
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Global Simulation Parameters")
                        .font(semibold_font(16.0))
                        .color(p.text_primary),
                );
                ui.label(
                    egui::RichText::new(
                        "Applied consistently across all offers and VWEM years 2022–2025.",
                    )
                    .size(12.5)
                    .color(p.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_button(ui, "Reset Defaults").clicked() {
                    app.sim_params = SimulationParams::default();
                }
            });
        });
        ui.add_space(12.0);

        if narrow {
            render_global_param_field(
                ui,
                "Exchange rate",
                "ex_rate_narrow",
                &mut app.sim_params.exchange_rate_vnd_per_usd,
                0,
                1000.0,
                100_000.0,
                "VND/USD",
            );
            render_global_param_field(
                ui,
                "DPPA charge",
                "dppa_narrow",
                &mut app.sim_params.dppa_charge_cents,
                2,
                0.0,
                20.0,
                "c/kWh",
            );
            render_global_param_field(
                ui,
                "Consumption inflator",
                "cons_inf_narrow",
                &mut app.sim_params.consumption_inflator,
                2,
                0.1,
                10.0,
                "x",
            );
            render_global_param_field(
                ui,
                "Retail price inflator",
                "ret_inf_narrow",
                &mut app.sim_params.retail_price_inflator,
                2,
                0.1,
                10.0,
                "x",
            );
            render_global_param_field(
                ui,
                "Wind location inflator",
                "wind_inf_narrow",
                &mut app.sim_params.wind_location_inflator,
                2,
                0.1,
                3.0,
                "x",
            );
        } else {
            egui::Grid::new("sim_params_grid")
                .num_columns(6)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Exchange rate:").color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        "ex_rate_wide",
                        &mut app.sim_params.exchange_rate_vnd_per_usd,
                        0,
                        1000.0,
                        100_000.0,
                        "VND/USD",
                        86.0,
                    );
                    ui.label(egui::RichText::new("DPPA charge:").color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        "dppa_wide",
                        &mut app.sim_params.dppa_charge_cents,
                        2,
                        0.0,
                        20.0,
                        "c/kWh",
                        74.0,
                    );
                    ui.label(egui::RichText::new("Consumption inflator:").color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        "cons_inf_wide",
                        &mut app.sim_params.consumption_inflator,
                        2,
                        0.1,
                        10.0,
                        "x",
                        74.0,
                    );
                    ui.end_row();

                    ui.label(egui::RichText::new("Retail price inflator:").color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        "ret_inf_wide",
                        &mut app.sim_params.retail_price_inflator,
                        2,
                        0.1,
                        10.0,
                        "x",
                        86.0,
                    );
                    ui.label(egui::RichText::new("Wind location inflator:").color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        "wind_inf_wide",
                        &mut app.sim_params.wind_location_inflator,
                        2,
                        0.1,
                        3.0,
                        "x",
                        74.0,
                    );
                    ui.label("");
                    ui.label("");
                    ui.end_row();
                });
        }
    });

    ui.add_space(14.0);

    // Ensure selection index stays within bounds
    if app.offer_drafts.is_empty() {
        app.offer_drafts
            .push(OfferDraft::default_solar(app.next_offer_idx));
        app.next_offer_idx += 1;
    }
    if app.selected_offer_idx >= app.offer_drafts.len() {
        app.selected_offer_idx = app.offer_drafts.len() - 1;
    }

    // 2. Master-Detail Offer Workbench
    let mut add_offer = false;
    let mut duplicate_idx: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;

    if narrow {
        card_frame(p).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("Offers ({})", app.offer_drafts.len()))
                        .font(semibold_font(15.0))
                        .color(p.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, &format!("{} Add Offer", regular::PLUS)).clicked() {
                        add_offer = true;
                    }
                });
            });
            ui.add_space(8.0);
            let mut chosen = app.selected_offer_idx;
            let labels: Vec<(usize, String)> = app
                .offer_drafts
                .iter()
                .enumerate()
                .map(|(i, d)| (i, format!("#{} {}", i + 1, short_name(&d.name, 20))))
                .collect();
            let refs: Vec<(usize, &str)> = labels.iter().map(|(i, s)| (*i, s.as_str())).collect();
            if segmented_pills(ui, &mut chosen, &refs) {
                app.selected_offer_idx = chosen;
            }
        });
        ui.add_space(12.0);

        let idx = app.selected_offer_idx;
        let total = app.offer_drafts.len();
        let (dup, rem) = render_offer_detail_editor(ui, idx, total, &mut app.offer_drafts[idx], true);
        if dup {
            duplicate_idx = Some(idx);
        }
        if rem {
            remove_idx = Some(idx);
        }
    } else {
        let total_w = ui.available_width();
        let rail_w = 270.0_f32.min((total_w * 0.28).max(230.0));
        let editor_w = (total_w - rail_w - 14.0).max(400.0);

        ui.horizontal_top(|ui| {
            // Left Offer Rail
            ui.allocate_ui_with_layout(
                egui::vec2(rail_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(rail_w);
                    card_frame(p).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("Offers ({})", app.offer_drafts.len()))
                                    .font(semibold_font(15.0))
                                    .color(p.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_button(ui, &format!("{} Add", regular::PLUS))
                                    .clicked()
                                {
                                    add_offer = true;
                                }
                            });
                        });

                        ui.add_space(10.0);
                        for (idx, draft) in app.offer_drafts.iter().enumerate() {
                            let selected = app.selected_offer_idx == idx;
                            let (fill, stroke) = if selected {
                                (p.primary_soft, Stroke::new(1.2_f32, p.primary))
                            } else {
                                (p.bg_subtle, Stroke::new(1.0_f32, p.border))
                            };

                            let resp = Frame::NONE
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        badge(
                                            ui,
                                            &format!("#{}", idx + 1),
                                            if selected { p.primary } else { p.bg_surface },
                                            if selected { p.primary_fg } else { p.text_muted },
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&draft.name)
                                                    .font(semibold_font(13.0))
                                                    .color(if selected {
                                                        p.primary
                                                    } else {
                                                        p.text_primary
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(offer_tech_summary(draft))
                                            .font(mono_font(11.5))
                                            .color(p.text_muted),
                                    );
                                })
                                .response
                                .interact(Sense::click());

                            if resp.clicked() {
                                app.selected_offer_idx = idx;
                            }
                            ui.add_space(6.0);
                        }
                    });
                },
            );

            ui.add_space(14.0);

            // Right Active Offer Editor
            ui.allocate_ui_with_layout(
                egui::vec2(editor_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(editor_w);
                    let idx = app.selected_offer_idx;
                    let total = app.offer_drafts.len();
                    let (dup, rem) = render_offer_detail_editor(
                        ui,
                        idx,
                        total,
                        &mut app.offer_drafts[idx],
                        false,
                    );
                    if dup {
                        duplicate_idx = Some(idx);
                    }
                    if rem {
                        remove_idx = Some(idx);
                    }
                },
            );
        });
    }

    if add_offer {
        app.offer_drafts
            .push(OfferDraft::default_solar(app.next_offer_idx));
        app.next_offer_idx += 1;
        app.selected_offer_idx = app.offer_drafts.len() - 1;
    }
    if let Some(idx) = duplicate_idx {
        let mut copy = app.offer_drafts[idx].clone();
        copy.id = format!("offer-{}", app.next_offer_idx);
        copy.cloud_id = None;
        copy.cloud_version = None;
        copy.name = format!("{} (Copy)", copy.name);
        app.next_offer_idx += 1;
        app.offer_drafts.push(copy);
        app.selected_offer_idx = app.offer_drafts.len() - 1;
    }
    if let Some(idx) = remove_idx {
        if app.offer_drafts.len() > 1 {
            app.offer_drafts.remove(idx);
            if app.selected_offer_idx >= app.offer_drafts.len() {
                app.selected_offer_idx = app.offer_drafts.len() - 1;
            }
        }
    }

    ui.add_space(12.0);
    if let Some(err) = &app.sim_error {
        banner_frame(p.error_bg, p.error_fg).show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!("{} {err}", regular::WARNING)).color(p.error_fg),
            );
        });
        ui.add_space(10.0);
    }

    // Run Simulation & Cloud Save CTA
    ui.horizontal_wrapped(|ui| {
        if app.session.is_some() && app.selected_site_id.is_some() {
            ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                if secondary_button(ui, "Save Offers to Cloud").clicked() {
                    app.save_offers_to_cloud(ctx);
                }
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can_run = app.can_run_simulation();
            ui.add_enabled_ui(can_run, |ui| {
                if primary_button(
                    ui,
                    &format!("{} Run 2022–2025 Simulation", regular::PLAY),
                )
                .clicked()
                {
                    app.run_simulations();
                }
            });
            if can_run {
                keycap_badge(ui, "Ctrl+Enter");
            } else {
                ui.label(
                    egui::RichText::new("Upload a valid consumption file in Import & Profile to run.")
                        .size(12.5)
                        .color(p.warning_fg),
                );
            }
        });
    });
}

/// Returns `(duplicate_clicked, remove_clicked)`.
fn render_offer_detail_editor(
    ui: &mut egui::Ui,
    idx: usize,
    total_offers: usize,
    draft: &mut OfferDraft,
    narrow: bool,
) -> (bool, bool) {
    let p = palette(ui);
    let mut dup = false;
    let mut rem = false;

    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            badge(
                ui,
                &format!("Offer #{}", idx + 1),
                p.primary_soft,
                p.primary,
            );
            let name_w = if narrow {
                (ui.available_width() - 160.0).max(160.0)
            } else {
                320.0
            };
            ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(name_w));

            let total_mw = (if draft.rts_enabled { draft.rts_size_mwp } else { 0.0 })
                + (if draft.solar_enabled { draft.solar_size_mwp } else { 0.0 })
                + (if draft.wind_enabled { draft.wind_size_mw } else { 0.0 });
            badge(
                ui,
                &format!("Total RE: {} MW", format_grouped_f64(total_mw, 2)),
                p.bg_subtle,
                p.text_primary,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if total_offers > 1
                    && ghost_icon_button(ui, regular::TRASH, "Remove offer").clicked()
                {
                    rem = true;
                }
                if ghost_icon_button(ui, regular::COPY, "Duplicate offer").clicked() {
                    dup = true;
                }
            });
        });

        ui.add_space(6.0);
        toggle_switch(ui, &mut draft.selected_for_export, "Include in CSV export");
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(10.0);

        let use_three_cols = !narrow && ui.available_width() >= 760.0;
        if use_three_cols {
            ui.columns(3, |cols| {
                render_rts_section(&mut cols[0], idx, draft);
                render_vppa_section(
                    &mut cols[1],
                    "Solar vPPA",
                    ("solar", idx),
                    "MWp",
                    &mut draft.solar_enabled,
                    &mut draft.solar_size_mwp,
                    &mut draft.solar_strike_mode,
                    &mut draft.solar_strike_value,
                );
                render_vppa_section(
                    &mut cols[2],
                    "Wind vPPA",
                    ("wind", idx),
                    "MW",
                    &mut draft.wind_enabled,
                    &mut draft.wind_size_mw,
                    &mut draft.wind_strike_mode,
                    &mut draft.wind_strike_value,
                );
            });
        } else {
            render_rts_section(ui, idx, draft);
            ui.add_space(10.0);
            render_vppa_section(
                ui,
                "Solar vPPA",
                ("solar", idx),
                "MWp",
                &mut draft.solar_enabled,
                &mut draft.solar_size_mwp,
                &mut draft.solar_strike_mode,
                &mut draft.solar_strike_value,
            );
            ui.add_space(10.0);
            render_vppa_section(
                ui,
                "Wind vPPA",
                ("wind", idx),
                "MW",
                &mut draft.wind_enabled,
                &mut draft.wind_size_mw,
                &mut draft.wind_strike_mode,
                &mut draft.wind_strike_value,
            );
        }
    });

    (dup, rem)
}

fn offer_tech_summary(draft: &OfferDraft) -> String {
    let mut parts = Vec::new();
    if draft.rts_enabled {
        parts.push(format!("RTS {:.2} MWp", draft.rts_size_mwp));
    }
    if draft.solar_enabled {
        parts.push(format!("Solar {:.2} MWp", draft.solar_size_mwp));
    }
    if draft.wind_enabled {
        parts.push(format!("Wind {:.2} MW", draft.wind_size_mw));
    }
    if parts.is_empty() {
        "No technologies enabled".to_string()
    } else {
        parts.join(" • ")
    }
}

fn short_name(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}

fn render_rts_section(ui: &mut egui::Ui, idx: usize, draft: &mut OfferDraft) {
    let p = palette(ui);
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        toggle_switch(ui, &mut draft.rts_enabled, "RTS / Direct Wire");
        ui.add_space(8.0);
        ui.add_enabled_ui(draft.rts_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Size:").size(12.5).color(p.text_muted));
                numeric_input_with_unit(
                    ui,
                    ("rts_size", idx),
                    &mut draft.rts_size_mwp,
                    2,
                    0.0,
                    100.0,
                    "MWp",
                    72.0,
                );
            });
            ui.add_space(6.0);
            toggle_switch(ui, &mut draft.rts_use_annual_override, "Manual savings");
            ui.add_space(6.0);
            if draft.rts_use_annual_override {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Annual:").size(12.5).color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        ("rts_override", idx),
                        &mut draft.rts_annual_override_usd,
                        0,
                        0.0,
                        5_000_000.0,
                        "USD/yr",
                        82.0,
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Tariff:").size(12.5).color(p.text_muted));
                    numeric_input_with_unit(
                        ui,
                        ("rts_tariff", idx),
                        &mut draft.rts_tariff_cents,
                        2,
                        0.0,
                        30.0,
                        "c/kWh",
                        72.0,
                    );
                });
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_vppa_section(
    ui: &mut egui::Ui,
    title: &str,
    id_prefix: (&str, usize),
    size_unit: &str,
    enabled: &mut bool,
    size_mw: &mut f64,
    strike_mode: &mut StrikeModeUi,
    strike_value: &mut f64,
) {
    let p = palette(ui);
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        toggle_switch(ui, enabled, title);
        ui.add_space(8.0);
        ui.add_enabled_ui(*enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Size:").size(12.5).color(p.text_muted));
                numeric_input_with_unit(
                    ui,
                    (id_prefix.0, "size", id_prefix.1),
                    size_mw,
                    2,
                    0.0,
                    500.0,
                    size_unit,
                    72.0,
                );
            });
            ui.add_space(6.0);
            render_strike_editor(
                ui,
                &format!("{}_strike_{}", id_prefix.0, id_prefix.1),
                strike_mode,
                strike_value,
            );
        });
    });
}

fn render_strike_editor(ui: &mut egui::Ui, id: &str, mode: &mut StrikeModeUi, value: &mut f64) {
    let p = palette(ui);
    let mode_label = match *mode {
        StrikeModeUi::FixedVndPerKwh => "Fixed VND/kWh",
        StrikeModeUi::FixedCentsPerKwh => "Fixed cents/kWh",
        StrikeModeUi::DiscountFromRetailPct => "% Discount Retail",
    };

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Strike:").size(12.5).color(p.text_muted));
        egui::ComboBox::from_id_salt(id)
            .selected_text(mode_label)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_value(mode, StrikeModeUi::FixedVndPerKwh, "Fixed VND/kWh")
                    .changed()
                {
                    *value = 1_100.0;
                }
                if ui
                    .selectable_value(mode, StrikeModeUi::FixedCentsPerKwh, "Fixed cents/kWh")
                    .changed()
                {
                    *value = 5.0;
                }
                if ui
                    .selectable_value(mode, StrikeModeUi::DiscountFromRetailPct, "% Discount Retail")
                    .changed()
                {
                    *value = 27.0;
                }
            });
    });

    ui.add_space(4.0);
    let (decimals, min, max, unit) = match *mode {
        StrikeModeUi::FixedVndPerKwh => (0, 0.0, 10_000.0, "VND/kWh"),
        StrikeModeUi::FixedCentsPerKwh => (2, 0.0, 50.0, "c/kWh"),
        StrikeModeUi::DiscountFromRetailPct => (1, 0.0, 100.0, "%"),
    };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Value:").size(12.5).color(p.text_muted));
        numeric_input_with_unit(ui, (id, "val"), value, decimals, min, max, unit, 82.0);
    });
}

#[allow(clippy::too_many_arguments)]
fn render_global_param_field(
    ui: &mut egui::Ui,
    label: &str,
    id_salt: &str,
    val: &mut f64,
    decimals: usize,
    min: f64,
    max: f64,
    unit: &str,
) {
    let p = palette(ui);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("{label}:")).color(p.text_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            numeric_input_with_unit(ui, id_salt, val, decimals, min, max, unit, 88.0);
        });
    });
    ui.add_space(4.0);
}
