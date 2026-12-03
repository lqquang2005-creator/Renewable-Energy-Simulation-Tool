mod components;
mod prefs;
mod state;
mod sync_bridge;
mod theme;
mod views;

use state::{AppTab, EnergySimApp};
use theme::palette_for_ctx;
use views::audit_view::render_audit_view;
use views::import_view::render_import_view;
use views::offers_view::render_offers_view;
use views::projects_view::render_projects_view;
use views::results_view::render_results_view;
use views::shell::{
    handle_keyboard_shortcuts, render_left_sidebar, render_shortcuts_modal,
    render_top_context_header, render_unified_status_strip,
};

impl EnergySimApp {
    /// Runs one full egui frame (extracted so headless tests drive the identical UI path).
    pub(crate) fn render_frame(&mut self, ctx: &egui::Context) {
        // Poll async file upload & Supabase sync events
        let uploaded = if let Ok(mut guard) = self.pending_upload.lock() {
            guard.take()
        } else {
            None
        };
        if let Some((filename, bytes)) = uploaded {
            self.load_uploaded_bytes(filename, &bytes);
        }
        self.handle_dropped_files(ctx);
        self.poll_sync_events(ctx);
        handle_keyboard_shortcuts(ctx, self);

        // 1. Collapsible Left Sidebar + Top Context Header
        render_left_sidebar(ctx, self);
        render_top_context_header(ctx, self);
        render_shortcuts_modal(ctx, self);

        // 2. Central Workspace (centered up to 1440px, full-width below)
        let bg_canvas = palette_for_ctx(ctx).bg_canvas;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(bg_canvas)
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        let content_w = avail_w.min(1440.0);
                        let side_pad = ((avail_w - content_w) * 0.5).max(0.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if side_pad > 0.0 {
                                ui.add_space(side_pad);
                            }
                            ui.allocate_ui_with_layout(
                                egui::vec2(content_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(content_w);
                                    render_unified_status_strip(ui, self);

                                    match self.active_tab {
                                        AppTab::ProjectsCloud => render_projects_view(ui, self, ctx),
                                        AppTab::ImportProfile => render_import_view(ui, self, ctx),
                                        AppTab::OffersParams => render_offers_view(ui, self, ctx),
                                        AppTab::ResultsExport => render_results_view(ui, self, ctx),
                                        AppTab::AuditTrace => render_audit_view(ui, self),
                                    }
                                },
                            );
                        });
                    });
            });
    }
}

impl eframe::App for EnergySimApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_frame(ctx);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Energy Sim",
        options,
        Box::new(|cc| Ok(Box::new(EnergySimApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");
        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("Failed to find the_canvas_id")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id was not a HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(EnergySimApp::new(cc)))),
            )
            .await;
        if let Err(e) = start_result {
            web_sys::console::error_1(&format!("Failed to start eframe: {e:?}").into());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::ThemeMode;
    use crate::theme::configure_styles;

    fn run_headless_frame(ctx: &egui::Context, app: &mut EnergySimApp, width: f32, height: f32) {
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        let output = ctx.run(raw_input, |ctx| {
            app.render_frame(ctx);
        });
        assert!(
            !output.shapes.is_empty(),
            "headless frame should emit shapes"
        );
    }

    #[test]
    fn headless_startup_frames_do_not_deadlock() {
        let ctx = egui::Context::default();
        let mut app = EnergySimApp::init_with_ctx(&ctx, false);

        run_headless_frame(&ctx, &mut app, 1280.0, 800.0);
        // Second frame, narrow viewport, shortcuts modal, and dark mode
        app.show_shortcuts_modal = true;
        configure_styles(&ctx, ThemeMode::Dark);
        run_headless_frame(&ctx, &mut app, 720.0, 800.0);
    }

    #[test]
    fn headless_renders_all_tabs_with_sample_data() {
        let ctx = egui::Context::default();
        let mut app = EnergySimApp::init_with_ctx(&ctx, false);
        app.load_sample_di();
        app.run_simulations();
        assert!(
            !app.results.is_empty(),
            "sample dataset simulation should produce offer results"
        );

        let all_tabs = [
            AppTab::ProjectsCloud,
            AppTab::ImportProfile,
            AppTab::OffersParams,
            AppTab::ResultsExport,
            AppTab::AuditTrace,
        ];
        for tab in all_tabs {
            app.active_tab = tab;
            run_headless_frame(&ctx, &mut app, 1280.0, 800.0);
        }
    }
}
