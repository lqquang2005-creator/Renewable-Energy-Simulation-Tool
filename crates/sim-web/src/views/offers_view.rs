use egui::Color32;

use crate::state::{EnergySimApp, OfferDraft, StrikeModeUi};
use crate::theme::{
    badge, banner_frame, card_frame, primary_button, ERROR_BG, ERROR_TEXT, PRIMARY, PRIMARY_LIGHT,
    TEXT_MUTED, TEXT_PRIMARY,
};

pub fn render_offers_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    // 1. Global Simulation Parameters Card
    card_frame().show(ui, |ui| {
        ui.label(
            egui::RichText::new("Global Simulation Parameters")
                .size(16.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            egui::RichText::new("Applied consistently across all offers and VWEM years 2022–2025.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);

        egui::Grid::new("sim_params_grid")
            .num_columns(4)
            .spacing([18.0, 10.0])
            .show(ui, |ui| {
                ui.label("Exchange rate (VND/USD):");
                ui.add(
                    egui::DragValue::new(&mut app.sim_params.exchange_rate_vnd_per_usd)
                        .speed(10.0)
                        .range(1000.0..=100_000.0),
                );
                ui.label("DPPA charge (US cents/kWh):");
                ui.add(
                    egui::DragValue::new(&mut app.sim_params.dppa_charge_cents)
                        .speed(0.05)
                        .range(0.0..=20.0),
                );
                ui.end_row();

                ui.label("Consumption inflator:");
                ui.add(
                    egui::DragValue::new(&mut app.sim_params.consumption_inflator)
                        .speed(0.01)
                        .range(0.1..=10.0),
                );
                ui.label("Retail price inflator:");
                ui.add(
                    egui::DragValue::new(&mut app.sim_params.retail_price_inflator)
                        .speed(0.01)
                        .range(0.1..=10.0),
                );
                ui.end_row();

                ui.label("Wind location inflator:");
                ui.add(
                    egui::DragValue::new(&mut app.sim_params.wind_location_inflator)
                        .speed(0.01)
                        .range(0.1..=3.0),
                );
                ui.label("");
                ui.label("");
                ui.end_row();
            });
    });

    ui.add_space(14.0);

    // 2. Offers Header
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Independent Offers")
                .size(16.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("+ Add Offer").clicked() {
                app.offer_drafts
                    .push(OfferDraft::default_solar(app.next_offer_idx));
                app.next_offer_idx += 1;
            }
        });
    });

    ui.add_space(8.0);

    let mut to_remove: Option<usize> = None;
    let mut to_duplicate: Option<usize> = None;
    let total_offers = app.offer_drafts.len();

    for (idx, draft) in app.offer_drafts.iter_mut().enumerate() {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                badge(
                    ui,
                    &format!("Offer #{}", idx + 1),
                    PRIMARY_LIGHT,
                    PRIMARY,
                );
                ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .desired_width(300.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if total_offers > 1 && ui.button("Remove").clicked() {
                        to_remove = Some(idx);
                    }
                    if ui.button("Duplicate").clicked() {
                        to_duplicate = Some(idx);
                    }
                });
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            ui.columns(3, |cols| {
                // Column 1: RTS / Direct Wire
                cols[0].checkbox(&mut draft.rts_enabled, egui::RichText::new("RTS / Direct Wire").strong());
                cols[0].add_enabled_ui(draft.rts_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Size (MWp):");
                        ui.add(
                            egui::DragValue::new(&mut draft.rts_size_mwp)
                                .speed(0.05)
                                .range(0.0..=100.0),
                        );
                    });
                    ui.checkbox(&mut draft.rts_use_annual_override, "Manual annual savings (USD)");
                    if draft.rts_use_annual_override {
                        ui.horizontal(|ui| {
                            ui.label("USD/yr:");
                            ui.add(
                                egui::DragValue::new(&mut draft.rts_annual_override_usd)
                                    .speed(100.0)
                                    .range(0.0..=5_000_000.0),
                            );
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Tariff (cents/kWh):");
                            ui.add(
                                egui::DragValue::new(&mut draft.rts_tariff_cents)
                                    .speed(0.05)
                                    .range(0.0..=30.0),
                            );
                        });
                    }
                });

                // Column 2: Solar vPPA
                cols[1].checkbox(&mut draft.solar_enabled, egui::RichText::new("Solar vPPA").strong());
                cols[1].add_enabled_ui(draft.solar_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Size (MWp):");
                        ui.add(
                            egui::DragValue::new(&mut draft.solar_size_mwp)
                                .speed(0.1)
                                .range(0.0..=500.0),
                        );
                    });
                    render_strike_editor(
                        ui,
                        &format!("solar_strike_{idx}"),
                        &mut draft.solar_strike_mode,
                        &mut draft.solar_strike_value,
                    );
                });

                // Column 3: Wind vPPA
                cols[2].checkbox(&mut draft.wind_enabled, egui::RichText::new("Wind vPPA").strong());
                cols[2].add_enabled_ui(draft.wind_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Size (MW):");
                        ui.add(
                            egui::DragValue::new(&mut draft.wind_size_mw)
                                .speed(0.1)
                                .range(0.0..=500.0),
                        );
                    });
                    render_strike_editor(
                        ui,
                        &format!("wind_strike_{idx}"),
                        &mut draft.wind_strike_mode,
                        &mut draft.wind_strike_value,
                    );
                });
            });
        });
        ui.add_space(10.0);
    }

    if let Some(idx) = to_remove {
        app.offer_drafts.remove(idx);
    }
    if let Some(idx) = to_duplicate {
        let mut copy = app.offer_drafts[idx].clone();
        copy.id = format!("offer-{}", app.next_offer_idx);
        copy.cloud_id = None;
        copy.cloud_version = None;
        copy.name = format!("{} (Copy)", copy.name);
        app.next_offer_idx += 1;
        app.offer_drafts.push(copy);
    }

    if let Some(err) = &app.sim_error {
        banner_frame(ERROR_BG, ERROR_TEXT).show(ui, |ui| {
            ui.label(egui::RichText::new(err).color(ERROR_TEXT));
        });
        ui.add_space(8.0);
    }

    if let Some((is_err, msg)) = &app.sync_status {
        let (bg, fg) = if *is_err {
            (ERROR_BG, ERROR_TEXT)
        } else {
            (crate::theme::SUCCESS_BG, crate::theme::SUCCESS_TEXT)
        };
        banner_frame(bg, fg).show(ui, |ui| {
            ui.label(egui::RichText::new(msg).color(fg));
        });
        ui.add_space(8.0);
    }

    // Run Simulation & Cloud Save CTA
    ui.horizontal(|ui| {
        if app.session.is_some() && app.selected_site_id.is_some() {
            ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                if ui.button("Save Offers to Cloud").clicked() {
                    app.save_offers_to_cloud(ctx);
                }
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can_run = app.can_run_simulation();
            ui.add_enabled_ui(can_run, |ui| {
                if primary_button(ui, "Run 2022–2025 Simulation").clicked() {
                    app.run_simulations();
                }
            });
            if !can_run {
                ui.label(
                    egui::RichText::new("Upload a valid consumption file in Step 1 to run.")
                        .size(12.5)
                        .color(Color32::from_rgb(180, 83, 9)),
                );
            }
        });
    });
}

fn render_strike_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    mode: &mut StrikeModeUi,
    value: &mut f64,
) {
    let mode_label = match mode {
        StrikeModeUi::FixedVndPerKwh => "Fixed VND/kWh",
        StrikeModeUi::FixedCentsPerKwh => "Fixed US cents/kWh",
        StrikeModeUi::DiscountFromRetailPct => "% Discount from Retail",
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(mode_label)
        .show_ui(ui, |ui| {
            ui.selectable_value(mode, StrikeModeUi::FixedVndPerKwh, "Fixed VND/kWh");
            ui.selectable_value(mode, StrikeModeUi::FixedCentsPerKwh, "Fixed US cents/kWh");
            ui.selectable_value(
                mode,
                StrikeModeUi::DiscountFromRetailPct,
                "% Discount from Retail",
            );
        });
    ui.horizontal(|ui| {
        let unit = match mode {
            StrikeModeUi::FixedVndPerKwh => "VND/kWh:",
            StrikeModeUi::FixedCentsPerKwh => "cents/kWh:",
            StrikeModeUi::DiscountFromRetailPct => "Discount %:",
        };
        ui.label(unit);
        ui.add(egui::DragValue::new(value).speed(1.0).range(0.0..=10_000.0));
    });
}
