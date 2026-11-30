use egui::{Color32, CornerRadius, Frame, Margin, Stroke};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use sim_sync::DatasetStatus;

use crate::state::{AppTab, EnergySimApp, SiteSubTab};
use crate::sync_bridge::{
    run_activate_dataset, run_create_customer, run_create_site, run_delete_customer,
    run_load_customers, run_load_dataset_bytes, run_mark_superseded, run_sign_in, run_sign_out,
    run_update_customer, run_upload_dataset,
};
use crate::theme::{
    badge, banner_frame, card_frame, primary_button, ACCENT_BLUE, BG_SUBTLE, BORDER, ERROR_BG,
    ERROR_TEXT, PRIMARY, PRIMARY_LIGHT, SUCCESS_BG, SUCCESS_TEXT, TEXT_MUTED, TEXT_PRIMARY,
    WARNING_BG, WARNING_TEXT,
};

pub fn render_projects_view(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    // 1. Busy & Status Banners
    if let Some(busy) = &app.sync_busy {
        banner_frame(PRIMARY_LIGHT, PRIMARY).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(egui::RichText::new(busy).strong().color(PRIMARY));
            });
        });
        ui.add_space(10.0);
    }

    if let Some((is_err, msg)) = app.sync_status.clone() {
        let (bg, fg) = if is_err {
            (ERROR_BG, ERROR_TEXT)
        } else {
            (SUCCESS_BG, SUCCESS_TEXT)
        };
        banner_frame(bg, fg).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(msg).color(fg));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Dismiss").clicked() {
                        app.sync_status = None;
                    }
                });
            });
        });
        ui.add_space(10.0);
    }

    // 2. Supabase Authentication Bar
    render_auth_card(ui, app, ctx);

    if app.session.is_none() {
        return;
    }

    ui.add_space(14.0);

    // 3. Two-Column SaaS Workspace: Left = Searchable Customer List, Right = Customer + Sites + Sub-tabs
    let total_width = ui.available_width();
    let sidebar_width = 300.0_f32.min((total_width * 0.34).max(240.0));
    let right_width = (total_width - sidebar_width - 14.0).max(360.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(sidebar_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(sidebar_width);
                render_customer_sidebar(ui, app, ctx);
            },
        );

        ui.add_space(14.0);

        ui.allocate_ui_with_layout(
            egui::vec2(right_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(right_width);
                render_customer_workspace(ui, app, ctx);
            },
        );
    });

    // 4. Delete Customer Confirmation Modal
    render_delete_customer_modal(ui, app, ctx);
}

fn render_auth_card(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Supabase Cloud Workspace")
                        .size(16.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    egui::RichText::new(
                        "Manage customers, sites, versioned baselines, offers, and frozen simulation snapshots.",
                    )
                    .size(12.5)
                    .color(TEXT_MUTED),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Work Offline / Local Import ->").clicked() {
                    app.active_tab = AppTab::ImportProfile;
                }
                if let Some(session) = app.session.clone() {
                    if let Some(client) = app.sync_client.clone() {
                        if ui.button("Sign Out").clicked() && app.sync_busy.is_none() {
                            app.sync_busy = Some("Signing out...".to_string());
                            run_sign_out(client.clone(), session.clone(), app.sync_queue.clone(), ctx.clone());
                        }
                        if ui.button("Refresh").clicked() && app.sync_busy.is_none() {
                            app.sync_busy = Some("Refreshing customers...".to_string());
                            run_load_customers(
                                client,
                                session.clone(),
                                app.sync_queue.clone(),
                                ctx.clone(),
                            );
                        }
                    }
                    badge(
                        ui,
                        session.user.email.as_deref().unwrap_or("analyst"),
                        SUCCESS_BG,
                        SUCCESS_TEXT,
                    );
                }
            });
        });

        if let Some(err) = &app.sync_config_error {
            ui.add_space(8.0);
            banner_frame(WARNING_BG, WARNING_TEXT).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Cloud sync unavailable ({err}). Set SUPABASE_URL and SUPABASE_ANON_KEY in .env (or build environment) to enable sync."
                    ))
                    .color(WARNING_TEXT),
                );
            });
            return;
        }

        if app.session.is_none() {
            if let Some(client) = app.sync_client.clone() {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Email:");
                    let email_resp = ui.add(
                        egui::TextEdit::singleline(&mut app.login_email)
                            .hint_text("analyst@company.com")
                            .desired_width(220.0),
                    );
                    ui.label("Password:");
                    let pass_resp = ui.add(
                        egui::TextEdit::singleline(&mut app.login_password)
                            .password(true)
                            .desired_width(180.0),
                    );
                    let submit_enter = (email_resp.lost_focus() || pass_resp.lost_focus())
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    let can_submit = !app.login_email.trim().is_empty()
                        && !app.login_password.is_empty()
                        && app.sync_busy.is_none();

                    ui.add_enabled_ui(can_submit, |ui| {
                        if primary_button(ui, "Sign In").clicked() || (can_submit && submit_enter) {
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
                });
            }
        }
    });
}

fn render_customer_sidebar(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Customers ({})", app.customers.len()))
                    .size(15.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn_label = if app.show_new_customer_form { "Close" } else { "+ New" };
                if ui.button(btn_label).clicked() {
                    app.show_new_customer_form = !app.show_new_customer_form;
                }
            });
        });

        ui.add_space(6.0);

        // Search input
        ui.horizontal(|ui| {
            let search_w = if app.customer_search.is_empty() {
                ui.available_width()
            } else {
                (ui.available_width() - 30.0).max(120.0)
            };
            ui.add(
                egui::TextEdit::singleline(&mut app.customer_search)
                    .hint_text("Search customers...")
                    .desired_width(search_w),
            );
            if !app.customer_search.is_empty() && ui.small_button("x").clicked() {
                app.customer_search.clear();
            }
        });

        // Collapsible New Customer form
        if app.show_new_customer_form {
            ui.add_space(8.0);
            Frame::NONE
                .fill(BG_SUBTLE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Create Customer").size(12.5).strong());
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
                        if ui.button("Cancel").clicked() {
                            app.show_new_customer_form = false;
                            app.new_customer_name.clear();
                            app.new_customer_notes.clear();
                        }
                    });
                });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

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
            let empty_msg = if app.customers.is_empty() {
                "No customers yet. Click '+ New' above."
            } else {
                "No customers match your search."
            };
            ui.label(egui::RichText::new(empty_msg).size(12.5).color(TEXT_MUTED));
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
                        (PRIMARY_LIGHT, Stroke::new(1.5_f32, PRIMARY))
                    } else {
                        (BG_SUBTLE, Stroke::new(1.0_f32, BORDER))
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
                                    .strong()
                                    .size(13.5)
                                    .color(if selected { PRIMARY } else { TEXT_PRIMARY }),
                            );
                            if !c.notes.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(&c.notes)
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "Updated {}",
                                    c.updated_at.format("%Y-%m-%d")
                                ))
                                .size(10.5)
                                .color(TEXT_MUTED),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());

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

fn render_customer_workspace(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    let Some(customer) = app.selected_customer_id.and_then(|id| {
        app.customers.iter().find(|c| c.id == id).cloned()
    }) else {
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new("No Customer Selected")
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(
                egui::RichText::new(
                    "Select a customer from the left sidebar or click '+ New' to create one.",
                )
                .color(TEXT_MUTED),
            );
        });
        return;
    };

    // A. Customer Detail Header Card (with Edit & Delete)
    card_frame().show(ui, |ui| {
        let is_editing = app
            .editing_customer
            .as_ref()
            .map(|(id, _, _)| *id == customer.id)
            .unwrap_or(false);

        if is_editing {
            if let Some((cid, edit_name, edit_notes)) = app.editing_customer.as_mut() {
                let cid = *cid;
                ui.label(egui::RichText::new("Edit Customer").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(6.0);
                egui::Grid::new("edit_customer_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Customer Name:");
                        ui.add(
                            egui::TextEdit::singleline(edit_name)
                                .desired_width(340.0),
                        );
                        ui.end_row();
                        ui.label("Notes:");
                        ui.add(
                            egui::TextEdit::singleline(edit_notes)
                                .desired_width(340.0),
                        );
                        ui.end_row();
                    });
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
                    if ui.button("Cancel").clicked() {
                        app.editing_customer = None;
                    }
                });
            }
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&customer.name)
                            .size(18.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if customer.notes.trim().is_empty() {
                        ui.label(
                            egui::RichText::new("No notes")
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(&customer.notes)
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del_btn = egui::Button::new(
                        egui::RichText::new("Delete")
                            .size(13.0)
                            .strong()
                            .color(ERROR_TEXT),
                    )
                    .fill(ERROR_BG)
                    .stroke(Stroke::new(1.0_f32, ERROR_TEXT))
                    .corner_radius(CornerRadius::same(8));
                    if ui.add_enabled(app.sync_busy.is_none(), del_btn).clicked() {
                        app.confirm_delete_customer =
                            Some((customer.id, customer.name.clone()));
                    }

                    if ui.button("Edit").clicked() {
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
                    .size(14.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let txt = if app.show_new_site_form { "Close" } else { "+ Add Site" };
                if ui.button(txt).clicked() {
                    app.show_new_site_form = !app.show_new_site_form;
                }
            });
        });

        ui.add_space(6.0);
        if app.sites.is_empty() {
            ui.label(
                egui::RichText::new("No sites for this customer yet. Click '+ Add Site' to create one.")
                    .size(12.5)
                    .color(TEXT_MUTED),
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
                        (PRIMARY_LIGHT, PRIMARY, Stroke::new(1.5_f32, PRIMARY))
                    } else {
                        (BG_SUBTLE, TEXT_PRIMARY, Stroke::new(1.0_f32, BORDER))
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(label).size(13.0).strong().color(text_color),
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

    // C. Selected Site Sub-tabs (Datasets & Files | Offers | Run History)
    card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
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
            for (tab, label) in subtabs {
                let active = app.site_subtab == tab;
                let (fill, fg, stroke) = if active {
                    (PRIMARY_LIGHT, PRIMARY, Stroke::new(1.0_f32, PRIMARY))
                } else {
                    (BG_SUBTLE, TEXT_PRIMARY, Stroke::new(1.0_f32, Color32::TRANSPARENT))
                };
                let btn = egui::Button::new(egui::RichText::new(label).strong().color(fg))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(8));
                if ui.add(btn).clicked() {
                    app.site_subtab = tab;
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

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
    if app.cloud_datasets.is_empty() {
        ui.label(
            egui::RichText::new(
                "No datasets uploaded to this site yet. Upload a file in '1. Import & Profile' and save it below.",
            )
            .color(TEXT_MUTED),
        );
    } else {
        let mut action_load: Option<sim_sync::ConsumptionDataset> = None;
        let mut action_activate: Option<uuid::Uuid> = None;
        let mut action_supersede: Option<uuid::Uuid> = None;

        egui::ScrollArea::horizontal()
            .id_salt("cloud_datasets_scroll")
            .show(ui, |ui| {
                egui::Grid::new("cloud_datasets_grid")
                    .striped(true)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Ver").strong());
                        ui.label(egui::RichText::new("Status").strong());
                        ui.label(egui::RichText::new("Label").strong());
                        ui.label(egui::RichText::new("Year / Period").strong());
                        ui.label(egui::RichText::new("Rows").strong());
                        ui.label(egui::RichText::new("Filename").strong());
                        ui.label(egui::RichText::new("Actions").strong());
                        ui.end_row();

                        for ds in &app.cloud_datasets {
                            let is_loaded = app.loaded_dataset_id == Some(ds.id);
                            ui.label(if is_loaded {
                                egui::RichText::new(format!("v{} *", ds.version_no))
                                    .strong()
                                    .color(PRIMARY)
                            } else {
                                egui::RichText::new(format!("v{}", ds.version_no))
                            });

                            let (st_txt, st_bg, st_fg) = match ds.status {
                                DatasetStatus::Active => ("ACTIVE", SUCCESS_BG, SUCCESS_TEXT),
                                DatasetStatus::Archived => {
                                    ("ARCHIVED", BG_SUBTLE, TEXT_MUTED)
                                }
                                DatasetStatus::Draft => ("DRAFT", WARNING_BG, WARNING_TEXT),
                                DatasetStatus::Superseded => ("SUPERSEDED", ERROR_BG, ERROR_TEXT),
                            };
                            badge(ui, st_txt, st_bg, st_fg);

                            ui.label(if ds.label.is_empty() { "-" } else { &ds.label });
                            let period = match (ds.data_year, ds.period_start, ds.period_end) {
                                (Some(y), Some(s), Some(e)) => format!("{y} ({s}..{e})"),
                                (Some(y), _, _) => format!("{y}"),
                                _ => "-".to_string(),
                            };
                            ui.label(period);
                            ui.label(format!("{}", ds.row_count));
                            ui.label(&ds.source_filename);

                            ui.horizontal(|ui| {
                                if ui.button("Load").clicked() && app.sync_busy.is_none() {
                                    action_load = Some(ds.clone());
                                }
                                if ds.status != DatasetStatus::Active {
                                    ui.add_enabled_ui(
                                        ds.is_simulatable() && app.sync_busy.is_none(),
                                        |ui| {
                                            if ui
                                                .button("Activate")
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
                                    && ui.button("Supersede").clicked()
                                    && app.sync_busy.is_none()
                                {
                                    action_supersede = Some(ds.id);
                                }
                            });
                            ui.end_row();
                        }
                    });
            });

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
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            render_baseline_diff(ui, app);
        }
    }

    // Upload Local File Form
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("Upload Local Consumption File to This Site")
            .size(14.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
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
                &format!("Local file: {filename} ({} rows)", app.records.len()),
                PRIMARY_LIGHT,
                PRIMARY,
            );
            ui.label("Label:");
            ui.add(
                egui::TextEdit::singleline(&mut app.upload_label)
                    .hint_text("e.g. 2026 Baseline")
                    .desired_width(170.0),
            );

            ui.label("Supersedes:");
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

        ui.horizontal_wrapped(|ui| {
            if app.upload_supersedes_id.is_some() {
                ui.label("Reason:");
                ui.add(
                    egui::TextEdit::singleline(&mut app.upload_change_reason)
                        .hint_text("Correction reason")
                        .desired_width(220.0),
                );
            }
            ui.add_enabled_ui(can_activate, |ui| {
                ui.checkbox(&mut app.upload_activate_now, "Set as Active Baseline");
            });
            if !can_activate {
                ui.label(
                    egui::RichText::new("(Saved as Draft: requires 17,520 valid rows to Activate)")
                        .size(11.5)
                        .color(WARNING_TEXT),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_upload = !app.records.is_empty() && app.sync_busy.is_none();
                ui.add_enabled_ui(can_upload, |ui| {
                    if primary_button(ui, "Upload to Site").clicked() {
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
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("No local file loaded yet.")
                    .size(12.5)
                    .color(TEXT_MUTED),
            );
            if ui.button("Open 1. Import & Profile").clicked() {
                app.active_tab = AppTab::ImportProfile;
            }
        });
    }
}

fn render_site_offers_subtab(ui: &mut egui::Ui, app: &mut EnergySimApp, ctx: &egui::Context) {
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, "Save Editor Offers to Cloud").clicked() && app.sync_busy.is_none() {
            app.save_offers_to_cloud(ctx);
        }
        ui.add_enabled_ui(!app.cloud_offers.is_empty(), |ui| {
            if ui.button("Load Cloud Offers into Editor").clicked() {
                app.load_cloud_offers_into_drafts();
                app.active_tab = AppTab::OffersParams;
            }
        });
    });

    ui.add_space(10.0);
    if app.cloud_offers.is_empty() {
        ui.label(
            egui::RichText::new("No cloud offers saved for this site yet.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
    } else {
        egui::Grid::new("cloud_offers_grid")
            .striped(true)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Offer Name").strong());
                ui.label(egui::RichText::new("Version").strong());
                ui.label(egui::RichText::new("RTS").strong());
                ui.label(egui::RichText::new("Solar vPPA").strong());
                ui.label(egui::RichText::new("Wind vPPA").strong());
                ui.label(egui::RichText::new("Updated").strong());
                ui.end_row();

                for o in &app.cloud_offers {
                    ui.label(egui::RichText::new(&o.name).strong());
                    ui.label(format!("v{}", o.version));
                    ui.label(
                        o.rts_config_json
                            .as_ref()
                            .map(|r| format!("{:.2} MWp", r.size_mwp))
                            .unwrap_or_else(|| "-".to_string()),
                    );
                    ui.label(
                        o.solar_vppa_config_json
                            .as_ref()
                            .map(|s| format!("{:.2} MWp", s.size_mwp))
                            .unwrap_or_else(|| "-".to_string()),
                    );
                    ui.label(
                        o.wind_vppa_config_json
                            .as_ref()
                            .map(|w| format!("{:.2} MW", w.size_mw))
                            .unwrap_or_else(|| "-".to_string()),
                    );
                    ui.label(o.updated_at.format("%Y-%m-%d %H:%M").to_string());
                    ui.end_row();
                }
            });
    }
}

fn render_site_runs_subtab(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    if app.simulation_runs.is_empty() {
        ui.label(
            egui::RichText::new(
                "No simulation snapshots saved yet. Run simulations in Step 2 and click 'Save Run Snapshots to Cloud' in Step 3.",
            )
            .size(12.5)
            .color(TEXT_MUTED),
        );
        return;
    }

    egui::ScrollArea::horizontal()
        .id_salt("sim_runs_scroll")
        .show(ui, |ui| {
            egui::Grid::new("sim_runs_grid")
                .striped(true)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Run Time (UTC)").strong());
                    ui.label(egui::RichText::new("Offer").strong());
                    ui.label(egui::RichText::new("Baseline Dataset").strong());
                    ui.label(egui::RichText::new("VWEM Bundle").strong());
                    ui.label(egui::RichText::new("4-Yr Savings").strong());
                    ui.label(egui::RichText::new("RE %").strong());
                    ui.label(egui::RichText::new("Cost / Total REC").strong());
                    ui.label(egui::RichText::new("Cost Change %").strong());
                    ui.end_row();

                    for run in &app.simulation_runs {
                        ui.label(run.run_at.format("%Y-%m-%d %H:%M").to_string());
                        let offer_name = app
                            .cloud_offers
                            .iter()
                            .find(|o| o.id == run.offer_id)
                            .map(|o| o.name.as_str())
                            .unwrap_or("Unknown Offer");
                        ui.label(offer_name);

                        let ds_label = app
                            .cloud_datasets
                            .iter()
                            .find(|d| d.id == run.consumption_dataset_id)
                            .map(|d| format!("v{} ({:?})", d.version_no, d.status))
                            .unwrap_or_else(|| "Unknown".to_string());
                        ui.label(ds_label);

                        ui.label(&run.vwem_bundle_version);
                        let s = &run.four_year_summary_json;
                        ui.label(format!("${:.0}", s.total_savings_usd));
                        ui.label(format!("{:.1}%", s.total_fulfillment_pct * 100.0));
                        ui.label(
                            s.cost_per_total_rec_usd
                                .map(|v| format!("${v:.2}"))
                                .unwrap_or_else(|| "-".to_string()),
                        );
                        ui.label(
                            s.change_in_total_electricity_cost_pct
                                .map(|v| format!("{:.2}%", v * 100.0))
                                .unwrap_or_else(|| "-".to_string()),
                        );
                        ui.end_row();
                    }
                });
        });
}

fn render_delete_customer_modal(
    ui: &mut egui::Ui,
    app: &mut EnergySimApp,
    ctx: &egui::Context,
) {
    let Some((cust_id, cust_name)) = app.confirm_delete_customer.clone() else {
        return;
    };

    let mut close_modal = false;
    egui::Window::new("Delete Customer")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(
                egui::RichText::new(format!(
                    "Are you sure you want to permanently delete customer '{cust_name}'?"
                ))
                .strong()
                .color(TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(
                    "This will permanently delete all Sites, Datasets, uploaded raw files in Storage, Offers, and Simulation Runs belonging to this customer. This action cannot be undone.",
                )
                .size(12.5)
                .color(ERROR_TEXT),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close_modal = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del_btn = egui::Button::new(
                        egui::RichText::new("Delete Permanently")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(ERROR_TEXT)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));

                    if ui.add_enabled(app.sync_busy.is_none(), del_btn).clicked() {
                        if let (Some(client), Some(session)) =
                            (app.sync_client.clone(), app.session.clone())
                        {
                            app.sync_busy = Some(format!("Deleting '{cust_name}'..."));
                            run_delete_customer(
                                client,
                                session,
                                app.sync_queue.clone(),
                                ctx.clone(),
                                cust_id,
                            );
                        }
                        close_modal = true;
                    }
                });
            });
        });

    if close_modal {
        app.confirm_delete_customer = None;
    }
    let _ = ui;
}

fn render_baseline_diff(ui: &mut egui::Ui, app: &mut EnergySimApp) {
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
            .strong(),
        );
        ui.label("vs");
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
        ui.label(
            egui::RichText::new(format!(
                "Avg daily load delta: {:+.2}% (v{}: {:.1} kWh/day vs v{}: {:.1} kWh/day)",
                delta_pct, base_ds.version_no, base_mean, cmp_ds.version_no, cmp_mean
            ))
            .size(12.5)
            .color(TEXT_MUTED),
        );

        Plot::new("baseline_diff_plot")
            .height(170.0)
            .legend(Legend::default())
            .x_axis_label("Half-hour slot (0..47)")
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
                        .color(PRIMARY),
                );
                plot_ui.line(
                    Line::new(p2)
                        .name(format!("v{} {}", cmp_ds.version_no, cmp_ds.label))
                        .color(ACCENT_BLUE),
                );
            });
    }
}
