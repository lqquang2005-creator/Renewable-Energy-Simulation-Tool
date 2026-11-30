pub mod audit_view;
pub mod import_view;
pub mod offers_view;
pub mod projects_view;
pub mod results_view;

use egui::{Color32, CornerRadius, Frame, Margin, Stroke};

use crate::state::{AppTab, EnergySimApp};
use crate::theme::{
    BG_CARD, BG_SUBTLE, BORDER, PRIMARY, PRIMARY_LIGHT, SUCCESS_BG, SUCCESS_TEXT, TEXT_MUTED,
    TEXT_PRIMARY,
};

pub fn render_top_nav(ui: &mut egui::Ui, app: &mut EnergySimApp) {
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::symmetric(20, 12))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Energy Sim")
                            .size(18.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new("Renewable Offer & VWEM 2022–2025 Simulator")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });

                ui.add_space(20.0);

                let tabs = [
                    (AppTab::ProjectsCloud, "0. Projects"),
                    (AppTab::ImportProfile, "1. Import & Profile"),
                    (AppTab::OffersParams, "2. Offers & Params"),
                    (AppTab::ResultsExport, "3. Results & Export"),
                    (AppTab::AuditTrace, "4. Audit Trace"),
                ];

                for (tab, label) in tabs {
                    let active = app.active_tab == tab;
                    let (fill, text_color, stroke) = if active {
                        (PRIMARY_LIGHT, PRIMARY, Stroke::new(1.0_f32, PRIMARY))
                    } else {
                        (BG_SUBTLE, TEXT_PRIMARY, Stroke::new(1.0_f32, Color32::TRANSPARENT))
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(label).size(13.0).strong().color(text_color),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add(btn).clicked() {
                        app.active_tab = tab;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(sess) = &app.session {
                        let email = sess.user.email.as_deref().unwrap_or("Cloud");
                        crate::theme::badge(ui, &format!("Cloud: {email}"), PRIMARY_LIGHT, PRIMARY);
                    } else {
                        crate::theme::badge(ui, "Cloud: Offline", BG_SUBTLE, TEXT_MUTED);
                    }
                    if let Some(site) = app.active_site() {
                        crate::theme::badge(
                            ui,
                            &format!("Site: {}", site.name),
                            PRIMARY_LIGHT,
                            PRIMARY,
                        );
                    }
                    if let Some(name) = &app.uploaded_filename {
                        crate::theme::badge(
                            ui,
                            &format!("File: {name}"),
                            SUCCESS_BG,
                            SUCCESS_TEXT,
                        );
                    } else {
                        crate::theme::badge(ui, "No file loaded", BG_SUBTLE, TEXT_MUTED);
                    }
                });
            });
        });
}
