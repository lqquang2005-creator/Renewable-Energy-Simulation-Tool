mod state;
mod sync_bridge;
mod theme;
mod views;

use state::{AppTab, EnergySimApp};
use theme::{apply_modern_theme, BG_CANVAS};
use views::audit_view::render_audit_view;
use views::import_view::render_import_view;
use views::offers_view::render_offers_view;
use views::projects_view::render_projects_view;
use views::render_top_nav;
use views::results_view::render_results_view;

impl eframe::App for EnergySimApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_modern_theme(ctx);

        // Poll async file upload & Supabase sync events
        let uploaded = if let Ok(mut guard) = self.pending_upload.lock() {
            guard.take()
        } else {
            None
        };
        if let Some((filename, bytes)) = uploaded {
            self.load_uploaded_bytes(filename, &bytes);
        }
        self.poll_sync_events(ctx);

        egui::TopBottomPanel::top("top_nav")
            .frame(egui::Frame::NONE.fill(BG_CANVAS))
            .show(ctx, |ui| {
                render_top_nav(ui, self);
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(egui::Margin::symmetric(24, 16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(1240.0);
                    match self.active_tab {
                        AppTab::ProjectsCloud => render_projects_view(ui, self, ctx),
                        AppTab::ImportProfile => render_import_view(ui, self, ctx),
                        AppTab::OffersParams => render_offers_view(ui, self, ctx),
                        AppTab::ResultsExport => render_results_view(ui, self, ctx),
                        AppTab::AuditTrace => render_audit_view(ui, self),
                    }
                });
            });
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
