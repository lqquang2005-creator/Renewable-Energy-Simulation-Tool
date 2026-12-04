//! Shared minimalist UI primitives (buttons, KPI cards, tabs, toggle switches, hairline tables, modals).

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::epaint::PathShape;
use egui::{Align, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Sense, Stroke, Vec2};
use egui_phosphor::regular;
use egui_plot::{GridInput, GridMark};

use crate::theme::{icon_font, mono_font, palette, palette_for_ctx, semibold_font, ThemePalette};

/// Routes Phosphor PUA icon glyphs (`U+E000..=U+F8FF`) through the dedicated `"icons"` font family
/// so Inter's own PUA stylistic alternates never hijack Phosphor icon codepoints.
pub fn mixed_icon_text(text: &str, font: egui::FontId, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let ic_font = icon_font(font.size);
    let is_pua = |c: char| ('\u{E000}'..='\u{F8FF}').contains(&c);

    let mut iter = text.char_indices().peekable();
    while let Some((start, first)) = iter.next() {
        let pua_run = is_pua(first);
        let mut end = start + first.len_utf8();
        while let Some(&(idx, ch)) = iter.peek() {
            if is_pua(ch) != pua_run {
                break;
            }
            end = idx + ch.len_utf8();
            iter.next();
        }
        job.append(
            &text[start..end],
            0.0,
            egui::TextFormat::simple(if pua_run { ic_font.clone() } else { font.clone() }, color),
        );
    }
    job
}

pub fn card_frame(p: ThemePalette) -> Frame {
    Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
}

pub fn subtle_card_frame(p: ThemePalette) -> Frame {
    Frame::NONE
        .fill(p.bg_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn banner_frame(bg: Color32, border: Color32) -> Frame {
    Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = palette(ui);
    let btn = egui::Button::new(mixed_icon_text(text, semibold_font(13.5), p.primary_fg))
        .fill(p.primary)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8));
    ui.add(btn)
}

pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = palette(ui);
    let btn = egui::Button::new(mixed_icon_text(text, semibold_font(13.0), p.text_primary))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8));
    ui.add(btn)
}

pub fn danger_button(ui: &mut egui::Ui, text: &str, filled: bool) -> egui::Response {
    let p = palette(ui);
    let (fill, fg, stroke) = if filled {
        (p.error_fg, Color32::WHITE, Stroke::NONE)
    } else {
        (p.error_bg, p.error_fg, Stroke::new(1.0_f32, p.error_fg))
    };
    let btn = egui::Button::new(mixed_icon_text(text, semibold_font(13.0), fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8));
    ui.add(btn)
}

pub fn ghost_icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str) -> egui::Response {
    let p = palette(ui);
    let size = Vec2::splat(32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), p.bg_subtle);
        }
        let color = if resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            icon_font(16.0),
            color,
        );
    }
    resp.on_hover_text(tooltip)
}

pub fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(mixed_icon_text(text, semibold_font(11.5), fg));
        });
}

/// Bento-style KPI card with a tinted icon container, muted label, tabular value, and sublabel.
#[allow(clippy::too_many_arguments)]
pub fn kpi_card(
    ui: &mut egui::Ui,
    icon: &str,
    icon_fg: Color32,
    icon_bg: Color32,
    label: &str,
    value: &str,
    sublabel: &str,
) {
    let p = palette(ui);
    Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(175.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    Frame::NONE
                        .fill(icon_bg)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(7))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(icon)
                                    .font(icon_font(16.0))
                                    .color(icon_fg),
                            );
                        });
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(label)
                                .size(12.0)
                                .color(p.text_muted),
                        );
                        ui.label(
                            egui::RichText::new(value)
                                .font(mono_font(18.0))
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                });
                if !sublabel.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(sublabel).size(11.5).color(p.text_muted));
                }
            });
        });
}

/// Minimalist underline tabs matching engvocab-web's UnderlineTabs (full hairline + crisp active bar).
pub fn underline_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, String)],
) -> bool {
    let p = palette(ui);
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        for (value, label) in items {
            let active = *current == *value;
            let text_color = if active { p.text_primary } else { p.text_muted };
            let galley = ui.painter().layout_no_wrap(
                label.clone(),
                if active {
                    semibold_font(14.0)
                } else {
                    egui::FontId::proportional(14.0)
                },
                text_color,
            );
            let desired = Vec2::new(galley.size().x + 6.0, galley.size().y + 12.0);
            let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
            if ui.is_rect_visible(rect) {
                let text_pos = egui::pos2(rect.min.x + 3.0, rect.min.y + 2.0);
                ui.painter().galley(text_pos, galley, text_color);

                if active {
                    let y = rect.max.y - 1.5;
                    ui.painter().line_segment(
                        [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                        Stroke::new(2.5_f32, p.text_primary),
                    );
                } else if resp.hovered() {
                    let y = rect.max.y - 1.5;
                    ui.painter().line_segment(
                        [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                        Stroke::new(2.0_f32, p.border_strong),
                    );
                }
            }
            if resp.clicked() && !active {
                *current = *value;
                changed = true;
            }
        }
    });

    // Subtle full-width base hairline directly beneath tabs
    let avail = ui.available_rect_before_wrap();
    let y = avail.min.y - 4.0;
    ui.painter().line_segment(
        [egui::pos2(avail.min.x, y), egui::pos2(avail.max.x, y)],
        Stroke::new(1.0_f32, p.border),
    );
    changed
}

/// High-contrast segmented pill controls (active = inverted solid, inactive = subtle fill).
pub fn segmented_pills<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let p = palette(ui);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (value, label) in items {
            let active = *current == *value;
            let (fill, fg) = if active {
                (p.cta_invert_bg, p.cta_invert_fg)
            } else {
                (p.bg_subtle, p.text_primary)
            };
            let btn = egui::Button::new(
                egui::RichText::new(*label)
                    .font(if active {
                        semibold_font(12.5)
                    } else {
                        egui::FontId::proportional(12.5)
                    })
                    .color(fg),
            )
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7));
            if ui.add(btn).clicked() && !active {
                *current = *value;
                changed = true;
            }
        }
    });
    changed
}

/// Smooth pill toggle switch with clickable label.
pub fn toggle_switch(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let p = palette(ui);
    ui.horizontal(|ui| {
        let desired_size = Vec2::new(36.0, 20.0);
        let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
        if resp.clicked() {
            *value = !*value;
            resp.mark_changed();
        }
        if ui.is_rect_visible(rect) {
            let how_on = ui.ctx().animate_bool_responsive(resp.id, *value);
            let bg = if *value {
                p.primary
            } else if resp.hovered() {
                p.border_strong
            } else {
                p.border
            };
            let radius = rect.height() * 0.5;
            ui.painter().rect_filled(rect, CornerRadius::same(radius as u8), bg);

            let thumb_r = radius - 3.0;
            let x = egui::lerp((rect.min.x + radius)..=(rect.max.x - radius), how_on);
            let center = egui::pos2(x, rect.center().y);
            let thumb_color = if *value { p.primary_fg } else { p.bg_surface };
            ui.painter().circle_filled(center, thumb_r, thumb_color);
        }

        if !label.is_empty() {
            let lbl_resp = ui.add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .font(semibold_font(13.5))
                        .color(p.text_primary),
                )
                .sense(Sense::click()),
            );
            if lbl_resp.clicked() {
                *value = !*value;
                resp.mark_changed();
            }
        }
        resp
    })
    .inner
}

/// Bordered numeric text field with unit suffix badge; edits safely without accidental scroll-drag shifts.
#[allow(clippy::too_many_arguments)]
pub fn numeric_input_with_unit(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    value: &mut f64,
    decimals: usize,
    min: f64,
    max: f64,
    unit: &str,
    width: f32,
) -> bool {
    let p = palette(ui);
    let id = ui.make_persistent_id(id_salt);
    let mut changed = false;

    let mut buf = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| format_plain_f64(*value, decimals));

    let focused = ui.ctx().memory(|m| m.has_focus(id.with("edit")));
    let stroke_color = if focused { p.primary } else { p.border };

    let frame_resp = Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(if focused { 1.5_f32 } else { 1.0_f32 }, stroke_color))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut buf)
                        .id(id.with("edit"))
                        .frame(false)
                        .font(mono_font(13.0))
                        .desired_width(width.max(56.0))
                        .horizontal_align(Align::Max),
                );
                if !unit.is_empty() {
                    ui.label(egui::RichText::new(unit).size(11.5).color(p.text_muted));
                }
                resp
            })
            .inner
        });

    let resp = frame_resp.inner;
    if resp.gained_focus() {
        buf = format_plain_f64(*value, decimals);
        ui.ctx().data_mut(|d| d.insert_temp(id, buf.clone()));
    } else if resp.has_focus() {
        if let Some(parsed) = parse_numeric_input(&buf) {
            let clamped = parsed.clamp(min, max);
            if (*value - clamped).abs() > f64::EPSILON {
                *value = clamped;
                changed = true;
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, buf));
    } else if resp.lost_focus() {
        if let Some(parsed) = parse_numeric_input(&buf) {
            let clamped = parsed.clamp(min, max);
            if (*value - clamped).abs() > f64::EPSILON {
                *value = clamped;
                changed = true;
            }
        }
        ui.ctx().data_mut(|d| d.remove::<String>(id));
    } else {
        ui.ctx().data_mut(|d| d.remove::<String>(id));
    }

    changed
}

pub fn uint_input_with_unit(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    value: &mut u16,
    min: u16,
    max: u16,
    unit: &str,
    width: f32,
) -> bool {
    let mut as_f64 = *value as f64;
    let changed = numeric_input_with_unit(
        ui,
        id_salt,
        &mut as_f64,
        0,
        min as f64,
        max as f64,
        unit,
        width,
    );
    let rounded = as_f64.round().clamp(min as f64, max as f64) as u16;
    if rounded != *value {
        *value = rounded;
        return true;
    }
    changed
}

/// Sets compact item spacing around `TableBuilder` so header/body cells bridge column gaps without clipping hairlines.
pub fn hairline_table_scope(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
        add_contents(ui);
    });
}

/// Paints a subtle tinted table header cell with top/bottom 1px hairlines.
pub fn table_header_cell(
    row: &mut egui_extras::TableRow<'_, '_>,
    label: &str,
    right_align: bool,
) {
    row.col(|ui| {
        let p = palette(ui);
        let half_gap = (0.5 * ui.spacing().item_spacing)
            .min(egui::Vec2::splat(ui.visuals().clip_rect_margin));
        let gapless = ui.max_rect().expand2(half_gap);
        ui.painter()
            .rect_filled(gapless, CornerRadius::ZERO, p.bg_subtle);
        ui.painter().line_segment(
            [
                egui::pos2(gapless.min.x, gapless.min.y + 0.5),
                egui::pos2(gapless.max.x, gapless.min.y + 0.5),
            ],
            Stroke::new(1.0_f32, p.border),
        );
        ui.painter().line_segment(
            [
                egui::pos2(gapless.min.x, gapless.max.y - 0.5),
                egui::pos2(gapless.max.x, gapless.max.y - 0.5),
            ],
            Stroke::new(1.0_f32, p.border),
        );
        let layout = if right_align {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        ui.with_layout(layout, |ui| {
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .font(semibold_font(12.0))
                        .color(p.text_muted),
                )
                .truncate(),
            );
        });
    });
}

/// Renders a table body cell with a continuous 1px bottom hairline divider.
pub fn table_cell(
    row: &mut egui_extras::TableRow<'_, '_>,
    right_align: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    row.col(|ui| {
        let p = palette(ui);
        let half_gap = (0.5 * ui.spacing().item_spacing)
            .min(egui::Vec2::splat(ui.visuals().clip_rect_margin));
        let gapless = ui.max_rect().expand2(half_gap);
        let y = gapless.max.y - 0.5;
        ui.painter().line_segment(
            [egui::pos2(gapless.min.x, y), egui::pos2(gapless.max.x, y)],
            Stroke::new(1.0_f32, p.border),
        );
        let layout = if right_align {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        ui.with_layout(layout, |ui| {
            ui.add_space(6.0);
            add_contents(ui);
        });
    })
    .1
}

/// Convenience helper for right-aligned monospace numeric table cells.
pub fn table_mono_cell(
    row: &mut egui_extras::TableRow<'_, '_>,
    text: &str,
    color: Color32,
) {
    table_cell(row, true, |ui| {
        ui.add(
            egui::Label::new(egui::RichText::new(text).font(mono_font(12.5)).color(color))
                .truncate(),
        );
    });
}

/// Convenience helper for left-aligned text table cells.
pub fn table_text_cell(
    row: &mut egui_extras::TableRow<'_, '_>,
    text: &str,
    strong: bool,
    color: Color32,
) {
    table_cell(row, false, |ui| {
        let rt = if strong {
            egui::RichText::new(text).font(semibold_font(13.0)).color(color)
        } else {
            egui::RichText::new(text).size(13.0).color(color)
        };
        ui.add(egui::Label::new(rt).truncate());
    });
}

/// Centered modal overlay with dimmed backdrop and Escape-key dismissal.
pub fn confirm_modal(
    ctx: &egui::Context,
    id_salt: &str,
    title: &str,
    message: &str,
    warning_detail: &str,
    confirm_label: &str,
    busy: bool,
) -> Option<bool> {
    let p = palette_for_ctx(ctx);

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new(id_salt).with("backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, p.backdrop_dim);
            resp
        });

    let mut decision: Option<bool> = None;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        decision = Some(false);
    }

    egui::Area::new(Id::new(id_salt).with("dialog"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width((screen.width() - 48.0).clamp(280.0, 440.0));
                ui.label(
                    egui::RichText::new(title)
                        .font(semibold_font(17.0))
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(message)
                        .size(13.5)
                        .color(p.text_primary),
                );
                if !warning_detail.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(warning_detail)
                            .size(12.5)
                            .color(p.error_fg),
                    );
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Cancel").clicked() {
                        decision = Some(false);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            if danger_button(ui, confirm_label, true).clicked() {
                                decision = Some(true);
                            }
                        });
                    });
                });
            });
        });

    decision
}

pub fn format_usd_grouped(v: f64) -> String {
    if v.abs() < 0.5 {
        return "$0".to_string();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let rounded = v.abs().round() as u64;
    format!("{sign}${}", insert_thousands_commas(&rounded.to_string()))
}

pub fn format_grouped_f64(v: f64, decimals: usize) -> String {
    let threshold = 0.5 * 10_f64.powi(-(decimals as i32));
    if v.abs() < threshold {
        return format!("{:.prec$}", 0.0, prec = decimals);
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let raw = format!("{:.prec$}", v.abs(), prec = decimals);
    if let Some((int_part, frac_part)) = raw.split_once('.') {
        format!("{sign}{}.{frac_part}", insert_thousands_commas(int_part))
    } else {
        format!("{sign}{}", insert_thousands_commas(&raw))
    }
}

pub fn format_grouped_usize(v: usize) -> String {
    insert_thousands_commas(&v.to_string())
}

fn format_plain_f64(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

fn parse_numeric_input(raw: &str) -> Option<f64> {
    let cleaned: String = raw.trim().chars().filter(|&c| c != ',').collect();
    if cleaned.is_empty() || cleaned == "-" || cleaned == "." || cleaned == "-." {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub struct DonutSegment<'a> {
    pub label: &'a str,
    pub value: f64,
    pub formatted_value: String,
    pub color: Color32,
}

/// Renders a crisp ring donut chart with center summary and 2-column aligned legend rows.
pub fn render_donut_with_legend(
    ui: &mut egui::Ui,
    center_label: &str,
    center_value: &str,
    segments: &[DonutSegment<'_>],
) {
    let p = palette(ui);
    let total: f64 = segments.iter().map(|s| s.value.max(0.0)).sum();
    let arcs = compute_donut_angles(segments);

    let ring_size = 176.0_f32;
    let r_out = 78.0_f32;
    let r_in = 52.0_f32;
    let mid_r = (r_out + r_in) * 0.5;
    let thickness = r_out - r_in;

    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(ring_size), Sense::hover());
        if ui.is_rect_visible(rect) {
            let center = rect.center();
            let painter = ui.painter();

            if arcs.is_empty() {
                painter.circle_stroke(center, mid_r, Stroke::new(thickness, p.bg_subtle));
            } else if arcs.len() == 1 {
                painter.circle_stroke(center, mid_r, Stroke::new(thickness, arcs[0].2));
            } else {
                for &(start_rad, end_rad, color) in &arcs {
                    let span = (end_rad - start_rad).max(0.01);
                    let steps = ((span * 48.0 / TAU).ceil() as usize).max(6);
                    let pts: Vec<Pos2> = (0..=steps)
                        .map(|i| {
                            let a = start_rad + span * (i as f32 / steps as f32);
                            Pos2::new(center.x + mid_r * a.cos(), center.y + mid_r * a.sin())
                        })
                        .collect();
                    painter.add(PathShape::line(pts, Stroke::new(thickness, color)));
                }

                // Paint crisp radial cuts in surface color so segment edges stay sharp
                let divider_stroke = Stroke::new(3.0_f32, p.bg_surface);
                for &(start_rad, _, _) in &arcs {
                    let p1 = Pos2::new(
                        center.x + (r_in - 2.0) * start_rad.cos(),
                        center.y + (r_in - 2.0) * start_rad.sin(),
                    );
                    let p2 = Pos2::new(
                        center.x + (r_out + 2.0) * start_rad.cos(),
                        center.y + (r_out + 2.0) * start_rad.sin(),
                    );
                    painter.line_segment([p1, p2], divider_stroke);
                }
            }

            painter.text(
                Pos2::new(center.x, center.y - 13.0),
                egui::Align2::CENTER_CENTER,
                center_label,
                egui::FontId::proportional(11.5),
                p.text_muted,
            );
            painter.text(
                Pos2::new(center.x, center.y + 8.0),
                egui::Align2::CENTER_CENTER,
                center_value,
                mono_font(16.5),
                p.text_primary,
            );
        }
    });

    ui.add_space(12.0);
    for seg in segments {
        let pct = if total > 0.0 {
            (seg.value.max(0.0) / total) * 100.0
        } else {
            0.0
        };
        ui.horizontal(|ui| {
            let (pill_rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 14.0), Sense::hover());
            ui.painter()
                .rect_filled(pill_rect, CornerRadius::same(2), seg.color);
            ui.add_space(4.0);
            ui.label(egui::RichText::new(seg.label).size(13.0).color(p.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("({pct:.1}%)"))
                        .font(mono_font(12.0))
                        .color(p.text_muted),
                );
                ui.label(
                    egui::RichText::new(&seg.formatted_value)
                        .font(mono_font(13.0))
                        .color(p.text_primary),
                );
            });
        });
        ui.add_space(3.0);
    }
}

/// Converts segments into `(start_rad, end_rad, color)` with a 2% minimum visual floor per visible slice.
fn compute_donut_angles(segments: &[DonutSegment<'_>]) -> Vec<(f32, f32, Color32)> {
    let visible: Vec<&DonutSegment<'_>> = segments.iter().filter(|s| s.value > 0.0).collect();
    let total: f64 = visible.iter().map(|s| s.value).sum();
    if visible.is_empty() || total <= 0.0 {
        return Vec::new();
    }

    let min_pct = (2.0_f64).min(100.0 / visible.len() as f64);
    let mut percents: Vec<f64> = visible
        .iter()
        .map(|s| (s.value / total * 100.0).max(min_pct))
        .collect();
    let sum_pct: f64 = percents.iter().sum();

    if sum_pct > 100.0 {
        let excess = sum_pct - 100.0;
        let flex: Vec<f64> = percents.iter().map(|&v| (v - min_pct).max(0.0)).collect();
        let flex_sum: f64 = flex.iter().sum();
        if flex_sum > 0.0 {
            for (v, f) in percents.iter_mut().zip(flex.iter()) {
                *v -= excess * (*f / flex_sum);
            }
        } else {
            let eq = 100.0 / visible.len() as f64;
            percents.fill(eq);
        }
    }

    let mut out = Vec::with_capacity(visible.len());
    let mut cursor = -FRAC_PI_2;
    for (seg, pct) in visible.iter().zip(percents.iter()) {
        let span = ((*pct / 100.0) as f32) * TAU;
        out.push((cursor, cursor + span, seg.color));
        cursor += span;
    }
    out
}

/// Interactive drag-and-drop upload zone returning `(browse_clicked, sample_clicked)`.
pub fn render_upload_dropzone(
    ui: &mut egui::Ui,
    is_file_hovered: bool,
    loaded_filename: Option<&str>,
) -> (bool, bool) {
    let p = palette(ui);
    let (fill, stroke) = if is_file_hovered {
        (p.primary_soft, Stroke::new(1.5_f32, p.primary))
    } else {
        (p.bg_subtle, Stroke::new(1.0_f32, p.border_strong))
    };

    let mut browse_clicked = false;
    let mut sample_clicked = false;

    Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                Frame::NONE
                    .fill(p.primary_soft)
                    .corner_radius(CornerRadius::same(20))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(regular::UPLOAD_SIMPLE)
                                .font(icon_font(20.0))
                                .color(p.primary),
                        );
                    });

                ui.add_space(8.0);
                let headline = if is_file_hovered {
                    "Release to load consumption file"
                } else if let Some(name) = loaded_filename {
                    name
                } else {
                    "Drop .xlsx or .csv file here"
                };
                ui.label(
                    egui::RichText::new(headline)
                        .font(semibold_font(14.0))
                        .color(p.text_primary),
                );
                ui.label(
                    egui::RichText::new("17,520 half-hour intervals • Processed 100% locally")
                        .size(12.0)
                        .color(p.text_muted),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let total_btn_w = 224.0_f32;
                    let pad = ((ui.available_width() - total_btn_w) * 0.5).max(0.0);
                    ui.add_space(pad);
                    if primary_button(
                        ui,
                        &format!("{} Browse File", regular::UPLOAD_SIMPLE),
                    )
                    .clicked()
                    {
                        browse_clicked = true;
                    }
                    if secondary_button(ui, "Load Sample").clicked() {
                        sample_clicked = true;
                    }
                });
            });
        });

    (browse_clicked, sample_clicked)
}

/// Renders a crisp keyboard shortcut keycap pill (e.g. `Ctrl + Enter`).
pub fn keycap_badge(ui: &mut egui::Ui, keys: &str) {
    let p = palette(ui);
    Frame::NONE
        .fill(p.bg_subtle)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(keys)
                    .font(mono_font(11.0))
                    .color(p.text_muted),
            );
        });
}

/// Subtle animated loading skeleton bars for async cloud queries.
pub fn skeleton_bars(ui: &mut egui::Ui, rows: usize, row_height: f32) {
    let p = palette(ui);
    let t = ui.ctx().input(|i| i.time);
    let alpha_factor = (0.55 + 0.35 * (t * 3.0).sin()) as f32;
    let base = p.bg_subtle;
    let pulse_color = Color32::from_rgba_unmultiplied(
        base.r(),
        base.g(),
        base.b(),
        (255.0 * alpha_factor).round().clamp(90.0, 240.0) as u8,
    );
    ui.ctx().request_repaint();

    let widths = [1.0_f32, 0.85, 0.92, 0.72, 0.96, 0.80];
    let avail_w = ui.available_width();
    for i in 0..rows {
        let w = avail_w * widths[i % widths.len()];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, row_height), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), pulse_color);
        }
        ui.add_space(6.0);
    }
}

/// Clean empty-state card with tinted icon box, title, and muted description.
pub fn empty_state_card(ui: &mut egui::Ui, icon: &str, title: &str, subtitle: &str) {
    let p = palette(ui);
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            Frame::NONE
                .fill(p.bg_subtle)
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(icon)
                            .font(icon_font(20.0))
                            .color(p.text_muted),
                    );
                });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(title)
                    .font(semibold_font(15.0))
                    .color(p.text_primary),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(subtitle)
                    .size(12.5)
                    .color(p.text_muted),
            );
            ui.add_space(10.0);
        });
    });
}

/// Formats half-hour slot `0..=47` as `HH:MM` (`0` -> `"00:30"`, `23` -> `"12:00"`, `47` -> `"24:00"`).
pub fn format_slot_hhmm(slot: f64) -> String {
    let rounded = slot.round();
    if (slot - rounded).abs() > 0.05 || !(0.0..=47.0).contains(&rounded) {
        return String::new();
    }
    let idx = rounded as u32;
    let total_mins = (idx + 1) * 30;
    let hh = total_mins / 60;
    let mm = total_mins % 60;
    format!("{hh:02}:{mm:02}")
}

/// Formats half-hour boundary `0..=48` as `HH:MM` (`0` -> `"00:00"`, `24` -> `"12:00"`, `48` -> `"24:00"`).
pub fn format_hour_boundary_hhmm(boundary: f64) -> String {
    let rounded = boundary.round();
    if (boundary - rounded).abs() > 0.05 || !(0.0..=48.0).contains(&rounded) {
        return String::new();
    }
    let total_mins = (rounded as u32) * 30;
    format!("{:02}:{:02}", total_mins / 60, total_mins % 60)
}

/// Grid spacer marking 3-hour and 6-hour boundaries on `[0.0, 48.0]` consumption bar charts.
pub fn interval_48_grid_spacer(_input: GridInput) -> Vec<GridMark> {
    let major = [0.0, 12.0, 24.0, 36.0, 48.0];
    let minor = [6.0, 18.0, 30.0, 42.0];
    let mut marks = Vec::with_capacity(major.len() + minor.len());
    for v in major {
        marks.push(GridMark {
            value: v,
            step_size: 12.0,
        });
    }
    for v in minor {
        marks.push(GridMark {
            value: v,
            step_size: 6.0,
        });
    }
    marks
}

/// Grid spacer marking 3-hour and 6-hour boundaries on 48-slot load profiles.
pub fn slot_grid_spacer(_input: GridInput) -> Vec<GridMark> {
    let major = [0.0, 11.0, 23.0, 35.0, 47.0];
    let minor = [5.0, 17.0, 29.0, 41.0];
    let mut marks = Vec::with_capacity(major.len() + minor.len());
    for v in major {
        marks.push(GridMark {
            value: v,
            step_size: 12.0,
        });
    }
    for v in minor {
        marks.push(GridMark {
            value: v,
            step_size: 6.0,
        });
    }
    marks
}

/// Grid spacer for VWEM annual bar charts (`0..=3` mapped to `2022..=2025`).
pub fn year_grid_spacer(_input: GridInput) -> Vec<GridMark> {
    (0..4)
        .map(|i| GridMark {
            value: i as f64,
            step_size: 1.0,
        })
        .collect()
}

pub fn format_year_tick(x: f64) -> String {
    let rounded = x.round();
    if (x - rounded).abs() > 0.05 {
        return String::new();
    }
    match rounded as i32 {
        0 => "2022".to_string(),
        1 => "2023".to_string(),
        2 => "2024".to_string(),
        3 => "2025".to_string(),
        _ => String::new(),
    }
}

pub fn format_compact_usd(v: f64) -> String {
    if v.abs() < 0.5 {
        return "$0".to_string();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let abs = v.abs();
    if abs >= 1_000_000.0 {
        format!("{sign}${:.1}M", abs / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{sign}${:.0}k", abs / 1_000.0)
    } else {
        format_usd_grouped(v)
    }
}

fn insert_thousands_commas(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_usd_and_numbers_with_thousands_commas() {
        assert_eq!(format_usd_grouped(0.0), "$0");
        assert_eq!(format_usd_grouped(123456.4), "$123,456");
        assert_eq!(format_usd_grouped(-9876.6), "-$9,877");
        assert_eq!(format_grouped_f64(17520.5, 1), "17,520.5");
        assert_eq!(format_grouped_f64(-0.001, 2), "0.00");
        assert_eq!(format_grouped_usize(17520), "17,520");
    }

    #[test]
    fn parses_comma_separated_numeric_inputs() {
        assert_eq!(parse_numeric_input("26,150"), Some(26150.0));
        assert_eq!(parse_numeric_input(" 4.93 "), Some(4.93));
        assert_eq!(parse_numeric_input(""), None);
        assert_eq!(parse_numeric_input("NaN"), None);
    }

    #[test]
    fn donut_angles_preserve_full_circle_and_min_floor() {
        let segs = vec![
            DonutSegment {
                label: "Tiny",
                value: 1.0,
                formatted_value: "1".into(),
                color: Color32::RED,
            },
            DonutSegment {
                label: "Major",
                value: 999.0,
                formatted_value: "999".into(),
                color: Color32::BLUE,
            },
        ];
        let arcs = compute_donut_angles(&segs);
        assert_eq!(arcs.len(), 2);
        let span0 = arcs[0].1 - arcs[0].0;
        let span1 = arcs[1].1 - arcs[1].0;
        assert!(span0 >= (0.019 * TAU));
        assert!(((span0 + span1) - TAU).abs() < 1e-4);
    }

    #[test]
    fn formats_slots_and_compact_usd_cleanly() {
        assert_eq!(format_slot_hhmm(0.0), "00:30");
        assert_eq!(format_slot_hhmm(11.0), "06:00");
        assert_eq!(format_slot_hhmm(23.0), "12:00");
        assert_eq!(format_slot_hhmm(47.0), "24:00");
        assert_eq!(format_slot_hhmm(48.0), "");
        assert_eq!(format_hour_boundary_hhmm(0.0), "00:00");
        assert_eq!(format_hour_boundary_hhmm(24.0), "12:00");
        assert_eq!(format_hour_boundary_hhmm(48.0), "24:00");
        assert_eq!(format_hour_boundary_hhmm(49.0), "");
        assert_eq!(format_year_tick(0.0), "2022");
        assert_eq!(format_year_tick(3.0), "2025");
        assert_eq!(format_compact_usd(45200.0), "$45k");
        assert_eq!(format_compact_usd(-1_500_000.0), "-$1.5M");
        assert_eq!(format_compact_usd(850.0), "$850");
    }
}
