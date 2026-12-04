use egui::{Align, CornerRadius, Frame, Layout, Margin, Sense, Stroke};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular;
use egui_plot::{Legend, Line, Plot, PlotPoints};
use sim_sync::DatasetStatus;

use crate::components::{
    badge, card_frame, confirm_modal, danger_button, empty_state_card,
    format_grouped_f64, format_grouped_usize, format_slot_hhmm, format_usd_grouped,
    ghost_icon_button, hairline_table_scope, mixed_icon_text, primary_button, secondary_button,
    segmented_pills, skeleton_bars, slot_grid_spacer, subtle_card_frame, table_cell,
    table_header_cell, table_mono_cell, table_text_cell, toggle_switch, underline_tabs,
};
use crate::prefs::ThemeMode;
use crate::state::{AppTab, DatasetStatusFilter, EnergySimApp, SiteSubTab};
use crate::sync_bridge::{
    run_activate_dataset, run_create_customer, run_create_site, run_delete_customer,
    run_load_dataset_bytes, run_mark_superseded, run_sign_in, run_sign_out,
    run_update_customer, run_upload_dataset,
};
use crate::theme::{icon_font, mono_font, palette, palette_for_ctx, semibold_font};
use crate::views::shell::{is_narrow_viewport, render_unified_status_strip};

pub fn render_login_gate(ctx: &egui::Context, app: &mut EnergySimApp) {
    let p = palette_for_ctx(ctx);

    egui::CentralPanel::default()
        .frame(
            Frame::NONE
                .fill(p.bg_canvas)
                .inner_margin(Margin::symmetric(24, 18)),
        )
        .show(ctx, |ui| {
            // Subtle top-right theme toggle on the entry screen
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let theme_icon = match app.ui_prefs.theme_mode {
                        ThemeMode::System => regular::DESKTOP,
                        ThemeMode::Light => regular::SUN,
                        ThemeMode::Dark => regular::MOON,
                    };
                    let label = format!("{theme_icon} {}", app.ui_prefs.theme_mode.label());
                    if secondary_button(ui, &label).clicked() {
                        app.update_prefs(ctx, |prefs| {
                            prefs.theme_mode = prefs.theme_mode.next();
                        });
                    }
                });
            });

            let avail_h = ui.available_height();
            let top_pad = ((avail_h - 380.0) * 0.42).max(16.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(top_pad);
                    let avail_w = ui.available_width();
                    let card_w = avail_w.min(400.0);
                    let pad_left = ((avail_w - card_w) * 0.5).max(0.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if pad_left > 0.0 {
                            ui.add_space(pad_left);
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(card_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(card_w);
                                render_internal_login_card(ui, app, ctx);
                            },
                        );
                    });
                });
        });
}

fn render_internal_login_card(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            Frame::NONE
                .fill(p.primary_soft)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(9))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(regular::LIGHTNING)
                            .font(icon_font(18.0))
                            .color(p.primary),
                    );
                });
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Energy Sim")
                        .font(semibold_font(17.0))
                        .color(p.text_primary),
                );
                ui.label(
                    egui::RichText::new("Internal Simulation Portal")
                        .size(12.5)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(14.0);
        render_unified_status_strip(ui, app);

        let field_w = ui.available_width();

        if let Some(err) = &app.sync_config_error {
            subtle_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(format!(
                        "{} Cloud workspace is not configured ({err}).",
                        regular::INFO
                    ))
                    .size(12.0)
                    .color(p.text_muted),
                );
            });
            ui.add_space(12.0);
            let offline_primary = egui::Button::new(mixed_icon_text(
                "Work Offline ->",
                semibold_font(13.5),
                p.primary_fg,
            ))
            .fill(p.primary)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(field_w, 36.0));
            if ui.add(offline_primary).clicked() {
                app.sync_status = None;
                app.entered_workspace = true;
                app.active_tab = AppTab::ProjectsCloud;
            }
            return;
        }

        if let Some(client) = app.sync_client.clone() {
            ui.label(egui::RichText::new("Account").size(12.5).color(p.text_muted));
            ui.add_space(3.0);
            let email_resp = ui.add(
                egui::TextEdit::singleline(&mut app.login_email)
                    .hint_text("username@company.com")
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(field_w),
            );
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Password").size(12.5).color(p.text_muted));
            ui.add_space(3.0);
            let pass_resp = ui.add(
                egui::TextEdit::singleline(&mut app.login_password)
                    .password(true)
                    .hint_text("Enter password")
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(field_w),
            );

            let submit_enter = (email_resp.lost_focus() || pass_resp.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter));

            let can_submit = !app.login_email.trim().is_empty()
                && !app.login_password.is_empty()
                && app.sync_busy.is_none();

            ui.add_space(16.0);
            ui.add_enabled_ui(can_submit, |ui| {
                let sign_in_btn = egui::Button::new(mixed_icon_text(
                    &format!("{} Sign In", regular::SIGN_IN),
                    semibold_font(13.5),
                    p.primary_fg,
                ))
                .fill(p.primary)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8))
                .min_size(egui::vec2(field_w, 36.0));
                if ui.add(sign_in_btn).clicked() || (can_submit && submit_enter) {
                    app.sync_busy = Some("Signing in...".to_string());
                    run_sign_in(
                        client,
                        app.sync_queue.clone(),
                        ctx.clone(),
                        app.login_email.trim().to_string(),
                        app.login_password.clone(),
                    );
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            let offline_btn = egui::Button::new(mixed_icon_text(
                "Work Offline",
                semibold_font(13.0),
                p.text_primary,
            ))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(field_w, 34.0));
            if ui.add(offline_btn).clicked() {
                app.sync_status = None;
                app.entered_workspace = true;
                app.active_tab = AppTab::ProjectsCloud;
            }
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Continue locally without cloud project sync")
                        .size(11.5)
                        .color(p.text_muted),
                );
            });
        }
    });
}

pub fn render_projects_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    if app.session.is_none() {
        render_offline_projects_view(ui, app);
        return;
    }

    let narrow = is_narrow_viewport(ctx);
    render_workspace_top_strip(ui, app, ctx, narrow);
    ui.add_space(12.0);

    let show_customer_panel = !narrow && !app.ui_prefs.customer_panel_collapsed;

    if show_customer_panel {
        let total_width = ui.available_width();
        let sidebar_width = 264.0_f32.min((total_width * 0.30).max(220.0));
        let right_width = (total_width - sidebar_width - 14.0).max(340.0);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(sidebar_width, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(sidebar_width);
                    render_customer_panel(ui, app, ctx, true);
                },
            );

            ui.add_space(14.0);

            ui.allocate_ui_with_layout(
                egui::vec2(right_width, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_width);
                    render_customer_workspace(ui, app, ctx, narrow);
                },
            );
        });
    } else {
        if app.show_new_customer_form || app.selected_customer_id.is_none() {
            render_customer_panel(ui, app, ctx, false);
            ui.add_space(12.0);
        }
        render_customer_workspace(ui, app, ctx, narrow);
    }

    render_delete_customer_modal(app, ctx);
}

fn render_offline_projects_view(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(mixed_icon_text(
                &format!("{} Projects", regular::BUILDINGS),
                semibold_font(17.0),
                p.text_primary,
            ));
            badge(ui, "Offline Mode", p.bg_subtle, p.text_muted);
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "You are working locally in Offline Mode. Customer and site cloud synchronization is paused; consumption files, offers, and simulation outputs stay within this session.",
            )
            .size(13.0)
            .color(p.text_muted),
        );
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, "Open Import & Profile ->").clicked() {
                app.active_tab = AppTab::ImportProfile;
            }
            if app.sync_client.is_some()
                && secondary_button(ui, &format!("{} Sign In to Sync Projects", regular::SIGN_IN))
                    .clicked()
            {
                app.sync_status = None;
                app.entered_workspace = false;
            }
        });
        if let Some(err) = &app.sync_config_error {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("Cloud sync unavailable: {err}"))
                    .size(12.0)
                    .color(p.text_muted),
            );
        }
    });

    if app.uploaded_filename.is_some() || !app.results.is_empty() {
        ui.add_space(12.0);
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Current Local Session")
                    .font(semibold_font(15.0))
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            if let Some(name) = &app.uploaded_filename {
                ui.label(
                    egui::RichText::new(format!(
                        "Loaded file: {} ({} intervals)",
                        name,
                        format_grouped_usize(app.records.len())
                    ))
                    .size(13.0)
                    .color(p.text_primary),
                );
            }
            ui.label(
                egui::RichText::new(format!(
                    "Configured offers: {}   •   Simulated results: {}",
                    app.offer_drafts.len(),
                    app.results.len()
                ))
                .size(12.5)
                .color(p.text_muted),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, "Configure Offers ->").clicked() {
                    app.active_tab = AppTab::OffersParams;
                }
                if !app.results.is_empty() && secondary_button(ui, "View Results ->").clicked() {
                    app.active_tab = AppTab::ResultsExport;
                }
            });
        });
    }
}

fn render_workspace_top_strip(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    ctx: &egui::Context,
    narrow: bool,
) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            // Left: Customer switcher when panel is collapsed or viewport is narrow
            if narrow || app.ui_prefs.customer_panel_collapsed {
                if !narrow
                    && secondary_button(
                        ui,
                        &format!(
                            "{} Show Customers ({})",
                            regular::SIDEBAR_SIMPLE,
                            app.customers.len()
                        ),
                    )
                    .clicked()
                {
                    app.update_prefs(ctx, |prefs| prefs.customer_panel_collapsed = false);
                }

                let selected_label = app
                    .active_customer()
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Select customer...".to_string());
                let mut picked: Option<uuid::Uuid> = None;
                egui::ComboBox::from_id_salt("compact_customer_picker")
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for c in &app.customers {
                            if ui
                                .selectable_label(app.selected_customer_id == Some(c.id), &c.name)
                                .clicked()
                            {
                                picked = Some(c.id);
                            }
                        }
                    });
                if let Some(cid) = picked {
                    app.select_customer(cid, ctx);
                }

                let new_label = if app.show_new_customer_form {
                    "Close Form"
                } else {
                    "+ New Customer"
                };
                if secondary_button(ui, new_label).clicked() {
                    app.show_new_customer_form = !app.show_new_customer_form;
                }
            } else {
                ui.label(
                    egui::RichText::new("Cloud Projects Workspace")
                        .font(semibold_font(15.0))
                        .color(p.text_primary),
                );
                badge(
                    ui,
                    &format!("{} customers", app.customers.len()),
                    p.bg_subtle,
                    p.text_muted,
                );
            }

            // Right: Session pill & Sign Out
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let (Some(session), Some(client)) =
                    (app.session.clone(), app.sync_client.clone())
                {
                    ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                        if secondary_button(ui, &format!("{} Sign Out", regular::SIGN_OUT))
                            .clicked()
                        {
                            app.sync_busy = Some("Signing out...".to_string());
                            run_sign_out(client, session.clone(), app.sync_queue.clone(), ctx.clone());
                        }
                    });
                    badge(
                        ui,
                        session.user.email.as_deref().unwrap_or("analyst"),
                        p.success_bg,
                        p.success_fg,
                    );
                }
            });
        });
    });
}

fn render_customer_panel(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    ctx: &egui::Context,
    can_collapse: bool,
) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Customers ({})", app.customers.len()))
                    .font(semibold_font(15.0))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if can_collapse
                    && ghost_icon_button(ui, regular::CARET_LEFT, "Collapse customer panel")
                        .clicked()
                {
                    app.update_prefs(ctx, |prefs| prefs.customer_panel_collapsed = true);
                }
                let btn_label = if app.show_new_customer_form {
                    "Close"
                } else {
                    "+ New"
                };
                if secondary_button(ui, btn_label).clicked() {
                    app.show_new_customer_form = !app.show_new_customer_form;
                }
            });
        });

        ui.add_space(8.0);

        // Search input
        ui.horizontal(|ui| {
            let search_w = if app.customer_search.is_empty() {
                ui.available_width()
            } else {
                (ui.available_width() - 34.0).max(120.0)
            };
            ui.add(
                egui::TextEdit::singleline(&mut app.customer_search)
                    .hint_text(format!("{} Search customers...", regular::MAGNIFYING_GLASS))
                    .desired_width(search_w),
            );
            if !app.customer_search.is_empty()
                && ghost_icon_button(ui, regular::X, "Clear search").clicked()
            {
                app.customer_search.clear();
            }
        });

        // Collapsible New Customer form
        if app.show_new_customer_form {
            ui.add_space(8.0);
            subtle_card_frame(p).show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Create Customer")
                        .font(semibold_font(12.5))
                        .color(p.text_primary),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_customer_name)
                        .hint_text("Customer name (required)")
                        .desired_width(ui.available_width()),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_customer_notes)
                        .hint_text("Notes / industry (optional)")
                        .desired_width(ui.available_width()),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let can_create =
                        !app.new_customer_name.trim().is_empty() && app.sync_busy.is_none();
                    ui.add_enabled_ui(can_create, |ui| {
                        if primary_button(ui, "Create").clicked() {
                            if let (Some(client), Some(session)) =
                                (app.sync_client.clone(), app.session.clone())
                            {
                                app.sync_busy = Some("Creating customer...".to_string());
                                run_create_customer(
                                    client,
                                    session,
                                    app.sync_queue.clone(),
                                    ctx.clone(),
                                    app.new_customer_name.trim().to_string(),
                                    app.new_customer_notes.trim().to_string(),
                                );
                            }
                        }
                    });
                    if secondary_button(ui, "Cancel").clicked() {
                        app.show_new_customer_form = false;
                        app.new_customer_name.clear();
                        app.new_customer_notes.clear();
                    }
                });
            });
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);

        let query = app.customer_search.trim().to_ascii_lowercase();
        let filtered: Vec<_> = app
            .customers
            .iter()
            .filter(|c| {
                query.is_empty()
                    || c.name.to_ascii_lowercase().contains(&query)
                    || c.notes.to_ascii_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            if app.customers.is_empty() && app.sync_busy.is_some() {
                skeleton_bars(ui, 5, 42.0);
                return;
            }
            let empty_msg = if app.customers.is_empty() {
                "No customers yet. Click '+ New' above."
            } else {
                "No customers match your search."
            };
            ui.label(egui::RichText::new(empty_msg).size(12.5).color(p.text_muted));
            return;
        }

        let mut clicked_cust = None;
        egui::ScrollArea::vertical()
            .id_salt("customers_sidebar_scroll")
            .max_height(460.0)
            .show(ui, |ui| {
                for c in &filtered {
                    let selected = app.selected_customer_id == Some(c.id);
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
                            ui.label(
                                egui::RichText::new(&c.name)
                                    .font(semibold_font(13.5))
                                    .color(if selected { p.primary } else { p.text_primary }),
                            );
                            if !c.notes.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(&c.notes)
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "Updated {}",
                                    c.updated_at.format("%Y-%m-%d")
                                ))
                                .font(mono_font(10.5))
                                .color(p.text_muted),
                            );
                        })
                        .response
                        .interact(Sense::click());

                    if resp.clicked() {
                        clicked_cust = Some(c.id);
                    }
                    ui.add_space(4.0);
                }
            });

        if let Some(cid) = clicked_cust {
            app.select_customer(cid, ctx);
        }
    });
}

fn render_customer_workspace(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    ctx: &egui::Context,
    narrow: bool,
) {
    let p = palette(ui);
    let Some(customer) = app.active_customer().cloned() else {
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("No Customer Selected")
                    .font(semibold_font(16.0))
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Select a customer from the Customers list or click '+ New' to create one.",
                )
                .color(p.text_muted),
            );
        });
        return;
    };

    // A. Customer Detail & Sites Header Card
    card_frame(p).show(ui, |ui| {
        let is_editing = app
            .editing_customer
            .as_ref()
            .map(|(id, _, _)| *id == customer.id)
            .unwrap_or(false);

        if is_editing {
            if let Some((cid, edit_name, edit_notes)) = app.editing_customer.as_mut() {
                let cid = *cid;
                ui.label(
                    egui::RichText::new("Edit Customer")
                        .font(semibold_font(15.0))
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                let field_w = if narrow { ui.available_width() } else { 340.0 };
                ui.label(egui::RichText::new("Customer Name").size(12.0).color(p.text_muted));
                ui.add(egui::TextEdit::singleline(edit_name).desired_width(field_w));
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Notes").size(12.0).color(p.text_muted));
                ui.add(egui::TextEdit::singleline(edit_notes).desired_width(field_w));
                ui.add_space(8.0);
                let name_trimmed = edit_name.trim().to_string();
                let notes_trimmed = edit_notes.trim().to_string();
                ui.horizontal(|ui| {
                    let can_save = !name_trimmed.is_empty() && app.sync_busy.is_none();
                    ui.add_enabled_ui(can_save, |ui| {
                        if primary_button(ui, "Save Changes").clicked() {
                            if let (Some(client), Some(session)) =
                                (app.sync_client.clone(), app.session.clone())
                            {
                                app.sync_busy = Some("Saving customer...".to_string());
                                run_update_customer(
                                    client,
                                    session,
                                    app.sync_queue.clone(),
                                    ctx.clone(),
                                    cid,
                                    name_trimmed,
                                    notes_trimmed,
                                );
                            }
                        }
                    });
                    if secondary_button(ui, "Cancel").clicked() {
                        app.editing_customer = None;
                    }
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&customer.name)
                            .font(semibold_font(18.0))
                            .color(p.text_primary),
                    );
                    let note_txt = if customer.notes.trim().is_empty() {
                        "No notes"
                    } else {
                        customer.notes.trim()
                    };
                    ui.label(egui::RichText::new(note_txt).size(12.5).color(p.text_muted));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                        if danger_button(ui, &format!("{} Delete", regular::TRASH), false).clicked()
                        {
                            app.confirm_delete_customer =
                                Some((customer.id, customer.name.clone()));
                        }
                    });
                    if secondary_button(ui, &format!("{} Edit", regular::PENCIL_SIMPLE)).clicked() {
                        app.editing_customer = Some((
                            customer.id,
                            customer.name.clone(),
                            customer.notes.clone(),
                        ));
                    }
                });
            });
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);

        // B. Sites Selector Bar
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Sites ({})", app.sites.len()))
                    .font(semibold_font(14.0))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let txt = if app.show_new_site_form {
                    "Close"
                } else {
                    "+ Add Site"
                };
                if secondary_button(ui, txt).clicked() {
                    app.show_new_site_form = !app.show_new_site_form;
                }
            });
        });

        ui.add_space(6.0);
        if app.sites.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No sites for this customer yet. Click '+ Add Site' to create one.",
                )
                .size(12.5)
                .color(p.text_muted),
            );
        } else {
            let mut clicked_site = None;
            ui.horizontal_wrapped(|ui| {
                for s in &app.sites {
                    let selected = app.selected_site_id == Some(s.id);
                    let label = if s.location.trim().is_empty() {
                        s.name.clone()
                    } else {
                        format!("{} ({})", s.name, s.location)
                    };
                    let (fill, text_color, stroke) = if selected {
                        (p.cta_invert_bg, p.cta_invert_fg, Stroke::NONE)
                    } else {
                        (p.bg_subtle, p.text_primary, Stroke::new(1.0_f32, p.border))
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .font(semibold_font(13.0))
                            .color(text_color),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add(btn).clicked() {
                        clicked_site = Some(s.id);
                    }
                }
            });
            if let Some(sid) = clicked_site {
                app.select_site(sid, ctx);
            }
        }

        if app.show_new_site_form {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_site_name)
                        .hint_text("Site / factory name")
                        .desired_width(200.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_site_location)
                        .hint_text("Location (optional)")
                        .desired_width(180.0),
                );
                let can_create =
                    !app.new_site_name.trim().is_empty() && app.sync_busy.is_none();
                ui.add_enabled_ui(can_create, |ui| {
                    if primary_button(ui, "Create Site").clicked() {
                        if let (Some(client), Some(session)) =
                            (app.sync_client.clone(), app.session.clone())
                        {
                            app.sync_busy = Some("Creating site...".to_string());
                            run_create_site(
                                client,
                                session,
                                app.sync_queue.clone(),
                                ctx.clone(),
                                customer.id,
                                app.new_site_name.trim().to_string(),
                                app.new_site_location.trim().to_string(),
                            );
                        }
                    }
                });
            });
        }
    });

    let Some(site_id) = app.selected_site_id else {
        return;
    };

    ui.add_space(12.0);

    // C. Selected Site Sub-tabs (Datasets & Files | Cloud Offers | Run History)
    card_frame(p).show(ui, |ui| {
        let subtabs = [
            (
                SiteSubTab::Datasets,
                format!("Datasets & Baselines ({})", app.cloud_datasets.len()),
            ),
            (
                SiteSubTab::Offers,
                format!("Cloud Offers ({})", app.cloud_offers.len()),
            ),
            (
                SiteSubTab::RunHistory,
                format!("Run History ({})", app.simulation_runs.len()),
            ),
        ];
        underline_tabs(ui, &mut app.site_subtab, &subtabs);
        ui.add_space(12.0);

        match app.site_subtab {
            SiteSubTab::Datasets => render_site_datasets_subtab(ui, app, ctx, site_id),
            SiteSubTab::Offers => render_site_offers_subtab(ui, app, ctx),
            SiteSubTab::RunHistory => render_site_runs_subtab(ui, app),
        }
    });
}

fn render_site_datasets_subtab(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    ctx: &egui::Context,
    site_id: uuid::Uuid,
) {
    let p = palette(ui);

    if app.cloud_datasets.is_empty() {
        if app.sync_busy.is_some() {
            skeleton_bars(ui, 4, 30.0);
        } else {
            empty_state_card(
                ui,
                regular::DATABASE,
                "No datasets uploaded yet",
                "Upload a consumption file in Import & Profile, then save it to this site below.",
            );
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("{} Filter:", regular::FUNNEL))
                    .size(12.5)
                    .color(p.text_muted),
            );
            segmented_pills(
                ui,
                &mut app.dataset_status_filter,
                &[
                    (DatasetStatusFilter::All, "All"),
                    (DatasetStatusFilter::Active, "Active"),
                    (DatasetStatusFilter::Draft, "Draft"),
                    (DatasetStatusFilter::Archived, "Archived"),
                ],
            );
        });
        ui.add_space(8.0);

        let filtered_datasets: Vec<sim_sync::ConsumptionDataset> = app
            .cloud_datasets
            .iter()
            .filter(|ds| match app.dataset_status_filter {
                DatasetStatusFilter::All => true,
                DatasetStatusFilter::Active => ds.status == DatasetStatus::Active,
                DatasetStatusFilter::Draft => ds.status == DatasetStatus::Draft,
                DatasetStatusFilter::Archived => {
                    ds.status == DatasetStatus::Archived || ds.status == DatasetStatus::Superseded
                }
            })
            .cloned()
            .collect();

        let mut action_load: Option<sim_sync::ConsumptionDataset> = None;
        let mut action_activate: Option<uuid::Uuid> = None;
        let mut action_supersede: Option<uuid::Uuid> = None;

        if filtered_datasets.is_empty() {
            empty_state_card(
                ui,
                regular::FUNNEL,
                "No datasets match this status",
                "Select 'All' to view all uploaded baseline versions for this site.",
            );
        } else {
            egui::ScrollArea::horizontal()
                .id_salt("cloud_datasets_scroll")
                .show(ui, |ui| {
                    hairline_table_scope(ui, |ui| {
                        TableBuilder::new(ui)
                            .id_salt("cloud_datasets_hairline_table")
                            .striped(false)
                            .vscroll(false)
                            .sense(Sense::hover())
                            .column(Column::exact(60.0))
                            .column(Column::exact(105.0))
                            .column(Column::initial(150.0).at_least(120.0).clip(true))
                            .column(Column::exact(140.0))
                            .column(Column::exact(76.0))
                            .column(Column::initial(160.0).at_least(130.0).clip(true))
                            .column(Column::exact(220.0))
                            .header(30.0, |mut header| {
                                table_header_cell(&mut header, "Ver", false);
                                table_header_cell(&mut header, "Status", false);
                                table_header_cell(&mut header, "Label", false);
                                table_header_cell(&mut header, "Year / Period", false);
                                table_header_cell(&mut header, "Rows", true);
                                table_header_cell(&mut header, "Filename", false);
                                table_header_cell(&mut header, "Actions", false);
                            })
                            .body(|mut body| {
                                for ds in &filtered_datasets {
                                    let is_loaded = app.loaded_dataset_id == Some(ds.id);
                                    body.row(36.0, |mut row| {
                                        let ver_txt = if is_loaded {
                                            format!("v{} *", ds.version_no)
                                        } else {
                                            format!("v{}", ds.version_no)
                                        };
                                        table_text_cell(
                                            &mut row,
                                            &ver_txt,
                                            is_loaded,
                                            if is_loaded { p.primary } else { p.text_primary },
                                        );

                                        table_cell(&mut row, false, |ui| {
                                            let (st_txt, st_bg, st_fg) = match ds.status {
                                                DatasetStatus::Active => ("ACTIVE", p.success_bg, p.success_fg),
                                                DatasetStatus::Archived => ("ARCHIVED", p.bg_subtle, p.text_muted),
                                                DatasetStatus::Draft => ("DRAFT", p.warning_bg, p.warning_fg),
                                                DatasetStatus::Superseded => ("SUPERSEDED", p.error_bg, p.error_fg),
                                            };
                                            badge(ui, st_txt, st_bg, st_fg);
                                        });

                                        let lbl = if ds.label.is_empty() { "-" } else { &ds.label };
                                        table_text_cell(&mut row, lbl, false, p.text_primary);

                                        let period = match (ds.data_year, ds.period_start, ds.period_end) {
                                            (Some(y), Some(s), Some(e)) => format!("{y} ({s}..{e})"),
                                            (Some(y), _, _) => format!("{y}"),
                                            _ => "-".to_string(),
                                        };
                                        table_text_cell(&mut row, &period, false, p.text_muted);

                                        table_mono_cell(
                                            &mut row,
                                            &format_grouped_usize(ds.row_count as usize),
                                            p.text_primary,
                                        );
                                        table_text_cell(&mut row, &ds.source_filename, false, p.text_muted);

                                        table_cell(&mut row, false, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if secondary_button(ui, "Load").clicked()
                                                    && app.sync_busy.is_none()
                                                {
                                                    action_load = Some(ds.clone());
                                                }
                                                if ds.status != DatasetStatus::Active {
                                                    ui.add_enabled_ui(
                                                        ds.is_simulatable() && app.sync_busy.is_none(),
                                                        |ui| {
                                                            if secondary_button(ui, "Activate")
                                                                .on_hover_text(
                                                                    "Requires 17,520 rows and zero blocking errors",
                                                                )
                                                                .clicked()
                                                            {
                                                                action_activate = Some(ds.id);
                                                            }
                                                        },
                                                    );
                                                }
                                                if ds.status != DatasetStatus::Superseded
                                                    && ds.status != DatasetStatus::Active
                                                    && secondary_button(ui, "Supersede").clicked()
                                                    && app.sync_busy.is_none()
                                                {
                                                    action_supersede = Some(ds.id);
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                    });
                });
        }

        if let Some(ds) = action_load {
            if let (Some(client), Some(session)) = (app.sync_client.clone(), app.session.clone()) {
                app.sync_busy = Some(format!("Loading v{}...", ds.version_no));
                run_load_dataset_bytes(
                    client,
                    app.file_cache.clone(),
                    session,
                    app.sync_queue.clone(),
                    ctx.clone(),
                    ds,
                );
            }
        }
        if let Some(ds_id) = action_activate {
            if let (Some(client), Some(session)) = (app.sync_client.clone(), app.session.clone()) {
                app.sync_busy = Some("Activating baseline...".to_string());
                run_activate_dataset(client, session, app.sync_queue.clone(), ctx.clone(), ds_id);
            }
        }
        if let Some(ds_id) = action_supersede {
            if let (Some(client), Some(session)) = (app.sync_client.clone(), app.session.clone()) {
                app.sync_busy = Some("Updating dataset status...".to_string());
                run_mark_superseded(
                    client,
                    session,
                    app.sync_queue.clone(),
                    ctx.clone(),
                    ds_id,
                    None,
                );
            }
        }

        if app.cloud_datasets.len() >= 2 {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);
            render_baseline_diff(ui, app);
        }
    }

    // Upload Local File Form
    ui.add_space(14.0);
    ui.separator();
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("Upload Local Consumption File to This Site")
            .font(semibold_font(14.0))
            .color(p.text_primary),
    );
    ui.add_space(6.0);

    if let (Some(filename), Some(raw_bytes), Some(report)) = (
        app.uploaded_filename.clone(),
        app.uploaded_bytes.clone(),
        app.validation_report.clone(),
    ) {
        let can_activate = app.records.len() == 17_520 && !report.is_blocking;
        if !can_activate {
            app.upload_activate_now = false;
        }

        ui.horizontal_wrapped(|ui| {
            badge(
                ui,
                &format!(
                    "Local file: {filename} ({} rows)",
                    format_grouped_usize(app.records.len())
                ),
                p.primary_soft,
                p.primary,
            );
            ui.label(egui::RichText::new("Label:").color(p.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut app.upload_label)
                    .hint_text("e.g. 2026 Baseline")
                    .desired_width(170.0),
            );

            ui.label(egui::RichText::new("Supersedes:").color(p.text_muted));
            let sup_label = app
                .upload_supersedes_id
                .and_then(|id| app.cloud_datasets.iter().find(|d| d.id == id))
                .map(|d| format!("v{} ({})", d.version_no, d.label))
                .unwrap_or_else(|| "(None)".to_string());
            egui::ComboBox::from_id_salt("upload_supersedes_combo")
                .selected_text(sup_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.upload_supersedes_id, None, "(None)");
                    for d in &app.cloud_datasets {
                        ui.selectable_value(
                            &mut app.upload_supersedes_id,
                            Some(d.id),
                            format!("v{} — {}", d.version_no, d.label),
                        );
                    }
                });
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if app.upload_supersedes_id.is_some() {
                ui.label(egui::RichText::new("Reason:").color(p.text_muted));
                ui.add(
                    egui::TextEdit::singleline(&mut app.upload_change_reason)
                        .hint_text("Correction reason")
                        .desired_width(220.0),
                );
            }
            ui.add_enabled_ui(can_activate, |ui| {
                toggle_switch(ui, &mut app.upload_activate_now, "Set as Active Baseline");
            });
            if !can_activate {
                ui.label(
                    egui::RichText::new("(Saved as Draft: requires 17,520 valid rows to Activate)")
                        .size(11.5)
                        .color(p.warning_fg),
                );
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_upload = !app.records.is_empty() && app.sync_busy.is_none();
                ui.add_enabled_ui(can_upload, |ui| {
                    if primary_button(
                        ui,
                        &format!("{} Upload to Site", regular::UPLOAD_SIMPLE),
                    )
                    .clicked()
                    {
                        if let (Some(client), Some(session)) =
                            (app.sync_client.clone(), app.session.clone())
                        {
                            let label = if app.upload_label.trim().is_empty() {
                                filename.clone()
                            } else {
                                app.upload_label.trim().to_string()
                            };
                            let reason = if app.upload_change_reason.trim().is_empty() {
                                None
                            } else {
                                Some(app.upload_change_reason.trim().to_string())
                            };
                            app.sync_busy = Some("Uploading dataset to Supabase...".to_string());
                            run_upload_dataset(
                                client,
                                app.file_cache.clone(),
                                session,
                                app.sync_queue.clone(),
                                ctx.clone(),
                                site_id,
                                label,
                                filename,
                                raw_bytes,
                                app.records.clone(),
                                app.mapping.clone(),
                                report,
                                app.assumptions.clone(),
                                app.upload_supersedes_id,
                                reason,
                                app.upload_activate_now,
                            );
                        }
                    }
                });
            });
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("No local file loaded yet.")
                    .size(12.5)
                    .color(p.text_muted),
            );
            if secondary_button(ui, "Open Import & Profile ->").clicked() {
                app.active_tab = AppTab::ImportProfile;
            }
        });
    }
}

fn render_site_offers_subtab(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let p = palette(ui);
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
            if primary_button(ui, "Save Editor Offers to Cloud").clicked() {
                app.save_offers_to_cloud(ctx);
            }
        });
        ui.add_enabled_ui(!app.cloud_offers.is_empty(), |ui| {
            if secondary_button(ui, "Load Cloud Offers into Editor").clicked() {
                app.load_cloud_offers_into_drafts();
                app.active_tab = AppTab::OffersParams;
            }
        });
    });

    ui.add_space(12.0);
    if app.cloud_offers.is_empty() {
        if app.sync_busy.is_some() {
            skeleton_bars(ui, 3, 30.0);
        } else {
            empty_state_card(
                ui,
                regular::SLIDERS_HORIZONTAL,
                "No cloud offers saved yet",
                "Configure offers in Offers & Params, then click 'Save Editor Offers to Cloud'.",
            );
        }
    } else {
        egui::ScrollArea::horizontal()
            .id_salt("cloud_offers_scroll")
            .show(ui, |ui| {
                hairline_table_scope(ui, |ui| {
                    TableBuilder::new(ui)
                        .id_salt("cloud_offers_hairline_table")
                        .striped(false)
                        .vscroll(false)
                        .sense(Sense::hover())
                        .column(Column::initial(220.0).at_least(160.0).clip(true))
                        .column(Column::exact(68.0))
                        .column(Column::exact(105.0))
                        .column(Column::exact(105.0))
                        .column(Column::exact(105.0))
                        .column(Column::exact(140.0))
                        .header(30.0, |mut header| {
                            table_header_cell(&mut header, "Offer Name", false);
                            table_header_cell(&mut header, "Version", true);
                            table_header_cell(&mut header, "RTS", true);
                            table_header_cell(&mut header, "Solar vPPA", true);
                            table_header_cell(&mut header, "Wind vPPA", true);
                            table_header_cell(&mut header, "Updated", false);
                        })
                        .body(|mut body| {
                            for o in &app.cloud_offers {
                                body.row(34.0, |mut row| {
                                    table_text_cell(&mut row, &o.name, true, p.text_primary);
                                    table_mono_cell(&mut row, &format!("v{}", o.version), p.text_muted);
                                    table_mono_cell(
                                        &mut row,
                                        &o.rts_config_json
                                            .as_ref()
                                            .map(|r| format!("{:.2} MWp", r.size_mwp))
                                            .unwrap_or_else(|| "-".to_string()),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &o.solar_vppa_config_json
                                            .as_ref()
                                            .map(|s| format!("{:.2} MWp", s.size_mwp))
                                            .unwrap_or_else(|| "-".to_string()),
                                        p.text_primary,
                                    );
                                    table_mono_cell(
                                        &mut row,
                                        &o.wind_vppa_config_json
                                            .as_ref()
                                            .map(|w| format!("{:.2} MW", w.size_mw))
                                            .unwrap_or_else(|| "-".to_string()),
                                        p.text_primary,
                                    );
                                    table_text_cell(
                                        &mut row,
                                        &o.updated_at.format("%Y-%m-%d %H:%M").to_string(),
                                        false,
                                        p.text_muted,
                                    );
                                });
                            }
                        });
                });
            });
    }
}

fn render_site_runs_subtab(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    let p = palette(ui);
    if app.simulation_runs.is_empty() {
        if app.sync_busy.is_some() {
            skeleton_bars(ui, 4, 30.0);
        } else {
            empty_state_card(
                ui,
                regular::CHART_BAR,
                "No simulation snapshots saved yet",
                "Run simulations in Offers & Params, then save run snapshots in Results & Export.",
            );
        }
        return;
    }

    egui::ScrollArea::horizontal()
        .id_salt("sim_runs_scroll")
        .show(ui, |ui| {
            hairline_table_scope(ui, |ui| {
                TableBuilder::new(ui)
                    .id_salt("sim_runs_hairline_table")
                    .striped(false)
                    .vscroll(false)
                    .sense(Sense::hover())
                    .column(Column::exact(132.0))
                    .column(Column::initial(180.0).at_least(140.0).clip(true))
                    .column(Column::exact(125.0))
                    .column(Column::exact(125.0))
                    .column(Column::exact(115.0))
                    .column(Column::exact(82.0))
                    .column(Column::exact(115.0))
                    .column(Column::exact(105.0))
                    .header(30.0, |mut header| {
                        table_header_cell(&mut header, "Run Time (UTC)", false);
                        table_header_cell(&mut header, "Offer", false);
                        table_header_cell(&mut header, "Baseline Dataset", false);
                        table_header_cell(&mut header, "VWEM Bundle", false);
                        table_header_cell(&mut header, "4-Yr Savings", true);
                        table_header_cell(&mut header, "RE %", true);
                        table_header_cell(&mut header, "Cost / REC", true);
                        table_header_cell(&mut header, "Cost Change", true);
                    })
                    .body(|mut body| {
                        for run in &app.simulation_runs {
                            body.row(34.0, |mut row| {
                                table_text_cell(
                                    &mut row,
                                    &run.run_at.format("%Y-%m-%d %H:%M").to_string(),
                                    false,
                                    p.text_muted,
                                );
                                let offer_name = app
                                    .cloud_offers
                                    .iter()
                                    .find(|o| o.id == run.offer_id)
                                    .map(|o| o.name.as_str())
                                    .unwrap_or("Unknown Offer");
                                table_text_cell(&mut row, offer_name, true, p.text_primary);

                                let ds_info = app
                                    .cloud_datasets
                                    .iter()
                                    .find(|d| d.id == run.consumption_dataset_id);
                                table_cell(&mut row, false, |ui| {
                                    if let Some(d) = ds_info {
                                        let (txt, bg, fg) = match d.status {
                                            DatasetStatus::Active => (
                                                format!("v{} ACTIVE", d.version_no),
                                                p.success_bg,
                                                p.success_fg,
                                            ),
                                            DatasetStatus::Archived => (
                                                format!("v{} ARCHIVED", d.version_no),
                                                p.bg_subtle,
                                                p.text_muted,
                                            ),
                                            DatasetStatus::Draft => (
                                                format!("v{} DRAFT", d.version_no),
                                                p.warning_bg,
                                                p.warning_fg,
                                            ),
                                            DatasetStatus::Superseded => (
                                                format!("v{} OLD", d.version_no),
                                                p.error_bg,
                                                p.error_fg,
                                            ),
                                        };
                                        badge(ui, &txt, bg, fg);
                                    } else {
                                        ui.label(
                                            egui::RichText::new("Unknown").color(p.text_muted),
                                        );
                                    }
                                });

                                table_text_cell(&mut row, &run.vwem_bundle_version, false, p.text_muted);
                                let s = &run.four_year_summary_json;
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
                                    &format!("{:.1}%", s.total_fulfillment_pct * 100.0),
                                    p.text_primary,
                                );
                                table_mono_cell(
                                    &mut row,
                                    &s.cost_per_total_rec_usd
                                        .map(|v| format!("${v:.2}"))
                                        .unwrap_or_else(|| "-".to_string()),
                                    p.text_primary,
                                );
                                table_mono_cell(
                                    &mut row,
                                    &s.change_in_total_electricity_cost_pct
                                        .map(|v| format!("{:.2}%", v * 100.0))
                                        .unwrap_or_else(|| "-".to_string()),
                                    p.text_primary,
                                );
                            });
                        }
                    });
            });
        });
}

fn render_delete_customer_modal(app: &mut EnergySimApp, ctx: &egui::Context) {
    let Some((cust_id, cust_name)) = app.confirm_delete_customer.clone() else {
        return;
    };

    let decision = confirm_modal(
        ctx,
        "delete_customer_modal",
        "Delete Customer",
        &format!("Are you sure you want to permanently delete customer '{cust_name}'?"),
        "This will permanently delete all Sites, Datasets, uploaded raw files in Storage, Offers, and Simulation Runs belonging to this customer. This action cannot be undone.",
        "Delete Permanently",
        app.sync_busy.is_some(),
    );

    match decision {
        Some(true) => {
            if let (Some(client), Some(session)) = (app.sync_client.clone(), app.session.clone()) {
                app.sync_busy = Some(format!("Deleting '{cust_name}'..."));
                run_delete_customer(
                    client,
                    session,
                    app.sync_queue.clone(),
                    ctx.clone(),
                    cust_id,
                );
            }
            app.confirm_delete_customer = None;
        }
        Some(false) => {
            app.confirm_delete_customer = None;
        }
        None => {}
    }
}

fn render_baseline_diff(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    let p = palette(ui);
    let active = app
        .cloud_datasets
        .iter()
        .find(|d| d.status == DatasetStatus::Active)
        .or_else(|| app.cloud_datasets.first())
        .cloned();

    let Some(base_ds) = active else {
        return;
    };

    if app.compare_dataset_id.is_none() || app.compare_dataset_id == Some(base_ds.id) {
        app.compare_dataset_id = app
            .cloud_datasets
            .iter()
            .find(|d| d.id != base_ds.id)
            .map(|d| d.id);
    }

    let Some(cmp_id) = app.compare_dataset_id else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "Baseline Comparison: v{} ({})",
                base_ds.version_no, base_ds.label
            ))
            .font(semibold_font(13.5))
            .color(p.text_primary),
        );
        ui.label(egui::RichText::new("vs").color(p.text_muted));
        let cmp_label = app
            .cloud_datasets
            .iter()
            .find(|d| d.id == cmp_id)
            .map(|d| format!("v{} ({})", d.version_no, d.label))
            .unwrap_or_else(|| "Select".to_string());
        egui::ComboBox::from_id_salt("compare_ds_combo")
            .selected_text(cmp_label)
            .show_ui(ui, |ui| {
                for d in &app.cloud_datasets {
                    if d.id != base_ds.id {
                        ui.selectable_value(
                            &mut app.compare_dataset_id,
                            Some(d.id),
                            format!("v{} — {}", d.version_no, d.label),
                        );
                    }
                }
            });
    });

    if let Some(cmp_ds) = app.cloud_datasets.iter().find(|d| d.id == cmp_id) {
        let base_mean: f64 = base_ds.daily_profile_48_json.iter().sum::<f64>();
        let cmp_mean: f64 = cmp_ds.daily_profile_48_json.iter().sum::<f64>();
        let delta_pct = if base_mean.abs() > 1e-9 {
            (cmp_mean - base_mean) / base_mean * 100.0
        } else {
            0.0
        };
        let (delta_bg, delta_fg) = if delta_pct.abs() >= 10.0 {
            (p.warning_bg, p.warning_fg)
        } else {
            (p.primary_soft, p.primary)
        };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            badge(ui, &format!("Load delta: {delta_pct:+.2}%"), delta_bg, delta_fg);
            ui.label(
                egui::RichText::new(format!(
                    "v{}: {} kWh/day  vs  v{}: {} kWh/day",
                    base_ds.version_no,
                    format_grouped_f64(base_mean, 1),
                    cmp_ds.version_no,
                    format_grouped_f64(cmp_mean, 1)
                ))
                .font(mono_font(12.0))
                .color(p.text_muted),
            );
        });

        ui.add_space(6.0);
        Plot::new("baseline_diff_plot")
            .height(175.0)
            .allow_scroll(false)
            .legend(Legend::default())
            .x_grid_spacer(slot_grid_spacer)
            .x_axis_formatter(|mark, _| format_slot_hhmm(mark.value))
            .label_formatter(|name, val| {
                let s = val.x.round().clamp(0.0, 47.0);
                format!(
                    "{name}\nSlot {} ({})\n{} kWh",
                    s as i32,
                    format_slot_hhmm(s),
                    format_grouped_f64(val.y, 1)
                )
            })
            .x_axis_label("Time of Day (00:30–24:00)")
            .y_axis_label("Mean kWh / 30 min")
            .show(ui, |plot_ui| {
                let p1: PlotPoints = base_ds
                    .daily_profile_48_json
                    .iter()
                    .enumerate()
                    .map(|(i, v)| [i as f64, *v])
                    .collect();
                let p2: PlotPoints = cmp_ds
                    .daily_profile_48_json
                    .iter()
                    .enumerate()
                    .map(|(i, v)| [i as f64, *v])
                    .collect();
                plot_ui.line(
                    Line::new(p1)
                        .name(format!("v{} {}", base_ds.version_no, base_ds.label))
                        .color(p.primary)
                        .stroke(Stroke::new(2.0_f32, p.primary)),
                );
                plot_ui.line(
                    Line::new(p2)
                        .name(format!("v{} {}", cmp_ds.version_no, cmp_ds.label))
                        .color(p.accent_blue)
                        .stroke(Stroke::new(1.5_f32, p.accent_blue)),
                );
            });
    }
}
