//! Reusable painted widgets.

use eframe::egui::{self, Color32, RichText};

use super::theme;

/// Small rotary knob: drag vertically to change, with sub-step accumulation.
pub(crate) fn knob(ui: &mut egui::Ui, value: &mut u32, min: u32, max: u32) -> bool {
    if max <= min {
        return false;
    }
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click_and_drag());

    let id = response.id;
    let mut changed = false;
    if response.dragged() {
        let mut accumulate: f32 =
            ui.memory_mut(|memory| *memory.data.get_temp_mut_or_default::<f32>(id));
        accumulate += -response.drag_delta().y * 0.5;
        let steps = accumulate.trunc();
        if steps != 0.0 {
            accumulate -= steps;
            let next = (*value as f32 + steps).clamp(min as f32, max as f32);
            if next as u32 != *value {
                *value = next as u32;
                changed = true;
            }
        }
        ui.memory_mut(|memory| *memory.data.get_temp_mut_or_default::<f32>(id) = accumulate);
    }

    let painter = ui.painter_at(rect.expand(2.0));
    let radius = rect.width().min(rect.height()) * 0.5;
    let center = rect.center();

    // Brushed-metal body: dark rim, then progressively lighter discs.
    painter.circle_filled(center, radius, Color32::from_rgb(14, 15, 17));
    for (scale, shade) in [
        (0.97, Color32::from_rgb(54, 57, 63)),
        (0.90, Color32::from_rgb(70, 74, 81)),
        (0.76, Color32::from_rgb(86, 91, 99)),
        (0.56, Color32::from_rgb(101, 107, 116)),
        (0.30, Color32::from_rgb(114, 120, 130)),
    ] {
        painter.circle_filled(center, radius * scale, shade);
    }
    painter.circle_stroke(
        center,
        radius * 0.97,
        egui::Stroke::new(1.0, Color32::from_rgb(12, 13, 15)),
    );

    // Tick marks around the sweep.
    let start_angle = (-135.0_f32).to_radians();
    let sweep = 270.0_f32.to_radians();
    for step in 0..=10 {
        let angle = start_angle + (step as f32 / 10.0) * sweep;
        let direction = egui::vec2(angle.cos(), angle.sin());
        let inner = center + direction * (radius * 0.74);
        let outer = center + direction * (radius * 0.92);
        let color = if step % 5 == 0 {
            theme::ACCENT_DARK
        } else {
            Color32::from_rgb(38, 40, 44)
        };
        painter.line_segment([inner, outer], egui::Stroke::new(1.0, color));
    }

    // Amber pointer.
    let fraction = ((*value - min) as f32 / (max - min) as f32).clamp(0.0, 1.0);
    let angle = start_angle + fraction * sweep;
    let direction = egui::vec2(angle.cos(), angle.sin());
    let base = center + direction * (radius * 0.20);
    let tip = center + direction * (radius * 0.72);
    painter.line_segment([base, tip], egui::Stroke::new(2.4, theme::ACCENT));
    painter.circle_filled(tip, 2.0, theme::ACCENT);

    if response.hovered() {
        painter.circle_stroke(
            center,
            radius - 1.0,
            egui::Stroke::new(1.0, theme::ACCENT_DARK),
        );
    }

    changed
}

/// Renders a muted, italic hint line.
pub(crate) fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::MUTED).italics().size(11.0));
}
