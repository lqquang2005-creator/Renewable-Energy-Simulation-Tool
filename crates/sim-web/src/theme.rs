//! Modern web-inspired light theme and reusable card/badge UI helpers.

use egui::{Color32, CornerRadius, Frame, Margin, Stroke, Style, Visuals};

pub const BG_CANVAS: Color32 = Color32::from_rgb(248, 250, 252); // #F8FAFC
pub const BG_CARD: Color32 = Color32::WHITE;
pub const BG_SUBTLE: Color32 = Color32::from_rgb(241, 245, 249); // #F1F5F9
pub const BORDER: Color32 = Color32::from_rgb(226, 232, 240); // #E2E8F0

pub const PRIMARY: Color32 = Color32::from_rgb(15, 118, 110); // #0F766E (Teal 700)
pub const PRIMARY_LIGHT: Color32 = Color32::from_rgb(204, 251, 241); // #CCFBF1
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(37, 99, 235); // #2563EB
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(217, 119, 6); // #D97706

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(15, 23, 42); // #0F172A
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

pub const SUCCESS_BG: Color32 = Color32::from_rgb(236, 253, 245);
pub const SUCCESS_TEXT: Color32 = Color32::from_rgb(6, 95, 70);
pub const WARNING_BG: Color32 = Color32::from_rgb(255, 251, 235);
pub const WARNING_TEXT: Color32 = Color32::from_rgb(146, 64, 14);
pub const ERROR_BG: Color32 = Color32::from_rgb(254, 242, 242);
pub const ERROR_TEXT: Color32 = Color32::from_rgb(153, 27, 27);

pub fn apply_modern_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::light();

    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_CARD;
    visuals.faint_bg_color = BG_SUBTLE;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_SUBTLE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(226, 232, 240);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = PRIMARY_LIGHT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = PRIMARY;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.window_margin = Margin::same(16);

    ctx.set_style(style);
}

pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
}

pub fn banner_frame(bg: Color32, border: Color32) -> Frame {
    Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
}

pub fn kpi_card(ui: &mut egui::Ui, label: &str, value: &str, sublabel: &str) {
    Frame::NONE
        .fill(BG_SUBTLE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(160.0);
            ui.label(
                egui::RichText::new(label)
                    .size(12.0)
                    .color(TEXT_MUTED)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(value)
                    .size(20.0)
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if !sublabel.is_empty() {
                ui.add_space(2.0);
                ui.label(egui::RichText::new(sublabel).size(11.0).color(TEXT_MUTED));
            }
        });
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(text)
            .color(Color32::WHITE)
            .strong()
            .size(14.0),
    )
    .fill(PRIMARY)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(8));
    ui.add(btn)
}

pub fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).color(fg).strong());
        });
}
