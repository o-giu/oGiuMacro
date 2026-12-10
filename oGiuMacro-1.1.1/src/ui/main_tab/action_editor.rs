use eframe::egui::{self, CornerRadius, Margin, Stroke, Vec2};

use crate::core::ClickType;
use crate::ui::ThemeMode;
use super::MainTab;

impl MainTab {
    pub(super) fn render_action_editor(&mut self, ui: &mut egui::Ui, macro_idx: usize, act_idx: usize, theme: &ThemeMode) {
        let capture_engine = self.macros[macro_idx].capture_engine;
        let stream_err_active = self.streaming_required_error.map(|t| t.elapsed().as_secs() < 6).unwrap_or(false);
        let mut clear_stream_err = false;
        let mut trigger_kb_flash = false;
        let kb_flash_t = self.kb_flash_until.and_then(|until| {
            let now = std::time::Instant::now();
            if until > now {
                ui.ctx().request_repaint();
                Some(((until - now).as_secs_f32() / 0.45).clamp(0.0, 1.0))
            } else {
                None
            }
        });
        if kb_flash_t.is_none() {
            self.kb_flash_until = None;
        }
        let mut open_manage_images = false;
        let mut pick_mode_requested = None;
        let a = &mut self.macros[macro_idx].actions[act_idx];

        if a.action_type == crate::core::ActionType::Mouse || a.action_type == crate::core::ActionType::Keyboard || a.action_type == crate::core::ActionType::Scroll {
            let is_streaming = crate::core::is_screen_capture_worker_running();
            let card_border = if a.use_image_recognition && is_streaming {
                theme.run_green().gamma_multiply(0.32)
            } else {
                theme.border_card()
            };

            egui::Frame::new()
                .fill(theme.bg_inner_card())
                .corner_radius(CornerRadius::same(11))
                .stroke(Stroke::new(1.0, card_border))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        theme.section_heading(ui, "Image Recognition");
                        if a.use_image_recognition {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (badge_text, badge_col, is_live) = if is_streaming {
                                    ("LIVE • 60 FPS", theme.run_green(), true)
                                } else if stream_err_active {
                                    ("STREAM REQUIRED", theme.stop_red(), false)
                                } else {
                                    ("OFFLINE", theme.text_muted(), false)
                                };
                                let pill_bg = if is_live || stream_err_active {
                                    badge_col.gamma_multiply(0.14)
                                } else {
                                    theme.bg_elevated()
                                };
                                let pill_stroke = if is_live || stream_err_active {
                                    badge_col.gamma_multiply(0.34)
                                } else {
                                    theme.border_card()
                                };
                                egui::Frame::new()
                                    .fill(pill_bg)
                                    .corner_radius(CornerRadius::same(99))
                                    .stroke(Stroke::new(1.0, pill_stroke))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            if is_live {
                                                let time = ui.input(|i| i.time);
                                                let pulse = ((time * std::f64::consts::PI * 2.0).sin() * 0.5 + 0.5) as f32;
                                                ui.ctx().request_repaint();
                                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                                                ui.painter().circle_filled(dr.center(), 3.2 + pulse * 2.0, badge_col.gamma_multiply(0.3));
                                                ui.painter().circle_filled(dr.center(), 3.0, badge_col);
                                            }
                                            ui.label(
                                                egui::RichText::new(badge_text)
                                                    .size(10.0)
                                                    .monospace()
                                                    .strong()
                                                    .color(badge_col),
                                            );
                                        });
                                    });
                            });
                        }
                    });
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut a.use_image_recognition, "Wait for Image");
                        if a.use_image_recognition {
                            ui.add_space(4.0);
                            if theme.secondary_button_animated(ui, "Manage Images", Vec2::new(112.0, 27.0)).clicked() {
                                open_manage_images = true;
                            }
                            ui.label(
                                egui::RichText::new(format!("{} image(s)", a.image_paths.len()))
                                    .color(theme.text_secondary())
                                    .size(11.5),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let stream_resp = theme.stream_button(ui, is_streaming, stream_err_active && !is_streaming);
                                if stream_resp
                                    .on_hover_text("Start or stop live screen streaming in RAM.\nTip: When prompted by the system, selecting 'Entire Screen' (Monitor) gives exact 1:1 mouse positioning for desktop targeting.")
                                    .clicked()
                                {
                                    if is_streaming {
                                        crate::core::stop_screen_capture_worker();
                                    } else {
                                        clear_stream_err = true;
                                        crate::core::start_screen_capture_worker_with_engine(capture_engine);
                                    }
                                }
                            });
                        }
                    });

                    if a.use_image_recognition {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Match Threshold:");
                            theme.full_width_slider(ui, egui::Slider::new(&mut a.image_threshold, 0.1..=1.0).step_by(0.05));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Scan Interval (s):");
                            theme.full_width_slider(ui, egui::Slider::new(&mut a.image_poll_rate, 0.0..=5.0).step_by(0.1));
                        });

                        if a.action_type == crate::core::ActionType::Mouse {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Mouse Target Location:").strong().size(12.5).color(theme.text_secondary()));
                            ui.horizontal(|ui| {
                                let r_img = ui.radio_value(&mut a.image_target_mouse, true, "Move to Detected Image");
                                let r_pos = ui.radio_value(&mut a.image_target_mouse, false, "Keep Configured Position (Pick Position)");
                                r_img.on_hover_text("When detected, cursor moves exactly to the center of the matching image on screen.\n(Note: When starting screen recording, select 'Entire Screen / Monitor' so coordinates match your desktop).");
                                r_pos.on_hover_text("When detected, cursor moves to the coordinates configured below in Mouse Settings (Pick Position).");
                            });
                        } else if a.action_type == crate::core::ActionType::Keyboard {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("When the image is detected on screen, the macro will automatically type the text configured below.")
                                    .color(theme.text_muted())
                                    .size(12.0)
                                    .italics(),
                            );
                        } else if a.action_type == crate::core::ActionType::Scroll {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Scroll Position:").strong().size(12.5).color(theme.text_secondary()));
                            ui.horizontal(|ui| {
                                let r_img = ui.radio_value(&mut a.image_target_mouse, true, "Move cursor to Detected Image before scrolling");
                                let r_curr = ui.radio_value(&mut a.image_target_mouse, false, "Scroll at current cursor position");
                                r_img.on_hover_text("When detected, cursor moves to the center of the detected image first, then scrolls.");
                                r_curr.on_hover_text("When detected, scrolls immediately wherever the mouse cursor currently is.");
                            });
                        }
                    }
                });

            ui.add_space(8.0);
        }

        theme.show_inner_card(ui, |ui| {
            match a.action_type {
                crate::core::ActionType::Mouse => {
                    theme.section_heading(ui, "Mouse Settings");
                    ui.add_space(6.0);

                    let auto_target_image = a.use_image_recognition && a.image_target_mouse;

                    if a.mouse.click_type == ClickType::DragAndDrop {
                        ui.horizontal(|ui| {
                            ui.label("Start X:");
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.x).speed(1.0));
                            });
                            ui.add_space(4.0);
                            ui.label("Start Y:");
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.y).speed(1.0));
                            });
                            ui.add_space(6.0);
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                let pick_resp = theme.secondary_button_animated(ui, "Pick Start Position", Vec2::new(124.0, 27.0)).on_hover_ui(|ui| {
                                    ui.set_max_width(280.0);
                                    ui.label(egui::RichText::new("Pick Start Position").strong().color(theme.text_primary()));
                                    ui.label("Opens a full-screen crosshair overlay to capture drag start coordinates.");
                                    ui.label(egui::RichText::new("• Click anywhere on screen to capture\n• Press ESC to cancel").color(theme.text_secondary()).size(11.5));
                                });
                                if pick_resp.clicked() && !auto_target_image {
                                    pick_mode_requested = Some(1);
                                }
                            });
                        });
                        let is_wayland = std::env::var("WAYLAND_DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
                        if is_wayland && !crate::core::which_command("slurp") {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.colored_label(theme.danger_text(), "⚠ 'slurp' missing for crosshair picker.");
                                let distro = crate::core::detect_linux_distro();
                                if let Some(cmd) = distro.install_command_for_missing(&["slurp"]) {
                                    ui.label(egui::RichText::new(format!("Run: {}", cmd)).monospace().size(11.5).color(theme.text_secondary()));
                                    if theme.secondary_button_animated(ui, "Copy", Vec2::new(54.0, 23.0)).clicked() {
                                        ui.ctx().copy_text(cmd);
                                    }
                                }
                            });
                        }
                        if auto_target_image {
                            ui.label(
                                egui::RichText::new("Start position will automatically be the detected image object on screen.")
                                    .color(theme.text_secondary())
                                    .size(11.5)
                                    .italics(),
                            );
                        }

                        ui.add_space(3.0);

                        ui.horizontal(|ui| {
                            ui.label("End X:");
                            ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.end_x).speed(1.0));
                            ui.add_space(4.0);
                            ui.label("End Y:");
                            ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.end_y).speed(1.0));
                            ui.add_space(6.0);
                            let pick_resp = theme.secondary_button_animated(ui, "Pick End Position", Vec2::new(118.0, 27.0)).on_hover_ui(|ui| {
                                ui.set_max_width(280.0);
                                ui.label(egui::RichText::new("Pick End Position").strong().color(theme.text_primary()));
                                ui.label("Opens a full-screen crosshair overlay to capture drag end coordinates.");
                                ui.label(egui::RichText::new("• Click anywhere on screen to capture\n• Press ESC to cancel").color(theme.text_secondary()).size(11.5));
                            });
                            if pick_resp.clicked() {
                                pick_mode_requested = Some(2);
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("X:");
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.x).speed(1.0));
                            });
                            ui.add_space(4.0);
                            ui.label("Y:");
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                ui.add_sized([70.0, 24.0], egui::DragValue::new(&mut a.mouse.y).speed(1.0));
                            });
                            ui.add_space(6.0);
                            ui.add_enabled_ui(!auto_target_image, |ui| {
                                let pick_resp = theme.secondary_button_animated(ui, "Pick Position", Vec2::new(100.0, 27.0)).on_hover_ui(|ui| {
                                    ui.set_max_width(280.0);
                                    ui.label(egui::RichText::new("Pick Position").strong().color(theme.text_primary()));
                                    ui.label("Activates a desktop-wide crosshair overlay to capture click coordinates.");
                                    ui.label(egui::RichText::new("• Screen dims subtly with crosshair & live X/Y\n• Click anywhere on screen to capture\n• Press ESC to cancel").color(theme.text_secondary()).size(11.5));
                                });
                                if pick_resp.clicked() && !auto_target_image {
                                    pick_mode_requested = Some(1);
                                }
                            });
                        });
                        let is_wayland = std::env::var("WAYLAND_DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
                        if is_wayland && !crate::core::which_command("slurp") {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.colored_label(theme.danger_text(), "⚠ 'slurp' missing for crosshair picker.");
                                let distro = crate::core::detect_linux_distro();
                                if let Some(cmd) = distro.install_command_for_missing(&["slurp"]) {
                                    ui.label(egui::RichText::new(format!("Run: {}", cmd)).monospace().size(11.5).color(theme.text_secondary()));
                                    if theme.secondary_button_animated(ui, "Copy", Vec2::new(54.0, 23.0)).clicked() {
                                        ui.ctx().copy_text(cmd);
                                    }
                                }
                            });
                        }
                        if auto_target_image {
                            ui.label(
                                egui::RichText::new("Coordinates will automatically be the detected image object on screen.")
                                    .color(theme.text_secondary())
                                    .size(11.5)
                                    .italics(),
                            );
                        }
                    }

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Click Type:");
                        let ct_options: Vec<String> = ClickType::ALL.iter().map(|c| c.display_name().to_string()).collect();
                        let cur_sel = ClickType::ALL.iter().position(|c| *c == a.mouse.click_type).unwrap_or(0);
                        theme.custom_dropdown(
                            ui,
                            &format!("click_type_dropdown_{}", act_idx),
                            a.mouse.click_type.display_name(),
                            220.0,
                            &ct_options,
                            cur_sel,
                            |idx| {
                                if idx < ClickType::ALL.len() {
                                    a.mouse.click_type = ClickType::ALL[idx];
                                }
                            },
                        );
                    });

                    if a.mouse.click_type != ClickType::DragAndDrop {
                        ui.horizontal(|ui| {
                            ui.label("Hold Time (s):");
                            theme.full_width_slider(ui, egui::Slider::new(&mut a.mouse.hold_time, 0.01..=5.0).step_by(0.01));
                        });
                    }

                    ui.horizontal(|ui| {
                        ui.label("Pre-delay (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.delay_time, 0.0..=10.0).step_by(0.05));
                    });
                }

                crate::core::ActionType::Keyboard => {
                    theme.section_heading(ui, "Keyboard Settings");
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label("Text Input:");
                        let avail_w = ui.available_width();
                        let te_resp = ui.add_sized(
                            Vec2::new(avail_w, 32.0),
                            egui::TextEdit::singleline(&mut a.keyboard.text)
                                .hint_text("Type text or tags...")
                                .margin(Margin::symmetric(10, 6)),
                        );
                        if let Some(ft) = kb_flash_t {
                            let flash_rect = te_resp.rect;
                            ui.painter().rect_stroke(
                                flash_rect.expand(1.5 * ft),
                                CornerRadius::same(8),
                                Stroke::new(1.5, theme.text_primary().gamma_multiply(0.45 * ft)),
                                egui::StrokeKind::Outside,
                            );
                            ui.painter().rect_stroke(
                                flash_rect,
                                CornerRadius::same(7),
                                Stroke::new(1.2, theme.text_primary().gamma_multiply(0.85 * ft)),
                                egui::StrokeKind::Inside,
                            );
                        }
                    });

                    let open_count = a.keyboard.text.chars().filter(|&c| c == '[').count();
                    let close_count = a.keyboard.text.chars().filter(|&c| c == ']').count();
                    if open_count != close_count {
                        ui.add_space(2.0);
                        ui.colored_label(theme.danger_text(), "⚠ Warning: Unclosed tag bracket detected (missing '[' or ']').");
                    }

                    ui.add_space(4.0);

                    let tags_tooltip = "Tag Reference & Shortcuts:\n\n\
                        • System combinations: [CTRL+C], [CTRL+V], [CTRL+A], [CTRL+Z], [CTRL+X], [WIN+D], [ALT+F4], [ALT+TAB]\n\
                        • Navigation: [UP], [DOWN], [LEFT], [RIGHT], [HOME], [END], [PGUP], [PGDN]\n\
                        • Editing & control: [ENTER], [ESC], [TAB], [SPACE], [BACKSPACE], [DEL], [INS], [PRTSC], [CAPSLOCK]\n\
                        • Function keys: [F1] through [F12]\n\n\
                        Click any tag chip below to insert it directly into your text input.";

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Quick Tags:")
                                .color(theme.text_secondary())
                                .size(12.5)
                                .strong(),
                        ).on_hover_text(tags_tooltip);

                        for tag in &self.custom_quick_tags {
                            let clean_display = if tag.starts_with('[') && tag.ends_with(']') && tag.len() >= 2 {
                                &tag[1..tag.len() - 1]
                            } else {
                                tag.as_str()
                            };
                            if theme.tag_button(ui, clean_display).on_hover_text(tags_tooltip).clicked() {
                                a.keyboard.text.push_str(tag);
                                trigger_kb_flash = true;
                            }
                        }

                        if theme.secondary_button_animated(ui, "Edit", Vec2::new(48.0, 24.0))
                            .on_hover_text("Customize your Quick Tags list (up to 16 tags)")
                            .clicked()
                        {
                            self.new_tag_input.clear();
                            self.tag_input_error = None;
                            self.show_manage_tags_modal = true;
                        }

                        let toggle_label = if self.show_all_tags { "[-] Less Tags" } else { "[+] All Tags..." };
                        if theme.secondary_button_animated(ui, toggle_label, Vec2::new(96.0, 24.0)).clicked() {
                            self.show_all_tags = !self.show_all_tags;
                        }
                    });

                    if self.show_all_tags {
                        ui.add_space(3.0);
                        egui::Frame::new()
                            .fill(theme.bg_card())
                            .stroke(Stroke::new(1.0, theme.border_card()))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("Shortcuts:").size(11.5).color(theme.text_muted()));
                                    for tag in ["CTRL+V", "CTRL+C", "CTRL+X", "CTRL+A", "CTRL+Z", "WIN+D", "ALT+F4", "ALT+TAB"] {
                                        let tag_formatted = format!("[{}]", tag);
                                        if theme.tag_button(ui, tag).clicked() {
                                            a.keyboard.text.push_str(&tag_formatted);
                                            trigger_kb_flash = true;
                                        }
                                    }
                                });

                                ui.add_space(3.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("Navigation:").size(11.5).color(theme.text_muted()));
                                    for tag in ["UP", "DOWN", "LEFT", "RIGHT", "HOME", "END", "PGUP", "PGDN", "INS", "PRTSC", "CAPSLOCK"] {
                                        let tag_formatted = format!("[{}]", tag);
                                        if theme.tag_button(ui, tag).clicked() {
                                            a.keyboard.text.push_str(&tag_formatted);
                                            trigger_kb_flash = true;
                                        }
                                    }
                                });

                                ui.add_space(3.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("Modifiers:").size(11.5).color(theme.text_muted()));
                                    for tag in ["CTRL", "SHIFT", "ALT", "WIN", "ENTER", "ESC", "TAB", "BACKSPACE", "DEL", "SPACE"] {
                                        let tag_formatted = format!("[{}]", tag);
                                        if theme.tag_button(ui, tag).clicked() {
                                            a.keyboard.text.push_str(&tag_formatted);
                                            trigger_kb_flash = true;
                                        }
                                    }
                                });

                                ui.add_space(3.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("Function:").size(11.5).color(theme.text_muted()));
                                    for f in 1..=12 {
                                        let tag = format!("F{}", f);
                                        let tag_formatted = format!("[{}]", tag);
                                        if theme.tag_button(ui, &tag).clicked() {
                                            a.keyboard.text.push_str(&tag_formatted);
                                            trigger_kb_flash = true;
                                        }
                                    }
                                });
                            });
                    }

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Typing Speed:");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.keyboard.speed, 0.1..=5.0).step_by(0.1));
                    });

                    ui.horizontal(|ui| {
                        ui.label("Pre-delay (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.delay_time, 0.0..=10.0).step_by(0.05));
                    });
                }

                crate::core::ActionType::Delay => {
                    theme.section_heading(ui, "Wait Settings");
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label("Wait Time (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.delay_time, 0.01..=60.0).step_by(0.05));
                    });
                    ui.label(
                        egui::RichText::new("Pauses the macro for the set duration.")
                            .color(theme.text_secondary())
                            .size(12.5),
                    );
                }

                crate::core::ActionType::Scroll => {
                    theme.section_heading(ui, "Scroll Settings");
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label("Direction:");
                        for dir in &crate::core::ScrollDirection::ALL {
                            let text = dir.display_name();
                            let is_sel = a.scroll.direction == *dir;
                            let clicked = if is_sel {
                                theme.primary_button_animated(ui, text, Vec2::new(66.0, 27.0)).clicked()
                            } else {
                                theme.secondary_button_animated(ui, text, Vec2::new(66.0, 27.0)).clicked()
                            };
                            if clicked {
                                a.scroll.direction = *dir;
                            }
                        }
                    });

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Amount (lines):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.scroll.amount, 1..=100).step_by(1.0));
                    });

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut a.scroll.smooth, "Smooth scrolling");
                    });

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label("Pre-delay (s):");
                        theme.full_width_slider(ui, egui::Slider::new(&mut a.delay_time, 0.0..=10.0).step_by(0.05));
                    });
                }
            }
        });

        if trigger_kb_flash {
            self.kb_flash_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(450));
        }

        if clear_stream_err {
            self.streaming_required_error = None;
        }

        if open_manage_images {
            self.new_image_path.clear();
            self.image_path_error = None;
            self.show_manage_images_modal = true;
        }

        if let Some(mode) = pick_mode_requested {
            self.start_picking_coordinates(mode);
        }
    }


}
