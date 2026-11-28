//! Horizontal signal-chain strip.

use crate::model::{block_model_label, block_toggle_target, is_control_stage};
use eframe::egui::{self, Color32, FontId};
use rp_edit_model::{Device, EffectList, Page};

use super::{theme, RenderContext};

/// Height shared by the block tiles and the IN/OUT/CTRL endcaps.
const ROW_HEIGHT: f32 = 56.0;
/// Width of an endcap.
const CAP_WIDTH: f32 = 26.0;
/// Gap between two chain elements.
const ROW_SPACING: f32 = 5.0;
/// Extra gap that separates the controller group from the audio path.
const CONTROL_GAP: f32 = 10.0;
/// A tile never grows wider than the original fixed-size tile.
const MAX_TILE_WIDTH: f32 = 132.0;
/// Below this width the chain scrolls instead of squeezing the tiles further.
const MIN_TILE_WIDTH: f32 = 34.0;

/// Result of interacting with one signal-chain tile.
#[derive(Clone, Copy)]
struct ChainTileResponse {
    clicked: bool,
    rect: egui::Rect,
}

/// Horizontal signal chain in the unit's hardware path order. Audio blocks
/// run between IN and OUT; controller-only blocks (expression assignment,
/// LFOs, tone library, global settings) sit after OUT under a CTRL cap.
///
/// The tile width is derived from `available_width` so the whole chain fits the
/// current window instead of forcing a horizontal scrollbar. Very long chains
/// (RP355) get narrower tiles; the caller's scroll area remains a fallback for
/// windows too narrow for the minimum tile width.
pub(crate) fn render_chain(
    ui: &mut egui::Ui,
    device: &Device,
    page: &Page,
    order: &[usize],
    selected: Option<&str>,
    available_width: f32,
    ctx: &mut RenderContext,
) -> Option<String> {
    let mut selection = None;
    let mut audio = Vec::new();
    let mut controls = Vec::new();
    for &index in order {
        let list = &page.lists[index];
        if is_control_stage(device, list, ctx.values) {
            controls.push(list);
        } else {
            audio.push(list);
        }
    }
    let tile_width = chain_tile_width(available_width, audio.len(), controls.len());

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_SPACING;
        ui.horizontal_centered(|ui| {
            let mut path = Vec::with_capacity(audio.len() + 2);
            path.push(chain_cap(ui, "IN"));

            for list in audio {
                let response = chain_tile(
                    ui,
                    list,
                    selected == Some(list.label.as_str()),
                    tile_width,
                    ctx,
                );
                if response.clicked {
                    selection = Some(list.label.clone());
                }
                path.push(response.rect);
            }

            path.push(chain_cap(ui, "OUT"));
            paint_connectors(ui, &path);

            if !controls.is_empty() {
                ui.add_space(CONTROL_GAP);
                chain_cap(ui, "CTRL");
                for list in controls {
                    let response = chain_tile(
                        ui,
                        list,
                        selected == Some(list.label.as_str()),
                        tile_width,
                        ctx,
                    );
                    if response.clicked {
                        selection = Some(list.label.clone());
                    }
                }
            }
        });
    });

    selection
}

/// Width of one tile for a chain of `audio + controls` blocks. The available
/// width is split evenly after subtracting the endcaps, the controller gap and
/// the inter-element spacing; the result is clamped to a readable range.
pub(crate) fn chain_tile_width(available_width: f32, audio: usize, controls: usize) -> f32 {
    let tiles = audio + controls;
    if tiles == 0 {
        return MAX_TILE_WIDTH;
    }
    let width = ((available_width - chain_fixed_width(tiles, controls)) / tiles as f32).floor();
    if width.is_finite() {
        width.clamp(MIN_TILE_WIDTH, MAX_TILE_WIDTH)
    } else {
        MAX_TILE_WIDTH
    }
}

/// Total width used by a chain of `audio + controls` blocks at `tile_width`.
#[cfg(test)]
pub(crate) fn chain_width(tile_width: f32, audio: usize, controls: usize) -> f32 {
    (audio + controls) as f32 * tile_width + chain_fixed_width(audio + controls, controls)
}

/// Width taken up by endcaps, controller gap and spacing for `tiles` blocks.
fn chain_fixed_width(tiles: usize, controls: usize) -> f32 {
    let has_controls = controls > 0;
    let caps = if has_controls { 3 } else { 2 };
    let gaps = tiles + caps - 1;
    caps as f32 * CAP_WIDTH
        + if has_controls { CONTROL_GAP } else { 0.0 }
        + gaps as f32 * ROW_SPACING
}

/// Paints one chain tile and reports clicks and LED bypass toggles.
fn chain_tile(
    ui: &mut egui::Ui,
    list: &EffectList,
    selected: bool,
    width: f32,
    ctx: &mut RenderContext,
) -> ChainTileResponse {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::click());
    let toggle = block_toggle_target(list, ctx.values);
    let bypassed = toggle.is_some_and(|(_, enabled)| !enabled);
    let model = block_model_label(list, ctx.values);

    let fill = if selected {
        Color32::from_rgb(52, 45, 35)
    } else if bypassed {
        theme::PANEL
    } else {
        theme::CARD
    };
    let border = if selected {
        theme::ACCENT
    } else if response.hovered() {
        theme::ACCENT_DARK
    } else {
        theme::BORDER
    };
    let stroke_width = if selected { 2.0 } else { 1.0 };

    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        egui::CornerRadius::same(5),
        fill,
        egui::Stroke::new(stroke_width, border),
        egui::StrokeKind::Inside,
    );

    let title_color = if bypassed {
        theme::MUTED
    } else {
        theme::ACCENT
    };
    let model_color = if bypassed { theme::MUTED } else { theme::TEXT };
    let text_painter = painter.with_clip_rect(rect.shrink(4.0));

    // Small tiles use a shorter typeface so the full label still has a chance;
    // labels that cannot fit are shortened and, as a last resort, elided.
    let title_size = if width < 64.0 { 9.0 } else { 11.0 };
    let text_width = width - 12.0;
    let title = fit_label(ui, &list.label, title_size, text_width);
    text_painter.text(
        rect.left_top() + egui::vec2(6.0, 6.0),
        egui::Align2::LEFT_TOP,
        title,
        FontId::proportional(title_size),
        title_color,
    );

    // Keep the secondary lines only when the tile is wide enough to read them;
    // the full name and model remain available in the hover tooltip.
    if width >= 56.0 {
        let label = model.clone().unwrap_or_else(|| "—".to_string());
        let model_text = elide(ui, &label, 9.0, width - 12.0);
        text_painter.text(
            rect.left_top() + egui::vec2(6.0, 22.0),
            egui::Align2::LEFT_TOP,
            model_text,
            FontId::proportional(9.0),
            model_color,
        );
        text_painter.text(
            rect.left_bottom() + egui::vec2(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            list.slots.len().to_string(),
            FontId::proportional(8.0),
            theme::MUTED,
        );
    }

    if let Some((key, enabled)) = toggle {
        let center = rect.right_bottom() + egui::vec2(-9.0, -9.0);
        let led_rect = egui::Rect::from_center_size(center, egui::vec2(18.0, 18.0));
        let led_hovered = response
            .hover_pos()
            .is_some_and(|pos| led_rect.contains(pos));
        let color = if enabled {
            theme::OK
        } else {
            Color32::from_rgb(96, 100, 107)
        };
        painter.circle_filled(center, 3.5, color);
        if led_hovered {
            painter.circle_stroke(center, 5.5, egui::Stroke::new(1.0, theme::ACCENT));
        }
        let led_clicked = response
            .interact_pointer_pos()
            .is_some_and(|pos| led_rect.contains(pos));
        if led_clicked && response.clicked() {
            ctx.changes.push((key, u32::from(!enabled)));
        }
        if led_hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    if response.hovered() {
        let mut tooltip = list.label.clone();
        if let Some(model) = model {
            tooltip.push('\n');
            tooltip.push_str(&model);
        }
        tooltip.push_str(&format!(
            "\n{} section{}",
            list.slots.len(),
            if list.slots.len() == 1 { "" } else { "s" }
        ));
        if toggle.is_some() {
            tooltip.push_str(if bypassed {
                "\nClick the LED to enable this block"
            } else {
                "\nClick the LED to bypass this block"
            });
        }
        response.clone().on_hover_text(tooltip);
    }

    ChainTileResponse {
        clicked: response.clicked(),
        rect,
    }
}

/// Short forms used when a tile is too narrow for the full block label.
fn short_label(label: &str) -> Option<&'static str> {
    Some(match label {
        "Pickup" | "Pickup/Misc" => "Pickup",
        "Compressor" => "Comp",
        "Chorus/FX" => "FX",
        "Distortion" => "Dist",
        "Select Amp" => "Amp Sel",
        "Amplifier" => "Amp",
        "Amplifier A" => "Amp A",
        "Amplifier B" => "Amp B",
        "Equalizer" => "EQ",
        "Equalizer A" => "EQ A",
        "Equalizer B" => "EQ B",
        "Noisegate" => "Gate",
        "Expression Pedal" => "Expr",
        "Pedal1 Assign" => "Pedal1",
        "Global Settings" => "Global",
        "Tone Library" => "Tones",
        _ => return None,
    })
}

/// Picks the full label, its short form or an elided version, whichever fits.
fn fit_label(ui: &egui::Ui, label: &str, size: f32, max_width: f32) -> String {
    let font = FontId::proportional(size);
    if text_width(ui, label, &font) <= max_width {
        return label.to_owned();
    }
    if let Some(short) = short_label(label) {
        if text_width(ui, short, &font) <= max_width {
            return short.to_owned();
        }
        return elide_text(ui, short, &font, max_width);
    }
    elide_text(ui, label, &font, max_width)
}

/// Clips a label to `max_width`, appending an ellipsis when needed.
fn elide(ui: &egui::Ui, text: &str, size: f32, max_width: f32) -> String {
    elide_text(ui, text, &FontId::proportional(size), max_width)
}

/// Ellipsis helper shared by the tile title and its model label.
fn elide_text(ui: &egui::Ui, text: &str, font: &FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    if text_width(ui, text, font) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    for end in (1..chars.len()).rev() {
        let mut candidate: String = chars[..end].iter().collect();
        candidate.truncate(candidate.trim_end().len());
        candidate.push('…');
        if text_width(ui, &candidate, font) <= max_width {
            return candidate;
        }
    }
    String::new()
}

/// Measured width of one line of text in the given font.
fn text_width(ui: &egui::Ui, text: &str, font: &FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// Paints an IN/OUT/CTRL endcap for the chain row and returns its rectangle.
fn chain_cap(ui: &mut egui::Ui, label: &str) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(CAP_WIDTH, ROW_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        egui::CornerRadius::same(5),
        theme::PANEL,
        egui::Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.0),
        theme::MUTED,
    );
    rect
}

/// Connectors between consecutive audio-path elements. They are painted into
/// the row spacing rather than allocated, which keeps the chain compact.
fn paint_connectors(ui: &egui::Ui, rects: &[egui::Rect]) {
    let painter = ui.painter();
    for pair in rects.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        let y = left.center().y;
        let start = egui::pos2(left.right() + 1.0, y);
        let tip = egui::pos2(right.left() - 1.0, y);
        if tip.x <= start.x {
            continue;
        }
        painter.line_segment([start, tip], egui::Stroke::new(1.0, theme::BORDER));
        painter.add(egui::Shape::convex_polygon(
            vec![
                tip,
                tip + egui::vec2(-2.5, -2.0),
                tip + egui::vec2(-2.5, 2.0),
            ],
            theme::MUTED,
            egui::Stroke::NONE,
        ));
    }
}
