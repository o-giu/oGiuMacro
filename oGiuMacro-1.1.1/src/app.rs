use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use eframe::egui::{self, Color32, CornerRadius, Margin, Vec2};

use crate::core::{
    load_main_macros, load_rec_macros, save_main_macros, save_rec_macros, GlobalHotkeyListener,
    InputRecorder, MacroEngine, RecordedInputEvent,
};
use crate::ui::theme::{ToastKind, ToastManager};
use crate::ui::{AboutTab, MainTab, RecPlayTab, ThemeMode};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
pub enum Tab {
    #[default]
    Main,
    RecPlay,
    About,
}

pub struct MacroApp {
    active_tab: Tab,
    main_tab: MainTab,
    rec_play_tab: RecPlayTab,
    about_tab: AboutTab,
    theme: ThemeMode,
    last_save_instant: Option<Instant>,
    engine: MacroEngine,
    recorder: InputRecorder,
    hotkey_listener: GlobalHotkeyListener,
    event_tx: Sender<RecordedInputEvent>,
    event_rx: Receiver<RecordedInputEvent>,
    hotkey_rx: Receiver<u32>,
    show_startup_diagnosis: bool,
    diagnosis_data: crate::core::SystemDiagnosis,
    skip_diagnosis_checkbox: bool,
    toasts: ToastManager,
    theme_spin_started: Option<Instant>,
    last_saved_snapshot: String,
    has_unsaved_changes: bool,
    last_dirty_check: Instant,
    show_unsaved_exit_modal: bool,
    allow_close_now: bool,
}

impl Default for MacroApp {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (hk_tx, hk_rx) = channel();
        let mut main_tab = MainTab::new();
        let mut rec_play_tab = RecPlayTab::new();

        if let Some((macros, hardware)) = load_main_macros() {
            main_tab.set_data(macros, hardware);
        }

        if let Some(recordings) = load_rec_macros() {
            rec_play_tab.set_recordings(recordings);
        }

        let hotkey_listener = GlobalHotkeyListener::new();
        hotkey_listener.start(hk_tx);

        let skip_diagnosis = crate::core::load_skip_startup_diagnosis();
        let diagnosis_data = crate::core::SystemDiagnosis::collect();
        let initial_snapshot = serde_json::to_string(&(
            main_tab.get_macros(),
            main_tab.get_hardware(),
            rec_play_tab.get_recordings(),
        ))
        .unwrap_or_default();

        Self {
            active_tab: Tab::Main,
            main_tab,
            rec_play_tab,
            about_tab: AboutTab::new(),
            theme: ThemeMode::Dark,
            last_save_instant: None,
            engine: MacroEngine::new(),
            recorder: InputRecorder::new(),
            hotkey_listener,
            event_tx: tx,
            event_rx: rx,
            hotkey_rx: hk_rx,
            show_startup_diagnosis: !skip_diagnosis,
            diagnosis_data,
            skip_diagnosis_checkbox: skip_diagnosis,
            toasts: ToastManager::default(),
            theme_spin_started: None,
            last_saved_snapshot: initial_snapshot,
            has_unsaved_changes: false,
            last_dirty_check: Instant::now(),
            show_unsaved_exit_modal: false,
            allow_close_now: false,
        }
    }
}

impl MacroApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();

        let candidates = [
            ("Symbola", "/usr/share/fonts/gdouros-symbola/Symbola.ttf"),
            ("NotoEmoji", "/usr/share/fonts/google-noto-emoji-fonts/NotoEmoji-Regular.ttf"),
            ("DejaVuSans", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf"),
        ];

        for (name, path) in &candidates {
            if let Ok(data) = std::fs::read(path) {
                fonts.font_data.insert(
                    name.to_string(),
                    std::sync::Arc::new(egui::FontData::from_owned(data)),
                );
                if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    prop.push(name.to_string());
                }
                if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    mono.push(name.to_string());
                }
            }
        }

        cc.egui_ctx.set_fonts(fonts);

        let app = Self::default();
        let wake_ctx = cc.egui_ctx.clone();
        let wake_cb: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || {
            wake_ctx.request_repaint();
        });
        app.engine.set_wake_callback(std::sync::Arc::clone(&wake_cb));
        app.recorder.set_wake_callback(std::sync::Arc::clone(&wake_cb));
        app.hotkey_listener.set_wake_callback(wake_cb);
        app
    }

    fn state_snapshot(&self) -> String {
        serde_json::to_string(&(
            self.main_tab.get_macros(),
            self.main_tab.get_hardware(),
            self.rec_play_tab.get_recordings(),
        ))
        .unwrap_or_default()
    }

    fn save_all_settings(&mut self) {
        self.main_tab.sync_current_quick_tags();
        let _ = save_main_macros(self.main_tab.get_macros(), self.main_tab.get_hardware());
        let _ = save_rec_macros(self.rec_play_tab.get_recordings());
        self.last_saved_snapshot = self.state_snapshot();
        self.has_unsaved_changes = false;
        self.last_save_instant = Some(Instant::now());
    }

    fn stop_all_activity(&mut self) {
        self.engine.stop();
        self.recorder.stop();
        crate::core::stop_screen_capture_worker();
    }

    fn handle_global_hotkey(&mut self, fkey: u32, ctx: &egui::Context) {
        if fkey == 999 {
            let was_running = self.engine.is_active() || self.recorder.is_active();
            self.stop_all_activity();
            if was_running {
                self.toasts.push(ctx, ToastKind::Warning, "Emergency stop triggered (ESC 3x)");
            }
            return;
        }

        match self.active_tab {
            Tab::Main => {
                if let Some(m) = self.main_tab.get_active_macro() {
                    if fkey == m.start_hotkey && !self.engine.is_active() {
                        self.main_tab.toggle_run_current(&self.engine);
                    } else if fkey == m.stop_hotkey && self.engine.is_active() {
                        self.engine.stop();
                    } else if fkey == m.pick_window_hotkey {
                        self.main_tab.pick_current_window();
                    }
                }
            }
            Tab::RecPlay => {
                if let Some(r) = self.rec_play_tab.get_active_rec() {
                    if fkey == r.start_rec_hotkey && !self.recorder.is_active() {
                        self.rec_play_tab.toggle_record(&self.recorder, &self.event_tx);
                    } else if fkey == r.stop_rec_hotkey && self.recorder.is_active() {
                        self.recorder.stop();
                    } else if fkey == r.start_play_hotkey && !self.engine.is_active() {
                        self.rec_play_tab.toggle_play(&self.engine);
                    } else if fkey == r.stop_play_hotkey && self.engine.is_active() {
                        self.engine.stop();
                    }
                }
            }
            Tab::About => {}
        }
    }
}

impl Drop for MacroApp {
    fn drop(&mut self) {
        self.stop_all_activity();
        self.hotkey_listener.stop();
    }
}

impl eframe::App for MacroApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.theme.apply(ui.ctx());

        while let Ok(event) = self.event_rx.try_recv() {
            self.rec_play_tab.add_recorded_event(event);
        }

        while let Ok(fkey) = self.hotkey_rx.try_recv() {
            self.handle_global_hotkey(fkey, ui.ctx());
        }

        if let Some(err) = self.engine.take_last_error() {
            self.toasts.push(ui.ctx(), ToastKind::Error, err);
        }
        if let Some(err) = self.recorder.take_last_error() {
            self.toasts.push(ui.ctx(), ToastKind::Error, err);
        }

        if self.last_dirty_check.elapsed().as_millis() >= 400 {
            self.has_unsaved_changes = self.state_snapshot() != self.last_saved_snapshot;
            self.last_dirty_check = Instant::now();
        }

        if ui.ctx().input(|i| i.viewport().close_requested()) && !self.allow_close_now {
            self.has_unsaved_changes = self.state_snapshot() != self.last_saved_snapshot;
            if self.has_unsaved_changes {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_unsaved_exit_modal = true;
            }
        }

        let is_busy = self.engine.is_active()
            || self.recorder.is_active()
            || self.main_tab.is_animating()
            || self.rec_play_tab.is_animating()
            || self.toasts.has_active()
            || self.theme_spin_started.is_some()
            || self.last_save_instant.map(|i| i.elapsed().as_secs_f32() < 2.2).unwrap_or(false);
        let repaint_ms = if is_busy { 50 } else { 400 };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(repaint_ms));

        let previous_tab = self.active_tab;

        egui::Frame::new()
            .fill(self.theme.bg_window())
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());

                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let (brand_rect, _) = ui.allocate_exact_size(Vec2::new(92.0, 31.0), egui::Sense::hover());
                        let bp = ui.painter();
                        bp.circle_filled(
                            egui::pos2(brand_rect.min.x + 5.0, brand_rect.center().y),
                            4.0,
                            self.theme.text_primary(),
                        );
                        bp.text(
                            egui::pos2(brand_rect.min.x + 16.0, brand_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "oGiuMacro",
                            egui::FontId::proportional(13.0),
                            self.theme.text_primary(),
                        );

                        ui.add_space(10.0);

                        self.theme.animated_tab_bar(
                            ui,
                            "main_nav_tabs",
                            &[
                                ("Main", Tab::Main),
                                ("Rec/Play", Tab::RecPlay),
                                ("About", Tab::About),
                            ],
                            &mut self.active_tab,
                        );

                        if previous_tab != self.active_tab {
                            let was_active = self.engine.is_active() || self.recorder.is_active();
                            self.stop_all_activity();
                            if was_active {
                                self.toasts.push(ui.ctx(), ToastKind::Info, "Stopped active execution on tab change");
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_hover = if self.theme.is_dark() {
                            "Switch to Light Mode"
                        } else {
                            "Switch to Dark Mode"
                        };

                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::click());
                        let theme_hover_t = ui.ctx().animate_bool_with_time(resp.id.with("theme_hover"), resp.hovered(), 0.14);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.theme.toggle();
                            self.theme_spin_started = Some(Instant::now());
                            let msg = if self.theme.is_dark() { "Switched to Dark Mode" } else { "Switched to Light Mode" };
                            self.toasts.push(ui.ctx(), ToastKind::Info, msg);
                        }
                        let resp = resp.on_hover_text(theme_hover);

                        let spin_t = self.theme_spin_started.and_then(|st| {
                            let el = st.elapsed().as_secs_f32();
                            if el < 0.34 {
                                ui.ctx().request_repaint();
                                Some((el / 0.34).clamp(0.0, 1.0))
                            } else {
                                None
                            }
                        });
                        if spin_t.is_none() {
                            self.theme_spin_started = None;
                        }

                        let draw_rect = if resp.is_pointer_button_down_on() {
                            rect.shrink(0.9)
                        } else {
                            rect.translate(Vec2::new(0.0, -1.0 * theme_hover_t))
                        };

                        let bg_color = crate::ui::theme::lerp_color(Color32::TRANSPARENT, self.theme.bg_hover(), theme_hover_t);
                        let border_color = crate::ui::theme::lerp_color(self.theme.border_card(), self.theme.border_strong(), theme_hover_t);

                        let painter = ui.painter();
                        if bg_color.a() > 0 {
                            painter.rect_filled(draw_rect, CornerRadius::same(9), bg_color);
                        }
                        painter.rect_stroke(draw_rect, CornerRadius::same(9), egui::Stroke::new(1.0, border_color), egui::StrokeKind::Inside);

                        let center = draw_rect.center();
                        let icon_color = crate::ui::theme::lerp_color(self.theme.text_secondary(), self.theme.text_primary(), theme_hover_t);
                        let spin_rot = spin_t.map(|t| t * std::f32::consts::PI).unwrap_or(0.0);
                        let spin_scale = spin_t.map(|t| 1.0 + 0.14 * (t * std::f32::consts::PI).sin()).unwrap_or(1.0);
                        let icon_scale = (1.0 + 0.10 * theme_hover_t) * spin_scale;

                        if self.theme.is_dark() {
                            let sun_r = 4.0 * icon_scale;
                            painter.circle_stroke(center, sun_r, egui::Stroke::new(1.5, icon_color));
                            let ray_len = 2.0 * icon_scale;
                            let ray_dist = 6.3 * icon_scale;
                            for i in 0..8 {
                                let angle = (i as f32) * std::f32::consts::PI / 4.0 + spin_rot;
                                let dir = Vec2::new(angle.cos(), angle.sin());
                                let p_start = center + dir * ray_dist;
                                let p_end = center + dir * (ray_dist + ray_len);
                                painter.line_segment([p_start, p_end], egui::Stroke::new(1.4, icon_color));
                            }
                        } else {
                            let moon_r = 5.8 * icon_scale;
                            painter.circle_filled(center, moon_r, icon_color);
                            let cut_bg = if theme_hover_t > 0.1 {
                                crate::ui::theme::lerp_color(self.theme.bg_window(), self.theme.bg_hover(), theme_hover_t)
                            } else {
                                self.theme.bg_window()
                            };
                            let offset_angle = -0.7 + spin_rot;
                            let cut_center = center + Vec2::new(offset_angle.cos(), offset_angle.sin()) * (3.6 * icon_scale);
                            painter.circle_filled(cut_center, moon_r * 0.85, cut_bg);
                        }

                        ui.add_space(4.0);

                        let (folder_rect, folder_resp) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::click());
                        let folder_hover_t = ui.ctx().animate_bool_with_time(folder_resp.id.with("folder_hover"), folder_resp.hovered(), 0.14);
                        if folder_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if folder_resp.clicked() {
                            crate::core::open_config_folder();
                            self.toasts.push(ui.ctx(), ToastKind::Info, "Opened ~/.config/oGiuMacro/");
                        }
                        let folder_resp = folder_resp.on_hover_text("Open Config & Save Folder (~/.config/oGiuMacro/)");

                        let folder_draw = if folder_resp.is_pointer_button_down_on() {
                            folder_rect.shrink(0.9)
                        } else {
                            folder_rect.translate(Vec2::new(0.0, -1.0 * folder_hover_t))
                        };

                        let folder_bg = crate::ui::theme::lerp_color(Color32::TRANSPARENT, self.theme.bg_hover(), folder_hover_t);
                        let folder_border = crate::ui::theme::lerp_color(self.theme.border_card(), self.theme.border_strong(), folder_hover_t);

                        let painter = ui.painter();
                        if folder_bg.a() > 0 {
                            painter.rect_filled(folder_draw, CornerRadius::same(9), folder_bg);
                        }
                        painter.rect_stroke(folder_draw, CornerRadius::same(9), egui::Stroke::new(1.0, folder_border), egui::StrokeKind::Inside);

                        let fc = folder_draw.center();
                        let f_color = crate::ui::theme::lerp_color(self.theme.text_secondary(), self.theme.text_primary(), folder_hover_t);
                        let f_sc = 1.0 + 0.08 * folder_hover_t;
                        let f_w = 6.8 * f_sc;
                        let f_h = 4.8 * f_sc;
                        let tab_w = 3.2 * f_sc;
                        let tab_h = 1.6 * f_sc;

                        painter.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(fc.x - f_w, fc.y - f_h - tab_h + 1.0),
                                egui::pos2(fc.x - f_w + tab_w, fc.y - f_h + 1.0),
                            ),
                            CornerRadius::same(1),
                            f_color,
                        );
                        painter.rect_stroke(
                            egui::Rect::from_min_max(
                                egui::pos2(fc.x - f_w, fc.y - f_h + 1.0),
                                egui::pos2(fc.x + f_w, fc.y + f_h + 1.0),
                            ),
                            CornerRadius::same(2),
                            egui::Stroke::new(1.4, f_color),
                            egui::epaint::StrokeKind::Inside,
                        );

                        ui.add_space(4.0);

                        let save_elapsed = self.last_save_instant.map(|i| i.elapsed().as_secs_f32());
                        let recently_saved = save_elapsed.map(|e| e < 2.0).unwrap_or(false);
                        if save_elapsed.map(|e| e < 0.6).unwrap_or(false) {
                            ui.ctx().request_repaint();
                        }

                        let save_w = ui.ctx().animate_value_with_time(
                            ui.scope_id().with("save_btn_w"),
                            if recently_saved { 76.0 } else { 30.0 },
                            0.18,
                        );
                        let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(save_w, 30.0), egui::Sense::click());
                        let hover_t = ui.ctx().animate_bool_with_time(btn_resp.id.with("save_btn_hover"), btn_resp.hovered(), 0.14);

                        if btn_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }

                        let save_tooltip = if recently_saved {
                            "All Settings Saved!"
                        } else if self.has_unsaved_changes {
                            "Save All Settings (unsaved changes)"
                        } else {
                            "Save All Settings"
                        };
                        let btn_resp = btn_resp.on_hover_text(save_tooltip);

                        let btn_draw = if btn_resp.is_pointer_button_down_on() {
                            btn_rect.shrink(0.9)
                        } else {
                            btn_rect.translate(Vec2::new(0.0, -1.0 * hover_t))
                        };

                        let bg_col = if recently_saved {
                            self.theme.run_green().gamma_multiply(0.16)
                        } else {
                            crate::ui::theme::lerp_color(Color32::TRANSPARENT, self.theme.bg_hover(), hover_t)
                        };
                        let border_col = if recently_saved {
                            self.theme.run_green().gamma_multiply(0.45)
                        } else {
                            crate::ui::theme::lerp_color(self.theme.border_card(), self.theme.border_strong(), hover_t)
                        };

                        let painter = ui.painter();
                        if let Some(el) = save_elapsed {
                            if el < 0.50 {
                                let pt = (el / 0.50).clamp(0.0, 1.0);
                                painter.rect_stroke(
                                    btn_draw.expand(pt * 7.5),
                                    CornerRadius::same(11),
                                    egui::Stroke::new(1.5, self.theme.run_green().gamma_multiply(0.45 * (1.0 - pt))),
                                    egui::StrokeKind::Outside,
                                );
                            }
                        }
                        if bg_col.a() > 0 {
                            painter.rect_filled(btn_draw, CornerRadius::same(9), bg_col);
                        }
                        painter.rect_stroke(
                            btn_draw,
                            CornerRadius::same(9),
                            egui::Stroke::new(1.0, border_col),
                            egui::epaint::StrokeKind::Inside,
                        );

                        if recently_saved {
                            let draw_prog = save_elapsed.map(|e| (e / 0.26).clamp(0.0, 1.0)).unwrap_or(1.0);
                            let chk_x = btn_draw.min.x + 15.0;
                            let chk_y = btn_draw.center().y;
                            let chk_stroke = egui::Stroke::new(1.8, self.theme.run_green());
                            let p0 = egui::pos2(chk_x - 4.0, chk_y);
                            let p1 = egui::pos2(chk_x - 1.0, chk_y + 3.2);
                            let p2 = egui::pos2(chk_x + 4.5, chk_y - 3.2);
                            let t1 = (draw_prog * 2.0).clamp(0.0, 1.0);
                            painter.line_segment([p0, p0 + (p1 - p0) * t1], chk_stroke);
                            if draw_prog > 0.5 {
                                let t2 = ((draw_prog - 0.5) * 2.0).clamp(0.0, 1.0);
                                painter.line_segment([p1, p1 + (p2 - p1) * t2], chk_stroke);
                            }
                            if save_w > 54.0 {
                                painter.text(
                                    egui::pos2(btn_draw.min.x + 25.0, btn_draw.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "Saved",
                                    egui::FontId::proportional(12.0),
                                    self.theme.run_green(),
                                );
                            }
                        } else {
                            let sc = btn_draw.center();
                            let save_icon_color = crate::ui::theme::lerp_color(self.theme.text_secondary(), self.theme.text_primary(), hover_t);
                            let d_sc = 1.0 + 0.08 * hover_t;
                            let d_w = 6.0 * d_sc;
                            let d_h = 6.0 * d_sc;
                            let disk_rect = egui::Rect::from_min_max(
                                egui::pos2(sc.x - d_w, sc.y - d_h),
                                egui::pos2(sc.x + d_w, sc.y + d_h),
                            );
                            painter.rect_stroke(disk_rect, CornerRadius::same(2), egui::Stroke::new(1.4, save_icon_color), egui::epaint::StrokeKind::Inside);
                            let top_rect = egui::Rect::from_min_max(
                                egui::pos2(sc.x - 3.0 * d_sc, sc.y - d_h),
                                egui::pos2(sc.x + 2.0 * d_sc, sc.y - 2.0 * d_sc),
                            );
                            painter.rect_filled(top_rect, CornerRadius::same(1), save_icon_color);
                            let bottom_rect = egui::Rect::from_min_max(
                                egui::pos2(sc.x - 3.0 * d_sc, sc.y + 1.0 * d_sc),
                                egui::pos2(sc.x + 3.0 * d_sc, sc.y + d_h - 1.5 * d_sc),
                            );
                            painter.rect_stroke(bottom_rect, CornerRadius::same(1), egui::Stroke::new(1.0, save_icon_color), egui::epaint::StrokeKind::Inside);
                            if self.has_unsaved_changes {
                                painter.circle_filled(
                                    egui::pos2(btn_draw.max.x - 5.5, btn_draw.min.y + 5.5),
                                    2.6,
                                    Color32::from_rgb(245, 158, 11),
                                );
                            }
                        }

                        if btn_resp.clicked() {
                            self.save_all_settings();
                            self.toasts.push(ui.ctx(), ToastKind::Success, "All settings persisted to ~/.config/oGiuMacro/");
                        }

                        ui.add_space(4.0);

                        let (h_rect, h_resp) = ui.allocate_exact_size(Vec2::new(76.0, 30.0), egui::Sense::click());
                        let h_hover = ui.ctx().animate_bool_with_time(h_resp.id.with("health_hover"), h_resp.hovered(), 0.14);
                        if h_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let h_resp = h_resp.on_hover_text("System Health & Environment Diagnosis");
                        let h_draw = if h_resp.is_pointer_button_down_on() {
                            h_rect.shrink(0.9)
                        } else {
                            h_rect.translate(Vec2::new(0.0, -1.0 * h_hover))
                        };
                        let h_bg = crate::ui::theme::lerp_color(Color32::TRANSPARENT, self.theme.bg_hover(), h_hover);
                        let h_border = crate::ui::theme::lerp_color(self.theme.border_card(), self.theme.border_strong(), h_hover);
                        let h_col = crate::ui::theme::lerp_color(self.theme.text_secondary(), self.theme.text_primary(), h_hover);
                        let hp = ui.painter();
                        if h_bg.a() > 0 {
                            hp.rect_filled(h_draw, CornerRadius::same(9), h_bg);
                        }
                        hp.rect_stroke(h_draw, CornerRadius::same(9), egui::Stroke::new(1.0, h_border), egui::StrokeKind::Inside);
                        let ox = h_draw.min.x + 10.0;
                        let cy = h_draw.center().y;
                        let h_sc = 1.0 + 0.08 * h_hover;
                        let pulse_pts = vec![
                            egui::pos2(ox, cy),
                            egui::pos2(ox + 2.5, cy),
                            egui::pos2(ox + 4.5, cy - 4.5 * h_sc),
                            egui::pos2(ox + 7.5, cy + 4.5 * h_sc),
                            egui::pos2(ox + 9.5, cy),
                            egui::pos2(ox + 12.0, cy),
                        ];
                        hp.add(egui::Shape::line(pulse_pts, egui::Stroke::new(1.4, h_col)));
                        hp.text(
                            egui::pos2(ox + 18.0, cy),
                            egui::Align2::LEFT_CENTER,
                            "Health",
                            egui::FontId::proportional(12.0),
                            h_col,
                        );
                        if h_resp.clicked() {
                            self.diagnosis_data = crate::core::SystemDiagnosis::collect();
                            self.show_startup_diagnosis = true;
                        }
                    });
                });

                ui.add_space(8.0);

                let content_avail = ui.available_size();
                ui.allocate_ui_with_layout(
                    content_avail,
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        match self.active_tab {
                            Tab::Main => self.main_tab.render(ui, &self.engine, &self.theme),
                            Tab::RecPlay => self.rec_play_tab.render(ui, &self.engine, &self.recorder, &self.event_tx, &self.theme),
                            Tab::About => {
                                if self.about_tab.render(ui, &self.theme) {
                                    match crate::core::delete_config_folder() {
                                        Ok(()) => {
                                            self.main_tab = MainTab::new();
                                            self.rec_play_tab = RecPlayTab::new();
                                            self.last_save_instant = None;
                                            self.last_saved_snapshot = self.state_snapshot();
                                            self.has_unsaved_changes = false;
                                            self.about_tab.set_reset_result(
                                                "All application data and configuration have been reset to factory defaults.".to_string(),
                                                true,
                                            );
                                            self.toasts.push(ui.ctx(), ToastKind::Warning, "Factory reset completed");
                                        }
                                        Err(e) => {
                                            self.about_tab.set_reset_result(e, false);
                                            self.toasts.push(ui.ctx(), ToastKind::Error, "Factory reset failed");
                                        }
                                    }
                                }
                            }
                        }
                    },
                );

                if self.show_startup_diagnosis {
                    self.render_startup_diagnosis_modal(ui.ctx());
                }

                if self.show_unsaved_exit_modal {
                    self.render_unsaved_exit_modal(ui.ctx());
                }

                self.toasts.show(ui.ctx(), self.theme);
            });
    }
}

impl MacroApp {
    fn render_unsaved_exit_modal(&mut self, ctx: &egui::Context) {
        self.theme.modal_backdrop(ctx, "unsaved_exit_backdrop");
        let theme = self.theme;
        egui::Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .min_width(390.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("You have unsaved changes in your macros or recordings.")
                        .size(13.5)
                        .color(theme.text_primary()),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Would you like to save before exiting?")
                        .size(12.5)
                        .color(theme.text_secondary()),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if theme.primary_button_animated(ui, "Save & Exit", Vec2::new(112.0, 32.0)).clicked() {
                        self.save_all_settings();
                        self.show_unsaved_exit_modal = false;
                        self.allow_close_now = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if theme.danger_button_animated(ui, "Discard & Exit", Vec2::new(124.0, 32.0)).clicked() {
                        self.show_unsaved_exit_modal = false;
                        self.allow_close_now = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if theme.secondary_button_animated(ui, "Cancel", Vec2::new(92.0, 32.0)).clicked() {
                        self.show_unsaved_exit_modal = false;
                    }
                });
            });
    }
    fn render_startup_diagnosis_modal(&mut self, ctx: &egui::Context) {
        let mut close_modal = false;
        let theme = &self.theme;
        theme.modal_backdrop(ctx, "diagnosis_backdrop");

        egui::Window::new("System Health & Environment")
            .collapsible(false)
            .resizable(false)
            .fixed_size([520.0, 440.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Detected System:")
                            .size(12.5)
                            .strong()
                            .color(theme.text_muted()),
                    );
                    ui.label(
                        egui::RichText::new(self.diagnosis_data.distro.display_name())
                            .size(13.0)
                            .strong()
                            .color(theme.text_primary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("• Session: {}", self.diagnosis_data.session_type))
                            .size(12.0)
                            .color(theme.text_secondary()),
                    );
                });

                ui.add_space(8.0);

                theme.show_inner_card(ui, |ui| {
                    theme.section_heading(ui, "Core Permissions");
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        let (icon, color, text) = if self.diagnosis_data.has_uinput {
                            ("✓", theme.run_green(), "/dev/uinput detected (Hardware Input Simulation active)")
                        } else {
                            ("✕", theme.danger_text(), "/dev/uinput missing (Kernel uinput module required)")
                        };
                        ui.colored_label(color, icon);
                        ui.label(egui::RichText::new(text).size(12.5));
                    });

                    ui.horizontal(|ui| {
                        let (icon, color, text) = if self.diagnosis_data.has_passwordless_access {
                            ("✓", theme.run_green(), "Udev rule installed (Runs without root password)")
                        } else {
                            ("ℹ", theme.text_secondary(), "Standard access (Prompts for password or requires udev rule)")
                        };
                        ui.colored_label(color, icon);
                        ui.label(egui::RichText::new(text).size(12.5));
                    });
                });

                ui.add_space(8.0);
                theme.section_heading(ui, "Optional Desktop Tools");
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .max_height(160.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                        for dep in &self.diagnosis_data.dependencies {
                            theme.show_inner_card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (icon, color) = if dep.installed {
                                        ("✓", theme.run_green())
                                    } else {
                                        ("✕", theme.danger_text())
                                    };
                                    ui.colored_label(color, egui::RichText::new(icon).strong());
                                    ui.label(egui::RichText::new(dep.name).strong().size(12.5))
                                        .on_hover_text(dep.description);
                                    ui.colored_label(theme.text_secondary(), format!("({})", dep.command));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if dep.installed {
                                            ui.colored_label(theme.run_green(), "Installed");
                                        } else {
                                            ui.colored_label(theme.danger_text(), format!("Needed for: {}", dep.required_for));
                                        }
                                    });
                                });
                            });
                        }
                    });

                if let Some(cmd) = self.diagnosis_data.install_command() {
                    ui.add_space(8.0);
                    theme.show_inner_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "To install missing optional tools via {}:",
                                    self.diagnosis_data.distro.package_manager_name()
                                ))
                                .size(12.0)
                                .color(theme.text_secondary()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme.secondary_button_animated(ui, "Copy", Vec2::new(56.0, 23.0)).clicked() {
                                    ui.ctx().copy_text(cmd.clone());
                                    self.toasts.push(ctx, ToastKind::Success, "Command copied to clipboard");
                                }
                            });
                        });
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(&cmd).monospace().size(11.5).color(theme.text_primary()));
                    });
                } else {
                    ui.add_space(8.0);
                    ui.colored_label(theme.run_green(), "✓ All system tools and dependencies are fully installed!");
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if ui.checkbox(&mut self.skip_diagnosis_checkbox, "Do not show this screen again on startup").changed() {
                        let _ = crate::core::save_skip_startup_diagnosis(self.skip_diagnosis_checkbox);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme.primary_button_animated(ui, "Continue to oGiuMacro", Vec2::new(172.0, 32.0)).clicked() {
                            close_modal = true;
                        }
                    });
                });
            });

        if close_modal {
            self.show_startup_diagnosis = false;
        }
    }
}

