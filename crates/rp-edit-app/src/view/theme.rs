//! X-Edit inspired look: charcoal panels, brushed-metal knobs, amber accents.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};

pub(crate) const BG: Color32 = Color32::from_rgb(21, 22, 25);
pub(crate) const PANEL: Color32 = Color32::from_rgb(31, 33, 37);
pub(crate) const CARD: Color32 = Color32::from_rgb(40, 43, 48);
pub(crate) const HEADER: Color32 = Color32::from_rgb(51, 55, 61);
pub(crate) const BORDER: Color32 = Color32::from_rgb(63, 67, 74);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(232, 146, 42);
pub(crate) const ACCENT_DARK: Color32 = Color32::from_rgb(146, 90, 26);
pub(crate) const TEXT: Color32 = Color32::from_rgb(226, 227, 229);
pub(crate) const MUTED: Color32 = Color32::from_rgb(148, 153, 160);
pub(crate) const OK: Color32 = Color32::from_rgb(112, 190, 122);
pub(crate) const ERROR: Color32 = Color32::from_rgb(232, 104, 96);

/// Installs the dark theme, widget colours and spacing into the egui context.
pub(crate) fn install(ctx: &egui::Context) {
    // Force the dark theme even when the desktop prefers a light theme.
    ctx.set_theme(egui::Theme::Dark);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(15, 16, 18);
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.menu_corner_radius = CornerRadius::same(4);
    visuals.selection.bg_fill = ACCENT_DARK;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(3);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(56, 60, 66);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(48, 51, 57);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(3);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(66, 71, 79);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(60, 64, 71);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_DARK);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(3);
    visuals.widgets.active.bg_fill = ACCENT_DARK;
    visuals.widgets.active.weak_bg_fill = ACCENT_DARK;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(3);
    visuals.widgets.open.bg_fill = Color32::from_rgb(62, 66, 73);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(62, 66, 73);
    visuals.widgets.open.corner_radius = CornerRadius::same(3);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    style.spacing.menu_margin = Margin::same(6);
    ctx.set_global_style(style);
}

/// Bordered, padded strip used for the toolbar, side panel and banner.
pub(crate) fn bar(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(8, 6))
}
