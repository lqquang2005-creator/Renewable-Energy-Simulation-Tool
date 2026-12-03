use egui::{Align, Color32, Layout, Stroke};
use egui_phosphor::regular;
use egui_plot::{Legend, Line, Plot, PlotPoints};
use sim_core::models::{ExistingRtsStatus, LunchPattern, ShiftCount, ValidationSeverity};
use sim_core::profile::{DayFilter, ProfileAggregation};

use crate::components::{
    badge, banner_frame, card_frame, format_grouped_f64, format_grouped_usize, format_slot_hhmm,
    kpi_card, mixed_icon_text, primary_button, render_upload_dropzone, segmented_pills,
    slot_grid_spacer, toggle_switch, uint_input_with_unit,
};
use crate::state::{trigger_file_pick, AppTab, EnergySimApp};
use crate::theme::{icon_font, palette, semibold_font};
use crate::views::shell::is_narrow_viewport;

pub fn render_import_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let narrow = is_narrow_viewport(ctx);

    if narrow {
        render_left_import_pane(ui, app, ctx);
        ui.add_space(14.0);
        render_right_profile_pane(ui, app, true);
    } else {
        let total_w = ui.available_width();
        let left_w = (total_w * 0.39).clamp(340.0, 480.0);
        let right_w = (total_w - left_w - 14.0).max(380.0);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_w);
                    ui.set_max_width(left_w);
                    render_left_import_pane(ui, app, ctx);
                },
            );

            ui.add_space(14.0);

            ui.allocate_ui_with_layout(
                egui::vec2(right_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_w);
                    ui.set_max_width(right_w);
                    render_right_profile_pane(ui, app, false);
                },
            );
        });
    }
}

fn render_left_import_pane(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let p = palette(ui);
    let is_hovered = ctx.input(|i| !i.raw.hovered_files.is_empty());

    // 1. Drag-and-Drop Upload + Column Mapping + Validation Card
    card_frame(p).show(ui, |ui| {
        ui.label(
            egui::RichText::new("Customer Consumption Data")
                .font(semibold_font(16.0))
                .color(p.text_primary),
        );
        ui.label(
            egui::RichText::new("Upload or drop a prepared .xlsx / .csv file (17,520 intervals).")
                .size(12.5)
                .color(p.text_muted),
        );
        ui.add_space(10.0);

        let (browse_clicked, sample_clicked) =
            render_upload_dropzone(ui, is_hovered, app.uploaded_filename.as_deref());
        if browse_clicked {
            trigger_file_pick(app.pending_upload.clone(), ctx.clone());
        }
        if sample_clicked {
            app.load_sample_di();
        }

        if let Some(err) = &app.parse_error {
            ui.add_space(10.0);
            banner_frame(p.error_bg, p.error_fg).show(ui, |ui| {
                ui.label(mixed_icon_text(
                    &format!("{} Error: {err}", regular::WARNING),
                    egui::FontId::proportional(13.0),
                    p.error_fg,
                ));
            });
        }

        if let Some(detected) = app.detected_columns.clone() {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Column Mapping")
                    .font(semibold_font(13.5))
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            let mut changed = false;
            egui::Grid::new("col_mapping_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Timestamp / Date:").color(p.text_muted));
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
                    ui.end_row();

                    ui.label(egui::RichText::new("Time (optional):").color(p.text_muted));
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
                    ui.end_row();

                    ui.label(egui::RichText::new("Consumption (kWh):").color(p.text_muted));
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
                    ui.end_row();
                });

            if changed {
                app.revalidate_and_recompute_profile();
            }
        }
    });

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

        let (status_txt, status_icon, status_fg, status_bg) = if report.is_blocking {
            ("Blocked", regular::WARNING, p.error_fg, p.error_bg)
        } else if warn_count > 0 {
            ("Warnings", regular::WARNING, p.warning_fg, p.warning_bg)
        } else {
            ("Valid", regular::CHECK, p.success_fg, p.success_bg)
        };

        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Data Quality & Validation")
                    .font(semibold_font(15.0))
                    .color(p.text_primary),
            );
            ui.add_space(10.0);
            ui.columns(2, |cols| {
                cols[0].vertical(|ui| {
                    kpi_card(
                        ui,
                        regular::DATABASE,
                        p.primary,
                        p.primary_soft,
                        "Total Rows",
                        &format_grouped_usize(report.row_count),
                        &report.filename,
                    );
                });
                cols[1].vertical(|ui| {
                    kpi_card(
                        ui,
                        regular::PULSE,
                        p.accent_blue,
                        p.bg_subtle,
                        "Parsed Intervals",
                        &format_grouped_usize(app.records.len()),
                        "Source preserved",
                    );
                });
            });
            ui.add_space(8.0);
            banner_frame(status_bg, status_fg).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(status_icon)
                            .font(icon_font(15.0))
                            .color(status_fg),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "Validation: {status_txt} ({err_count} errors, {warn_count} warnings)"
                        ))
                        .font(semibold_font(13.0))
                        .color(status_fg),
                    );
                });
            });

            if !report.issues.is_empty() {
                ui.add_space(10.0);
                let (bg, fg) = if report.is_blocking {
                    (p.error_bg, p.error_fg)
                } else {
                    (p.warning_bg, p.warning_fg)
                };
                banner_frame(bg, fg).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Validation Issues (showing up to 8 of {}):",
                            report.issues.len()
                        ))
                        .font(semibold_font(13.0))
                        .color(fg),
                    );
                    egui::ScrollArea::vertical()
                        .id_salt("validation_issues_scroll")
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for issue in report.issues.iter().take(8) {
                                let tag = match issue.severity {
                                    ValidationSeverity::Error => "[ERROR]",
                                    ValidationSeverity::Warning => "[WARN]",
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{tag} {}: {}",
                                        issue.code, issue.message
                                    ))
                                    .size(12.0)
                                    .color(fg),
                                );
                            }
                        });
                });
            }
        });
    }
}

fn render_right_profile_pane(ui: &mut egui::Ui, app: &mut EnergySimApp, narrow: bool) {
    let p = palette(ui);

    // 1. 48-Slot Daily Load Profile Card
    if let Some(profile) = app.daily_profile.clone() {
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Daily Load Profile (48 Half-Hour Slots)")
                    .font(semibold_font(16.0))
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let mut changed = false;
                if segmented_pills(
                    ui,
                    &mut app.profile_agg,
                    &[
                        (ProfileAggregation::Mean, "Mean"),
                        (ProfileAggregation::Median, "Median"),
                    ],
                ) {
                    changed = true;
                }
                ui.add_space(4.0);
                if segmented_pills(
                    ui,
                    &mut app.profile_day_filter,
                    &[
                        (DayFilter::AllDays, "All Days"),
                        (DayFilter::WeekdayOnly, "Mon–Sat"),
                        (DayFilter::SundayOnly, "Sunday"),
                    ],
                ) {
                    changed = true;
                }
                ui.add_space(6.0);
                if toggle_switch(
                    ui,
                    &mut app.profile_overlay_weekday_sun,
                    "Weekday / Sunday Overlay",
                )
                .changed()
                {
                    changed = true;
                }
                if changed {
                    app.recompute_profile();
                }
            });

            if !profile.slots_kwh.is_empty() {
                let daily_kwh: f64 = profile.slots_kwh.iter().sum();
                let peak_kwh = profile.slots_kwh.iter().copied().fold(0.0_f64, f64::max);
                let min_kwh = profile
                    .slots_kwh
                    .iter()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    badge(
                        ui,
                        &format!("Daily Total: {} kWh", format_grouped_f64(daily_kwh, 0)),
                        p.bg_subtle,
                        p.text_primary,
                    );
                    badge(
                        ui,
                        &format!("Peak Slot: {} kWh", format_grouped_f64(peak_kwh, 1)),
                        p.primary_soft,
                        p.primary,
                    );
                    badge(
                        ui,
                        &format!("Min Slot: {} kWh", format_grouped_f64(min_kwh, 1)),
                        p.bg_subtle,
                        p.text_muted,
                    );
                });
            }

            if let Some(msg) = &profile.midday_dip_warning.message {
                ui.add_space(10.0);
                banner_frame(p.warning_bg, p.warning_fg).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        badge(ui, "MIDDAY DIP WARNING", p.accent_amber, Color32::WHITE);
                        ui.label(egui::RichText::new(msg).size(12.5).color(p.warning_fg));
                    });
                });
            }

            ui.add_space(10.0);
            let plot_h = if narrow { 220.0 } else { 270.0 };
            let plot = Plot::new("daily_profile_plot")
                .height(plot_h)
                .allow_scroll(false)
                .legend(Legend::default())
                .x_grid_spacer(slot_grid_spacer)
                .x_axis_formatter(|mark, _| format_slot_hhmm(mark.value))
                .label_formatter(|name, val| {
                    let s = val.x.round().clamp(0.0, 47.0);
                    let hhmm = format_slot_hhmm(s);
                    format!(
                        "{name}\nSlot {} ({hhmm})\n{} kWh",
                        s as i32,
                        format_grouped_f64(val.y, 1)
                    )
                })
                .x_axis_label("Time of Day (30-min slots, 00:30–24:00)")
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
                        .color(p.primary)
                        .stroke(Stroke::new(2.5_f32, p.primary)),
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
                                .color(p.accent_blue)
                                .stroke(Stroke::new(1.5_f32, p.accent_blue)),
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
                                .color(p.accent_amber)
                                .stroke(Stroke::new(1.5_f32, p.accent_amber)),
                        );
                    }
                }
            });
        });
    } else {
        card_frame(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(regular::CHART_LINE)
                        .font(icon_font(20.0))
                        .color(p.text_muted),
                );
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Daily Load Profile Preview")
                            .font(semibold_font(15.5))
                            .color(p.text_primary),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Drop a .csv / .xlsx file on the left or click 'Load Sample (DI)' to inspect the 48-slot load curve and midday-dip diagnostics.",
                        )
                        .size(12.5)
                        .color(p.text_muted),
                    );
                });
            });
        });
    }

    ui.add_space(14.0);

    // 2. Operating Assumptions Card
    card_frame(p).show(ui, |ui| {
        ui.label(
            egui::RichText::new("Operating Assumptions & Existing RTS Status")
                .font(semibold_font(16.0))
                .color(p.text_primary),
        );
        ui.add_space(10.0);

        if narrow {
            ui.label(
                egui::RichText::new("Operating days per year")
                    .size(12.5)
                    .color(p.text_muted),
            );
            uint_input_with_unit(
                ui,
                "op_days_narrow",
                &mut app.assumptions.operating_days_per_year,
                1,
                366,
                "days/yr",
                90.0,
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Shift count")
                    .size(12.5)
                    .color(p.text_muted),
            );
            segmented_pills(
                ui,
                &mut app.assumptions.shift_count,
                &[
                    (ShiftCount::One, "1 Shift"),
                    (ShiftCount::Two, "2 Shifts"),
                    (ShiftCount::Three, "3 Shifts"),
                ],
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Lunch pattern")
                    .size(12.5)
                    .color(p.text_muted),
            );
            segmented_pills(
                ui,
                &mut app.assumptions.lunch_pattern,
                &[
                    (LunchPattern::NoSignificantChange, "No significant change"),
                    (LunchPattern::SignificantChange, "Significant change"),
                ],
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Existing RTS status")
                    .size(12.5)
                    .color(p.text_muted),
            );
            segmented_pills(
                ui,
                &mut app.assumptions.existing_rts_status,
                &[
                    (ExistingRtsStatus::Yes, "Yes"),
                    (ExistingRtsStatus::No, "No"),
                    (ExistingRtsStatus::Unknown, "Unknown"),
                ],
            );
        } else {
            egui::Grid::new("assumptions_grid")
                .num_columns(2)
                .spacing([14.0, 10.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Operating days per year:").color(p.text_muted));
                    uint_input_with_unit(
                        ui,
                        "op_days_wide",
                        &mut app.assumptions.operating_days_per_year,
                        1,
                        366,
                        "days/yr",
                        90.0,
                    );
                    ui.end_row();

                    ui.label(egui::RichText::new("Shift count:").color(p.text_muted));
                    segmented_pills(
                        ui,
                        &mut app.assumptions.shift_count,
                        &[
                            (ShiftCount::One, "1 Shift"),
                            (ShiftCount::Two, "2 Shifts"),
                            (ShiftCount::Three, "3 Shifts"),
                        ],
                    );
                    ui.end_row();

                    ui.label(egui::RichText::new("Lunch pattern:").color(p.text_muted));
                    segmented_pills(
                        ui,
                        &mut app.assumptions.lunch_pattern,
                        &[
                            (LunchPattern::NoSignificantChange, "No significant change"),
                            (LunchPattern::SignificantChange, "Significant change"),
                        ],
                    );
                    ui.end_row();

                    ui.label(egui::RichText::new("Existing RTS status:").color(p.text_muted));
                    segmented_pills(
                        ui,
                        &mut app.assumptions.existing_rts_status,
                        &[
                            (ExistingRtsStatus::Yes, "Yes"),
                            (ExistingRtsStatus::No, "No"),
                            (ExistingRtsStatus::Unknown, "Unknown"),
                        ],
                    );
                    ui.end_row();
                });
        }

        ui.add_space(14.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if primary_button(ui, "Next: Configure Offers ->").clicked() {
                app.active_tab = AppTab::OffersParams;
            }
            if !app.records.is_empty() {
                badge(
                    ui,
                    &format!("{} Ready for Offers", regular::CHECK),
                    p.success_bg,
                    p.success_fg,
                );
            }
        });
    });
}
