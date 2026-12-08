use egui::{
    Align, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::model::{
    AmbientMode, HwdecMode, PoTokenMode, PreferredQuality, ShortsFeedMode, SponsorAction,
    SponsorCategory, WindowMaterial,
};
use crate::theme::{self, icon};
use crate::ytdlp;
use crate::ui::{SettingsTab, YtApp};

impl YtApp {
    pub(in crate::ui) fn draw_settings_page(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let wide = total_w >= 740.0;

        if wide {
            let rail_w = (total_w * 0.24).clamp(204.0, 248.0);
            let total_h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(rail_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        Frame::new()
                            .fill(theme::card_fill())
                            .stroke(Stroke::new(1.0, theme::card_stroke()))
                            .corner_radius(14)
                            .inner_margin(Margin::symmetric(12, 14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.draw_settings_nav(ui, true);
                            });
                    },
                );
                ui.add_space(18.0);
                let avail_content_w = (ui.available_width() - 4.0).max(320.0);
                let max_body_w = avail_content_w.min(920.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(avail_content_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("settings_content_scroll")
                            .show(ui, |ui| {
                                ui.set_width(max_body_w);
                                self.draw_settings_groups(ui);
                                ui.add_space(28.0);
                            });
                    },
                );
            });
        } else {
            self.draw_settings_nav(ui, false);
            ui.add_space(10.0);
            let body_w = (ui.available_width() - 4.0).max(260.0);
            ScrollArea::vertical()
                .id_salt("settings_content_scroll_narrow")
                .show(ui, |ui| {
                    ui.set_width(body_w);
                    self.draw_settings_groups(ui);
                    ui.add_space(24.0);
                });
        }
    }

    fn draw_settings_nav(&mut self, ui: &mut egui::Ui, vertical: bool) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Settings")
                    .font(theme::bold(if vertical { 22.0 } else { 24.0 }))
                    .color(Color32::WHITE),
            );
            if !vertical {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(self.settings_tab.label())
                            .font(theme::medium(12.0))
                            .color(theme::TEXT_DIM),
                    );
                });
            }
        });
        ui.add_space(10.0);

        // Search input pill
        let search_h = 34.0;
        let search_w = if vertical {
            ui.available_width()
        } else {
            ui.available_width().min(420.0)
        };
        let (srect, sresp) = ui.allocate_exact_size(Vec2::new(search_w, search_h), Sense::click());
        let search_fill = if theme::is_translucent() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        } else {
            Color32::from_rgb(20, 20, 23)
        };
        ui.painter()
            .rect_filled(srect, search_h * 0.5, search_fill);
        ui.painter().rect_stroke(
            srect,
            search_h * 0.5,
            Stroke::new(1.0, theme::card_stroke()),
            egui::StrokeKind::Inside,
        );
        theme::draw_icon_centered(
            ui.painter(),
            pos2(srect.left() + 16.0, srect.center().y),
            icon::SEARCH,
            13.5,
            theme::TEXT_DIM,
        );
        let clearable = !self.settings_query.is_empty();
        let inner = Rect::from_min_max(
            pos2(srect.left() + 32.0, srect.center().y - 10.0),
            pos2(
                srect.right() - if clearable { 30.0 } else { 12.0 },
                srect.center().y + 10.0,
            ),
        );
        let mut input_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let edit = input_ui.add_sized(
            inner.size(),
            egui::TextEdit::singleline(&mut self.settings_query)
                .hint_text(
                    RichText::new("Search settings")
                        .font(theme::regular(12.5))
                        .color(theme::TEXT_FAINT),
                )
                .font(theme::regular(12.5))
                .frame(Frame::NONE)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(inner.width()),
        );
        if clearable {
            let x_rect = Rect::from_center_size(
                pos2(srect.right() - 16.0, srect.center().y),
                Vec2::splat(22.0),
            );
            let x_resp = ui
                .interact(x_rect, egui::Id::unique("settings_search_clear"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if x_resp.hovered() {
                ui.painter().circle_filled(
                    x_rect.center(),
                    10.0,
                    Color32::from_white_alpha(20),
                );
            }
            theme::draw_icon_centered(
                ui.painter(),
                x_rect.center(),
                icon::X,
                12.5,
                theme::TEXT_DIM,
            );
            if x_resp.clicked() {
                self.settings_query.clear();
                edit.request_focus();
            }
        }
        if sresp.clicked() {
            edit.request_focus();
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_query.clear();
        }

        // Per-group vs all-groups search toggle
        if !self.settings_query.trim().is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for (in_group, lbl) in [
                    (false, "All groups"),
                    (true, self.settings_tab.label()),
                ] {
                    let active = self.settings_search_in_group == in_group;
                    let fill = if active {
                        theme::YT_BLUE.gamma_multiply(0.24)
                    } else if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        theme::CHIP
                    };
                    let col = if active { Color32::WHITE } else { theme::TEXT_DIM };
                    let btn = egui::Button::new(
                        RichText::new(lbl).font(theme::medium(11.5)).color(col),
                    )
                    .fill(fill)
                    .stroke(Stroke::new(
                        1.0,
                        if active {
                            theme::YT_BLUE.gamma_multiply(0.65)
                        } else {
                            theme::card_stroke()
                        },
                    ))
                    .corner_radius(12);
                    if ui.add(btn).clicked() {
                        self.settings_search_in_group = in_group;
                    }
                }
            });
        }

        ui.add_space(10.0);
        let filtering = !self.settings_query.trim().is_empty();
        if vertical {
            ui.spacing_mut().item_spacing.y = 3.0;
            for tab in SettingsTab::ALL {
                let selected = (!filtering || self.settings_search_in_group) && self.settings_tab == tab;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hover_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique(("settings_nav_h", tab as usize)),
                    resp.hovered(),
                    0.14,
                );
                let sel_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique(("settings_nav_s", tab as usize)),
                    selected,
                    0.16,
                );
                if hover_t + sel_t > 0.01 {
                    let bg = if sel_t > 0.05 {
                        Color32::from_rgba_unmultiplied(
                            62,
                            166,
                            255,
                            (28.0 * sel_t + 10.0 * hover_t).round() as u8,
                        )
                    } else {
                        Color32::from_white_alpha((16.0 * hover_t).round() as u8)
                    };
                    ui.painter().rect_filled(rect, 9.0, bg);
                }
                if sel_t > 0.05 {
                    let accent = Rect::from_min_size(
                        pos2(rect.left() + 3.0, rect.center().y - 9.0 * sel_t),
                        Vec2::new(3.0, 18.0 * sel_t),
                    );
                    ui.painter().rect_filled(accent, 1.5, theme::YT_BLUE);
                }
                let ico_col = if selected {
                    theme::YT_BLUE
                } else if resp.hovered() {
                    Color32::WHITE
                } else {
                    theme::TEXT_DIM
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(rect.left() + 21.0, rect.center().y),
                    settings_tab_icon(tab),
                    15.0,
                    ico_col,
                );
                let text_col = if selected || resp.hovered() {
                    Color32::WHITE
                } else {
                    theme::TEXT_DIM
                };
                ui.painter().text(
                    pos2(rect.left() + 38.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    tab.label(),
                    if selected {
                        theme::semibold(13.0)
                    } else {
                        theme::medium(13.0)
                    },
                    text_col,
                );
                if resp.clicked() {
                    self.settings_tab = tab;
                    if filtering && !self.settings_search_in_group {
                        self.settings_query.clear();
                    }
                }
            }
        } else {
            ScrollArea::horizontal()
                .id_salt("settings_nav_chips_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for tab in SettingsTab::ALL {
                            let selected =
                                (!filtering || self.settings_search_in_group) && self.settings_tab == tab;
                            let fill = if selected {
                                theme::YT_BLUE.gamma_multiply(0.22)
                            } else if theme::is_translucent() {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                            } else {
                                theme::CHIP
                            };
                            let lbl = format!("{}  {}", settings_tab_icon(tab), tab.label());
                            let btn = egui::Button::new(
                                RichText::new(lbl)
                                    .font(if selected {
                                        theme::semibold(12.0)
                                    } else {
                                        theme::medium(12.0)
                                    })
                                    .color(if selected {
                                        Color32::WHITE
                                    } else {
                                        theme::TEXT_DIM
                                    }),
                            )
                            .fill(fill)
                            .stroke(Stroke::new(
                                1.0,
                                if selected {
                                    theme::YT_BLUE.gamma_multiply(0.65)
                                } else {
                                    theme::card_stroke()
                                },
                            ))
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.settings_tab = tab;
                                if filtering && !self.settings_search_in_group {
                                    self.settings_query.clear();
                                }
                            }
                        }
                    });
                });
        }
    }

    fn draw_settings_groups(&mut self, ui: &mut egui::Ui) {
        let raw_query = self.settings_query.trim().to_ascii_lowercase();
        let words: Vec<String> = raw_query
            .split_whitespace()
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        let filtering = !words.is_empty();

        let tabs_to_render: Vec<SettingsTab> = if !filtering || self.settings_search_in_group {
            vec![self.settings_tab]
        } else {
            SettingsTab::ALL.to_vec()
        };

        let mut shown_groups = 0usize;
        for tab in tabs_to_render {
            let group_name = tab.label();
            let rendered = match tab {
                SettingsTab::Account => self.draw_settings_account_group(ui, group_name, &words),
                SettingsTab::Playback => self.draw_settings_playback_group(ui, group_name, &words),
                SettingsTab::Appearance => self.draw_settings_appearance_group(ui, group_name, &words),
                SettingsTab::Engine => self.draw_settings_engine_group(ui, group_name, &words),
                SettingsTab::Connections => self.draw_settings_connections_group(ui, group_name, &words),
                SettingsTab::Shortcuts => self.draw_settings_shortcuts_group(ui, group_name, &words),
            };
            if rendered {
                shown_groups += 1;
                ui.add_space(18.0);
            }
        }

        if filtering && shown_groups == 0 {
            settings_group_frame(ui, "No matching settings", None, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "No settings found matching \"{}\"{}.",
                            self.settings_query.trim(),
                            if self.settings_search_in_group {
                                format!(" in {}", self.settings_tab.label())
                            } else {
                                String::new()
                            }
                        ))
                        .font(theme::regular(13.0))
                        .color(theme::TEXT_DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Clear search").clicked() {
                            self.settings_query.clear();
                        }
                    });
                });
            });
        }
    }

    fn draw_settings_account_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let mut any = false;
        let show_auth = settings_match(
            words,
            group,
            "Google account sign in sign out YouTube feed subscriptions channel",
        );
        let show_tv_link = settings_match(
            words,
            group,
            "TV playback link OAuth device code anti-bot activate TVHTML5 fast",
        );
        let show_sync =
            self.signed_in && settings_match(words, group, "Sync watch history playback progress");
        let show_topbar_name = self.signed_in
            && settings_match(words, group, "Show account name topbar header pill hide");
        if !show_auth && !show_tv_link && !show_sync && !show_topbar_name {
            return false;
        }
        settings_group_frame(ui, group, None, |ui| {
            if show_auth {
                any = true;
                if self.signed_in {
                    let name = self
                        .account_name
                        .as_deref()
                        .unwrap_or("Google Account")
                        .to_owned();
                    let own_cid = self.account_channel_id.clone();
                    settings_row(
                        ui,
                        &name,
                        Some("Signed in with Google. Home feed, subscriptions, playlists and likes come from this account."),
                        |ui| {
                            if let Some(cid) = own_cid {
                                if settings_pill_btn(ui, "View channel", Some(icon::USER)).clicked() {
                                    self.open_channel(cid, name.clone());
                                }
                            }
                            if settings_pill_btn(ui, "Sign out", Some(icon::LOG_OUT)).clicked() {
                                let _ = self.backend.tx.send(Request::SignOut);
                            }
                        },
                    );
                } else {
                    settings_row(
                        ui,
                        "Not signed in",
                        Some("Sign in with Google to access your Home feed, Subscriptions and synced history."),
                        |ui| {
                            if settings_pill_btn(ui, "Sign in", Some(icon::CIRCLE_USER)).clicked() {
                                self.start_sign_in();
                            }
                        },
                    );
                }
            }
            if show_tv_link {
                if any {
                    settings_divider(ui);
                }
                any = true;
                if self.tv_auth_linked {
                    settings_row(
                        ui,
                        "TV Playback Link (Active)",
                        Some("Fast in-process TVHTML5 playback is linked — skips bot-checks and yt-dlp on VODs & live streams."),
                        |ui| {
                            if settings_pill_btn(ui, "Unlink", Some(icon::X)).clicked() {
                                let _ = self.backend.tx.send(Request::UnlinkTvAuth);
                            }
                        },
                    );
                } else if self.tv_link_pending {
                    let code_opt = self.tv_link_code.clone();
                    let url_opt = self.tv_link_url.clone();
                    settings_row(
                        ui,
                        "Linking TV Playback...",
                        Some("Approve the code at youtube.com/activate in your browser."),
                        |ui| {
                            ui.spinner();
                            if let Some(ref code) = code_opt {
                                if settings_pill_btn(ui, code, Some(icon::COPY))
                                    .on_hover_text("Copy activation code")
                                    .clicked()
                                {
                                    ui.ctx().copy_text(code.clone());
                                    self.toast("Copied TV activation code");
                                }
                            }
                            if let Some(ref url) = url_opt {
                                if settings_pill_btn(ui, "Open page", Some(icon::LINK)).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                                }
                            }
                            if settings_pill_btn(ui, "Cancel", Some(icon::X)).clicked() {
                                self.tv_link_pending = false;
                                self.tv_link_code = None;
                                self.tv_link_url = None;
                                let _ = self.backend.tx.send(Request::CancelTvLink);
                            }
                        },
                    );
                } else {
                    let sub = self.tv_link_error.clone().unwrap_or_else(|| {
                        "Optional companion TV device-code link (youtube.com/activate) for fast in-process VOD & live playback on bot-checked IPs.".to_owned()
                    });
                    settings_row(
                        ui,
                        "TV Playback Link (Anti-Bot)",
                        Some(&sub),
                        |ui| {
                            if settings_pill_btn(ui, "Link TV Playback", Some(icon::RADIO))
                                .clicked()
                            {
                                self.tv_link_pending = true;
                                self.tv_link_error = None;
                                let _ = self.backend.tx.send(Request::StartTvLink);
                            }
                        },
                    );
                }
            }
            if show_topbar_name {
                if any {
                    settings_divider(ui);
                }
                any = true;
                settings_row(
                    ui,
                    "Show account name in top bar",
                    Some("Display your profile name next to the avatar pill in the top bar."),
                    |ui| {
                        settings_toggle(
                            ui,
                            &mut self.show_topbar_account_name,
                            "show_topbar_account_name",
                        );
                    },
                );
            }
            if show_sync {
                if any {
                    settings_divider(ui);
                }
                any = true;
                settings_row(
                    ui,
                    "Sync watch history",
                    Some("Report playback progress and watch history back to YouTube."),
                    |ui| {
                        settings_toggle(ui, &mut self.sync_history, "sync_history");
                    },
                );
            }
        });
        any
    }

    fn draw_settings_playback_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_quality = settings_match(words, group, "Preferred max quality resolution 4k 1080p 720p");
        let m_audio_dev = settings_match(
            words,
            group,
            "Audio output device speaker headphone wasapi default switch",
        );
        let m_loudnorm = settings_match(
            words,
            group,
            "Volume loudness normalization loudnorm equalizer eq bass voice music",
        );
        let m_hover = settings_match(
            words,
            group,
            "Hover video preview inline beranda home thumbnail 360p 480p 720p mute",
        );
        let m_autoplay = settings_match(words, group, "Autoplay next Up Next video");
        let m_audio_default = settings_match(
            words,
            group,
            "Audio-only mode default spectrum startup background",
        );
        let m_shorts_mode = settings_match(
            words,
            group,
            "Shorts feed recommendations algorithm subscriptions for you doomscroll",
        );
        let m_resume = settings_match(words, group, "Auto-resume last watched video tabs startup");
        let m_pot = settings_match(
            words,
            group,
            "BotGuard PO Token auto on off yt-dlp blocked 403 webview",
        );
        if !m_quality
            && !m_audio_dev
            && !m_loudnorm
            && !m_hover
            && !m_autoplay
            && !m_audio_default
            && !m_shorts_mode
            && !m_resume
            && !m_pot
        {
            return false;
        }
        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_quality {
                count += 1;
                settings_row(
                    ui,
                    "Preferred quality",
                    Some("Default resolution target when opening or auto-playing videos."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_quality")
                            .selected_text(self.preferred_quality.label())
                            .show_ui(ui, |ui| {
                                for q in PreferredQuality::ALL {
                                    ui.selectable_value(&mut self.preferred_quality, q, q.label());
                                }
                            });
                    },
                );
                settings_divider(ui);
                let mode_desc = match self.quality_mode {
                    crate::model::QualitySelectionMode::Auto => {
                        "Adapts quality automatically on buffering up to your preferred cap."
                    }
                    crate::model::QualitySelectionMode::RememberLast => {
                        "Remembers the last resolution you pick in the player for subsequent & auto-play videos."
                    }
                    crate::model::QualitySelectionMode::Locked => {
                        "Strictly enforces your preferred quality on every video and disables automatic downgrade."
                    }
                };
                settings_row(ui, "Quality mode", Some(mode_desc), |ui| {
                    egui::ComboBox::from_id_salt("settings_quality_mode")
                        .width(210.0)
                        .selected_text(self.quality_mode.label())
                        .show_ui(ui, |ui| {
                            for m in crate::model::QualitySelectionMode::ALL {
                                ui.selectable_value(&mut self.quality_mode, m, m.label());
                            }
                        });
                });
            }
            if m_hover {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_hover = self.hover_preview_quality;
                settings_row(
                    ui,
                    "Hover video preview",
                    Some("Play an inline preview when hovering video cards on feeds (with mute/unmute toggle)."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_hover_preview")
                            .selected_text(self.hover_preview_quality.label())
                            .show_ui(ui, |ui| {
                                for q in crate::model::HoverPreviewQuality::ALL {
                                    ui.selectable_value(
                                        &mut self.hover_preview_quality,
                                        q,
                                        q.label(),
                                    );
                                }
                            });
                    },
                );
                if self.hover_preview_quality != prev_hover
                    && self.hover_preview_quality == crate::model::HoverPreviewQuality::Off
                {
                    self.stop_hover_preview();
                }
            }
            if m_autoplay {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Autoplay next video",
                    Some("Automatically play the next queued or Up Next video when playback ends."),
                    |ui| {
                        settings_toggle(ui, &mut self.autoplay_next, "autoplay_next");
                    },
                );
            }
            if m_audio_default {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_dao = self.default_audio_only;
                settings_row(
                    ui,
                    "Start playback in Audio-Only mode",
                    Some("Automatically start and keep normal videos in Audio-Only mode with the spectrum visualizer."),
                    |ui| {
                        settings_toggle(ui, &mut self.default_audio_only, "default_audio_only");
                    },
                );
                if self.default_audio_only != prev_dao && self.default_audio_only && !self.audio_only_mode {
                    if self.watch.is_some() {
                        self.toggle_audio_only_mode();
                    } else {
                        self.audio_only_mode = true;
                    }
                }
            }
            if m_shorts_mode {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let mut picked_mode = self.shorts_feed_mode;
                settings_row(
                    ui,
                    "Shorts recommendation feed",
                    Some("Choose between YouTube's evolving recommendation algorithm (For You) or subscribed channels first."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_shorts_feed_mode")
                            .width(190.0)
                            .selected_text(picked_mode.label())
                            .show_ui(ui, |ui| {
                                for m in ShortsFeedMode::ALL {
                                    ui.selectable_value(&mut picked_mode, m, m.label());
                                }
                            });
                    },
                );
                if picked_mode != self.shorts_feed_mode {
                    self.set_shorts_feed_mode(picked_mode);
                }
            }
            if m_resume {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Auto-resume on startup",
                    Some("Reopen your last watched tab(s) and timestamps automatically when yt-rust starts."),
                    |ui| {
                        settings_toggle(
                            ui,
                            &mut self.auto_resume_on_start,
                            "auto_resume_on_start",
                        );
                    },
                );
            }
            if m_pot {
                if count > 0 {
                    settings_divider(ui);
                }
                let prev_pot = self.po_token_mode;
                settings_row(
                    ui,
                    "BotGuard PO Token",
                    Some("Mint Proof-of-Origin tokens on demand via hidden WebView2 when yt-dlp fallback hits bot checks or 403."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_potoken_mode")
                            .width(190.0)
                            .selected_text(self.po_token_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in PoTokenMode::ALL {
                                    ui.selectable_value(
                                        &mut self.po_token_mode,
                                        mode,
                                        mode.label(),
                                    );
                                }
                            });
                    },
                );
                if self.po_token_mode != prev_pot {
                    let _ = self
                        .backend
                        .tx
                        .send(Request::SetPoTokenMode(self.po_token_mode));
                    self.toast(format!("BotGuard PO Token: {}", self.po_token_mode.label()));
                }
            }
            if m_audio_dev {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let devices = self
                    .mpv
                    .as_ref()
                    .map(|m| m.audio_devices())
                    .unwrap_or_default();
                let current_label = devices
                    .iter()
                    .find(|(name, _)| name == &self.audio_device)
                    .map(|(_, desc)| desc.clone())
                    .unwrap_or_else(|| {
                        if self.audio_device == "auto" {
                            "System Default (Auto)".to_owned()
                        } else {
                            self.audio_device.clone()
                        }
                    });
                let prev_dev = self.audio_device.clone();
                settings_row(
                    ui,
                    "Audio output device",
                    Some("Follows Windows default output automatically when set to System Default (Auto)."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_audio_device")
                            .width(230.0)
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.audio_device,
                                    "auto".to_owned(),
                                    "System Default (Auto)",
                                );
                                for (name, desc) in &devices {
                                    if name == "auto" {
                                        continue;
                                    }
                                    ui.selectable_value(
                                        &mut self.audio_device,
                                        name.clone(),
                                        desc,
                                    );
                                }
                            });
                        if settings_pill_btn(ui, "Reload", None)
                            .on_hover_text("Rebind audio output to current Windows device")
                            .clicked()
                        {
                            self.reload_audio_devices_all();
                            self.toast("Audio output reloaded");
                        }
                    },
                );
                if self.audio_device != prev_dev {
                    self.reload_audio_devices_all();
                    self.toast("Audio output updated");
                }
            }
            if m_loudnorm {
                if count > 0 {
                    settings_divider(ui);
                }
                let prev_ln = self.loudnorm_enabled;
                let prev_eq = self.eq_preset;
                settings_row(
                    ui,
                    "Loudness normalization (loudnorm)",
                    Some("Balance quiet speech and loud videos using libmpv EBU R128 loudness normalization."),
                    |ui| {
                        settings_toggle(ui, &mut self.loudnorm_enabled, "loudnorm_enabled");
                    },
                );
                settings_divider(ui);
                settings_row(
                    ui,
                    "Equalizer preset",
                    Some("Multi-band audio EQ applied live across playback tabs."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_eq_preset")
                            .width(170.0)
                            .selected_text(self.eq_preset.label())
                            .show_ui(ui, |ui| {
                                for preset in crate::model::EqPreset::ALL {
                                    ui.selectable_value(
                                        &mut self.eq_preset,
                                        preset,
                                        preset.label(),
                                    );
                                }
                            });
                    },
                );
                if self.loudnorm_enabled != prev_ln || self.eq_preset != prev_eq {
                    self.apply_audio_filters_all();
                    self.toast(format!(
                        "Audio: {} · Loudnorm {}",
                        self.eq_preset.label(),
                        if self.loudnorm_enabled { "On" } else { "Off" }
                    ));
                }
            }
        });
        true
    }

    fn draw_settings_appearance_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let backdrop_supported = crate::win_shell::windows_backdrop_supported();
        let m_mat = backdrop_supported
            && settings_match(words, group, "Window material theme acrylic mica solid dark glass");
        let m_amb = settings_match(
            words,
            group,
            "Ambient mode background video ambilight live blur soft tiled repeat wallpaper",
        );
        let m_amb_op = self.ambient_mode != AmbientMode::Off
            && settings_match(words, group, "Ambient background strength opacity intensity");
        let m_glow = settings_match(
            words,
            group,
            "Player ambient light cinema glow behind video watch",
        );
        let m_spec = settings_match(
            words,
            group,
            "Audio-only spectrum visualizer theme bars neon wave led audio",
        );
        let m_sub_sz = settings_match(words, group, "Caption font size subtitles");
        let m_sub_op = settings_match(words, group, "Caption background opacity subtitles");
        let m_aot = settings_match(words, group, "Always on Top window pin");
        let m_close_tray = settings_match(words, group, "Close button system tray");
        let m_min_tray = settings_match(words, group, "Minimize button system tray");

        if !m_mat
            && !m_amb
            && !m_amb_op
            && !m_glow
            && !m_spec
            && !m_sub_sz
            && !m_sub_op
            && !m_aot
            && !m_close_tray
            && !m_min_tray
        {
            return false;
        }

        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_mat {
                count += 1;
                let prev = self.window_material;
                settings_row(
                    ui,
                    "Window material",
                    Some("Windows 11 translucent backdrop style (Acrylic / Mica) applied live."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_window_material")
                            .width(155.0)
                            .selected_text(self.window_material.label())
                            .show_ui(ui, |ui| {
                                for m in WindowMaterial::ALL {
                                    ui.selectable_value(&mut self.window_material, m, m.label());
                                }
                            });
                    },
                );
                if self.window_material != prev {
                    self.toast(format!("Theme material: {}", self.window_material.label()));
                }
            }
            if m_amb {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Ambient background",
                    Some("Video Ambilight syncs live to playing video frames; Soft Blur & Tiled use smooth artwork."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_ambient_mode")
                            .width(155.0)
                            .selected_text(self.ambient_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in AmbientMode::ALL {
                                    ui.selectable_value(&mut self.ambient_mode, mode, mode.label());
                                }
                            });
                    },
                );
            }
            if m_amb_op {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Ambient intensity",
                    Some("How subtly the blurred artwork blends into the app backdrop."),
                    |ui| {
                        let mut pct = (self.ambient_opacity * 100.0).round() as u32;
                        ui.label(
                            RichText::new(format!("{pct}%"))
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        if ui
                            .add(egui::Slider::new(&mut pct, 5..=70).show_value(false))
                            .changed()
                        {
                            self.ambient_opacity = pct as f32 / 100.0;
                        }
                    },
                );
            }
            if m_glow {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Player ambient light",
                    Some("Soft animated YouTube-style ambient light bleeding smoothly behind the video player."),
                    |ui| {
                        settings_toggle(ui, &mut self.ambient_glow, "ambient_glow");
                    },
                );
            }
            if m_spec {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Audio-only spectrum visualizer",
                    Some("Real-time audio spectrum visualizer over the dimmed thumbnail in Audio-Only mode."),
                    |ui| {
                        settings_toggle(ui, &mut self.audio_spectrum_enabled, "audio_spectrum_enabled");
                    },
                );
                if self.audio_spectrum_enabled {
                    settings_divider(ui);
                    count += 1;
                    settings_row(
                        ui,
                        "Audio spectrum theme",
                        Some("Visual style of the reactive spectrum in Audio-Only mode."),
                        |ui| {
                            egui::ComboBox::from_id_salt("settings_spectrum_theme")
                                .width(155.0)
                                .selected_text(self.audio_spectrum_theme.label())
                                .show_ui(ui, |ui| {
                                    for th in crate::model::SpectrumTheme::ALL {
                                        ui.selectable_value(
                                            &mut self.audio_spectrum_theme,
                                            th,
                                            th.label(),
                                        );
                                    }
                                });
                        },
                    );
                }
            }
            let mut sub_changed = false;
            if m_sub_sz {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(ui, "Caption font size", None, |ui| {
                    ui.label(
                        RichText::new(format!("{} px", self.sub_font_size))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut self.sub_font_size, 24..=80).show_value(false))
                        .changed()
                    {
                        sub_changed = true;
                    }
                });
            }
            if m_sub_op {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(ui, "Caption background opacity", None, |ui| {
                    let mut pct = (self.sub_bg_opacity * 100.0).round() as u32;
                    ui.label(
                        RichText::new(format!("{pct}%"))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut pct, 0..=100).show_value(false))
                        .changed()
                    {
                        self.sub_bg_opacity = pct as f32 / 100.0;
                        sub_changed = true;
                    }
                });
                settings_divider(ui);
                let prev_c1 = self.sub_color;
                settings_row(ui, "Primary caption color", None, |ui| {
                    egui::ComboBox::from_id_salt("settings_sub_color")
                        .width(140.0)
                        .selected_text(self.sub_color.label())
                        .show_ui(ui, |ui| {
                            for c in crate::model::SubtitleColorPreset::ALL {
                                ui.selectable_value(&mut self.sub_color, c, c.label());
                            }
                        });
                });
                if self.sub_color != prev_c1 {
                    sub_changed = true;
                }
                settings_divider(ui);
                settings_row(ui, "Secondary caption font size (dual subs)", None, |ui| {
                    ui.label(
                        RichText::new(format!("{} px", self.sec_sub_font_size))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut self.sec_sub_font_size, 20..=72).show_value(false))
                        .changed()
                    {
                        sub_changed = true;
                    }
                });
                settings_divider(ui);
                let prev_c2 = self.sec_sub_color;
                settings_row(ui, "Secondary caption color & backdrop", None, |ui| {
                    let mut sec_pct = (self.sec_sub_bg_opacity * 100.0).round() as u32;
                    if ui
                        .add(egui::Slider::new(&mut sec_pct, 0..=100).show_value(false))
                        .changed()
                    {
                        self.sec_sub_bg_opacity = sec_pct as f32 / 100.0;
                        sub_changed = true;
                    }
                    egui::ComboBox::from_id_salt("settings_sec_sub_color")
                        .width(130.0)
                        .selected_text(self.sec_sub_color.label())
                        .show_ui(ui, |ui| {
                            for c in crate::model::SubtitleColorPreset::ALL {
                                ui.selectable_value(&mut self.sec_sub_color, c, c.label());
                            }
                        });
                });
                if self.sec_sub_color != prev_c2 {
                    sub_changed = true;
                }
            }
            if sub_changed {
                self.apply_subtitle_style_all();
            }
            if m_aot {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let mut aot = self.always_on_top;
                let ctx = ui.ctx().clone();
                settings_row(
                    ui,
                    "Keep window Always on Top",
                    Some("Pin the main yt-rust window above all other windows."),
                    |ui| {
                        if settings_toggle(ui, &mut aot, "always_on_top") {
                            self.set_always_on_top(&ctx, aot);
                        }
                    },
                );
            }
            if m_close_tray {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Close to system tray",
                    Some("Close button hides window to tray (use tray menu -> Quit to exit)."),
                    |ui| {
                        settings_toggle(ui, &mut self.close_to_tray, "close_to_tray");
                    },
                );
            }
            if m_min_tray {
                if count > 0 {
                    settings_divider(ui);
                }
                settings_row(
                    ui,
                    "Minimize to system tray",
                    Some("Minimize button sends window to the Windows notification area."),
                    |ui| {
                        settings_toggle(ui, &mut self.minimize_to_tray, "minimize_to_tray");
                    },
                );
            }
        });
        true
    }

    fn draw_settings_engine_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_dl = settings_match(words, group, "Download folder offline directory open reset");
        let m_hw = settings_match(
            words,
            group,
            "Hardware decoding hwdec libmpv video engine auto-copy software",
        );
        let m_mpv = settings_match(words, group, "libmpv-2.dll status download video engine");
        let m_tools = settings_match(
            words,
            group,
            "yt-dlp ejs cipher solver update fallback playback engine",
        );
        if !m_dl && !m_hw && !m_mpv && !m_tools {
            return false;
        }
        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_dl {
                count += 1;
                let default_dir = ytdlp::default_downloads_dir(&self.backend.data_dir);
                let active_dir = self.effective_download_dir();
                ui.label(
                    RichText::new("Download folder")
                        .font(theme::medium(14.0))
                        .color(Color32::WHITE),
                );
                ui.label(
                    RichText::new("Leave empty to use the default app downloads directory.")
                        .font(theme::regular(12.0))
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let edit_w = (ui.available_width() - 210.0).max(160.0);
                    ui.add_sized(
                        Vec2::new(edit_w, 30.0),
                        egui::TextEdit::singleline(&mut self.download_dir)
                            .hint_text(default_dir.display().to_string()),
                    );
                    if !self.download_dir.trim().is_empty() && ui.button("Reset").clicked() {
                        self.download_dir.clear();
                    }
                    if settings_pill_btn(ui, "Open folder", Some(icon::FOLDER_OPEN)).clicked() {
                        let _ = std::fs::create_dir_all(&active_dir);
                        #[cfg(windows)]
                        let _ = std::process::Command::new("explorer").arg(&active_dir).spawn();
                        #[cfg(target_os = "macos")]
                        let _ = std::process::Command::new("open").arg(&active_dir).spawn();
                        #[cfg(all(unix, not(target_os = "macos")))]
                        let _ = std::process::Command::new("xdg-open").arg(&active_dir).spawn();
                    }
                });
            }
            if m_hw {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev = self.hwdec_mode;
                settings_row(
                    ui,
                    "Hardware decoding (hwdec)",
                    Some("Use GPU decoding when supported or fall back to CPU stability."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_hwdec")
                            .width(260.0)
                            .selected_text(self.hwdec_mode.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.hwdec_mode,
                                    HwdecMode::AutoCopy,
                                    HwdecMode::AutoCopy.label(),
                                );
                                ui.selectable_value(
                                    &mut self.hwdec_mode,
                                    HwdecMode::Software,
                                    HwdecMode::Software.label(),
                                );
                            });
                    },
                );
                if self.hwdec_mode != prev {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_hwdec(self.hwdec_mode);
                    }
                    self.toast(format!("hwdec: {}", self.hwdec_mode.mpv_value()));
                }
            }
            if m_mpv {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let discovered_dll = crate::mpv::find_libmpv(&self.backend.data_dir);
                let mpv_ready = self.mpv.is_some() || discovered_dll.is_some();
                let status_desc = if let Some(mpv) = &self.mpv {
                    if mpv.is_audio_only() {
                        format!("Active (Audio-Only headless): {}", mpv.dll_path.display())
                    } else {
                        format!("Active: {}", mpv.dll_path.display())
                    }
                } else if let Some(path) = discovered_dll {
                    format!("Standby (loaded on demand): {}", path.display())
                } else {
                    self.mpv_error
                        .as_deref()
                        .unwrap_or("libmpv-2.dll is not installed yet.")
                        .to_owned()
                };
                settings_row(ui, "libmpv Engine", Some(&status_desc), |ui| {
                    if mpv_ready {
                        ui.colored_label(Color32::from_rgb(110, 215, 135), "Ready");
                    } else if self.downloading_mpv {
                        ui.spinner();
                    } else if settings_pill_btn(ui, "Download libmpv-2.dll", Some(icon::DOWNLOAD))
                        .clicked()
                    {
                        self.downloading_mpv = true;
                        let _ = self.backend.tx.send(Request::DownloadLibmpv);
                    }
                });
            }
            if m_tools {
                if count > 0 {
                    settings_divider(ui);
                }
                let tools_desc = self
                    .stream_tools_status
                    .clone()
                    .unwrap_or_else(|| {
                        format!(
                            "EJS solver: {} · yt-dlp: {}",
                            crate::jsc::Solver::active_version_label(&self.backend.data_dir),
                            ytdlp::installed_ytdlp_label(&self.backend.data_dir)
                        )
                    });
                settings_row(
                    ui,
                    "Stream Solver & yt-dlp",
                    Some(&tools_desc),
                    |ui| {
                        if self.updating_stream_tools {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Updating...")
                                        .font(theme::regular(12.0))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                        } else if settings_pill_btn(
                            ui,
                            "Update yt-dlp & Solver",
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                        {
                            self.updating_stream_tools = true;
                            self.stream_tools_status =
                                Some("Downloading latest yt-dlp/ejs solver and yt-dlp...".to_owned());
                            let _ = self.backend.tx.send(Request::UpdateStreamTools);
                        }
                    },
                );
            }
        });
        true
    }

    fn draw_settings_connections_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_sb = settings_match(
            words,
            group,
            "SponsorBlock auto-skip sponsor intro outro interaction preview filler music highlight whitelist undo",
        );
        let m_da = settings_match(
            words,
            group,
            "DeArrow clickbait titles thumbnails branding feed cards original",
        );
        let m_ryd = settings_match(words, group, "Return YouTube Dislike counts RYD");
        if !m_sb && !m_da && !m_ryd {
            return false;
        }
        settings_group_frame(
            ui,
            group,
            Some("Optional privacy-friendly third-party enhancements."),
            |ui| {
                let mut count = 0usize;
                if m_sb {
                    count += 1;
                    let active_watch_id = self
                        .watch
                        .as_ref()
                        .map(|w| w.id.clone())
                        .filter(|id| !id.starts_with("local:"));
                    let status_sub = if !self.sponsorblock_enabled {
                        "Skip or highlight crowd-sourced sponsors, intros, outros, and reminders."
                            .to_owned()
                    } else {
                        let api_hint = match self.sponsorblock_last_ok {
                            Some(true) => "API connected",
                            Some(false) => "Last API fetch failed (click Retry)",
                            None => "Ready",
                        };
                        let active_rules = SponsorCategory::ALL
                            .iter()
                            .filter(|&&c| self.sponsor_action(c) != SponsorAction::Off)
                            .count();
                        if active_watch_id.is_some() {
                            format!(
                                "{api_hint} · {active_rules} categories active · {} segments on current video",
                                self.sponsor_segments.len()
                            )
                        } else {
                            format!("{api_hint} · {active_rules} categories active")
                        }
                    };

                    let mut sb_toggled = false;
                    let mut sb_retry = false;
                    settings_row(ui, "SponsorBlock", Some(&status_sub), |ui| {
                        sb_toggled = settings_toggle(ui, &mut self.sponsorblock_enabled, "sb_enabled");
                        if self.sponsorblock_enabled && active_watch_id.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Retry", None).clicked() {
                                sb_retry = true;
                            }
                        }
                    });
                    if (sb_toggled && self.sponsorblock_enabled) || sb_retry {
                        if let Some(vid) = active_watch_id.as_deref() {
                            self.request_community_meta(vid, true, false);
                            if sb_retry {
                                self.toast("Refreshing SponsorBlock segments...");
                            }
                        }
                    }

                    if self.sponsorblock_enabled {
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(Color32::from_white_alpha(7))
                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
                            .corner_radius(12)
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // Header + quick presets
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Category rules")
                                            .font(theme::semibold(12.5))
                                            .color(theme::TEXT),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Colors match seekbar markers")
                                            .font(theme::regular(11.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if sb_preset_chip(ui, "Seekbar only") {
                                            for &cat in SponsorCategory::ALL {
                                                self.sponsorblock_rules
                                                    .insert(cat, SponsorAction::SeekbarOnly);
                                            }
                                        }
                                        if sb_preset_chip(ui, "All auto") {
                                            for &cat in SponsorCategory::ALL {
                                                self.sponsorblock_rules.insert(
                                                    cat,
                                                    if cat.is_poi() {
                                                        SponsorAction::SeekbarOnly
                                                    } else {
                                                        SponsorAction::AutoSkip
                                                    },
                                                );
                                            }
                                        }
                                        if sb_preset_chip(ui, "Recommended") {
                                            self.sponsorblock_rules =
                                                SponsorCategory::default_rules();
                                        }
                                    });
                                });

                                ui.add_space(8.0);
                                let narrow = ui.available_width() < 520.0;
                                for (idx, &cat) in SponsorCategory::ALL.iter().enumerate() {
                                    if idx > 0 {
                                        ui.add_space(5.0);
                                        let (sep_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            sep_rect,
                                            0.0,
                                            Color32::from_white_alpha(12),
                                        );
                                        ui.add_space(5.0);
                                    }
                                    let cur = self.sponsor_action(cat);
                                    let [r, g, b] = cat.color_rgb();
                                    let dot_col = Color32::from_rgb(r, g, b);
                                    let allowed = SponsorAction::allowed_for(cat);

                                    let draw_cat_info = |ui: &mut egui::Ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let (dot_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(10.0, 14.0),
                                                Sense::hover(),
                                            );
                                            let dim = if cur == SponsorAction::Off { 0.35 } else { 1.0 };
                                            ui.painter().circle_filled(
                                                dot_rect.center(),
                                                4.5,
                                                dot_col.gamma_multiply(dim),
                                            );
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.label(
                                                    RichText::new(cat.label())
                                                        .font(theme::medium(12.5))
                                                        .color(if cur == SponsorAction::Off {
                                                            theme::TEXT_DIM
                                                        } else {
                                                            theme::TEXT
                                                        }),
                                                );
                                                ui.label(
                                                    RichText::new(cat.description())
                                                        .font(theme::regular(11.0))
                                                        .color(theme::TEXT_DIM),
                                                );
                                            });
                                        });
                                    };

                                    let mut next_action = cur;
                                    let draw_segmented = |ui: &mut egui::Ui, selected: &mut SponsorAction| {
                                        Frame::new()
                                            .fill(Color32::from_black_alpha(68))
                                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
                                            .corner_radius(8)
                                            .inner_margin(Margin::symmetric(3, 2))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    for &opt in allowed {
                                                        let active = *selected == opt;
                                                        let fill = if active {
                                                            if opt == SponsorAction::Off {
                                                                Color32::from_white_alpha(28)
                                                            } else {
                                                                Color32::from_rgba_unmultiplied(
                                                                    r, g, b, 52,
                                                                )
                                                            }
                                                        } else {
                                                            Color32::TRANSPARENT
                                                        };
                                                        let stroke = if active {
                                                            if opt == SponsorAction::Off {
                                                                Stroke::new(
                                                                    1.0,
                                                                    Color32::from_white_alpha(55),
                                                                )
                                                            } else {
                                                                Stroke::new(
                                                                    1.0,
                                                                    dot_col.gamma_multiply(0.85),
                                                                )
                                                            }
                                                        } else {
                                                            Stroke::NONE
                                                        };
                                                        let txt_col = if active {
                                                            Color32::WHITE
                                                        } else {
                                                            theme::TEXT_DIM
                                                        };
                                                        let btn = ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(opt.short_label())
                                                                        .font(if active {
                                                                            theme::semibold(11.0)
                                                                        } else {
                                                                            theme::medium(11.0)
                                                                        })
                                                                        .color(txt_col),
                                                                )
                                                                .fill(fill)
                                                                .stroke(stroke)
                                                                .corner_radius(6)
                                                                .min_size(Vec2::new(44.0, 22.0)),
                                                            )
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text(opt.label());
                                                        if btn.clicked() {
                                                            *selected = opt;
                                                        }
                                                    }
                                                });
                                            });
                                    };

                                    if narrow {
                                        draw_cat_info(ui);
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(18.0);
                                            draw_segmented(ui, &mut next_action);
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            draw_cat_info(ui);
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    draw_segmented(ui, &mut next_action);
                                                },
                                            );
                                        });
                                    }
                                    if next_action != cur {
                                        self.sponsorblock_rules.insert(cat, next_action);
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        settings_row(
                            ui,
                            "Skip in background tabs",
                            Some("Auto-skip matching segments in unpaused background tabs (podcasts & music)."),
                            |ui| {
                                settings_toggle(ui, &mut self.sponsorblock_skip_bg, "sb_skip_bg");
                            },
                        );
                        ui.add_space(6.0);
                        settings_row(
                            ui,
                            "On-player skip notice with Undo",
                            Some("Show a floating Undo pill after skipping so you can jump back with one click."),
                            |ui| {
                                settings_toggle(
                                    ui,
                                    &mut self.sponsorblock_show_undo,
                                    "sb_show_undo",
                                );
                            },
                        );

                        // Channel whitelist controls
                        ui.add_space(8.0);
                        let cur_channel = self
                            .watch
                            .as_ref()
                            .filter(|w| !w.id.starts_with("local:") && !w.channel.trim().is_empty())
                            .map(|w| (w.channel_id.clone(), w.channel.clone()));
                        settings_row(
                            ui,
                            "Whitelisted channels",
                            Some("Skip nothing on channels you want to support directly."),
                            |ui| {
                                if let Some((cid, cname)) = &cur_channel {
                                    let cid_str = cid.as_deref().unwrap_or("");
                                    let already =
                                        self.is_channel_whitelisted_for_sb(cid.as_deref(), cname);
                                    if already {
                                        if settings_pill_btn(
                                            ui,
                                            &format!("Unwhitelist {}", truncate_label(cname, 18)),
                                            Some(icon::X),
                                        )
                                        .clicked()
                                        {
                                            self.sponsorblock_whitelist.retain(|e| {
                                                !e.eq_ignore_ascii_case(cname)
                                                    && (cid_str.is_empty()
                                                        || !e.eq_ignore_ascii_case(cid_str))
                                            });
                                        }
                                    } else if settings_pill_btn(
                                        ui,
                                        &format!("+ Whitelist {}", truncate_label(cname, 18)),
                                        None,
                                    )
                                    .clicked()
                                    {
                                        self.sponsorblock_whitelist.push(cname.clone());
                                    }
                                }
                            },
                        );
                        if !self.sponsorblock_whitelist.is_empty() {
                            ui.add_space(4.0);
                            let mut remove_idx: Option<usize> = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for (idx, name) in self.sponsorblock_whitelist.iter().enumerate() {
                                    let chip = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("{name}  ×"))
                                                    .font(theme::medium(11.5))
                                                    .color(theme::TEXT),
                                            )
                                            .fill(Color32::from_white_alpha(14))
                                            .stroke(Stroke::new(
                                                1.0,
                                                Color32::from_white_alpha(24),
                                            ))
                                            .corner_radius(14)
                                            .min_size(Vec2::new(0.0, 24.0)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Click to remove from whitelist");
                                    if chip.clicked() {
                                        remove_idx = Some(idx);
                                    }
                                }
                            });
                            if let Some(i) = remove_idx {
                                self.sponsorblock_whitelist.remove(i);
                            }
                        }
                    }
                }
                if m_da {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    let mut changed = false;
                    let mut refresh_da = false;
                    let cur_vid = self
                        .watch
                        .as_ref()
                        .filter(|w| !w.id.starts_with("local:"))
                        .map(|w| (w.id.clone(), w.title.clone()));
                    let da_sub = if self.dearrow_enabled {
                        if let Some((vid, orig_title)) = &cur_vid {
                            if self.dearrow_inflight.contains(vid) {
                                "Crowd-sourced non-clickbait branding · Fetching current video..."
                                    .to_owned()
                            } else if self.dearrow_has_title(vid, orig_title) {
                                if self.dearrow_show_original.contains(vid) {
                                    "Active · Showing original title for current video".to_owned()
                                } else {
                                    "Active · Current video title replaced by DeArrow".to_owned()
                                }
                            } else if !self.dearrow_cache.is_empty() {
                                format!(
                                    "Crowd-sourced non-clickbait branding · {} cached lookups",
                                    self.dearrow_cache.len()
                                )
                            } else {
                                "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                                    .to_owned()
                            }
                        } else if !self.dearrow_cache.is_empty() {
                            format!(
                                "Crowd-sourced non-clickbait branding · {} cached lookups",
                                self.dearrow_cache.len()
                            )
                        } else {
                            "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                                .to_owned()
                        }
                    } else {
                        "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                            .to_owned()
                    };
                    settings_row(ui, "DeArrow", Some(&da_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.dearrow_enabled, "dearrow");
                        if self.dearrow_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Refresh", None).clicked() {
                                refresh_da = true;
                            }
                        }
                    });
                    if self.dearrow_enabled {
                        ui.add_space(6.0);
                        let mut sub_changed = false;
                        settings_row(
                            ui,
                            "Replace titles",
                            Some("Use crowd-sourced non-clickbait titles on Watch, tabs, and feeds."),
                            |ui| {
                                sub_changed |=
                                    settings_toggle(ui, &mut self.dearrow_titles, "dearrow_titles");
                            },
                        );
                        ui.add_space(4.0);
                        settings_row(
                            ui,
                            "Replace thumbnails",
                            Some("Swap clickbait thumbnails with real video frames from DeArrow."),
                            |ui| {
                                sub_changed |= settings_toggle(
                                    ui,
                                    &mut self.dearrow_thumbnails,
                                    "dearrow_thumbnails",
                                );
                            },
                        );
                        ui.add_space(4.0);
                        settings_row(
                            ui,
                            "Apply on feed cards",
                            Some("Look up DeArrow branding for visible cards on Home, Subscriptions, Search & Up Next."),
                            |ui| {
                                sub_changed |= settings_toggle(
                                    ui,
                                    &mut self.dearrow_feed_cards,
                                    "dearrow_feed_cards",
                                );
                            },
                        );
                        if (changed || sub_changed || refresh_da) && self.dearrow_any_active() {
                            if let Some((vid, _)) = cur_vid {
                                self.request_community_meta_ex(&vid, false, refresh_da, false);
                            }
                        }
                    }
                }
                if m_ryd {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    let mut changed = false;
                    let mut refresh_ryd = false;
                    let cur_vid = self
                        .watch
                        .as_ref()
                        .map(|w| (w.id.clone(), w.dislikes_text.clone()))
                        .filter(|(id, _)| !id.starts_with("local:"));
                    let ryd_sub = if self.ryd_enabled {
                        if let Some((vid, cur_dislikes)) = &cur_vid {
                            if let Some(d) = cur_dislikes {
                                format!("Showing estimated dislike counts · Current video: {d}")
                            } else if self.ryd_inflight.contains(vid) {
                                "Showing estimated dislike counts · Fetching current video..."
                                    .to_owned()
                            } else {
                                "Show estimated dislike counts beside the Dislike button (works on Watch, Tabs & Shorts).".to_owned()
                            }
                        } else {
                            "Show estimated dislike counts beside the Dislike button (works on Watch, Tabs & Shorts).".to_owned()
                        }
                    } else {
                        "Show estimated dislike counts beside the Dislike button.".to_owned()
                    };
                    settings_row(ui, "Return YouTube Dislike", Some(&ryd_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.ryd_enabled, "ryd");
                        if self.ryd_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Refresh", None).clicked() {
                                refresh_ryd = true;
                            }
                        }
                    });
                    if changed || refresh_ryd {
                        if self.ryd_enabled {
                            let mut open_ids: Vec<String> = Vec::new();
                            if let Some(w) = &mut self.watch {
                                if !w.id.starts_with("local:") {
                                    if !refresh_ryd {
                                        if let Some(cached) = self.ryd_cache.get(&w.id) {
                                            w.dislikes_text = Some(cached.clone());
                                        } else {
                                            open_ids.push(w.id.clone());
                                        }
                                    } else {
                                        self.ryd_cache.remove(&w.id);
                                        self.ryd_inflight.remove(&w.id);
                                        open_ids.push(w.id.clone());
                                    }
                                }
                            }
                            for slot in &mut self.bg_player_tabs {
                                if let Some(w) = &mut slot.watch {
                                    if !w.id.starts_with("local:") {
                                        if let Some(cached) = self.ryd_cache.get(&w.id) {
                                            w.dislikes_text = Some(cached.clone());
                                        } else {
                                            open_ids.push(w.id.clone());
                                        }
                                    }
                                }
                            }
                            if let Some(w) = &mut self.shorts_slot.watch {
                                if !w.id.starts_with("local:") {
                                    if let Some(cached) = self.ryd_cache.get(&w.id) {
                                        w.dislikes_text = Some(cached.clone());
                                    } else {
                                        open_ids.push(w.id.clone());
                                    }
                                }
                            }
                            for vid in open_ids {
                                self.request_community_meta(&vid, false, true);
                            }
                            if refresh_ryd {
                                self.toast("Refreshing dislike count...");
                            }
                        } else {
                            if let Some(w) = &mut self.watch {
                                w.dislikes_text = None;
                            }
                            for slot in &mut self.bg_player_tabs {
                                if let Some(w) = &mut slot.watch {
                                    w.dislikes_text = None;
                                }
                            }
                            if let Some(w) = &mut self.shorts_slot.watch {
                                w.dislikes_text = None;
                            }
                        }
                    }
                }
            },
        );
        true
    }

    fn draw_settings_shortcuts_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let slots: Vec<crate::model::ShortcutSlot> = crate::model::ShortcutSlot::ALL
            .iter()
            .copied()
            .filter(|slot| {
                let hay = format!(
                    "{} {}",
                    slot.label(),
                    self.shortcuts.get(*slot).display()
                );
                settings_match(words, group, &hay)
            })
            .collect();
        if slots.is_empty() {
            return false;
        }
        settings_group_frame(
            ui,
            group,
            Some("Click any shortcut pill and press a key combination (Esc cancels)."),
            |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if settings_pill_btn(ui, "Reset defaults", None).clicked() {
                            self.shortcuts = crate::model::ShortcutConfig::default();
                            self.rebinding_shortcut = None;
                            self.toast("Keyboard shortcuts reset to defaults");
                        }
                    });
                });
                ui.add_space(6.0);
                for (idx, slot) in slots.into_iter().enumerate() {
                    if idx > 0 {
                        settings_divider(ui);
                    }
                    let listening = self.rebinding_shortcut == Some(slot);
                    settings_row(ui, slot.label(), None, |ui| {
                        let label = if listening {
                            "Press key...".to_owned()
                        } else {
                            self.shortcuts.get(slot).display()
                        };
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .font(theme::medium(12.5))
                                .color(if listening {
                                    Color32::WHITE
                                } else {
                                    theme::TEXT
                                }),
                        )
                        .min_size(Vec2::new(112.0, 28.0))
                        .fill(if listening {
                            theme::YT_BLUE
                        } else if theme::is_translucent() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(8);
                        if ui.add(btn).clicked() {
                            self.rebinding_shortcut = if listening { None } else { Some(slot) };
                        }
                    });
                }
            },
        );
        true
    }
}

pub(super) fn settings_match(words: &[String], group: &str, text: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let hay = format!("{} {}", group.to_ascii_lowercase(), text.to_ascii_lowercase());
    words.iter().all(|w| hay.contains(w.as_str()))
}

fn settings_tab_icon(tab: SettingsTab) -> char {
    match tab {
        SettingsTab::Account => icon::CIRCLE_USER,
        SettingsTab::Playback => icon::PLAY,
        SettingsTab::Appearance => icon::SPARKLES,
        SettingsTab::Engine => icon::SETTINGS,
        SettingsTab::Connections => icon::LINK,
        SettingsTab::Shortcuts => icon::COMPASS,
    }
}

fn settings_group_icon(title: &str) -> char {
    match title {
        "Account" => icon::CIRCLE_USER,
        "Playback" => icon::PLAY,
        "Appearance" => icon::SPARKLES,
        "Engine & Storage" | "Engine" => icon::SETTINGS,
        "Connections" => icon::LINK,
        "Shortcuts" => icon::COMPASS,
        _ => icon::SETTINGS,
    }
}

fn settings_group_frame(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(theme::card_fill())
        .stroke(Stroke::new(1.0, theme::card_stroke()))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (badge_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    8.0,
                    theme::YT_BLUE.gamma_multiply(0.16),
                );
                theme::draw_icon_centered(
                    ui.painter(),
                    badge_rect.center(),
                    settings_group_icon(title),
                    15.0,
                    theme::YT_BLUE,
                );
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(title)
                            .font(theme::semibold(15.5))
                            .color(Color32::WHITE),
                    );
                    if let Some(sub) = subtitle {
                        ui.label(
                            RichText::new(sub)
                                .font(theme::regular(12.0))
                                .color(theme::TEXT_DIM),
                        );
                    }
                });
            });
            settings_divider(ui);
            add(ui);
        });
}

fn settings_divider(ui: &mut egui::Ui) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let line_col = if theme::is_translucent() {
        Color32::from_white_alpha(20)
    } else {
        Color32::from_rgb(42, 42, 46)
    };
    ui.painter().rect_filled(rect, 0.0, line_col);
    ui.add_space(10.0);
}

fn settings_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width();
    if total_w < 500.0 {
        // Fluid vertical stack on narrow windows so controls never clip or overlap
        ui.vertical(|ui| {
            ui.set_width(total_w);
            ui.label(
                RichText::new(title)
                    .font(theme::medium(13.5))
                    .color(Color32::WHITE),
            );
            if let Some(d) = desc {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(d)
                        .font(theme::regular(12.0))
                        .color(theme::TEXT_DIM),
                );
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                control(ui);
            });
        });
        return;
    }

    let label_w = (total_w * 0.56).clamp(180.0, (total_w - 230.0).max(180.0));
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.label(
                    RichText::new(title)
                        .font(theme::medium(13.5))
                        .color(Color32::WHITE),
                );
                if let Some(d) = desc {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(d)
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                    );
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            control(ui);
        });
    });
}

fn settings_toggle(ui: &mut egui::Ui, value: &mut bool, id_salt: &str) -> bool {
    let desired = Vec2::new(40.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let clicked = resp.clicked();
    if clicked {
        *value = !*value;
    }
    let t = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("settings_switch", id_salt)),
        *value,
        0.16,
    );
    let off_col = if theme::is_translucent() {
        Color32::from_white_alpha(38)
    } else {
        theme::CHIP_HOVER
    };
    let on_col = theme::YT_BLUE;
    let fill = Color32::from_rgb(
        (off_col.r() as f32 + (on_col.r() as f32 - off_col.r() as f32) * t).round() as u8,
        (off_col.g() as f32 + (on_col.g() as f32 - off_col.g() as f32) * t).round() as u8,
        (off_col.b() as f32 + (on_col.b() as f32 - off_col.b() as f32) * t).round() as u8,
    );
    ui.painter().rect_filled(rect, 11.0, fill);
    let knob_x = rect.left() + 11.0 + t * (rect.width() - 22.0);
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
    clicked
}

pub(super) fn settings_pill_btn(ui: &mut egui::Ui, label: &str, ico: Option<char>) -> egui::Response {
    let text = match ico {
        Some(c) => format!("{c}  {label}"),
        None => label.to_owned(),
    };
    let fill = if theme::is_translucent() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        theme::CHIP
    };
    ui.add(
        egui::Button::new(RichText::new(text).font(theme::medium(12.5)).color(Color32::WHITE))
            .fill(fill)
            .stroke(Stroke::new(1.0, theme::card_stroke()))
            .corner_radius(16)
            .min_size(Vec2::new(86.0, 30.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

fn sb_preset_chip(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(theme::medium(11.0))
                .color(theme::TEXT),
        )
        .fill(Color32::from_white_alpha(12))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 22.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
