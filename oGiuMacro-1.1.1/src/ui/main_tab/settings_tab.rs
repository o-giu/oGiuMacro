use eframe::egui::{self, Margin, Vec2};

use crate::ui::ThemeMode;
use super::MainTab;

impl MainTab {
    pub(super) fn render_settings_tab(&mut self, ui: &mut egui::Ui, macro_idx: usize, theme: &ThemeMode) {
        let mut do_refresh = false;
        let m = &mut self.macros[macro_idx];

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Random");
            ui.add_space(4.0);
            ui.checkbox(&mut m.human_like, "Human-like behavior");
            ui.label(
                egui::RichText::new("Simulates realistic hand gestures, natural Bézier curves, micro-tremors, and human typing cadence.")
                    .color(theme.text_muted())
                    .size(12.0),
            );
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Mouse");
            ui.add_space(4.0);
            ui.checkbox(&mut m.left_handed_override, "Left-handed mouse (swap buttons on playback)");
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Window");
            ui.add_space(4.0);

            ui.checkbox(&mut m.target_window_enabled, "Target specific app");

            if m.target_window_enabled {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut m.target_method, 0, "List Selection");
                    ui.radio_value(&mut m.target_method, 1, "Manual Entry");
                });

                ui.add_space(4.0);

                if m.target_method == 0 {
                    ui.horizontal(|ui| {
                        if !m.target_window_name.is_empty() {
                            if let Some(pos) = self.detected_windows.iter().position(|w| w == &m.target_window_name) {
                                m.target_window_idx = pos;
                            }
                        } else if let Some(cur) = self.detected_windows.get(m.target_window_idx) {
                            m.target_window_name = cur.clone();
                        }

                        let win_name = if !m.target_window_name.is_empty() {
                            m.target_window_name.clone()
                        } else {
                            self.detected_windows
                                .get(m.target_window_idx)
                                .cloned()
                                .unwrap_or_else(|| "Active Window".to_string())
                        };

                        theme.custom_dropdown(
                            ui,
                            "win_list_dropdown",
                            &win_name,
                            240.0,
                            &self.detected_windows,
                            m.target_window_idx,
                            |idx| {
                                m.target_window_idx = idx;
                                if let Some(name) = self.detected_windows.get(idx) {
                                    m.target_window_name = name.clone();
                                }
                            },
                        );

                        if theme.secondary_button_animated(ui, "Refresh List", Vec2::new(92.0, 27.0)).clicked() {
                            do_refresh = true;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Window Name:");
                        let input_w = (ui.available_width() - 12.0).max(160.0);
                        ui.add_sized(
                            Vec2::new(input_w, 28.0),
                            egui::TextEdit::singleline(&mut m.custom_window_name)
                                .hint_text("Exact or partial window title")
                                .margin(Margin::symmetric(10, 6)),
                        );
                    });
                }

                if let Some(feedback_time) = self.pick_window_feedback {
                    if feedback_time.elapsed().as_secs_f32() < 2.5 {
                        ui.colored_label(theme.run_green(), "✓ Target window picked!");
                    }
                }

                if !crate::core::which_command("wmctrl") {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.colored_label(theme.danger_text(), "⚠ 'wmctrl' is not installed.");
                        let distro = crate::core::detect_linux_distro();
                        if let Some(cmd) = distro.install_command_for_missing(&["wmctrl"]) {
                            ui.label(egui::RichText::new(format!("Run: {}", cmd)).monospace().size(11.5).color(theme.text_secondary()));
                            if theme.secondary_button_animated(ui, "Copy", Vec2::new(54.0, 23.0)).clicked() {
                                ui.ctx().copy_text(cmd);
                            }
                        }
                    });
                }

                ui.add_space(6.0);
                ui.checkbox(&mut m.minimize_and_stay_active, "Stealth Mode (minimize & cycle)");
                if m.minimize_and_stay_active {
                    if !crate::core::which_command("xdotool") {
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.colored_label(theme.danger_text(), "⚠ 'xdotool' is required for window minimization.");
                            let distro = crate::core::detect_linux_distro();
                            if let Some(cmd) = distro.install_command_for_missing(&["xdotool"]) {
                                ui.label(egui::RichText::new(format!("Run: {}", cmd)).monospace().size(11.5).color(theme.text_secondary()));
                                if theme.secondary_button_animated(ui, "Copy", Vec2::new(54.0, 23.0)).clicked() {
                                    ui.ctx().copy_text(cmd);
                                }
                            }
                        });
                    }
                    ui.label(
                        egui::RichText::new("Macro pauses while window is minimized.")
                            .color(theme.text_secondary())
                            .size(12.5),
                    );
                    ui.horizontal(|ui| {
                        ui.label("Active time (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut m.active_seconds, 0.5..=60.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Hidden time (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut m.hide_seconds, 0.5..=60.0));
                    });
                }
            }
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            ui.horizontal(|ui| {
                theme.section_heading(ui, "Hardware Cloning");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme.secondary_button_animated(ui, "Manage Global Hardware List", Vec2::new(180.0, 23.0)).clicked() {
                        self.show_manage_hardware_modal = true;
                    }
                });
            });

            ui.add_space(4.0);
            if let Some(ref prof) = m.hardware_profile {
                if let Some(pos) = self.hardware_profiles.iter().position(|h| h.vendor_id == prof.vendor_id && h.product_id == prof.product_id) {
                    m.hardware_idx = pos;
                } else {
                    self.hardware_profiles.push(prof.clone());
                    m.hardware_idx = self.hardware_profiles.len() - 1;
                }
            }
            if m.hardware_idx >= self.hardware_profiles.len() {
                m.hardware_idx = 0;
            }
            ui.horizontal(|ui| {
                ui.label("Selected Hardware:");
                let current_name = self
                    .hardware_profiles
                    .get(m.hardware_idx)
                    .map(|h| h.name.as_str())
                    .unwrap_or("Generic Device");

                let hw_options: Vec<String> = self.hardware_profiles.iter().map(|h| h.name.clone()).collect();
                theme.custom_dropdown(
                    ui,
                    "hw_dropdown",
                    current_name,
                    220.0,
                    &hw_options,
                    m.hardware_idx,
                    |idx| {
                        m.hardware_idx = idx;
                        m.hardware_profile = self.hardware_profiles.get(idx).cloned();
                        self.selected_hw_idx = idx;
                    },
                );
            });
            ui.label(
                egui::RichText::new("This hardware ID will be spoofed when the macro starts.")
                    .color(theme.text_secondary())
                    .size(12.5),
            );
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Keyboard Layout");
            ui.add_space(4.0);

            let layout_names: Vec<String> = crate::core::KeyboardLayout::ALL
                .iter()
                .map(|l| l.display_name().to_string())
                .collect();
            let cur_layout_idx = crate::core::KeyboardLayout::ALL
                .iter()
                .position(|l| *l == m.keyboard_layout)
                .unwrap_or(0);

            ui.horizontal(|ui| {
                ui.label("Layout:");
                theme.custom_dropdown(
                    ui,
                    "keyboard_layout_dropdown",
                    m.keyboard_layout.display_name(),
                    260.0,
                    &layout_names,
                    cur_layout_idx,
                    |idx| {
                        if idx < crate::core::KeyboardLayout::ALL.len() {
                            m.keyboard_layout = crate::core::KeyboardLayout::ALL[idx];
                        }
                    },
                );
            });
            ui.label(
                egui::RichText::new("Maps evdev hardware keycodes for your physical keyboard layout.")
                    .color(theme.text_secondary())
                    .size(12.0),
            );
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Screen Capture Engine (Wait for Image)");
            ui.add_space(4.0);

            let engine_names: Vec<String> = crate::core::CaptureEngine::ALL
                .iter()
                .map(|e| e.display_name().to_string())
                .collect();
            let cur_engine_idx = crate::core::CaptureEngine::ALL
                .iter()
                .position(|e| *e == m.capture_engine)
                .unwrap_or(0);

            ui.horizontal(|ui| {
                ui.label("Backend:");
                theme.custom_dropdown(
                    ui,
                    "capture_engine_dropdown",
                    m.capture_engine.display_name(),
                    300.0,
                    &engine_names,
                    cur_engine_idx,
                    |idx| {
                        if idx < crate::core::CaptureEngine::ALL.len() {
                            m.capture_engine = crate::core::CaptureEngine::ALL[idx];
                        }
                    },
                );
            });

            ui.label(
                egui::RichText::new("• Portal ScreenCast: Modern standard (Wayland/Universal) direct in RAM at ~60 FPS.\n• Scrot: Fast capture via native utility (~20ms).\n• Fast X11/XShm: Direct RAM memory capture (~2-5ms / 200 FPS).")
                    .color(theme.text_secondary())
                    .size(12.0),
            );

            let is_kde = std::env::var("XDG_CURRENT_DESKTOP").map(|v| v.to_uppercase().contains("KDE")).unwrap_or(false);
            if is_kde {
                let eavesdropping_active = crate::core::is_kde_xwayland_eavesdropping_enabled();
                ui.add_space(6.0);
                if !eavesdropping_active {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("KDE Wayland detected:")
                                .color(theme.text_primary())
                                .strong()
                                .size(12.0),
                        );
                        if theme.secondary_button_animated(ui, "Enable Ultra-Fast Capture (~2ms)", Vec2::new(204.0, 27.0)).clicked() {
                            match crate::core::enable_kde_xwayland_eavesdropping() {
                                Ok(_) => {
                                    self.kde_eavesdropping_status = Some("Configuration applied! Log out and log back in to KDE to load Xwayland at 200+ FPS.".to_string());
                                }
                                Err(err) => {
                                    self.kde_eavesdropping_status = Some(format!("Configuration error: {}", err));
                                }
                            }
                        }
                    });
                    ui.label(
                        egui::RichText::new("Tip: Allows apps to read screen in real time on Wayland (KDE KWin XwaylandEavesdrops=All).")
                            .color(theme.text_muted())
                            .size(11.5),
                    );
                } else {
                    ui.label(
                        egui::RichText::new("KDE Xwayland Eavesdrops active (Instant ~2ms memory capture enabled)")
                            .color(theme.run_green())
                            .size(12.0),
                    );
                }

                if let Some(ref status_msg) = self.kde_eavesdropping_status {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(status_msg)
                            .color(theme.text_primary())
                            .size(12.0),
                    );
                }
            }
        });

        ui.add_space(8.0);

        theme.show_inner_card(ui, |ui| {
            theme.section_heading(ui, "Hotkey Customization (F1-F12)");
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label("Start Hotkey:");
                let label = crate::core::fkey_name(m.start_hotkey);
                if theme.hotkey_button_animated(ui, &label, false, Vec2::new(56.0, 26.0)).clicked() {
                    self.hotkey_target_slot = 0;
                    self.hotkey_conflict_error = false;
                    self.show_hotkey_modal = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Stop Hotkey:");
                let label = crate::core::fkey_name(m.stop_hotkey);
                if theme.hotkey_button_animated(ui, &label, false, Vec2::new(56.0, 26.0)).clicked() {
                    self.hotkey_target_slot = 1;
                    self.hotkey_conflict_error = false;
                    self.show_hotkey_modal = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Pick Window Hotkey:");
                let label = crate::core::fkey_name(m.pick_window_hotkey);
                if theme.hotkey_button_animated(ui, &label, false, Vec2::new(56.0, 26.0)).clicked() {
                    self.hotkey_target_slot = 2;
                    self.hotkey_conflict_error = false;
                    self.show_hotkey_modal = true;
                }
            });
        });

        if do_refresh {
            self.detected_windows = crate::core::list_detected_windows();
            if let Some(m) = self.macros.get_mut(macro_idx) {
                if !m.target_window_name.is_empty() {
                    if let Some(pos) = self.detected_windows.iter().position(|w| w == &m.target_window_name) {
                        m.target_window_idx = pos;
                    }
                }
            }
        }
    }


}
