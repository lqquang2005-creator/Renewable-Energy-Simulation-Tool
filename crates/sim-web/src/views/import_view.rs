use egui::{Color32, Stroke};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use sim_core::models::{ExistingRtsStatus, LunchPattern, ShiftCount, ValidationSeverity};
use sim_core::profile::{DayFilter, ProfileAggregation};

use crate::state::{trigger_file_pick, AppTab, EnergySimApp};
use crate::theme::{
    badge, banner_frame, card_frame, kpi_card, primary_button, ACCENT_AMBER, ACCENT_BLUE, BORDER,
    ERROR_BG, ERROR_TEXT, PRIMARY, SUCCESS_BG, SUCCESS_TEXT, TEXT_MUTED, TEXT_PRIMARY, WARNING_BG,
    WARNING_TEXT,
};

pub fn render_import_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    // 1. Upload & Column Mapping Card
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Customer Consumption Data")
                        .size(16.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    egui::RichText::new(
                        "Upload a prepared .xlsx or .csv file (17,520 half-hour intervals). Processed 100% locally in your browser.",
                    )
                    .size(12.5)
                    .color(TEXT_MUTED),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "Upload XLSX / CSV").clicked() {
                    trigger_file_pick(app.pending_upload.clone(), ctx.clone());
                }
                if ui.button("Load Sample (DI)").clicked() {
                    app.load_sample_di();
                }
            });
        });

        if let Some(err) = &app.parse_error {
            ui.add_space(10.0);
            banner_frame(ERROR_BG, ERROR_TEXT).show(ui, |ui| {
                ui.label(egui::RichText::new(format!("Error: {err}")).color(ERROR_TEXT));
            });
        }

        if let Some(detected) = app.detected_columns.clone() {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Column Mapping")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Timestamp / Date:");
                egui::ComboBox::from_id_salt("ts_col_combo")
                    .selected_text(&app.mapping.timestamp_col)
                    .show_ui(ui, |ui| {
                        for h in &detected.headers {
                            if ui
                                .selectable_value(&mut app.mapping.timestamp_col, h.clone(), h)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });

                ui.add_space(12.0);
                ui.label("Time (optional):");
                let time_label = app
                    .mapping
                    .time_col
                    .clone()
                    .unwrap_or_else(|| "(None)".to_string());
                egui::ComboBox::from_id_salt("time_col_combo")
                    .selected_text(time_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut app.mapping.time_col, None, "(None)")
                            .changed()
                        {
                            changed = true;
                        }
                        for h in &detected.headers {
                            if ui
                                .selectable_value(&mut app.mapping.time_col, Some(h.clone()), h)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });

                ui.add_space(12.0);
                ui.label("Consumption (kWh):");
                egui::ComboBox::from_id_salt("cons_col_combo")
                    .selected_text(&app.mapping.consumption_col)
                    .show_ui(ui, |ui| {
                        for h in &detected.headers {
                            if ui
                                .selectable_value(&mut app.mapping.consumption_col, h.clone(), h)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            });
            if changed {
                app.revalidate_and_recompute_profile();
            }
        }

        if let Some(report) = &app.validation_report {
            ui.add_space(12.0);
            let err_count = report
                .issues
                .iter()
                .filter(|i| i.severity == ValidationSeverity::Error)
                .count();
            let warn_count = report
                .issues
                .iter()
                .filter(|i| i.severity == ValidationSeverity::Warning)
                .count();

            ui.horizontal(|ui| {
                kpi_card(
                    ui,
                    "Total Rows",
                    &format!("{}", report.row_count),
                    &report.filename,
                );
                kpi_card(
                    ui,
                    "Parsed Intervals",
                    &format!("{}", app.records.len()),
                    "Source values preserved",
                );
                kpi_card(
                    ui,
                    "Validation Status",
                    if report.is_blocking {
                        "Blocked"
                    } else if warn_count > 0 {
                        "Ready (Warnings)"
                    } else {
                        "Valid"
                    },
                    &format!("{err_count} errors, {warn_count} warnings"),
                );
            });

            if !report.issues.is_empty() {
                ui.add_space(10.0);
                let (bg, fg) = if report.is_blocking {
                    (ERROR_BG, ERROR_TEXT)
                } else {
                    (WARNING_BG, WARNING_TEXT)
                };
                banner_frame(bg, fg).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Validation Issues (showing up to 8 of {}):",
                            report.issues.len()
                        ))
                        .strong()
                        .color(fg),
                    );
                    for issue in report.issues.iter().take(8) {
                        let tag = match issue.severity {
                            ValidationSeverity::Error => "[ERROR]",
                            ValidationSeverity::Warning => "[WARN]",
                        };
                        ui.label(
                            egui::RichText::new(format!("{tag} {}: {}", issue.code, issue.message))
                                .size(12.0)
                                .color(fg),
                        );
                    }
                });
            }
        }
    });

    ui.add_space(14.0);

    // 2. 48-Slot Daily Load Profile Card
    if let Some(profile) = app.daily_profile.clone() {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Daily Load Profile (48 Half-Hour Slots)")
                        .size(16.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut changed = false;
                    if ui
                        .checkbox(&mut app.profile_overlay_weekday_sun, "Weekday / Sunday Overlay")
                        .changed()
                    {
                        changed = true;
                    }
                    ui.separator();
                    if ui
                        .selectable_value(
                            &mut app.profile_day_filter,
                            DayFilter::SundayOnly,
                            "Sunday",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .selectable_value(
                            &mut app.profile_day_filter,
                            DayFilter::WeekdayOnly,
                            "Mon–Sat",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .selectable_value(
                            &mut app.profile_day_filter,
                            DayFilter::AllDays,
                            "All Days",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.separator();
                    if ui
                        .selectable_value(
                            &mut app.profile_agg,
                            ProfileAggregation::Median,
                            "Median",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .selectable_value(&mut app.profile_agg, ProfileAggregation::Mean, "Mean")
                        .changed()
                    {
                        changed = true;
                    }
                    if changed {
                        app.recompute_profile();
                    }
                });
            });

            if let Some(msg) = &profile.midday_dip_warning.message {
                ui.add_space(8.0);
                banner_frame(WARNING_BG, WARNING_TEXT).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        badge(ui, "MIDDAY DIP WARNING", ACCENT_AMBER, Color32::WHITE);
                        ui.label(egui::RichText::new(msg).size(12.5).color(WARNING_TEXT));
                    });
                });
            }

            ui.add_space(10.0);
            let plot = Plot::new("daily_profile_plot")
                .height(250.0)
                .legend(Legend::default())
                .x_axis_label("Half-hour slot (0 = 00:30, 24 = 12:30, 47 = 24:00)")
                .y_axis_label("Consumption (kWh / 30 min)");

            plot.show(ui, |plot_ui| {
                let pts: PlotPoints = profile
                    .slots_kwh
                    .iter()
                    .enumerate()
                    .map(|(i, v)| [i as f64, *v])
                    .collect();
                plot_ui.line(
                    Line::new(pts)
                        .name("Selected Profile")
                        .color(PRIMARY)
                        .stroke(Stroke::new(2.5_f32, PRIMARY)),
                );

                if app.profile_overlay_weekday_sun {
                    if let Some(wd) = &app.weekday_profile {
                        let wd_pts: PlotPoints = wd
                            .slots_kwh
                            .iter()
                            .enumerate()
                            .map(|(i, v)| [i as f64, *v])
                            .collect();
                        plot_ui.line(
                            Line::new(wd_pts)
                                .name("Mon–Sat")
                                .color(ACCENT_BLUE)
                                .stroke(Stroke::new(1.5_f32, ACCENT_BLUE)),
                        );
                    }
                    if let Some(sun) = &app.sunday_profile {
                        let sun_pts: PlotPoints = sun
                            .slots_kwh
                            .iter()
                            .enumerate()
                            .map(|(i, v)| [i as f64, *v])
                            .collect();
                        plot_ui.line(
                            Line::new(sun_pts)
                                .name("Sunday")
                                .color(ACCENT_AMBER)
                                .stroke(Stroke::new(1.5_f32, ACCENT_AMBER)),
                        );
                    }
                }
            });
        });

        ui.add_space(14.0);
    }

    // 3. Operating Assumptions Card
    card_frame().show(ui, |ui| {
        ui.label(
            egui::RichText::new("Operating Assumptions & Existing RTS Status")
                .size(16.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        egui::Grid::new("assumptions_grid")
            .num_columns(2)
            .spacing([24.0, 10.0])
            .show(ui, |ui| {
                ui.label("Operating days per year:");
                ui.add(
                    egui::DragValue::new(&mut app.assumptions.operating_days_per_year)
                        .range(1..=366),
                );
                ui.end_row();

                ui.label("Shift count:");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut app.assumptions.shift_count, ShiftCount::One, "1 Shift");
                    ui.selectable_value(&mut app.assumptions.shift_count, ShiftCount::Two, "2 Shifts");
                    ui.selectable_value(
                        &mut app.assumptions.shift_count,
                        ShiftCount::Three,
                        "3 Shifts",
                    );
                });
                ui.end_row();

                ui.label("Lunch pattern:");
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut app.assumptions.lunch_pattern,
                        LunchPattern::NoSignificantChange,
                        "No significant change",
                    );
                    ui.selectable_value(
                        &mut app.assumptions.lunch_pattern,
                        LunchPattern::SignificantChange,
                        "Significant change",
                    );
                });
                ui.end_row();

                ui.label("Existing RTS status:");
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut app.assumptions.existing_rts_status,
                        ExistingRtsStatus::Yes,
                        "Yes",
                    );
                    ui.selectable_value(
                        &mut app.assumptions.existing_rts_status,
                        ExistingRtsStatus::No,
                        "No",
                    );
                    ui.selectable_value(
                        &mut app.assumptions.existing_rts_status,
                        ExistingRtsStatus::Unknown,
                        "Unknown",
                    );
                });
                ui.end_row();
            });

        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "Next: Configure Offers ->").clicked() {
                app.active_tab = AppTab::OffersParams;
            }
            if !app.records.is_empty() {
                badge(ui, "Ready for Offers", SUCCESS_BG, SUCCESS_TEXT);
            }
        });
    });

    let _ = BORDER;
}
