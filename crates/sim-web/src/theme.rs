//! High-contrast Light/Dark design tokens, embedded Vietnamese-capable fonts, and egui Visuals setup.

use std::sync::Arc;

use egui::epaint::Shadow;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Theme, ThemePreference, Visuals,
};

use crate::prefs::ThemeMode;

const INTER_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_subtle: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub primary: Color32,
    pub primary_fg: Color32,
    pub primary_soft: Color32,
    pub cta_invert_bg: Color32,
    pub cta_invert_fg: Color32,
    pub success_fg: Color32,
    pub success_bg: Color32,
    pub warning_fg: Color32,
    pub warning_bg: Color32,
    pub error_fg: Color32,
    pub error_bg: Color32,
    pub accent_blue: Color32,
    pub accent_amber: Color32,
    pub backdrop_dim: Color32,
}

impl ThemePalette {
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: Color32::WHITE,
            bg_surface: Color32::WHITE,
            bg_subtle: Color32::from_rgb(244, 244, 245), // #F4F4F5
            border: Color32::from_rgb(228, 228, 231), // #E4E4E7
            border_strong: Color32::from_rgb(161, 161, 170), // #A1A1AA
            text_primary: Color32::from_rgb(23, 23, 23), // #171717
            text_muted: Color32::from_rgb(107, 114, 128), // #6B7280
            primary: Color32::from_rgb(15, 118, 110), // #0F766E
            primary_fg: Color32::WHITE,
            primary_soft: Color32::from_rgb(230, 244, 241), // ~12% teal tint over white
            cta_invert_bg: Color32::from_rgb(23, 23, 23), // #171717
            cta_invert_fg: Color32::WHITE,
            success_fg: Color32::from_rgb(4, 120, 87), // #047857
            success_bg: Color32::from_rgb(236, 253, 245),
            warning_fg: Color32::from_rgb(180, 83, 9), // #B45309
            warning_bg: Color32::from_rgb(255, 251, 235),
            error_fg: Color32::from_rgb(217, 45, 32), // #D92D20
            error_bg: Color32::from_rgb(254, 242, 242),
            accent_blue: Color32::from_rgb(37, 99, 235), // #2563EB
            accent_amber: Color32::from_rgb(217, 119, 6), // #D97706
            backdrop_dim: Color32::from_rgba_premultiplied(0, 0, 0, 120),
        }
    }

    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: Color32::BLACK, // #000000
            bg_surface: Color32::from_rgb(22, 22, 24), // #161618
            bg_subtle: Color32::from_rgb(34, 34, 37), // #222225
            border: Color32::from_rgb(46, 46, 51), // #2E2E33
            border_strong: Color32::from_rgb(82, 82, 91), // #52525B
            text_primary: Color32::from_rgb(237, 237, 237), // #EDEDED
            text_muted: Color32::from_rgb(156, 163, 175), // #9CA3AF
            primary: Color32::from_rgb(45, 212, 191), // #2DD4BF
            primary_fg: Color32::from_rgb(4, 47, 46), // #042F2E
            primary_soft: Color32::from_rgb(13, 45, 42), // ~15% teal tint over #000/#161618
            cta_invert_bg: Color32::from_rgb(250, 250, 250), // #FAFAFA
            cta_invert_fg: Color32::from_rgb(9, 9, 11), // #09090B
            success_fg: Color32::from_rgb(52, 211, 153), // #34D399
            success_bg: Color32::from_rgb(6, 52, 39),
            warning_fg: Color32::from_rgb(251, 191, 36), // #FBBF24
            warning_bg: Color32::from_rgb(58, 38, 10),
            error_fg: Color32::from_rgb(248, 113, 113), // #F87171
            error_bg: Color32::from_rgb(62, 21, 21),
            accent_blue: Color32::from_rgb(96, 165, 250), // #60A5FA
            accent_amber: Color32::from_rgb(251, 191, 36), // #FBBF24
            backdrop_dim: Color32::from_rgba_premultiplied(0, 0, 0, 185),
        }
    }
}

pub fn palette(ui: &egui::Ui) -> ThemePalette {
    if ui.visuals().dark_mode {
        ThemePalette::dark()
    } else {
        ThemePalette::light()
    }
}

pub fn palette_for_ctx(ctx: &egui::Context) -> ThemePalette {
    if ctx.style().visuals.dark_mode {
        ThemePalette::dark()
    } else {
        ThemePalette::light()
    }
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("semibold")))
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("icons")))
}

/// Registers Inter Regular/SemiBold, JetBrains Mono, and Phosphor icons into egui.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "inter-regular".to_owned(),
        FontData::from_static(INTER_REGULAR_BYTES).into(),
    );
    fonts.font_data.insert(
        "inter-semibold".to_owned(),
        FontData::from_static(INTER_SEMIBOLD_BYTES).into(),
    );
    fonts.font_data.insert(
        "jetbrains-mono".to_owned(),
        FontData::from_static(JETBRAINS_MONO_BYTES).into(),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "inter-regular".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.insert(0, "jetbrains-mono".to_owned());
    }

    // Add Phosphor icon glyphs into Proportional/Monospace fallbacks AND a dedicated
    // "icons" family (so Inter's own PUA glyphs never override Phosphor codepoints).
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    fonts.families.insert(
        FontFamily::Name(Arc::from("icons")),
        vec!["phosphor".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("semibold")),
        vec![
            "inter-semibold".to_owned(),
            "phosphor".to_owned(),
            "inter-regular".to_owned(),
        ],
    );
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.insert(1, "phosphor".to_owned());
    }

    ctx.set_fonts(fonts);
}

/// Configures both Light and Dark egui styles once at startup, then applies the user's ThemeMode.
pub fn configure_styles(ctx: &egui::Context, mode: ThemeMode) {
    ctx.set_style_of(Theme::Light, build_style(ThemePalette::light()));
    ctx.set_style_of(Theme::Dark, build_style(ThemePalette::dark()));
    apply_theme_mode(ctx, mode);
}

pub fn apply_theme_mode(ctx: &egui::Context, mode: ThemeMode) {
    let pref = match mode {
        ThemeMode::System => ThemePreference::System,
        ThemeMode::Light => ThemePreference::Light,
        ThemeMode::Dark => ThemePreference::Dark,
    };
    ctx.set_theme(pref);
}

fn build_style(p: ThemePalette) -> egui::Style {
    let mut style = egui::Style::default();
    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.dark_mode = p.is_dark;
    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.bg_surface;
    visuals.extreme_bg_color = p.bg_surface;
    visuals.faint_bg_color = p.bg_subtle;
    visuals.code_bg_color = p.bg_subtle;
    visuals.warn_fg_color = p.warning_fg;
    visuals.error_fg_color = p.error_fg;
    visuals.hyperlink_color = p.primary;

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = if p.is_dark {
        Shadow::NONE
    } else {
        Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
        }
    };
    visuals.popup_shadow = visuals.window_shadow;

    visuals.striped = false;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.indent_has_left_vline = false;

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.bg_surface;
    visuals.widgets.inactive.weak_bg_fill = p.bg_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = p.bg_subtle;
    visuals.widgets.hovered.weak_bg_fill = p.bg_subtle;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = p.primary_soft;
    visuals.widgets.active.weak_bg_fill = p.primary_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.widgets.open.bg_fill = p.bg_subtle;
    visuals.widgets.open.weak_bg_fill = p.bg_subtle;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = p.primary;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary_fg);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = Margin::same(18);
    style.spacing.scroll = egui::style::ScrollStyle::floating();

    style.text_styles.insert(TextStyle::Heading, semibold_font(18.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Button, semibold_font(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(TextStyle::Monospace, mono_font(13.0));

    style
}
