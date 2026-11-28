//! Signal-chain and block-editor orchestration.

use crate::app::RpeditApp;
use crate::model::{resolve_selection, signal_order};
use eframe::egui::{self, Layout, RichText};

use super::block_editor::render_block_editor;
use super::signal_chain::render_chain;
use super::widgets::note;
use super::{theme, RenderContext};

impl RpeditApp {
    /// Draws the signal-chain strip and the editor for the selected block.
    pub(crate) fn show_editor(&mut self, ui: &mut egui::Ui) {
        let Some(device) = self.device.clone() else {
            return;
        };
        let pages = device.pages.clone();
        let page_index = self.selected_page.min(pages.len().saturating_sub(1));
        let page = pages[page_index].clone();
        let order = signal_order(&device, &page, &self.values);
        let selected_index = resolve_selection(&page.lists, &order, self.selected_block.as_deref());
        let selected_label = selected_index.map(|index| page.lists[index].label.clone());

        let mut changes = Vec::new();
        let mut requested_page = page_index;
        let mut requested_selection: Option<String> = None;
        let min_chain_height = ui.ctx().content_rect().height() * 0.25;

        egui::Panel::top("signal_chain")
            .min_size(min_chain_height)
            .frame(theme::bar(theme::PANEL))
            .show(ui, |ui| {
                let chain_width = ui.available_width();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SIGNAL CHAIN").color(theme::MUTED).size(11.0));
                    ui.add_space(6.0);
                    for (index, page) in pages.iter().enumerate() {
                        if ui
                            .selectable_label(
                                index == page_index,
                                RichText::new(&page.name).size(14.0),
                            )
                            .clicked()
                        {
                            requested_page = index;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(
                                "click a block to edit  ·  ordered by the unit's signal path",
                            )
                            .color(theme::MUTED)
                            .size(10.0),
                        );
                    });
                });
                ui.add_space(2.0);
                egui::ScrollArea::horizontal()
                    .id_salt("signal_chain_scroll")
                    .auto_shrink([true, false])
                    .show(ui, |ui| {
                        let mut render = RenderContext {
                            index: &self.model.index,
                            values: &self.values,
                            assignments: &self.assignments,
                            changes: &mut changes,
                        };
                        let selection = render_chain(
                            ui,
                            &device,
                            &page,
                            &order,
                            selected_label.as_deref(),
                            chain_width,
                            &mut render,
                        );
                        if selection.is_some() {
                            requested_selection = selection;
                        }
                    });
            });

        let active_label = requested_selection.clone().or(selected_label);

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(index) = resolve_selection(&page.lists, &order, active_label.as_deref())
            else {
                note(ui, "Select a block in the signal chain");
                return;
            };
            let list = &page.lists[index];
            let mut render = RenderContext {
                index: &self.model.index,
                values: &self.values,
                assignments: &self.assignments,
                changes: &mut changes,
            };
            render_block_editor(ui, list, &mut render);
        });

        self.apply_changes(changes);
        if requested_page != self.selected_page {
            self.selected_page = requested_page;
            self.selected_block = None;
        } else if self.selected_block.as_deref() != active_label.as_deref() {
            self.selected_block = active_label;
        }
    }
}
