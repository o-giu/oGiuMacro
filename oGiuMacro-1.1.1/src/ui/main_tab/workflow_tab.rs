use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, Vec2};

use crate::core::{Action, ClickType};
use crate::ui::ThemeMode;
use super::MainTab;

impl MainTab {
    pub(super) fn render_workflow_tab(
        &mut self,
        ui: &mut egui::Ui,
        macro_idx: usize,
        engine: &crate::core::MacroEngine,
        theme: &ThemeMode,
    ) {
        let m = &mut self.macros[macro_idx];

        ui.horizontal(|ui| {
            ui.checkbox(&mut m.is_loop, "Loop Sequence");
            if m.is_loop {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Times (0=Inf):")
                        .color(theme.text_secondary())
                        .size(13.0),
                );
                ui.add(
                    egui::DragValue::new(&mut m.loop_count)
                        .range(0..=99999),
                );
            }
        });

        ui.add_space(8.0);

        theme.show_action_panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Add Action:")
                        .color(theme.text_muted())
                        .size(12.0),
                );
                ui.add_space(4.0);
                if theme.action_add_button(ui, "+ Mouse").clicked() {
                    m.actions.push(Action::new_mouse());
                    self.selected_action_idx = Some(m.actions.len() - 1);
                }
                if theme.action_add_button(ui, "+ Keys").clicked() {
                    m.actions.push(Action::new_keyboard());
                    self.selected_action_idx = Some(m.actions.len() - 1);
                }
                if theme.action_add_button(ui, "+ Scroll").clicked() {
                    m.actions.push(Action::new_scroll());
                    self.selected_action_idx = Some(m.actions.len() - 1);
                }
                if theme.action_add_button(ui, "+ Wait").clicked() {
                    m.actions.push(Action::new_delay());
                    self.selected_action_idx = Some(m.actions.len() - 1);
                }
            });

            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .id_salt("actions_list_scroll")
                .max_height(140.0)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if m.actions.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("No actions yet. Click '+ Mouse', '+ Keys', '+ Scroll' or '+ Wait' to add actions.")
                                .color(theme.text_muted())
                                .size(12.5),
                        );
                        ui.add_space(8.0);
                    } else {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 5.0);
                        let mut duplicate_idx = None;
                        let mut move_up_idx = None;
                        let mut move_down_idx = None;
                        let mut remove_idx = None;
                        let actions_count = m.actions.len();
                        let mut row_rects: Vec<Rect> = Vec::with_capacity(actions_count);

                        for i in 0..actions_count {
                            let is_sel = self.selected_action_idx == Some(i);
                            let a = &m.actions[i];
                            let has_img = a.use_image_recognition;
                            let label = match a.action_type {
                                crate::core::ActionType::Mouse => {
                                    if a.mouse.click_type == ClickType::DragAndDrop {
                                        format!(
                                            "{}. Drag ({},{}) -> ({},{})  •  {:.2}s",
                                            i + 1,
                                            a.mouse.x,
                                            a.mouse.y,
                                            a.mouse.end_x,
                                            a.mouse.end_y,
                                            a.delay_time
                                        )
                                    } else {
                                        format!(
                                            "{}. {} ({},{})  •  {:.2}s",
                                            i + 1,
                                            a.mouse.click_type.display_name(),
                                            a.mouse.x,
                                            a.mouse.y,
                                            a.delay_time
                                        )
                                    }
                                }
                                crate::core::ActionType::Keyboard => {
                                    let preview = if a.keyboard.text.len() > 22 {
                                        format!("{}...", &a.keyboard.text[..22])
                                    } else {
                                        a.keyboard.text.clone()
                                    };
                                    format!("{}. Keys \"{}\"  •  {:.2}s", i + 1, preview, a.delay_time)
                                }
                                crate::core::ActionType::Delay => {
                                    format!("{}. Wait {:.2}s", i + 1, a.delay_time)
                                }
                                crate::core::ActionType::Scroll => {
                                    format!(
                                        "{}. Scroll {} ({} lines)  •  {:.2}s",
                                        i + 1,
                                        a.scroll.direction.display_name(),
                                        a.scroll.amount,
                                        a.delay_time
                                    )
                                }
                            };

                            let row_w = ui.available_width();
                            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 33.0), egui::Sense::hover());
                            row_rects.push(row_rect);

                            let btn_size = Vec2::splat(24.0);
                            let btn_gap = 4.0;
                            let btn_y = row_rect.min.y + (row_rect.height() - btn_size.y) * 0.5;

                            let rem_x = row_rect.max.x - 6.0 - btn_size.x;
                            let down_x = rem_x - btn_gap - btn_size.x;
                            let up_x = down_x - btn_gap - btn_size.x;
                            let dup_x = up_x - btn_gap - btn_size.x;

                            let rem_rect = Rect::from_min_size(egui::pos2(rem_x, btn_y), btn_size);
                            let down_rect = Rect::from_min_size(egui::pos2(down_x, btn_y), btn_size);
                            let up_rect = Rect::from_min_size(egui::pos2(up_x, btn_y), btn_size);
                            let dup_rect = Rect::from_min_size(egui::pos2(dup_x, btn_y), btn_size);

                            let pill_rect = Rect::from_min_max(
                                row_rect.min,
                                egui::pos2(dup_x - 5.0, row_rect.max.y),
                            );

                            let resp = ui.interact(pill_rect, ui.scope_id().with(("act_pill", i)), egui::Sense::click_and_drag());
                            if resp.clicked() {
                                self.selected_action_idx = Some(i);
                            }
                            if resp.drag_started() {
                                self.dragging_action_idx = Some(i);
                                self.selected_action_idx = Some(i);
                            }
                            if self.dragging_action_idx == Some(i) {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            } else if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            let is_currently_active = engine.is_active() && engine.current_action() == Some(i);
                            let is_being_dragged = self.dragging_action_idx == Some(i);
                            if is_currently_active || is_being_dragged {
                                ui.ctx().request_repaint();
                            }

                            let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("act_pill_anim"), resp.hovered(), 0.14);

                            let dot_color = if is_currently_active {
                                theme.run_green()
                            } else {
                                match a.action_type {
                                    crate::core::ActionType::Mouse => theme.text_primary(),
                                    crate::core::ActionType::Keyboard => theme.text_secondary(),
                                    crate::core::ActionType::Delay => Color32::from_rgb(234, 179, 8),
                                    crate::core::ActionType::Scroll => theme.run_green(),
                                }
                            };

                            let (bg, text_color, border_color) = if is_being_dragged {
                                (
                                    theme.bg_selected(),
                                    theme.text_primary(),
                                    theme.primary_bg(),
                                )
                            } else if is_currently_active {
                                (
                                    theme.run_green().gamma_multiply(0.15),
                                    theme.text_primary(),
                                    theme.run_green().gamma_multiply(0.55),
                                )
                            } else if is_sel {
                                (
                                    theme.bg_selected(),
                                    theme.text_primary(),
                                    theme.border_strong(),
                                )
                            } else {
                                (
                                    crate::ui::theme::lerp_color(Color32::TRANSPARENT, theme.bg_hover(), hover_t),
                                    crate::ui::theme::lerp_color(theme.text_secondary(), theme.text_primary(), hover_t),
                                    crate::ui::theme::lerp_color(theme.border_card(), theme.border_strong(), hover_t),
                                )
                            };

                            let mut y_shift = 0.0;
                            if let Some((idx_a, idx_b, start_time)) = self.action_reorder_anim {
                                let elapsed = start_time.elapsed().as_secs_f32();
                                if elapsed < 0.22 {
                                    let progress = (elapsed / 0.22).min(1.0);
                                    let ease = (1.0 - progress) * (1.0 - progress);
                                    let travel_dist = 34.0;
                                    if i == idx_a {
                                        y_shift = travel_dist * ease;
                                    } else if i == idx_b {
                                        y_shift = -travel_dist * ease;
                                    }
                                    ui.ctx().request_repaint();
                                }
                            }

                            let draw_rect = if is_being_dragged || resp.is_pointer_button_down_on() {
                                pill_rect.shrink(0.5).translate(Vec2::new(0.0, y_shift))
                            } else {
                                pill_rect.translate(Vec2::new(0.0, y_shift))
                            };

                            let painter = ui.painter();
                            if bg.a() > 0 {
                                painter.rect_filled(draw_rect, CornerRadius::same(9), bg);
                            }

                            if is_currently_active {
                                let time = ui.input(|inp| inp.time);
                                let t = ((time % 0.85) / 0.85) as f32;
                                let sweep_w = (draw_rect.width() * 0.35).max(30.0);
                                let sx = draw_rect.min.x + (draw_rect.width() + sweep_w) * t - sweep_w;
                                let sweep_rect = Rect::from_min_max(
                                    egui::pos2(sx.max(draw_rect.min.x + 2.0), draw_rect.min.y + 1.0),
                                    egui::pos2((sx + sweep_w).min(draw_rect.max.x - 2.0), draw_rect.max.y - 1.0),
                                );
                                if sweep_rect.width() > 2.0 {
                                    painter.rect_filled(sweep_rect, CornerRadius::same(7), theme.run_green().gamma_multiply(0.14));
                                }
                            }

                            painter.rect_stroke(draw_rect, CornerRadius::same(9), Stroke::new(1.0, border_color), egui::StrokeKind::Inside);

                            let grip_x = draw_rect.min.x + 8.5;
                            let grip_cy = draw_rect.center().y;
                            let grip_col = if is_being_dragged || resp.hovered() {
                                theme.text_secondary()
                            } else {
                                theme.text_muted().gamma_multiply(0.55)
                            };
                            for gx in [0.0, 3.0] {
                                for gy in [-3.5, 0.0, 3.5] {
                                    painter.circle_filled(egui::pos2(grip_x + gx, grip_cy + gy), 0.9, grip_col);
                                }
                            }

                            let dot_x = draw_rect.min.x + 21.0;
                            if is_currently_active {
                                painter.circle_filled(egui::pos2(dot_x, draw_rect.center().y), 5.0, theme.run_green().gamma_multiply(0.28));
                            }
                            painter.circle_filled(egui::pos2(dot_x, draw_rect.center().y), 2.5, dot_color);

                            painter.text(
                                egui::pos2(dot_x + 9.0, draw_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::proportional(12.0),
                                text_color,
                            );

                            if has_img {
                                let badge_rect = Rect::from_center_size(
                                    egui::pos2(draw_rect.max.x - 22.0, draw_rect.center().y),
                                    Vec2::new(28.0, 16.0),
                                );
                                painter.rect_filled(
                                    badge_rect,
                                    CornerRadius::same(4),
                                    theme.bg_elevated(),
                                );
                                painter.text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "IMG",
                                    egui::FontId::proportional(9.5),
                                    theme.text_primary(),
                                );
                            }

                            let dup_resp = theme.action_micro_button_at(ui, dup_rect, &format!("dup_{}", i), crate::ui::theme::ActionIconType::Duplicate, true);
                            if dup_resp.on_hover_text("Duplicate Action").clicked() {
                                duplicate_idx = Some(i);
                            }

                            let up_resp = theme.action_micro_button_at(ui, up_rect, &format!("up_{}", i), crate::ui::theme::ActionIconType::Up, i > 0);
                            if up_resp.on_hover_text("Move Up").clicked() && i > 0 {
                                move_up_idx = Some(i);
                            }

                            let down_resp = theme.action_micro_button_at(ui, down_rect, &format!("down_{}", i), crate::ui::theme::ActionIconType::Down, i + 1 < actions_count);
                            if down_resp.on_hover_text("Move Down").clicked() && i + 1 < actions_count {
                                move_down_idx = Some(i);
                            }

                            let rem_resp = theme.action_micro_button_at(ui, rem_rect, &format!("rem_{}", i), crate::ui::theme::ActionIconType::Remove, true);
                            if rem_resp.on_hover_text("Remove Action").clicked() {
                                remove_idx = Some(i);
                            }
                        }

                        if let Some(from_idx) = self.dragging_action_idx {
                            if from_idx < actions_count && !row_rects.is_empty() {
                                let pointer_y = ui.input(|inp| inp.pointer.interact_pos().or(inp.pointer.hover_pos()).map(|p| p.y));
                                let pointer_down = ui.input(|inp| inp.pointer.any_down());
                                let mut insert_idx = actions_count;
                                if let Some(py) = pointer_y {
                                    for (idx_r, r) in row_rects.iter().enumerate() {
                                        if py < r.center().y {
                                            insert_idx = idx_r;
                                            break;
                                        }
                                    }
                                    let line_y = if insert_idx == 0 {
                                        row_rects[0].min.y - 2.0
                                    } else if insert_idx >= row_rects.len() {
                                        row_rects[row_rects.len() - 1].max.y + 2.0
                                    } else {
                                        (row_rects[insert_idx - 1].max.y + row_rects[insert_idx].min.y) * 0.5
                                    };
                                    let line_x0 = row_rects[0].min.x + 4.0;
                                    let line_x1 = row_rects[0].max.x - 4.0;
                                    let ind_col = theme.primary_bg();
                                    ui.painter().line_segment(
                                        [egui::pos2(line_x0, line_y), egui::pos2(line_x1, line_y)],
                                        Stroke::new(2.0, ind_col),
                                    );
                                    ui.painter().circle_filled(egui::pos2(line_x0, line_y), 3.0, ind_col);
                                    ui.painter().circle_filled(egui::pos2(line_x1, line_y), 3.0, ind_col);
                                }
                                if !pointer_down {
                                    if insert_idx != from_idx && insert_idx != from_idx + 1 {
                                        let moved = m.actions.remove(from_idx);
                                        let target_idx = if insert_idx > from_idx {
                                            insert_idx - 1
                                        } else {
                                            insert_idx
                                        };
                                        m.actions.insert(target_idx, moved);
                                        self.selected_action_idx = Some(target_idx);
                                    }
                                    self.dragging_action_idx = None;
                                }
                            } else {
                                self.dragging_action_idx = None;
                            }
                        }

                        if let Some(i) = duplicate_idx {
                            if i < m.actions.len() {
                                let cloned = m.actions[i].clone();
                                m.actions.insert(i + 1, cloned);
                                self.selected_action_idx = Some(i + 1);
                            }
                        }
                        if let Some(i) = move_up_idx {
                            if i > 0 && i < m.actions.len() {
                                m.actions.swap(i, i - 1);
                                self.action_reorder_anim = Some((i - 1, i, std::time::Instant::now()));
                                ui.ctx().request_repaint();
                                if self.selected_action_idx == Some(i) {
                                    self.selected_action_idx = Some(i - 1);
                                } else if self.selected_action_idx == Some(i - 1) {
                                    self.selected_action_idx = Some(i);
                                }
                            }
                        }
                        if let Some(i) = move_down_idx {
                            if i + 1 < m.actions.len() {
                                m.actions.swap(i, i + 1);
                                self.action_reorder_anim = Some((i, i + 1, std::time::Instant::now()));
                                ui.ctx().request_repaint();
                                if self.selected_action_idx == Some(i) {
                                    self.selected_action_idx = Some(i + 1);
                                } else if self.selected_action_idx == Some(i + 1) {
                                    self.selected_action_idx = Some(i);
                                }
                            }
                        }
                        if let Some(i) = remove_idx {
                            self.action_idx_to_remove = Some(i);
                            self.show_remove_action_modal = true;
                        }
                    }
                });
        });

        ui.add_space(10.0);

        if let Some(act_idx) = self.selected_action_idx {
            if act_idx < m.actions.len() {
                self.render_action_editor(ui, macro_idx, act_idx, theme);
            }
        }
    }


}
