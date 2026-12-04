//! App Shell: collapsible left sidebar, top context header, and unified status strip.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Sense, Stroke, Vec2};
use egui_phosphor::regular;

use crate::prefs::ThemeMode;
use crate::state::{trigger_file_pick, AppTab, EnergySimApp};
use crate::theme::{icon_font, palette, palette_for_ctx, semibold_font};
use crate::components::{
    badge, banner_frame, card_frame, ghost_icon_button, keycap_badge, mixed_icon_text,
    primary_button, secondary_button,
};

const SIDEBAR_EXPANDED_W: f32 = 220.0;
const SIDEBAR_COLLAPSED_W: f32 = 58.0;
pub const NARROW_BREAKPOINT_W: f32 = 900.0;

pub fn is_narrow_viewport(ctx: &egui::Context) -> bool {
    ctx.screen_rect().width() < NARROW_BREAKPOINT_W
}

pub fn render_left_sidebar(ctx: &egui::Context, app: &mut EnergySimApp) {
    let p = palette_for_ctx(ctx);
    let narrow = is_narrow_viewport(ctx);
    let collapsed = narrow || app.ui_prefs.sidebar_collapsed;
    let width = if collapsed {
        SIDEBAR_COLLAPSED_W
    } else {
        SIDEBAR_EXPANDED_W
    };

    let panel_resp = egui::SidePanel::left("app_sidebar")
        .resizable(false)
        .exact_width(width)
        .frame(
            Frame::NONE
                .fill(p.bg_canvas)
                .inner_margin(Margin::symmetric(8, 12)),
        )
        .show(ctx, |ui| {
            // 1. Top Brand + Sidebar Toggle
            if collapsed {
                ui.vertical_centered(|ui| {
                    let tip = if narrow {
                        "Sidebar auto-collapsed on narrow window"
                    } else {
                        "Expand sidebar"
                    };
                    if ghost_icon_button(ui, regular::SIDEBAR_SIMPLE, tip).clicked() && !narrow {
                        app.update_prefs(ctx, |prefs| prefs.sidebar_collapsed = false);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(regular::LIGHTNING)
                            .size(18.0)
                            .color(p.primary),
                    );
                    ui.label(
                        egui::RichText::new("Energy Sim")
                            .font(semibold_font(15.5))
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_icon_button(ui, regular::SIDEBAR_SIMPLE, "Collapse sidebar")
                            .clicked()
                        {
                            app.update_prefs(ctx, |prefs| prefs.sidebar_collapsed = true);
                        }
                    });
                });
            }

            ui.add_space(16.0);

            // 2. Primary Workflow Navigation
            let nav_items = [
                (AppTab::ProjectsCloud, regular::BUILDINGS, "Projects"),
                (AppTab::ImportProfile, regular::UPLOAD_SIMPLE, "Import & Profile"),
                (AppTab::OffersParams, regular::SLIDERS_HORIZONTAL, "Offers & Params"),
                (AppTab::ResultsExport, regular::CHART_BAR, "Results & Export"),
                (AppTab::AuditTrace, regular::LIST_MAGNIFYING_GLASS, "Audit Trace"),
            ];

            for (tab, icon, label) in nav_items {
                let active = app.active_tab == tab;
                if sidebar_nav_item(ui, icon, label, active, collapsed) {
                    app.active_tab = tab;
                }
                ui.add_space(2.0);
            }

            // 3. Bottom Utilities (Theme Toggle & Cloud Account Status)
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                // Cloud user / offline shortcut
                let (cloud_icon, cloud_label, cloud_color, cloud_tip) =
                    if let Some(sess) = &app.session {
                        let email = sess.user.email.as_deref().unwrap_or("Online");
                        (
                            regular::CLOUD,
                            email.to_string(),
                            p.primary,
                            format!("{email} (open Projects)"),
                        )
                    } else {
                        (
                            regular::CLOUD_SLASH,
                            "Offline Mode".to_string(),
                            p.text_muted,
                            "Working offline — open Projects to sign in".to_string(),
                        )
                    };
                if sidebar_footer_item(
                    ui,
                    cloud_icon,
                    &cloud_label,
                    cloud_color,
                    collapsed,
                    &cloud_tip,
                ) {
                    app.active_tab = AppTab::ProjectsCloud;
                }

                ui.add_space(2.0);

                // Theme Switcher (System -> Light -> Dark)
                let theme_icon = match app.ui_prefs.theme_mode {
                    ThemeMode::System => regular::DESKTOP,
                    ThemeMode::Light => regular::SUN,
                    ThemeMode::Dark => regular::MOON,
                };
                let theme_label = app.ui_prefs.theme_mode.label();
                if sidebar_footer_item(
                    ui,
                    theme_icon,
                    theme_label,
                    p.text_muted,
                    collapsed,
                    "Switch theme (System / Light / Dark)",
                ) {
                    app.update_prefs(ctx, |prefs| {
                        prefs.theme_mode = prefs.theme_mode.next();
                    });
                }

                ui.add_space(2.0);

                // Keyboard Shortcuts Modal Trigger
                if sidebar_footer_item(
                    ui,
                    regular::KEYBOARD,
                    "Shortcuts (?)",
                    p.text_muted,
                    collapsed,
                    "Keyboard shortcuts (?)",
                ) {
                    app.show_shortcuts_modal = !app.show_shortcuts_modal;
                }
            });
        });

    // Crisp 1px right vertical hairline separator
    let r = panel_resp.response.rect;
    ctx.layer_painter(egui::LayerId::background()).line_segment(
        [egui::pos2(r.max.x - 0.5, r.min.y), egui::pos2(r.max.x - 0.5, r.max.y)],
        Stroke::new(1.0_f32, p.border),
    );
}

pub fn render_top_context_header(ctx: &egui::Context, app: &mut EnergySimApp) {
    let p = palette_for_ctx(ctx);
    let narrow = is_narrow_viewport(ctx);

    let panel_resp = egui::TopBottomPanel::top("context_header")
        .exact_height(50.0)
        .frame(
            Frame::NONE
                .fill(p.bg_canvas)
                .inner_margin(Margin::symmetric(20, 8)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Left: Breadcrumb & active context
                let tab_title = match app.active_tab {
                    AppTab::ProjectsCloud => "Projects",
                    AppTab::ImportProfile => "Import & Profile",
                    AppTab::OffersParams => "Offers & Params",
                    AppTab::ResultsExport => "Results & Export",
                    AppTab::AuditTrace => "Audit Trace",
                };
                ui.label(
                    egui::RichText::new(tab_title)
                        .font(semibold_font(15.0))
                        .color(p.text_primary),
                );

                if !narrow {
                    if let Some(cust) = app.active_customer() {
                        ui.label(
                            egui::RichText::new(regular::CARET_RIGHT)
                                .font(icon_font(12.0))
                                .color(p.text_muted),
                        );
                        ui.label(
                            egui::RichText::new(&cust.name)
                                .size(13.0)
                                .color(p.text_muted),
                        );
                    }
                    if let Some(site) = app.active_site() {
                        ui.label(
                            egui::RichText::new(regular::CARET_RIGHT)
                                .font(icon_font(12.0))
                                .color(p.text_muted),
                        );
                        badge(ui, &site.name, p.primary_soft, p.primary);
                    }
                    if let Some(name) = &app.uploaded_filename {
                        badge(
                            ui,
                            &format!("{} {}", regular::FILE_CSV, name),
                            p.success_bg,
                            p.success_fg,
                        );
                    }
                }

                // Right: Contextual primary action for current tab
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    match app.active_tab {
                        AppTab::ProjectsCloud => {
                            if let (Some(client), Some(session)) =
                                (app.sync_client.clone(), app.session.clone())
                            {
                                ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                                    if secondary_button(
                                        ui,
                                        &format!("{} Refresh", regular::ARROWS_CLOCKWISE),
                                    )
                                    .clicked()
                                    {
                                        app.sync_busy = Some("Refreshing customers...".to_string());
                                        crate::sync_bridge::run_load_customers(
                                            client,
                                            session,
                                            app.sync_queue.clone(),
                                            ctx.clone(),
                                        );
                                    }
                                });
                            }
                        }
                        AppTab::ImportProfile => {
                            if primary_button(
                                ui,
                                &format!("{} Upload XLSX / CSV", regular::UPLOAD_SIMPLE),
                            )
                            .clicked()
                            {
                                trigger_file_pick(app.pending_upload.clone(), ctx.clone());
                            }
                            if !narrow && secondary_button(ui, "Load Sample").clicked() {
                                app.load_sample_data();
                            }
                        }
                        AppTab::OffersParams => {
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
                            if !narrow
                                && app.session.is_some()
                                && app.selected_site_id.is_some()
                            {
                                ui.add_enabled_ui(app.sync_busy.is_none(), |ui| {
                                    if secondary_button(ui, "Save Offers").clicked() {
                                        app.save_offers_to_cloud(ctx);
                                    }
                                });
                            }
                        }
                        AppTab::ResultsExport => {
                            if !app.results.is_empty()
                                && primary_button(
                                    ui,
                                    &format!("{} Export Selected CSV", regular::DOWNLOAD_SIMPLE),
                                )
                                .clicked()
                            {
                                app.export_selected_results_csv();
                            }
                        }
                        AppTab::AuditTrace => {
                            if !app.results.is_empty()
                                && primary_button(
                                    ui,
                                    &format!("{} Download Trace CSV", regular::DOWNLOAD_SIMPLE),
                                )
                                .clicked()
                            {
                                app.export_active_audit_csv();
                            }
                        }
                    }
                });
            });
        });

    let r = panel_resp.response.rect;
    ctx.layer_painter(egui::LayerId::background()).line_segment(
        [egui::pos2(r.min.x, r.max.y - 0.5), egui::pos2(r.max.x, r.max.y - 0.5)],
        Stroke::new(1.0_f32, p.border),
    );
}

pub fn render_unified_status_strip(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    let p = palette(ui);

    if let Some(err) = &app.dataset_error {
        banner_frame(p.error_bg, p.error_fg).show(ui, |ui| {
            ui.label(mixed_icon_text(
                &format!("{} Embedded dataset error: {err}", regular::WARNING),
                egui::FontId::proportional(13.0),
                p.error_fg,
            ));
        });
        ui.add_space(10.0);
    }

    if let Some(busy) = &app.sync_busy {
        banner_frame(p.primary_soft, p.primary).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new(busy)
                        .font(semibold_font(13.0))
                        .color(p.primary),
                );
            });
        });
        ui.add_space(10.0);
    }

    if let Some((is_err, msg)) = app.sync_status.clone() {
        let (bg, fg) = if is_err {
            (p.error_bg, p.error_fg)
        } else {
            (p.success_bg, p.success_fg)
        };
        banner_frame(bg, fg).show(ui, |ui| {
            ui.horizontal(|ui| {
                let icon = if is_err {
                    regular::WARNING
                } else {
                    regular::CHECK
                };
                ui.label(mixed_icon_text(
                    &format!("{icon} {msg}"),
                    egui::FontId::proportional(13.0),
                    fg,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_icon_button(ui, regular::X, "Dismiss").clicked() {
                        app.sync_status = None;
                    }
                });
            });
        });
        ui.add_space(10.0);
    }
}

fn sidebar_nav_item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    active: bool,
    collapsed: bool,
) -> bool {
    let p = palette(ui);
    let height = 38.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if active {
            p.primary_soft
        } else if resp.hovered() {
            p.bg_subtle
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), bg);
        }

        let icon_color = if active {
            p.primary
        } else if resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        let text_color = if active || resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };

        if collapsed {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                icon_font(18.0),
                icon_color,
            );
        } else {
            let icon_pos = egui::pos2(rect.min.x + 18.0, rect.center().y);
            ui.painter().text(
                icon_pos,
                egui::Align2::CENTER_CENTER,
                icon,
                icon_font(17.0),
                icon_color,
            );
            let font = if active {
                semibold_font(13.5)
            } else {
                egui::FontId::proportional(13.5)
            };
            ui.painter().text(
                egui::pos2(rect.min.x + 36.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font,
                text_color,
            );
        }
    }

    let resp = if collapsed {
        resp.on_hover_text(label)
    } else {
        resp
    };
    resp.clicked()
}

fn sidebar_footer_item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    icon_color: Color32,
    collapsed: bool,
    tooltip: &str,
) -> bool {
    let p = palette(ui);
    let height = 34.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), p.bg_subtle);
        }
        if collapsed {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                icon_font(17.0),
                icon_color,
            );
        } else {
            ui.painter().text(
                egui::pos2(rect.min.x + 18.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                icon,
                icon_font(16.0),
                icon_color,
            );
            let truncated = truncate_middle(label, 21);
            ui.painter().text(
                egui::pos2(rect.min.x + 36.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                truncated,
                egui::FontId::proportional(12.5),
                if resp.hovered() {
                    p.text_primary
                } else {
                    p.text_muted
                },
            );
        }
    }

    resp.on_hover_text(tooltip).clicked()
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}

/// Global keyboard shortcuts (never steal input while typing in text fields).
pub fn handle_keyboard_shortcuts(ctx: &egui::Context, app: &mut EnergySimApp) {
    if !app.entered_workspace {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && app.show_shortcuts_modal {
        app.show_shortcuts_modal = false;
        return;
    }

    if app.confirm_delete_customer.is_some() {
        return;
    }

    let wants_kb = ctx.wants_keyboard_input();
    let (cmd_b, cmd_enter, nav_key, toggle_help) = ctx.input(|i| {
        let cmd_b = i.modifiers.command && i.key_pressed(egui::Key::B);
        let cmd_enter = i.modifiers.command && i.key_pressed(egui::Key::Enter);
        let no_mods = i.modifiers.is_none();
        let nav_key = if no_mods {
            if i.key_pressed(egui::Key::Num1) {
                Some(AppTab::ProjectsCloud)
            } else if i.key_pressed(egui::Key::Num2) {
                Some(AppTab::ImportProfile)
            } else if i.key_pressed(egui::Key::Num3) {
                Some(AppTab::OffersParams)
            } else if i.key_pressed(egui::Key::Num4) {
                Some(AppTab::ResultsExport)
            } else if i.key_pressed(egui::Key::Num5) {
                Some(AppTab::AuditTrace)
            } else {
                None
            }
        } else {
            None
        };
        let help = i.key_pressed(egui::Key::F1)
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "?"));
        (cmd_b, cmd_enter, nav_key, help)
    });

    if cmd_b && !is_narrow_viewport(ctx) {
        app.update_prefs(ctx, |prefs| {
            prefs.sidebar_collapsed = !prefs.sidebar_collapsed;
        });
    }

    if cmd_enter && app.can_run_simulation() {
        app.run_simulations();
        return;
    }

    if !wants_kb {
        if toggle_help {
            app.show_shortcuts_modal = !app.show_shortcuts_modal;
        } else if let Some(tab) = nav_key {
            app.active_tab = tab;
        }
    }
}

pub fn render_shortcuts_modal(ctx: &egui::Context, app: &mut EnergySimApp) {
    if !app.show_shortcuts_modal {
        return;
    }
    let p = palette_for_ctx(ctx);
    let screen = ctx.screen_rect();

    egui::Area::new(egui::Id::new("shortcuts_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, p.backdrop_dim);
            if resp.clicked() {
                app.show_shortcuts_modal = false;
            }
        });

    egui::Area::new(egui::Id::new("shortcuts_dialog"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width((screen.width() - 48.0).clamp(280.0, 420.0));
                ui.horizontal(|ui| {
                    ui.label(mixed_icon_text(
                        &format!("{} Keyboard Shortcuts", regular::KEYBOARD),
                        semibold_font(16.0),
                        p.text_primary,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_icon_button(ui, regular::X, "Close (Esc)").clicked() {
                            app.show_shortcuts_modal = false;
                        }
                    });
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                let shortcuts = [
                    ("1 – 5", "Switch main workspace tab"),
                    ("Ctrl + B", "Collapse / expand left sidebar"),
                    ("Ctrl + Enter", "Run 2022–2025 simulation"),
                    ("?", "Toggle this shortcuts guide"),
                    ("Esc", "Close active modal dialog"),
                ];

                for (keys, desc) in shortcuts {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(desc).size(13.0).color(p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            keycap_badge(ui, keys);
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        });
}
