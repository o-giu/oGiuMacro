use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Rect, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub fn lerp_color(c1: Color32, c2: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (c1.r() as f32 + (c2.r() as f32 - c1.r() as f32) * t).round() as u8;
    let g = (c1.g() as f32 + (c2.g() as f32 - c1.g() as f32) * t).round() as u8;
    let b = (c1.b() as f32 + (c2.b() as f32 - c1.b() as f32) * t).round() as u8;
    let a = (c1.a() as f32 + (c2.a() as f32 - c1.a() as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(r, g, b, a)
}

fn draw_ripple(ui: &egui::Ui, resp: &egui::Response, clip_rect: Rect, color: Color32) {
    let ripple_id = resp.id.with("ogiu_ripple");
    let now = ui.input(|i| i.time);
    if resp.clicked() {
        let origin = resp.interact_pointer_pos().unwrap_or(clip_rect.center());
        ui.data_mut(|d| d.insert_temp(ripple_id, (origin, now)));
    }
    if let Some((origin, started)) = ui.data_mut(|d| d.get_temp::<(egui::Pos2, f64)>(ripple_id)) {
        let elapsed = (now - started) as f32;
        let duration = 0.52;
        if elapsed < duration {
            let t = (elapsed / duration).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t) * (1.0 - t);
            let max_r = clip_rect.width().max(clip_rect.height()) * 0.95;
            let radius = max_r * ease;
            let alpha = (1.0 - t) * (1.0 - t) * 0.28;
            ui.painter()
                .with_clip_rect(clip_rect)
                .circle_filled(origin, radius, color.gamma_multiply(alpha));
            ui.ctx().request_repaint();
        } else {
            ui.data_mut(|d| d.remove::<(egui::Pos2, f64)>(ripple_id));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionIconType {
    Duplicate,
    Up,
    Down,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub kind: ToastKind,
    pub message: String,
    pub created_at: f64,
    pub duration: f64,
}

#[derive(Debug, Default)]
pub struct ToastManager {
    items: VecDeque<ToastItem>,
}

impl ToastManager {
    pub fn has_active(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn push(&mut self, ctx: &egui::Context, kind: ToastKind, message: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        if self.items.len() >= 3 {
            self.items.pop_front();
        }
        self.items.push_back(ToastItem {
            kind,
            message: message.into(),
            created_at: now,
            duration: 2.6,
        });
        ctx.request_repaint();
    }

    pub fn show(&mut self, ctx: &egui::Context, theme: ThemeMode) {
        let now = ctx.input(|i| i.time);
        self.items.retain(|t| now - t.created_at < t.duration);
        if self.items.is_empty() {
            return;
        }
        ctx.request_repaint();

        let screen = ctx
            .input(|i| i.raw.screen_rect)
            .unwrap_or(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1080.0, 790.0)));

        let anchor_pos = egui::pos2(screen.right() - 20.0, screen.bottom() - 20.0);
        egui::Area::new(egui::Id::unique("ogiu_toast_area"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(anchor_pos)
            .interactable(false)
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 8.0);
                    for item in self.items.iter().rev() {
                        let elapsed = (now - item.created_at) as f32;
                        let duration_f = item.duration as f32;
                        let remaining = (duration_f - elapsed).max(0.0);
                        let enter_t = (elapsed / 0.22).clamp(0.0, 1.0);
                        let slide_x = (1.0 - enter_t) * (1.0 - enter_t) * 20.0;
                        let alpha = if elapsed < 0.16 {
                            elapsed / 0.16
                        } else if remaining < 0.26 {
                            remaining / 0.26
                        } else {
                            1.0
                        }
                        .clamp(0.0, 1.0);

                        let (accent_col, glyph) = match item.kind {
                            ToastKind::Success => (theme.run_green(), "✓"),
                            ToastKind::Info => (theme.text_primary(), "•"),
                            ToastKind::Warning => (theme.stop_red(), "!"),
                            ToastKind::Error => (theme.stop_red(), "✕"),
                        };

                        let bg = theme.bg_elevated().gamma_multiply(alpha);
                        let stroke = theme.border_strong().gamma_multiply(alpha);
                        let text_col = theme.text_primary().gamma_multiply(alpha);

                        let resp = ui.horizontal(|ui| {
                            ui.add_space(slide_x.max(0.0));
                            Frame::new()
                                .fill(bg)
                                .corner_radius(CornerRadius::same(12))
                                .stroke(Stroke::new(1.0, stroke))
                                .inner_margin(Margin::symmetric(13, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let (ico_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                                        let p = ui.painter();
                                        let badge_bg = if item.kind == ToastKind::Info {
                                            theme.bg_selected()
                                        } else {
                                            accent_col.gamma_multiply(0.16)
                                        };
                                        p.circle_filled(ico_r.center(), 10.0, badge_bg.gamma_multiply(alpha));
                                        p.text(
                                            ico_r.center(),
                                            egui::Align2::CENTER_CENTER,
                                            glyph,
                                            egui::FontId::proportional(11.0),
                                            accent_col.gamma_multiply(alpha),
                                        );
                                        ui.label(
                                            egui::RichText::new(&item.message)
                                                .size(12.0)
                                                .color(text_col),
                                        );
                                    });
                                })
                                .response
                        });

                        let r = resp.inner.rect;
                        let frac = (remaining / duration_f).clamp(0.0, 1.0);
                        let bar_rect = Rect::from_min_max(
                            egui::pos2(r.min.x + 6.0, r.max.y - 2.0),
                            egui::pos2(r.min.x + 6.0 + (r.width() - 12.0) * frac, r.max.y),
                        );
                        if bar_rect.width() > 1.0 {
                            let drain_col = if item.kind == ToastKind::Info {
                                theme.text_muted()
                            } else {
                                accent_col
                            };
                            ui.painter().rect_filled(
                                bar_rect,
                                CornerRadius::same(1),
                                drain_col.gamma_multiply(alpha),
                            );
                        }
                    }
                });
            });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn is_dark(&self) -> bool {
        matches!(self, ThemeMode::Dark)
    }

    pub fn toggle(&mut self) {
        *self = match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
    }

    pub fn bg_window(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(8, 8, 10)
        } else {
            Color32::from_rgb(239, 239, 243)
        }
    }

    pub fn bg_card(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(18, 18, 21)
        } else {
            Color32::WHITE
        }
    }

    pub fn bg_inner_card(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(27, 27, 32)
        } else {
            Color32::from_rgb(242, 242, 246)
        }
    }

    pub fn bg_elevated(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(36, 36, 42)
        } else {
            Color32::from_rgb(230, 230, 236)
        }
    }

    pub fn bg_hover(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(34, 34, 39)
        } else {
            Color32::from_rgb(234, 234, 239)
        }
    }

    pub fn bg_selected(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(41, 41, 47)
        } else {
            Color32::from_rgb(227, 227, 234)
        }
    }

    pub fn border_card(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(42, 42, 48)
        } else {
            Color32::from_rgb(219, 219, 226)
        }
    }

    pub fn border_inner_card(&self) -> Color32 {
        self.border_card()
    }

    pub fn border_strong(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(66, 66, 73)
        } else {
            Color32::from_rgb(194, 194, 202)
        }
    }

    pub fn primary_bg(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(244, 244, 245)
        } else {
            Color32::from_rgb(17, 17, 19)
        }
    }

    pub fn primary_hover_bg(&self) -> Color32 {
        if self.is_dark() {
            Color32::WHITE
        } else {
            Color32::from_rgb(39, 39, 42)
        }
    }

    pub fn primary_fg(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(9, 9, 11)
        } else {
            Color32::WHITE
        }
    }

    pub fn text_primary(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(250, 250, 250)
        } else {
            Color32::from_rgb(17, 17, 19)
        }
    }

    pub fn text_secondary(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(180, 180, 189)
        } else {
            Color32::from_rgb(82, 82, 91)
        }
    }

    pub fn text_muted(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(128, 128, 140)
        } else {
            Color32::from_rgb(134, 134, 145)
        }
    }

    pub fn seg_bg(&self) -> Color32 {
        self.bg_inner_card()
    }

    pub fn seg_active_bg(&self) -> Color32 {
        if self.is_dark() {
            self.bg_elevated()
        } else {
            Color32::WHITE
        }
    }

    pub fn seg_active_fg(&self) -> Color32 {
        if self.is_dark() {
            Color32::WHITE
        } else {
            Color32::from_rgb(9, 9, 11)
        }
    }

    pub fn input_bg(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(10, 10, 12)
        } else {
            Color32::WHITE
        }
    }

    pub fn input_border(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(46, 46, 53)
        } else {
            Color32::from_rgb(208, 208, 216)
        }
    }

    pub fn run_green(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(34, 197, 94)
        } else {
            Color32::from_rgb(22, 163, 74)
        }
    }

    pub fn run_green_hover(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(74, 222, 128)
        } else {
            Color32::from_rgb(34, 197, 94)
        }
    }

    pub fn run_fg(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(4, 21, 9)
        } else {
            Color32::WHITE
        }
    }

    pub fn stop_red(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(239, 68, 68)
        } else {
            Color32::from_rgb(220, 38, 38)
        }
    }

    pub fn danger_text(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(248, 113, 113)
        } else {
            Color32::from_rgb(220, 38, 38)
        }
    }

    pub fn stream_accent(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgb(125, 211, 252)
        } else {
            Color32::from_rgb(2, 132, 199)
        }
    }

    pub fn section_heading(&self, ui: &mut egui::Ui, text: &str) {
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .size(10.5)
                .strong()
                .color(self.text_muted()),
        );
    }

    pub fn card_frame(&self) -> Frame {
        Frame::new()
            .fill(self.bg_card())
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.0, self.border_card()))
            .inner_margin(Margin::symmetric(16, 14))
    }

    pub fn inner_card_frame(&self) -> Frame {
        Frame::new()
            .fill(self.bg_inner_card())
            .corner_radius(CornerRadius::same(11))
            .stroke(Stroke::new(1.0, self.border_card()))
            .inner_margin(Margin::symmetric(14, 12))
    }

    pub fn show_inner_card<R>(&self, ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
        self.inner_card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
    }

    pub fn modal_backdrop(&self, ctx: &egui::Context, id_salt: &str) {
        let screen = ctx
            .input(|i| i.raw.screen_rect)
            .unwrap_or(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1080.0, 790.0)));
        let col = if self.is_dark() {
            Color32::from_rgba_premultiplied(0, 0, 0, 140)
        } else {
            Color32::from_rgba_premultiplied(30, 30, 35, 65)
        };
        egui::Area::new(egui::Id::NULL.with(id_salt))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::ZERO, col);
            });
    }

    pub fn top_bar_pill_container(&self) -> Frame {
        Frame::new()
            .fill(self.seg_bg())
            .corner_radius(CornerRadius::same(16))
            .stroke(Stroke::new(1.0, self.border_card()))
            .inner_margin(Margin::symmetric(3, 3))
    }

    pub fn animated_tab_bar<T: Copy + PartialEq>(
        &self,
        ui: &mut egui::Ui,
        id_salt: &str,
        options: &[(&str, T)],
        active: &mut T,
    ) -> bool {
        let count = options.len();
        if count == 0 {
            return false;
        }

        let target_idx = options.iter().position(|(_, val)| val == active).unwrap_or(0);
        let anim_id = ui.make_persistent_id(id_salt);
        let current_pos = ui.ctx().animate_value_with_time(anim_id, target_idx as f32, 0.24);

        let mut changed = false;

        self.top_bar_pill_container().show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);

            let min_btn_w = 70.0;
            let btn_h = 25.0;

            let mut tab_rects = Vec::with_capacity(count);
            let mut responses = Vec::with_capacity(count);

            for (title, val) in options.iter() {
                let text_w = ui.painter().layout_no_wrap(
                    title.to_string(),
                    egui::FontId::proportional(12.0),
                    Color32::WHITE,
                ).size().x;
                let desired_w = (text_w + 26.0).max(min_btn_w);

                let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, btn_h), egui::Sense::click());
                if resp.clicked() && *val != *active {
                    *active = *val;
                    changed = true;
                    ui.ctx().request_repaint();
                }
                tab_rects.push(rect);
                responses.push(resp);
            }

            let base_idx = (current_pos.floor() as usize).min(count - 1);
            let next_idx = (base_idx + 1).min(count - 1);
            let t = (current_pos - base_idx as f32).clamp(0.0, 1.0);

            let r_base = tab_rects[base_idx];
            let r_next = tab_rects[next_idx];

            let min_x = r_base.min.x + (r_next.min.x - r_base.min.x) * t;
            let max_x = r_base.max.x + (r_next.max.x - r_base.max.x) * t;
            let min_y = r_base.min.y + (r_next.min.y - r_base.min.y) * t;
            let max_y = r_base.max.y + (r_next.max.y - r_base.max.y) * t;

            let mut pill_rect = Rect::from_min_max(egui::pos2(min_x, min_y), egui::pos2(max_x, max_y));

            let velocity = target_idx as f32 - current_pos;
            let stretch = velocity.abs() * 11.0;
            if velocity > 0.01 {
                pill_rect.max.x += stretch;
            } else if velocity < -0.01 {
                pill_rect.min.x -= stretch;
            }

            let painter = ui.painter();
            painter.rect_filled(pill_rect, CornerRadius::same(13), self.seg_active_bg());
            painter.rect_stroke(
                pill_rect,
                CornerRadius::same(13),
                Stroke::new(1.0, self.border_strong()),
                egui::StrokeKind::Inside,
            );

            for (i, (title, _)) in options.iter().enumerate() {
                let rect = tab_rects[i];
                let resp = &responses[i];

                let proximity = (1.0 - (current_pos - i as f32).abs()).clamp(0.0, 1.0);
                let hover_factor = ui.ctx().animate_bool_with_time(
                    resp.id.with("tab_hover"),
                    resp.hovered() && proximity < 0.5,
                    0.12,
                );

                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                let base_color = lerp_color(self.text_secondary(), self.text_primary(), hover_factor);
                let text_color = lerp_color(base_color, self.seg_active_fg(), proximity);
                let press_y = if resp.is_pointer_button_down_on() { 0.8 } else { 0.0 };

                painter.text(
                    egui::pos2(rect.center().x, rect.center().y + press_y),
                    egui::Align2::CENTER_CENTER,
                    *title,
                    egui::FontId::proportional(12.0),
                    text_color,
                );
            }
        });

        changed
    }

    pub fn animated_subtab_bar<T: Copy + PartialEq>(
        &self,
        ui: &mut egui::Ui,
        id_salt: &str,
        options: &[(&str, T)],
        active: &mut T,
    ) -> bool {
        let count = options.len();
        if count == 0 {
            return false;
        }

        let target_idx = options.iter().position(|(_, val)| val == active).unwrap_or(0);
        let anim_id = ui.make_persistent_id(id_salt);
        let current_pos = ui.ctx().animate_value_with_time(anim_id, target_idx as f32, 0.24);

        let mut changed = false;

        Frame::new()
            .fill(self.seg_bg())
            .corner_radius(CornerRadius::same(9))
            .stroke(Stroke::new(1.0, self.border_card()))
            .inner_margin(Margin::symmetric(3, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);

                    let min_btn_w = 82.0;
                    let btn_h = 25.0;

                    let mut tab_rects = Vec::with_capacity(count);
                    let mut responses = Vec::with_capacity(count);

                    for (title, val) in options.iter() {
                        let text_w = ui.painter().layout_no_wrap(
                            title.to_string(),
                            egui::FontId::proportional(12.0),
                            Color32::WHITE,
                        ).size().x;
                        let desired_w = (text_w + 26.0).max(min_btn_w);

                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, btn_h), egui::Sense::click());
                        if resp.clicked() && *val != *active {
                            *active = *val;
                            changed = true;
                            ui.ctx().request_repaint();
                        }
                        tab_rects.push(rect);
                        responses.push(resp);
                    }

                    let base_idx = (current_pos.floor() as usize).min(count - 1);
                    let next_idx = (base_idx + 1).min(count - 1);
                    let t = (current_pos - base_idx as f32).clamp(0.0, 1.0);

                    let r_base = tab_rects[base_idx];
                    let r_next = tab_rects[next_idx];

                    let min_x = r_base.min.x + (r_next.min.x - r_base.min.x) * t;
                    let max_x = r_base.max.x + (r_next.max.x - r_base.max.x) * t;
                    let min_y = r_base.min.y + (r_next.min.y - r_base.min.y) * t;
                    let max_y = r_base.max.y + (r_next.max.y - r_base.max.y) * t;

                    let mut pill_rect = Rect::from_min_max(egui::pos2(min_x, min_y), egui::pos2(max_x, max_y));

                    let velocity = target_idx as f32 - current_pos;
                    let stretch = velocity.abs() * 11.0;
                    if velocity > 0.01 {
                        pill_rect.max.x += stretch;
                    } else if velocity < -0.01 {
                        pill_rect.min.x -= stretch;
                    }

                    let painter = ui.painter();
                    painter.rect_filled(pill_rect, CornerRadius::same(6), self.seg_active_bg());
                    painter.rect_stroke(
                        pill_rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0, self.border_strong()),
                        egui::StrokeKind::Inside,
                    );

                    for (i, (title, _)) in options.iter().enumerate() {
                        let rect = tab_rects[i];
                        let resp = &responses[i];

                        let proximity = (1.0 - (current_pos - i as f32).abs()).clamp(0.0, 1.0);
                        let hover_factor = ui.ctx().animate_bool_with_time(
                            resp.id.with("subtab_hover"),
                            resp.hovered() && proximity < 0.5,
                            0.12,
                        );

                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }

                        let base_color = lerp_color(self.text_secondary(), self.text_primary(), hover_factor);
                        let text_color = lerp_color(base_color, self.seg_active_fg(), proximity);
                        let press_y = if resp.is_pointer_button_down_on() { 0.8 } else { 0.0 };

                        painter.text(
                            egui::pos2(rect.center().x, rect.center().y + press_y),
                            egui::Align2::CENTER_CENTER,
                            *title,
                            egui::FontId::proportional(12.0),
                            text_color,
                        );
                    }
                });
            });

        changed
    }

    pub fn primary_button_animated(&self, ui: &mut egui::Ui, text: &str, min_size: Vec2) -> egui::Response {
        self.primary_button_enabled(ui, text, min_size, true)
    }

    pub fn primary_button_enabled(&self, ui: &mut egui::Ui, text: &str, min_size: Vec2, enabled: bool) -> egui::Response {
        let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(min_size, sense);
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("pri_btn_hover"), enabled && resp.hovered(), 0.14);
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let draw_rect = if enabled && resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let bg = if enabled {
            lerp_color(self.primary_bg(), self.primary_hover_bg(), hover_t)
        } else {
            self.primary_bg().gamma_multiply(0.35)
        };
        let fg = if enabled {
            self.primary_fg()
        } else {
            self.primary_fg().gamma_multiply(0.65)
        };

        let painter = ui.painter();
        if enabled && hover_t > 0.01 {
            painter.rect_filled(
                draw_rect.expand(2.2 * hover_t),
                CornerRadius::same(11),
                self.primary_bg().gamma_multiply(0.18 * hover_t),
            );
        }
        painter.rect_filled(draw_rect, CornerRadius::same(9), bg);

        if enabled {
            draw_ripple(ui, &resp, draw_rect, self.primary_fg());
        }

        painter.text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(12.5),
            fg,
        );

        resp
    }

    pub fn new_button_animated(&self, ui: &mut egui::Ui, min_size: Vec2) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(min_size, egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("new_btn_hover"), resp.hovered(), 0.16);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let bg = lerp_color(self.primary_bg(), self.primary_hover_bg(), hover_t);
        let painter = ui.painter();
        if hover_t > 0.01 {
            painter.rect_filled(
                draw_rect.expand(2.2 * hover_t),
                CornerRadius::same(12),
                self.primary_bg().gamma_multiply(0.18 * hover_t),
            );
        }
        painter.rect_filled(draw_rect, CornerRadius::same(10), bg);
        draw_ripple(ui, &resp, draw_rect, self.primary_fg());

        let fg = self.primary_fg();
        let icon_center = egui::pos2(draw_rect.center().x - 18.0, draw_rect.center().y);
        let angle = hover_t * std::f32::consts::FRAC_PI_2;
        let arm = 4.6 * (1.0 + 0.12 * hover_t);
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let stroke = Stroke::new(2.0, fg);
        painter.line_segment(
            [
                egui::pos2(icon_center.x - arm * cos_a, icon_center.y - arm * sin_a),
                egui::pos2(icon_center.x + arm * cos_a, icon_center.y + arm * sin_a),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(icon_center.x + arm * sin_a, icon_center.y - arm * cos_a),
                egui::pos2(icon_center.x - arm * sin_a, icon_center.y + arm * cos_a),
            ],
            stroke,
        );

        painter.text(
            egui::pos2(draw_rect.center().x - 7.0, draw_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "New",
            egui::FontId::proportional(12.5),
            fg,
        );

        resp
    }

    pub fn import_button_animated(&self, ui: &mut egui::Ui, min_size: Vec2) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(min_size, egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("imp_btn_hover"), resp.hovered(), 0.15);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let bg = lerp_color(Color32::TRANSPARENT, self.bg_hover(), hover_t);
        let stroke_color = lerp_color(self.input_border(), self.border_strong(), hover_t);
        let fg = lerp_color(self.text_secondary(), self.text_primary(), hover_t);

        let painter = ui.painter();
        if bg.a() > 0 {
            painter.rect_filled(draw_rect, CornerRadius::same(10), bg);
        }
        painter.rect_stroke(draw_rect, CornerRadius::same(10), Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);
        draw_ripple(ui, &resp, draw_rect, self.text_primary());

        let cx = draw_rect.center().x - 21.0;
        let cy = draw_rect.center().y;
        let s = Stroke::new(1.5, fg);
        let lift = -2.2 * hover_t;
        painter.line_segment([egui::pos2(cx, cy + 1.5 + lift), egui::pos2(cx, cy - 4.5 + lift)], s);
        painter.line_segment([egui::pos2(cx - 3.2, cy - 1.5 + lift), egui::pos2(cx, cy - 4.8 + lift)], s);
        painter.line_segment([egui::pos2(cx + 3.2, cy - 1.5 + lift), egui::pos2(cx, cy - 4.8 + lift)], s);
        painter.line_segment([egui::pos2(cx - 5.0, cy + 2.5), egui::pos2(cx - 5.0, cy + 4.8)], s);
        painter.line_segment([egui::pos2(cx - 5.0, cy + 4.8), egui::pos2(cx + 5.0, cy + 4.8)], s);
        painter.line_segment([egui::pos2(cx + 5.0, cy + 2.5), egui::pos2(cx + 5.0, cy + 4.8)], s);

        painter.text(
            egui::pos2(draw_rect.center().x - 10.0, cy),
            egui::Align2::LEFT_CENTER,
            "Import",
            egui::FontId::proportional(12.5),
            fg,
        );

        resp
    }

    pub fn secondary_button_animated(&self, ui: &mut egui::Ui, text: &str, min_size: Vec2) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(min_size, egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("sec_btn_hover"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let bg = lerp_color(Color32::TRANSPARENT, self.bg_hover(), hover_t);
        let stroke_color = lerp_color(self.input_border(), self.border_strong(), hover_t);

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let painter = ui.painter();
        if bg.a() > 0 {
            painter.rect_filled(draw_rect, CornerRadius::same(9), bg);
        }
        painter.rect_stroke(draw_rect, CornerRadius::same(9), Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);
        draw_ripple(ui, &resp, draw_rect, self.text_primary());

        let text_color = lerp_color(self.text_secondary(), self.text_primary(), hover_t);
        painter.text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(12.0),
            text_color,
        );

        resp
    }

    pub fn hotkey_button_animated(&self, ui: &mut egui::Ui, label: &str, is_current: bool, min_size: Vec2) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(min_size, egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hk_btn_hover"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(1.0)
        } else {
            rect.translate(Vec2::new(0.0, -2.0 * hover_t))
        };

        let painter = ui.painter();
        if is_current {
            let bg = lerp_color(self.primary_bg(), self.primary_hover_bg(), hover_t);
            painter.rect_filled(draw_rect, CornerRadius::same(7), bg);
            draw_ripple(ui, &resp, draw_rect, self.primary_fg());
            painter.text(
                draw_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::monospace(12.0),
                self.primary_fg(),
            );
        } else {
            let bg = lerp_color(Color32::TRANSPARENT, self.bg_hover(), hover_t);
            let border = lerp_color(self.border_card(), self.border_strong(), hover_t);
            let fg = lerp_color(self.text_secondary(), self.text_primary(), hover_t);
            if bg.a() > 0 {
                painter.rect_filled(draw_rect, CornerRadius::same(7), bg);
            }
            painter.rect_stroke(draw_rect, CornerRadius::same(7), Stroke::new(1.0, border), egui::StrokeKind::Inside);
            draw_ripple(ui, &resp, draw_rect, self.text_primary());
            painter.text(
                draw_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::monospace(12.0),
                fg,
            );
        }

        resp
    }

    pub fn danger_button_animated(&self, ui: &mut egui::Ui, text: &str, min_size: Vec2) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(min_size, egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("danger_btn_hover"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let bg_normal = self.stop_red();
        let bg_hover = Color32::from_rgb(248, 113, 113);
        let bg = lerp_color(bg_normal, bg_hover, hover_t);

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let painter = ui.painter();
        if hover_t > 0.01 {
            let glow = bg_normal.gamma_multiply(0.28 * hover_t);
            painter.rect_filled(draw_rect.expand(1.8 * hover_t), CornerRadius::same(10), glow);
        }

        painter.rect_filled(draw_rect, CornerRadius::same(9), bg);
        draw_ripple(ui, &resp, draw_rect, Color32::WHITE);

        painter.text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(12.5),
            Color32::WHITE,
        );

        resp
    }

    pub fn action_panel_frame(&self) -> Frame {
        self.inner_card_frame()
    }

    pub fn show_action_panel<R>(&self, ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
        self.action_panel_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
    }

    pub fn full_width_slider<'a>(
        &self,
        ui: &mut egui::Ui,
        slider: egui::Slider<'a>,
    ) -> egui::Response {
        let width = ui.available_width().max(60.0);
        ui.add_sized([width, 20.0], slider)
    }

    pub fn action_add_button(&self, ui: &mut egui::Ui, text: &str) -> egui::Response {
        let font_id = egui::FontId::proportional(11.5);
        let text_w = ui.painter().layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE).size().x;
        let desired_w = (text_w + 22.0).max(70.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 27.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("act_add_anim"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let bg = lerp_color(Color32::TRANSPARENT, self.bg_hover(), hover_t);
        let stroke_color = lerp_color(self.input_border(), self.border_strong(), hover_t);

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.8)
        } else {
            rect.translate(Vec2::new(0.0, -1.0 * hover_t))
        };

        let painter = ui.painter();
        if bg.a() > 0 {
            painter.rect_filled(draw_rect, CornerRadius::same(7), bg);
        }
        painter.rect_stroke(draw_rect, CornerRadius::same(7), Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);
        draw_ripple(ui, &resp, draw_rect, self.text_primary());

        let text_color = lerp_color(self.text_secondary(), self.text_primary(), hover_t);
        painter.text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font_id,
            text_color,
        );

        resp
    }

    #[allow(dead_code)]
    pub fn action_pill(&self, ui: &mut egui::Ui, text: &str, is_selected: bool) -> egui::Response {
        let font_id = egui::FontId::proportional(12.0);
        let desired_w = ui.available_width().max(160.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 33.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("act_pill_anim"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let (bg, text_color, border_color) = if is_selected {
            (self.bg_selected(), self.text_primary(), self.border_strong())
        } else {
            (
                lerp_color(Color32::TRANSPARENT, self.bg_hover(), hover_t),
                lerp_color(self.text_secondary(), self.text_primary(), hover_t),
                lerp_color(self.border_card(), self.border_strong(), hover_t),
            )
        };

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.6)
        } else {
            rect
        };

        let painter = ui.painter();
        if bg.a() > 0 {
            painter.rect_filled(draw_rect, CornerRadius::same(9), bg);
        }
        painter.rect_stroke(draw_rect, CornerRadius::same(9), Stroke::new(1.0, border_color), egui::StrokeKind::Inside);

        painter.text(
            egui::pos2(draw_rect.min.x + 12.0, draw_rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            font_id,
            text_color,
        );

        resp
    }

    pub fn action_micro_button_at(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        id_salt: &str,
        icon_type: ActionIconType,
        enabled: bool,
    ) -> egui::Response {
        let resp = ui.interact(rect, ui.scope_id().with(id_salt), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered() && enabled, 0.12);

        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let painter = ui.painter();
        let (base_bg, hover_bg, border_col, icon_color) = match icon_type {
            ActionIconType::Duplicate | ActionIconType::Up | ActionIconType::Down => {
                let hover = self.bg_selected();
                let b_col = lerp_color(self.input_border(), self.border_strong(), hover_t);
                let icon_col = if !enabled {
                    self.text_muted().gamma_multiply(0.32)
                } else {
                    lerp_color(self.text_secondary(), self.text_primary(), hover_t)
                };
                (Color32::TRANSPARENT, hover, b_col, icon_col)
            }
            ActionIconType::Remove => {
                let hover = self.stop_red().gamma_multiply(0.16);
                let b_col = lerp_color(self.input_border(), self.stop_red().gamma_multiply(0.45), hover_t);
                let icon_col = if !enabled {
                    self.text_muted().gamma_multiply(0.32)
                } else {
                    lerp_color(self.text_secondary(), self.stop_red(), hover_t)
                };
                (Color32::TRANSPARENT, hover, b_col, icon_col)
            }
        };

        let bg = lerp_color(base_bg, hover_bg, hover_t);
        let draw_rect = if resp.is_pointer_button_down_on() && enabled {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.0 * hover_t))
        };
        let center = draw_rect.center();

        if bg.a() > 0 {
            painter.rect_filled(draw_rect, CornerRadius::same(7), bg);
        }
        painter.rect_stroke(
            draw_rect,
            CornerRadius::same(7),
            Stroke::new(1.0, if enabled { border_col } else { self.input_border().gamma_multiply(0.45) }),
            egui::StrokeKind::Inside,
        );

        match icon_type {
            ActionIconType::Duplicate => {
                let s = Stroke::new(1.3, icon_color);
                let back = Rect::from_min_max(
                    egui::pos2(center.x - 4.2, center.y - 4.2),
                    egui::pos2(center.x + 1.8, center.y + 1.8),
                );
                let front = Rect::from_min_max(
                    egui::pos2(center.x - 1.5, center.y - 1.5),
                    egui::pos2(center.x + 4.5, center.y + 4.5),
                );
                painter.rect_stroke(back, CornerRadius::same(1), s, egui::StrokeKind::Inside);
                painter.rect_filled(front, CornerRadius::same(1), if bg.a() > 0 { bg } else { self.bg_inner_card() });
                painter.rect_stroke(front, CornerRadius::same(1), s, egui::StrokeKind::Inside);
            }
            ActionIconType::Up => {
                let s = Stroke::new(1.7, icon_color);
                painter.line_segment([egui::pos2(center.x - 3.8, center.y + 1.8), egui::pos2(center.x, center.y - 2.0)], s);
                painter.line_segment([egui::pos2(center.x, center.y - 2.0), egui::pos2(center.x + 3.8, center.y + 1.8)], s);
            }
            ActionIconType::Down => {
                let s = Stroke::new(1.7, icon_color);
                painter.line_segment([egui::pos2(center.x - 3.8, center.y - 1.8), egui::pos2(center.x, center.y + 2.0)], s);
                painter.line_segment([egui::pos2(center.x, center.y + 2.0), egui::pos2(center.x + 3.8, center.y - 1.8)], s);
            }
            ActionIconType::Remove => {
                let r = 3.2;
                painter.line_segment(
                    [egui::pos2(center.x - r, center.y - r), egui::pos2(center.x + r, center.y + r)],
                    Stroke::new(1.5, icon_color),
                );
                painter.line_segment(
                    [egui::pos2(center.x + r, center.y - r), egui::pos2(center.x - r, center.y + r)],
                    Stroke::new(1.5, icon_color),
                );
            }
        }

        resp
    }

    #[allow(dead_code)]
    pub fn action_micro_button(
        &self,
        ui: &mut egui::Ui,
        id_salt: &str,
        icon_type: ActionIconType,
        enabled: bool,
    ) -> egui::Response {
        let size = Vec2::splat(24.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let _ = resp;
        self.action_micro_button_at(ui, rect, id_salt, icon_type, enabled)
    }

    pub fn run_stop_button_labeled_enabled(
        &self,
        ui: &mut egui::Ui,
        is_running: bool,
        start_label: &str,
        stop_label: &str,
        enabled: bool,
    ) -> egui::Response {
        let label = if is_running { stop_label } else { start_label };
        let desired_w = if label.len() > 5 { 132.0 } else { 112.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 36.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("run_stop_hover"), enabled && resp.hovered(), 0.14);
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let base_bg = if is_running { self.stop_red() } else { self.run_green() };
        let bright_bg = if is_running {
            Color32::from_rgb(248, 113, 113)
        } else {
            self.run_green_hover()
        };
        let bg = if enabled {
            lerp_color(base_bg, bright_bg, hover_t)
        } else {
            base_bg.gamma_multiply(0.35)
        };
        let fg = if !enabled {
            if is_running { Color32::WHITE.gamma_multiply(0.6) } else { self.run_fg().gamma_multiply(0.6) }
        } else if is_running {
            Color32::WHITE
        } else {
            self.run_fg()
        };

        let draw_rect = if enabled && resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };

        let painter = ui.painter();
        if is_running {
            let time = ui.input(|i| i.time);
            let pulse = ((time * std::f64::consts::PI * 2.0).sin() * 0.5 + 0.5) as f32;
            ui.ctx().request_repaint();
            painter.rect_stroke(
                draw_rect.expand(1.0 + pulse * 4.5),
                CornerRadius::same(20),
                Stroke::new(1.5, base_bg.gamma_multiply(0.5 * (1.0 - pulse * 0.7))),
                egui::StrokeKind::Outside,
            );
        } else if enabled && hover_t > 0.01 {
            painter.rect_filled(
                draw_rect.expand(2.2 * hover_t),
                CornerRadius::same(19),
                base_bg.gamma_multiply(0.28 * hover_t),
            );
        }

        painter.rect_filled(draw_rect, CornerRadius::same(18), bg);
        if enabled {
            draw_ripple(ui, &resp, draw_rect, Color32::WHITE);
        }

        let badge_center = egui::pos2(draw_rect.min.x + 18.0, draw_rect.center().y);
        let badge_r = 12.0 * (1.0 + 0.08 * hover_t);
        let badge_bg = if is_running {
            Color32::WHITE.gamma_multiply(0.20)
        } else {
            lerp_color(
                Color32::BLACK.gamma_multiply(0.20),
                Color32::BLACK.gamma_multiply(0.27),
                hover_t,
            )
        };
        painter.circle_filled(badge_center, badge_r, badge_bg);

        if is_running {
            let sq_size = 8.0 * (1.0 + 0.1 * hover_t);
            let sq_rect = Rect::from_center_size(badge_center, Vec2::splat(sq_size));
            painter.rect_filled(sq_rect, CornerRadius::same(2), fg);
        } else {
            let nudge = 1.2 * hover_t;
            let p1 = egui::pos2(badge_center.x - 3.0 + nudge, badge_center.y - 4.5);
            let p2 = egui::pos2(badge_center.x - 3.0 + nudge, badge_center.y + 4.5);
            let p3 = egui::pos2(badge_center.x + 4.5 + nudge, badge_center.y);
            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
        }

        painter.text(
            egui::pos2(draw_rect.min.x + 39.0, draw_rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.5),
            fg,
        );

        resp
    }

    pub fn record_button_enabled(&self, ui: &mut egui::Ui, is_recording: bool, enabled: bool) -> egui::Response {
        let desired_w = if is_recording { 126.0 } else { 116.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 36.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("rec_btn_hover"), enabled && resp.hovered(), 0.14);
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let red = self.stop_red();
        let draw_rect = if enabled && resp.is_pointer_button_down_on() {
            rect.shrink(0.9)
        } else {
            rect.translate(Vec2::new(0.0, -1.2 * hover_t))
        };
        let painter = ui.painter();

        if is_recording {
            let time = ui.input(|i| i.time);
            let pulse = ((time * std::f64::consts::PI * 2.2).sin() * 0.5 + 0.5) as f32;
            ui.ctx().request_repaint();
            painter.rect_stroke(
                draw_rect.expand(1.0 + pulse * 4.5),
                CornerRadius::same(20),
                Stroke::new(1.5, red.gamma_multiply(0.5 * (1.0 - pulse * 0.7))),
                egui::StrokeKind::Outside,
            );
            painter.rect_filled(draw_rect, CornerRadius::same(18), red);
            draw_ripple(ui, &resp, draw_rect, Color32::WHITE);

            let badge_center = egui::pos2(draw_rect.min.x + 18.0, draw_rect.center().y);
            painter.circle_filled(badge_center, 12.0, Color32::WHITE.gamma_multiply(0.20));
            let blink = (0.45 + 0.55 * pulse).clamp(0.45, 1.0);
            let sq_rect = Rect::from_center_size(badge_center, Vec2::splat(8.0));
            painter.rect_filled(sq_rect, CornerRadius::same(2), Color32::WHITE.gamma_multiply(blink));

            painter.text(
                egui::pos2(draw_rect.min.x + 39.0, draw_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "STOP REC",
                egui::FontId::proportional(11.5),
                Color32::WHITE,
            );
        } else {
            let alpha_mult = if enabled { 1.0 } else { 0.35 };
            let bg = lerp_color(Color32::TRANSPARENT, red.gamma_multiply(0.16), hover_t);
            let border = lerp_color(red.gamma_multiply(0.40 * alpha_mult), red, hover_t);
            if bg.a() > 0 {
                painter.rect_filled(draw_rect, CornerRadius::same(18), bg);
            }
            painter.rect_stroke(draw_rect, CornerRadius::same(18), Stroke::new(1.0, border), egui::StrokeKind::Inside);
            if enabled {
                draw_ripple(ui, &resp, draw_rect, red);
            }

            let badge_center = egui::pos2(draw_rect.min.x + 18.0, draw_rect.center().y);
            let badge_r = 12.0 * (1.0 + 0.08 * hover_t);
            let badge_bg = lerp_color(red.gamma_multiply(0.16 * alpha_mult), red, hover_t);
            let dot_col = lerp_color(red.gamma_multiply(alpha_mult), Color32::WHITE, hover_t);
            painter.circle_filled(badge_center, badge_r, badge_bg);
            painter.circle_filled(badge_center, 4.2, dot_col);

            painter.text(
                egui::pos2(draw_rect.min.x + 39.0, draw_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "RECORD",
                egui::FontId::proportional(11.5),
                red.gamma_multiply(alpha_mult),
            );
        }

        resp
    }

    pub fn stream_button(&self, ui: &mut egui::Ui, is_streaming: bool, needs_attention: bool) -> egui::Response {
        let label = if is_streaming { "Stream Active" } else { "Start Stream" };
        let desired_w = if is_streaming { 136.0 } else { 126.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 29.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("stream_btn_hover"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let mut draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.8)
        } else {
            rect.translate(Vec2::new(0.0, -1.0 * hover_t))
        };
        let painter = ui.painter();

        if is_streaming {
            let bg = lerp_color(self.run_green(), self.stop_red(), hover_t);
            let fg = lerp_color(self.run_fg(), Color32::WHITE, hover_t);
            painter.rect_filled(draw_rect, CornerRadius::same(15), bg);
            draw_ripple(ui, &resp, draw_rect, Color32::WHITE);

            let dot_c = egui::pos2(draw_rect.min.x + 16.0, draw_rect.center().y);
            if resp.hovered() {
                painter.rect_filled(Rect::from_center_size(dot_c, Vec2::splat(7.5)), CornerRadius::same(1), fg);
            } else {
                let time = ui.input(|i| i.time);
                let pulse = ((time * std::f64::consts::PI * 2.0).sin() * 0.5 + 0.5) as f32;
                ui.ctx().request_repaint();
                painter.circle_filled(dot_c, 4.0 + pulse * 2.5, fg.gamma_multiply(0.32));
                painter.circle_filled(dot_c, 3.5, fg);
            }

            let display_text = if resp.hovered() { "Stop Stream" } else { label };
            painter.text(
                egui::pos2(draw_rect.min.x + 28.0, draw_rect.center().y),
                egui::Align2::LEFT_CENTER,
                display_text,
                egui::FontId::proportional(11.5),
                fg,
            );
        } else if needs_attention {
            let red = self.stop_red();
            let time = ui.input(|i| i.time);
            let pulse = ((time * std::f64::consts::PI * 2.2).sin() * 0.5 + 0.5) as f32;
            let shake_x = (time * 14.0).sin() as f32 * 1.8;
            draw_rect = draw_rect.translate(Vec2::new(shake_x, 0.0));
            ui.ctx().request_repaint();
            let bg = if self.is_dark() { red.gamma_multiply(0.22) } else { red };
            let fg = if self.is_dark() { Color32::from_rgb(252, 165, 165) } else { Color32::WHITE };
            painter.rect_stroke(
                draw_rect.expand(pulse * 4.5),
                CornerRadius::same(16),
                Stroke::new(1.5, red.gamma_multiply(0.45 * (1.0 - pulse))),
                egui::StrokeKind::Outside,
            );
            painter.rect_filled(draw_rect, CornerRadius::same(15), bg);
            painter.rect_stroke(draw_rect, CornerRadius::same(15), Stroke::new(1.0, red), egui::StrokeKind::Inside);
            draw_ripple(ui, &resp, draw_rect, Color32::WHITE);

            let ic = egui::pos2(draw_rect.min.x + 16.0, draw_rect.center().y);
            painter.circle_filled(ic, 2.2, fg);
            painter.circle_stroke(ic, 5.2, Stroke::new(1.3, fg.gamma_multiply(0.85)));

            painter.text(
                egui::pos2(draw_rect.min.x + 28.0, draw_rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.5),
                fg,
            );
        } else {
            let (idle_bg, hover_bg, idle_border, idle_fg, hover_fg) = if self.is_dark() {
                (
                    Color32::from_rgb(17, 53, 72),
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(38, 134, 178),
                    Color32::from_rgb(125, 211, 252),
                    Color32::from_rgb(4, 21, 33),
                )
            } else {
                (
                    Color32::from_rgb(2, 132, 199),
                    Color32::from_rgb(3, 105, 161),
                    Color32::from_rgb(3, 105, 161),
                    Color32::WHITE,
                    Color32::WHITE,
                )
            };

            let bg = lerp_color(idle_bg, hover_bg, hover_t);
            let border = lerp_color(idle_border, hover_bg, hover_t);
            let fg = lerp_color(idle_fg, hover_fg, hover_t);

            if hover_t > 0.01 {
                painter.rect_filled(
                    draw_rect.expand(1.8 * hover_t),
                    CornerRadius::same(16),
                    Color32::from_rgb(14, 165, 233).gamma_multiply(0.32 * hover_t),
                );
            }
            painter.rect_filled(draw_rect, CornerRadius::same(15), bg);
            painter.rect_stroke(draw_rect, CornerRadius::same(15), Stroke::new(1.0, border), egui::StrokeKind::Inside);
            draw_ripple(ui, &resp, draw_rect, fg);

            let ic = egui::pos2(draw_rect.min.x + 16.0, draw_rect.center().y);
            painter.circle_filled(ic, 2.0, fg);
            painter.circle_stroke(ic, 5.2, Stroke::new(1.3, fg.gamma_multiply(0.8)));

            painter.text(
                egui::pos2(draw_rect.min.x + 28.0, draw_rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.5),
                fg,
            );
        }

        resp
    }

    pub fn emergency_stop_hint(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Emergency Stop: Press")
                    .size(11.0)
                    .color(self.text_muted()),
            );

            Frame::new()
                .fill(self.bg_elevated())
                .corner_radius(CornerRadius::same(5))
                .stroke(Stroke::new(1.0, self.border_strong()))
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("ESC")
                            .size(10.5)
                            .monospace()
                            .color(self.text_primary()),
                    );
                });

            ui.label(
                egui::RichText::new("3x rapidly")
                    .size(11.0)
                    .color(self.text_muted()),
            );
        });
    }

    pub fn transport_divider_with_sweep(&self, ui: &mut egui::Ui, is_running: bool, is_recording: bool) {
        let avail_w = ui.available_width().max(40.0);
        let (line_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 2.0), egui::Sense::hover());
        let p = ui.painter();
        p.line_segment(
            [egui::pos2(line_rect.min.x, line_rect.center().y), egui::pos2(line_rect.max.x, line_rect.center().y)],
            Stroke::new(1.0, self.border_card()),
        );

        if is_running || is_recording {
            let color = if is_recording { self.stop_red() } else { self.run_green() };
            let time = ui.input(|i| i.time);
            ui.ctx().request_repaint();

            let period = if is_recording { 1.1 } else { 1.3 };
            let t = ((time % period) / period) as f32;
            let sweep_w = (line_rect.width() * 0.42).max(50.0);
            let x_start = line_rect.min.x + (line_rect.width() + sweep_w) * t - sweep_w;
            let bar_rect = Rect::from_min_max(
                egui::pos2(x_start.max(line_rect.min.x), line_rect.min.y),
                egui::pos2((x_start + sweep_w).min(line_rect.max.x), line_rect.max.y),
            );
            if bar_rect.width() > 2.0 {
                p.rect_filled(bar_rect, CornerRadius::same(1), color);
            }
        }
    }

    pub fn status_info(&self, ui: &mut egui::Ui, status_text: &str, is_active: bool) {
        let is_recording = is_active && status_text == "RECORDING";
        let base_color = if is_active {
            if is_recording {
                self.stop_red()
            } else {
                self.run_green()
            }
        } else {
            self.text_secondary()
        };

        let pill_bg = if is_active {
            base_color.gamma_multiply(0.14)
        } else {
            self.bg_inner_card()
        };
        let pill_border = if is_active {
            base_color.gamma_multiply(0.35)
        } else {
            self.border_card()
        };

        Frame::new()
            .fill(pill_bg)
            .corner_radius(CornerRadius::same(99))
            .stroke(Stroke::new(1.0, pill_border))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;

                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    let center = dot_rect.center();
                    let painter = ui.painter();

                    if is_active {
                        let time = ui.input(|i| i.time);
                        let pulse_t = ((time * std::f64::consts::PI * 1.8).sin() * 0.5 + 0.5) as f32;
                        ui.ctx().request_repaint();

                        let halo_radius = 3.5 + pulse_t * 3.0;
                        let halo_alpha = (0.35 - pulse_t * 0.25).max(0.0);
                        painter.circle_filled(center, halo_radius, base_color.gamma_multiply(halo_alpha));
                        painter.circle_filled(center, 3.0, base_color);
                    } else {
                        painter.circle_filled(center, 3.0, base_color);
                    }

                    ui.label(
                        egui::RichText::new(status_text)
                            .color(base_color)
                            .size(11.0)
                            .strong(),
                    );

                    if is_recording {
                        let time = ui.input(|i| i.time);
                        let (eq_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 11.0), egui::Sense::hover());
                        let p = ui.painter();
                        for b in 0..4 {
                            let phase = time * 8.5 + (b as f64) * 1.1;
                            let h = 3.0 + ((phase.sin() * 0.5 + 0.5) as f32) * 8.0;
                            let bx = eq_rect.min.x + (b as f32) * 3.8;
                            let bar = Rect::from_min_max(
                                egui::pos2(bx, eq_rect.max.y - h),
                                egui::pos2(bx + 2.0, eq_rect.max.y),
                            );
                            p.rect_filled(bar, CornerRadius::same(1), self.stop_red());
                        }
                    }
                });
            });
    }

    pub fn tag_button(&self, ui: &mut egui::Ui, tag: &str) -> egui::Response {
        let font_id = egui::FontId::monospace(10.5);
        let text_w = ui.painter().layout_no_wrap(tag.to_string(), font_id.clone(), Color32::WHITE).size().x;
        let desired_w = (text_w + 16.0).max(38.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 24.0), egui::Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("tag_hover"), resp.hovered(), 0.14);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let bg = lerp_color(self.bg_elevated(), self.bg_selected(), hover_t);
        let stroke_color = lerp_color(self.input_border(), self.border_strong(), hover_t);

        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(0.7)
        } else {
            rect.translate(Vec2::new(0.0, -1.0 * hover_t))
        };

        let painter = ui.painter();
        painter.rect_filled(draw_rect, CornerRadius::same(6), bg);
        painter.rect_stroke(draw_rect, CornerRadius::same(6), Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);
        draw_ripple(ui, &resp, draw_rect, self.text_primary());

        painter.text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            tag,
            font_id,
            self.text_primary(),
        );

        resp
    }

    pub fn empty_state_centered(&self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        let total_avail = ui.available_height();
        let content_h = 135.0;
        let top_pad = ((total_avail - content_h) * 0.45).max(12.0);

        ui.vertical_centered(|ui| {
            ui.add_space(top_pad);

            let circle_size = 52.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(circle_size), egui::Sense::hover());
            let painter = ui.painter();

            painter.circle_filled(rect.center(), circle_size * 0.5, self.bg_inner_card());
            painter.circle_stroke(
                rect.center(),
                circle_size * 0.5,
                Stroke::new(1.0, self.border_strong()),
            );

            let c = rect.center();
            let p1 = egui::pos2(c.x - 5.5, c.y - 8.5);
            let p2 = egui::pos2(c.x - 5.5, c.y + 8.5);
            let p3 = egui::pos2(c.x + 8.5, c.y);
            painter.add(egui::Shape::convex_polygon(
                vec![p1, p2, p3],
                self.text_primary(),
                Stroke::NONE,
            ));

            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(title)
                    .size(15.0)
                    .strong()
                    .color(self.text_primary()),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(subtitle)
                    .size(12.0)
                    .color(self.text_secondary()),
            );
        });
    }

    pub fn empty_state_left_panel(&self, ui: &mut egui::Ui, text: &str) {
        let total_avail = ui.available_height();
        let content_h = 90.0;
        let top_pad = ((total_avail - content_h) * 0.45).max(12.0);

        ui.vertical_centered(|ui| {
            ui.add_space(top_pad);

            let circle_size = 40.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(circle_size), egui::Sense::hover());
            let painter = ui.painter();

            painter.circle_filled(rect.center(), circle_size * 0.5, self.bg_inner_card());
            painter.circle_stroke(
                rect.center(),
                circle_size * 0.5,
                Stroke::new(1.0, self.border_card()),
            );

            let c = rect.center();
            let doc_rect = egui::Rect::from_center_size(c, Vec2::new(13.0, 17.0));
            painter.rect_stroke(
                doc_rect,
                CornerRadius::same(2),
                Stroke::new(1.3, self.text_muted()),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.5, c.y - 3.0), egui::pos2(c.x + 3.5, c.y - 3.0)],
                Stroke::new(1.1, self.text_muted()),
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.5, c.y + 0.5), egui::pos2(c.x + 3.5, c.y + 0.5)],
                Stroke::new(1.1, self.text_muted()),
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.5, c.y + 4.0), egui::pos2(c.x + 1.5, c.y + 4.0)],
                Stroke::new(1.1, self.text_muted()),
            );

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(text)
                    .size(11.5)
                    .color(self.text_secondary()),
            );
        });
    }

    pub fn custom_dropdown(
        &self,
        ui: &mut egui::Ui,
        id_salt: &str,
        selected_text: &str,
        width: f32,
        options: &[String],
        selected_idx: usize,
        mut on_select: impl FnMut(usize),
    ) {
        let combo_id = ui.make_persistent_id(id_salt);
        let mut is_open = ui.data_mut(|d| d.get_temp::<bool>(combo_id).unwrap_or(false));

        let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), egui::Sense::click());
        if btn_resp.clicked() {
            is_open = !is_open;
            ui.data_mut(|d| d.insert_temp(combo_id, is_open));
        }
        if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let screen_rect = ui.ctx()
            .input(|i| i.raw.screen_rect)
            .unwrap_or(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1080.0, 790.0)));

        let prev_btn_pos = ui.data_mut(|d| d.get_temp::<egui::Pos2>(combo_id.with("last_pos")));
        if is_open {
            if let Some(prev) = prev_btn_pos {
                if prev.distance(btn_rect.min) > 30.0 || !screen_rect.intersects(btn_rect) {
                    is_open = false;
                    ui.data_mut(|d| d.insert_temp(combo_id, false));
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(combo_id.with("last_pos"), btn_rect.min));

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            is_open = false;
            ui.data_mut(|d| d.insert_temp(combo_id, false));
        }

        let item_h = 28.0;
        let padding_v = 10.0;
        let desired_content_h = (options.len() as f32 * item_h) + padding_v;
        let max_dropdown_h = 240.0;
        let ideal_h = desired_content_h.min(max_dropdown_h);

        let space_below = (screen_rect.bottom() - btn_rect.max.y - 12.0).max(0.0);
        let space_above = (btn_rect.min.y - screen_rect.top() - 12.0).max(0.0);

        let open_upwards = space_below < ideal_h && space_above > space_below;

        let (actual_h, popup_y) = if open_upwards {
            let avail = space_above.min(max_dropdown_h).max(60.0);
            let h = ideal_h.min(avail);
            (h, btn_rect.min.y - 4.0 - h)
        } else {
            let avail = space_below.min(max_dropdown_h).max(60.0);
            let h = ideal_h.min(avail);
            (h, btn_rect.max.y + 4.0)
        };

        let mut popup_x = btn_rect.min.x;
        if popup_x + width > screen_rect.right() - 8.0 {
            popup_x = (screen_rect.right() - 8.0 - width).max(screen_rect.left() + 8.0);
        }
        if popup_x < screen_rect.left() + 8.0 {
            popup_x = screen_rect.left() + 8.0;
        }
        let popup_w = width.min(screen_rect.width() - 16.0);

        let popup_rect = Rect::from_min_size(
            egui::pos2(popup_x, popup_y),
            Vec2::new(popup_w, actual_h),
        );

        if is_open && ui.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                if !btn_rect.contains(pos) && !popup_rect.expand(6.0).contains(pos) {
                    is_open = false;
                    ui.data_mut(|d| d.insert_temp(combo_id, false));
                }
            }
        }

        let painter = ui.painter();
        let bg = if is_open { self.bg_inner_card() } else { self.input_bg() };
        let border = if is_open || btn_resp.hovered() { self.border_strong() } else { self.input_border() };
        painter.rect_filled(btn_rect, CornerRadius::same(7), bg);
        painter.rect_stroke(btn_rect, CornerRadius::same(7), Stroke::new(1.0, border), egui::StrokeKind::Inside);

        painter.text(
            egui::pos2(btn_rect.min.x + 10.0, btn_rect.center().y),
            egui::Align2::LEFT_CENTER,
            selected_text,
            egui::FontId::proportional(12.0),
            self.text_primary(),
        );

        let arrow_x = btn_rect.max.x - 14.0;
        let arrow_y = btn_rect.center().y;
        let arrow_stroke = Stroke::new(1.6, if is_open { self.text_primary() } else { self.text_muted() });
        if is_open {
            painter.line_segment([egui::pos2(arrow_x - 3.8, arrow_y + 1.8), egui::pos2(arrow_x, arrow_y - 1.8)], arrow_stroke);
            painter.line_segment([egui::pos2(arrow_x, arrow_y - 1.8), egui::pos2(arrow_x + 3.8, arrow_y + 1.8)], arrow_stroke);
        } else {
            painter.line_segment([egui::pos2(arrow_x - 3.8, arrow_y - 1.8), egui::pos2(arrow_x, arrow_y + 1.8)], arrow_stroke);
            painter.line_segment([egui::pos2(arrow_x, arrow_y + 1.8), egui::pos2(arrow_x + 3.8, arrow_y - 1.8)], arrow_stroke);
        }

        if is_open {
            let area = egui::Area::new(combo_id.with("popup"))
                .order(egui::Order::Foreground)
                .fixed_pos(popup_rect.min);

            area.show(ui.ctx(), |ui| {
                let popup_frame = Frame::new()
                    .fill(self.bg_card())
                    .corner_radius(CornerRadius::same(10))
                    .stroke(Stroke::new(1.0, self.border_strong()))
                    .inner_margin(Margin::symmetric(4, 4));

                popup_frame.show(ui, |ui| {
                    ui.set_width(popup_w - 8.0);
                    egui::ScrollArea::vertical()
                        .max_height(actual_h - 8.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let avail_w = ui.available_width();
                            for (i, opt) in options.iter().enumerate() {
                                let is_sel = i == selected_idx;
                                let (item_rect, item_resp) = ui.allocate_exact_size(Vec2::new(avail_w, item_h), egui::Sense::click());
                                if item_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if item_resp.clicked() {
                                    on_select(i);
                                    ui.data_mut(|d| d.insert_temp(combo_id, false));
                                }

                                let p = ui.painter();
                                if is_sel {
                                    p.rect_filled(item_rect, CornerRadius::same(6), self.bg_selected());
                                    p.text(
                                        egui::pos2(item_rect.min.x + 10.0, item_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        opt,
                                        egui::FontId::proportional(12.0),
                                        self.text_primary(),
                                    );

                                    let chk_x = item_rect.max.x - 16.0;
                                    let chk_y = item_rect.center().y;
                                    let chk_stroke = Stroke::new(1.8, self.text_primary());
                                    p.line_segment([egui::pos2(chk_x - 4.5, chk_y), egui::pos2(chk_x - 1.5, chk_y + 3.0)], chk_stroke);
                                    p.line_segment([egui::pos2(chk_x - 1.5, chk_y + 3.0), egui::pos2(chk_x + 4.5, chk_y - 3.5)], chk_stroke);
                                } else if item_resp.hovered() {
                                    p.rect_filled(item_rect, CornerRadius::same(6), self.bg_hover());
                                    p.text(
                                        egui::pos2(item_rect.min.x + 10.0, item_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        opt,
                                        egui::FontId::proportional(12.0),
                                        self.text_primary(),
                                    );
                                } else {
                                    p.text(
                                        egui::pos2(item_rect.min.x + 10.0, item_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        opt,
                                        egui::FontId::proportional(12.0),
                                        self.text_secondary(),
                                    );
                                }
                            }
                        });
                });
            });
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.panel_fill = self.bg_window();
        visuals.window_fill = self.bg_card();
        visuals.window_stroke = Stroke::new(1.0, self.border_strong());
        visuals.window_corner_radius = CornerRadius::same(16);

        visuals.widgets.noninteractive.bg_fill = self.bg_card();
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border_card());
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_primary());
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

        visuals.widgets.inactive.bg_fill = self.input_bg();
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.input_border());
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_primary());
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

        visuals.widgets.hovered.bg_fill = self.bg_hover();
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.border_strong());
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_primary());
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

        visuals.extreme_bg_color = self.input_bg();

        visuals.widgets.active.bg_fill = self.bg_selected();
        visuals.widgets.active.bg_stroke = Stroke::new(1.2, self.primary_bg());
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.text_primary());
        visuals.widgets.active.corner_radius = CornerRadius::same(7);

        visuals.widgets.open.bg_fill = self.bg_inner_card();
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.border_strong());
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text_primary());
        visuals.widgets.open.corner_radius = CornerRadius::same(7);

        visuals.widgets.noninteractive.expansion = 0.0;
        visuals.widgets.inactive.expansion = 0.0;
        visuals.widgets.hovered.expansion = 0.0;
        visuals.widgets.active.expansion = 0.0;
        visuals.widgets.open.expansion = 0.0;

        visuals.selection.bg_fill = if self.is_dark() {
            Color32::from_rgba_premultiplied(244, 244, 245, 58)
        } else {
            Color32::from_rgba_premultiplied(17, 17, 19, 45)
        };
        visuals.selection.stroke = Stroke::new(1.0, self.text_primary());
        visuals.slider_trailing_fill = true;

        ctx.set_visuals(visuals);

        let egui_theme = if self.is_dark() { egui::Theme::Dark } else { egui::Theme::Light };
        let mut style = (*ctx.style_of(egui_theme)).clone();
        style.animation_time = 0.0;
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.window_margin = Margin::symmetric(20, 18);
        style.spacing.combo_height = 260.0;
        style.spacing.scroll = egui::style::ScrollStyle {
            bar_width: 4.0,
            bar_inner_margin: 4.0,
            bar_outer_margin: 2.0,
            floating: false,
            ..style.spacing.scroll
        };
        ctx.set_style_of(egui_theme, style);
    }
}
