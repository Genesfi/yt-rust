//! Local Subscription Folders / Channel Groups.
//!
//! Users organize subscribed channels into custom folders (e.g. *Tech*, *Music*,
//! *Gaming*) stored locally in eframe storage (`channel_groups`). Each folder acts as a
//! filtered Subscriptions feed, and channels can be assigned from the All subscriptions
//! page, a channel's page, or from feed cards' channel rows.

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, Sense, Stroke,
    Vec2, pos2,
};

use crate::backend::Request;
use crate::model::{
    CHANNEL_GROUPS_MAX, ChannelGroup, ChannelGroupMember, new_channel_group_id,
    sanitize_channel_group_name,
};
use crate::theme::{self, icon};
use crate::ui::cards::{draw_menu_action_row, draw_menu_divider, draw_menu_option_row};
use crate::ui::state::ChannelGroupModal;
use crate::ui::{Page, YtApp};

use super::settings::settings_pill_btn;

/// Maximum extra Subscriptions feed pages fetched automatically to fill a sparse folder feed.
const FOLDER_AUTOLOAD_MAX_PAGES: u32 = 2;
/// A folder feed with fewer visible items than this keeps auto-paginating.
const FOLDER_AUTOLOAD_MIN_ITEMS: usize = 6;

/// Result of interacting with a channel's "Add to folder" menu.
pub(in crate::ui) enum FolderMenuAction {
    Toggle(String),
    NewFolder,
}

/// Draws the folder checklist for one channel inside an open popup.
pub(in crate::ui) fn draw_folder_menu(
    ui: &mut egui::Ui,
    groups: &[ChannelGroup],
    channel_id: &str,
) -> Option<FolderMenuAction> {
    let mut action = None;
    ui.set_width(232.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            RichText::new(crate::i18n::t("pages.folders.add_to_folder"))
                .font(theme::semibold(12.5))
                .color(theme::text_dim()),
        );
    });
    ui.add_space(2.0);
    if groups.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new(crate::i18n::t("pages.folders.no_folders_yet"))
                    .font(theme::regular(12.5))
                    .color(theme::text_faint()),
            );
        });
    }
    egui::ScrollArea::vertical()
        .id_salt(("folder_menu_scroll", channel_id))
        .max_height(260.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for g in groups {
                let label = format!("{}  ({})", g.name, g.channels.len());
                if draw_menu_option_row(ui, &label, g.contains_channel(channel_id), true) {
                    action = Some(FolderMenuAction::Toggle(g.id.clone()));
                }
            }
        });
    draw_menu_divider(ui);
    if draw_menu_action_row(
        ui,
        icon::LIST_PLUS,
        crate::i18n::t("pages.folders.new_folder_dots"),
        false,
    ) {
        action = Some(FolderMenuAction::NewFolder);
        ui.close();
    }
    action
}

impl YtApp {
    pub(in crate::ui) fn channel_group(&self, id: &str) -> Option<&ChannelGroup> {
        self.channel_groups.iter().find(|g| g.id == id)
    }

    /// Folder IDs that currently contain this channel.
    pub(in crate::ui) fn channel_group_names_for(&self, channel_id: &str) -> Vec<String> {
        self.channel_groups
            .iter()
            .filter(|g| g.contains_channel(channel_id))
            .map(|g| g.name.clone())
            .collect()
    }

    pub(in crate::ui) fn apply_folder_menu_action(
        &mut self,
        action: FolderMenuAction,
        member: ChannelGroupMember,
    ) {
        match action {
            FolderMenuAction::Toggle(gid) => {
                let display = if member.name.trim().is_empty() {
                    crate::i18n::t("nav.channel").to_owned()
                } else {
                    member.name.clone()
                };
                let Some(g) = self.channel_groups.iter_mut().find(|g| g.id == gid) else {
                    return;
                };
                let added = g.toggle_channel(member);
                let folder = g.name.clone();
                if added {
                    self.toast(crate::i18n::tf(
                        "pages.folders.added_to",
                        &[("channel", &display), ("folder", &folder)],
                    ));
                } else {
                    self.toast(crate::i18n::tf(
                        "pages.folders.removed_from",
                        &[("channel", &display), ("folder", &folder)],
                    ));
                }
                self.subs_group_autoload = 0;
                self.persist_channel_groups();
            }
            FolderMenuAction::NewFolder => {
                self.channel_group_modal = Some(ChannelGroupModal::Create {
                    name: String::new(),
                    member: Some(member),
                });
            }
        }
    }

    /// Creates a folder (optionally seeded with one channel). Returns the new folder ID.
    pub(in crate::ui) fn create_channel_group(
        &mut self,
        raw_name: &str,
        member: Option<ChannelGroupMember>,
    ) -> Result<String, &'static str> {
        let Some(name) = sanitize_channel_group_name(raw_name) else {
            return Err(crate::i18n::t("pages.folders.err_empty"));
        };
        if self
            .channel_groups
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(&name))
        {
            return Err(crate::i18n::t("pages.folders.err_exists"));
        }
        if self.channel_groups.len() >= CHANNEL_GROUPS_MAX {
            return Err(crate::i18n::t("pages.folders.err_limit"));
        }
        let id = new_channel_group_id(&self.channel_groups);
        let mut group = ChannelGroup {
            id: id.clone(),
            name,
            channels: Vec::new(),
        };
        if let Some(m) = member {
            group.toggle_channel(m);
        }
        self.channel_groups.push(group);
        self.persist_channel_groups();
        Ok(id)
    }

    pub(in crate::ui) fn rename_channel_group(
        &mut self,
        id: &str,
        raw_name: &str,
    ) -> Result<(), &'static str> {
        let Some(name) = sanitize_channel_group_name(raw_name) else {
            return Err(crate::i18n::t("pages.folders.err_empty"));
        };
        if self
            .channel_groups
            .iter()
            .any(|g| g.id != id && g.name.eq_ignore_ascii_case(&name))
        {
            return Err(crate::i18n::t("pages.folders.err_exists"));
        }
        if let Some(g) = self.channel_groups.iter_mut().find(|g| g.id == id) {
            g.name = name;
            self.persist_channel_groups();
        }
        Ok(())
    }

    pub(in crate::ui) fn delete_channel_group(&mut self, id: &str) {
        self.channel_groups.retain(|g| g.id != id);
        if self.subs_group.as_deref() == Some(id) {
            self.subs_group = None;
        }
        self.persist_channel_groups();
    }

    pub(in crate::ui) fn move_channel_group(&mut self, id: &str, delta: isize) {
        let Some(pos) = self.channel_groups.iter().position(|g| g.id == id) else {
            return;
        };
        let target = pos as isize + delta;
        if target < 0 || target as usize >= self.channel_groups.len() {
            return;
        }
        self.channel_groups.swap(pos, target as usize);
        self.persist_channel_groups();
    }

    /// Opens the Subscriptions feed filtered to a folder (`None` = all channels).
    pub(in crate::ui) fn open_subscriptions_group(&mut self, group: Option<String>) {
        if self.subs_group != group {
            self.subs_group = group;
            self.subs_group_autoload = 0;
        }
        self.open_subscriptions_feed();
    }

    /// Opens the searchable multi-select channel picker for `id` and ensures
    /// the user's subscribed channels list is loaded.
    pub(in crate::ui) fn open_manage_channel_group(&mut self, id: String) {
        if self.signed_in && self.all_subs_channels.is_empty() && !self.all_subs_loading {
            self.all_subs_loading = true;
            let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                params: None,
                continuation: None,
                append: false,
            });
        }
        self.channel_group_modal = Some(ChannelGroupModal::Manage {
            id,
            search: String::new(),
        });
    }

    /// Collects all known subscribed channels (from `all_subs_channels`, `guide_channels`,
    /// `subs_items`, and existing folder members), deduplicated by `channel_id`.
    fn collect_assignable_channels(&self, group: &ChannelGroup) -> Vec<(ChannelGroupMember, String)> {
        let mut seen = std::collections::HashSet::<String>::new();
        let mut out = Vec::new();
        let mut push = |cid: &str, name: &str, avatar: Option<&str>, handle: &str| {
            let cid = cid.trim();
            if cid.is_empty() {
                return;
            }
            let key = cid.to_ascii_lowercase();
            if !seen.insert(key) {
                return;
            }
            out.push((
                ChannelGroupMember {
                    channel_id: cid.to_owned(),
                    name: name.trim().to_owned(),
                    avatar_url: avatar.map(str::to_owned),
                },
                handle.trim().to_owned(),
            ));
        };
        for ch in &self.all_subs_channels {
            push(&ch.id, &ch.title, ch.avatar_url.as_deref(), &ch.handle);
        }
        for g in &self.guide_channels {
            push(&g.browse_id, &g.name, g.avatar_url.as_deref(), "");
        }
        for it in &self.subs_items {
            if let Some(cid) = it.channel_id.as_deref() {
                push(cid, &it.channel, it.channel_avatar_url.as_deref(), "");
            }
        }
        for m in &group.channels {
            push(&m.channel_id, &m.name, m.avatar_url.as_deref(), "");
        }
        out
    }

    /// Compact "folder" button showing the channel's folder memberships, with a checklist popup.
    pub(in crate::ui) fn draw_folder_button(
        &mut self,
        ui: &mut egui::Ui,
        member: ChannelGroupMember,
        compact: bool,
    ) -> egui::Response {
        let names = self.channel_group_names_for(&member.channel_id);
        let in_any = !names.is_empty();
        let resp = if compact {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            let fill = if resp.hovered() {
                theme::chip_hover()
            } else if in_any {
                theme::yt_blue().gamma_multiply(0.16)
            } else {
                theme::chip()
            };
            ui.painter().circle_filled(rect.center(), 16.0, fill);
            theme::draw_icon_centered(
                ui.painter(),
                rect.center(),
                icon::FOLDER_OPEN,
                14.5,
                if in_any { theme::yt_blue() } else { theme::text() },
            );
            resp
        } else {
            let label = match names.len() {
                0 => crate::i18n::t("pages.folders.add_to_folder").to_owned(),
                1 => names[0].clone(),
                n => {
                    let count = n.to_string();
                    crate::i18n::tf("pages.folders.n_folders", &[("count", &count)])
                }
            };
            ui.add(
                egui::Button::new(
                    RichText::new(format!("{}  {label}", icon::FOLDER_OPEN))
                        .font(theme::medium(12.5))
                        .color(if in_any { theme::yt_blue() } else { theme::text() }),
                )
                .fill(if in_any {
                    theme::yt_blue().gamma_multiply(0.14)
                } else {
                    theme::chip()
                })
                .corner_radius(18),
            )
        };
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let resp = if in_any {
            let joined = names.join(", ");
            resp.on_hover_text(crate::i18n::tf(
                "pages.folders.folders_list",
                &[("names", &joined)],
            ))
        } else {
            resp.on_hover_text(crate::i18n::t("pages.folders.add_tip"))
        };
        let groups = self.channel_groups.clone();
        let cid = member.channel_id.clone();
        let action = egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| draw_folder_menu(ui, &groups, &cid))
            .and_then(|r| r.inner);
        if let Some(act) = action {
            self.apply_folder_menu_action(act, member);
        }
        resp
    }

    /// Folder chip row shown on the Subscriptions feed page.
    pub(in crate::ui) fn draw_subs_group_bar(&mut self, ui: &mut egui::Ui) {
        if self
            .subs_group
            .as_deref()
            .is_some_and(|id| self.channel_group(id).is_none())
        {
            self.subs_group = None;
        }
        let mut select: Option<Option<String>> = None;
        let mut manage_id: Option<String> = None;
        let mut rename: Option<(String, String)> = None;
        let mut delete: Option<(String, String)> = None;
        let mut move_req: Option<(String, isize)> = None;
        let mut create = false;
        let n_groups = self.channel_groups.len();

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            let (ico_rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 26.0), Sense::hover());
            theme::draw_icon_centered(
                ui.painter(),
                ico_rect.center(),
                icon::FOLDER_OPEN,
                15.0,
                theme::text_dim(),
            );
            let chip = |ui: &mut egui::Ui, label: String, selected: bool| {
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::chip(), theme::text())
                };
                ui.add(
                    egui::Button::new(RichText::new(label).font(theme::medium(12.8)).color(text_col))
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
            };
            if chip(
                ui,
                crate::i18n::t("pages.folders.all_channels").to_owned(),
                self.subs_group.is_none(),
            )
            .clicked()
            {
                select = Some(None);
            }
            for (idx, g) in self.channel_groups.iter().enumerate() {
                let selected = self.subs_group.as_deref() == Some(g.id.as_str());
                let resp = chip(ui, format!("{}  {}", g.name, g.channels.len()), selected)
                    .on_hover_text(crate::i18n::t("pages.folders.chip_tip"));
                if resp.clicked() {
                    select = Some(Some(g.id.clone()));
                }
                resp.context_menu(|ui| {
                    ui.set_width(210.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if draw_menu_action_row(
                        ui,
                        icon::USER,
                        crate::i18n::t("pages.folders.manage_channels_dots"),
                        false,
                    ) {
                        manage_id = Some(g.id.clone());
                        ui.close();
                    }
                    if draw_menu_action_row(
                        ui,
                        icon::SETTINGS,
                        crate::i18n::t("common.rename"),
                        false,
                    ) {
                        rename = Some((g.id.clone(), g.name.clone()));
                        ui.close();
                    }
                    if idx > 0
                        && draw_menu_action_row(
                            ui,
                            icon::CHEVRON_LEFT,
                            crate::i18n::t("pages.folders.move_left"),
                            false,
                        )
                    {
                        move_req = Some((g.id.clone(), -1));
                        ui.close();
                    }
                    if idx + 1 < n_groups
                        && draw_menu_action_row(
                            ui,
                            icon::CHEVRON_RIGHT,
                            crate::i18n::t("pages.folders.move_right"),
                            false,
                        )
                    {
                        move_req = Some((g.id.clone(), 1));
                        ui.close();
                    }
                    draw_menu_divider(ui);
                    if draw_menu_action_row(
                        ui,
                        icon::TRASH_2,
                        crate::i18n::t("pages.folders.delete_folder"),
                        true,
                    ) {
                        delete = Some((g.id.clone(), g.name.clone()));
                        ui.close();
                    }
                });
            }
            if n_groups < CHANNEL_GROUPS_MAX
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(crate::i18n::t("pages.folders.new_folder"))
                                .font(theme::medium(12.8))
                                .color(theme::yt_blue()),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::t("pages.folders.new_folder_tip"))
                    .clicked()
            {
                create = true;
            }
        });

        if let Some(sel) = select {
            if self.subs_group != sel {
                self.subs_group = sel;
                self.subs_group_autoload = 0;
            }
        }
        if let Some(id) = manage_id {
            self.open_manage_channel_group(id);
        }
        if let Some((id, name)) = rename {
            self.channel_group_modal = Some(ChannelGroupModal::Rename { id, name });
        }
        if let Some((id, name)) = delete {
            self.channel_group_modal = Some(ChannelGroupModal::Delete { id, name });
        }
        if let Some((id, d)) = move_req {
            self.move_channel_group(&id, d);
        }
        if create {
            self.channel_group_modal = Some(ChannelGroupModal::Create {
                name: String::new(),
                member: None,
            });
        }

        if let Some(group) = self
            .subs_group
            .as_deref()
            .and_then(|id| self.channel_group(id))
            .cloned()
        {
            ui.add_space(6.0);
            self.draw_subs_group_members(ui, &group);
        }
    }

    /// Compact toolbar for the selected folder, with an optional collapsible member pill list.
    fn draw_subs_group_members(&mut self, ui: &mut egui::Ui, group: &ChannelGroup) {
        let mut open: Option<(String, String)> = None;
        let mut remove: Option<ChannelGroupMember> = None;
        let mut manage = false;
        let mut rename = false;
        let mut delete = false;
        let mut toggle_members = false;
        let members_open = self.subs_group_members_open && !group.channels.is_empty();
        Frame::new()
            .fill(theme::surface())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    let count_str = group.channels.len().to_string();
                    let header_lbl = if group.channels.len() == 1 {
                        crate::i18n::tf(
                            "pages.folders.header_count_one",
                            &[("name", &group.name), ("count", &count_str)],
                        )
                    } else {
                        crate::i18n::tf(
                            "pages.folders.header_count_many",
                            &[("name", &group.name), ("count", &count_str)],
                        )
                    };
                    ui.label(
                        RichText::new(header_lbl)
                            .font(theme::semibold(12.8))
                            .color(theme::text()),
                    );
                    if !group.channels.is_empty() {
                        let chev = if members_open {
                            icon::CHEVRON_UP
                        } else {
                            icon::CHEVRON_DOWN
                        };
                        let lbl = if members_open {
                            format!("{}  {chev}", crate::i18n::t("pages.folders.hide_channels"))
                        } else {
                            format!("{}  {chev}", crate::i18n::t("pages.folders.show_channels"))
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lbl)
                                        .font(theme::medium(12.0))
                                        .color(theme::text_dim()),
                                )
                                .fill(theme::chip())
                                .corner_radius(14),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            toggle_members = true;
                        }
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::LIST_PLUS,
                                    crate::i18n::t("pages.folders.manage_channels")
                                ))
                                .font(theme::medium(12.0))
                                .color(theme::yt_blue()),
                            )
                            .fill(theme::yt_blue().gamma_multiply(0.14))
                            .corner_radius(14),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(crate::i18n::t("pages.folders.manage_channels_tip"))
                        .clicked()
                    {
                        manage = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(crate::i18n::t("common.rename"))
                                    .font(theme::medium(12.0))
                                    .color(theme::text_dim()),
                            )
                            .fill(theme::chip())
                            .corner_radius(14),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        rename = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::TRASH_2,
                                    crate::i18n::t("common.delete")
                                ))
                                .font(theme::medium(12.0))
                                .color(Color32::from_rgb(240, 140, 140)),
                            )
                            .fill(Color32::from_rgba_unmultiplied(255, 72, 72, 22))
                            .corner_radius(14),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        delete = true;
                    }
                });
                if members_open {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for m in &group.channels {
                            let label = if m.name.trim().is_empty() {
                                m.channel_id.clone()
                            } else {
                                m.name.clone()
                            };
                            let font = theme::medium(12.0);
                            let text_w = ui
                                .painter()
                                .layout_no_wrap(label.clone(), font.clone(), theme::text())
                                .size()
                                .x
                                .min(160.0);
                            let size = Vec2::new(26.0 + 6.0 + text_w + 26.0, 28.0);
                            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                            let x_rect = egui::Rect::from_center_size(
                                pos2(rect.right() - 13.0, rect.center().y),
                                Vec2::splat(18.0),
                            );
                            let x_hover = ui.rect_contains_pointer(x_rect);
                            ui.painter().rect_filled(
                                rect,
                                14.0,
                                if resp.hovered() { theme::chip_hover() } else { theme::chip() },
                            );
                            let av = egui::Rect::from_center_size(
                                pos2(rect.left() + 15.0, rect.center().y),
                                Vec2::splat(22.0),
                            );
                            crate::ui::cards::paint_avatar_at(ui, av, m.avatar_url.as_deref(), &label);
                            let galley = ui.painter().layout(
                                label.clone(),
                                font,
                                theme::text(),
                                text_w,
                            );
                            let row1 = galley.rows.first().map(|r| r.rect().height()).unwrap_or(14.0);
                            ui.painter().galley(
                                pos2(av.right() + 6.0, rect.center().y - row1 * 0.5),
                                galley,
                                theme::text(),
                            );
                            if x_hover {
                                ui.painter().circle_filled(
                                    x_rect.center(),
                                    9.0,
                                    Color32::from_white_alpha(30),
                                );
                            }
                            theme::draw_icon_centered(
                                ui.painter(),
                                x_rect.center(),
                                icon::X,
                                11.0,
                                if x_hover { Color32::WHITE } else { theme::text_dim() },
                            );
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(if x_hover {
                                    crate::i18n::t("pages.folders.remove_from_folder")
                                } else {
                                    crate::i18n::t("pages.folders.open_channel")
                                });
                            if resp.clicked() {
                                if x_hover {
                                    remove = Some(m.clone());
                                } else {
                                    open = Some((m.channel_id.clone(), label.clone()));
                                }
                            }
                        }
                    });
                }
            });

        if toggle_members {
            self.subs_group_members_open = !self.subs_group_members_open;
        }

        if let Some(m) = remove {
            let gid = group.id.clone();
            self.apply_folder_menu_action(FolderMenuAction::Toggle(gid), m);
        }
        if let Some((cid, name)) = open {
            self.open_channel(cid, name);
        } else if manage {
            self.open_manage_channel_group(group.id.clone());
        } else if rename {
            self.channel_group_modal = Some(ChannelGroupModal::Rename {
                id: group.id.clone(),
                name: group.name.clone(),
            });
        } else if delete {
            self.channel_group_modal = Some(ChannelGroupModal::Delete {
                id: group.id.clone(),
                name: group.name.clone(),
            });
        }
    }

    /// Keeps fetching Subscriptions feed pages while a folder feed is sparse.
    pub(in crate::ui) fn subs_group_autoload_tick(&mut self, visible: usize) {
        let Some(group) = self.subs_group.as_deref().and_then(|id| self.channel_group(id)) else {
            return;
        };
        if group.channels.is_empty()
            || visible >= FOLDER_AUTOLOAD_MIN_ITEMS
            || self.subs_loading
            || self.subs_group_autoload >= FOLDER_AUTOLOAD_MAX_PAGES
        {
            return;
        }
        let Some(cont) = self.subs_continuation.clone() else {
            return;
        };
        self.subs_group_autoload += 1;
        self.subs_loading = true;
        let _ = self.backend.tx.send(Request::LoadSubscriptions {
            continuation: Some(cont),
        });
    }

    pub(in crate::ui) fn draw_channel_group_modals(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.channel_group_modal.clone() else {
            return;
        };
        let mut open = true;
        let mut next: Option<Option<ChannelGroupModal>> = None;
        let mut open_manage_id: Option<String> = None;
        let title = match &modal {
            ChannelGroupModal::Create { .. } => crate::i18n::t("pages.folders.modal_create"),
            ChannelGroupModal::Rename { .. } => crate::i18n::t("pages.folders.modal_rename"),
            ChannelGroupModal::Manage { .. } => crate::i18n::t("pages.folders.modal_manage"),
            ChannelGroupModal::Delete { .. } => crate::i18n::t("pages.folders.modal_delete"),
        };
        let screen_rect = ctx.content_rect();
        let (modal_w, modal_h) = match &modal {
            ChannelGroupModal::Manage { .. } => (
                500.0_f32.min((screen_rect.width() - 32.0).max(320.0)),
                (screen_rect.height() * 0.72).clamp(420.0, 600.0),
            ),
            _ => (360.0, 0.0),
        };
        let mut win = egui::Window::new(title)
            .id(egui::Id::unique("channel_group_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO);
        if modal_h > 0.0 {
            win = win.fixed_size(Vec2::new(modal_w, modal_h));
        } else {
            win = win.fixed_size(Vec2::new(modal_w, 0.0));
        }
        win.frame(
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| match modal.clone() {
                ChannelGroupModal::Create { mut name, member } => {
                    if let Some(m) = &member {
                        let m_name = if m.name.is_empty() {
                            &m.channel_id
                        } else {
                            &m.name
                        };
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "pages.folders.will_be_added",
                                &[("name", m_name)],
                            ))
                            .font(theme::regular(12.5))
                            .color(theme::text_dim()),
                        );
                        ui.add_space(8.0);
                    }
                    ui.label(
                        RichText::new(crate::i18n::t("pages.folders.folder_name"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    let te = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut name)
                            .char_limit(crate::model::CHANNEL_GROUP_NAME_MAX)
                            .hint_text(crate::i18n::t("pages.folders.folder_hint")),
                    );
                    if !te.has_focus() && name.is_empty() {
                        te.request_focus();
                    }
                    ui.add_space(14.0);
                    let mut submit = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut cancel = false;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        submit |= primary_btn(ui, crate::i18n::t("common.create")).clicked();
                        cancel =
                            settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked();
                    });
                    if cancel {
                        next = Some(None);
                    } else if submit {
                        match self.create_channel_group(&name, member.clone()) {
                            Ok(id) => {
                                let folder = self
                                    .channel_group(&id)
                                    .map(|g| g.name.clone())
                                    .unwrap_or_default();
                                match &member {
                                    Some(m) if !m.name.is_empty() => {
                                        self.toast(crate::i18n::tf(
                                            "pages.folders.added_to",
                                            &[("channel", &m.name), ("folder", &folder)],
                                        ))
                                    }
                                    _ => self.toast(crate::i18n::tf(
                                        "pages.folders.created_folder",
                                        &[("name", &folder)],
                                    )),
                                }
                                if member.is_none() {
                                    if self.page == Page::Subscriptions {
                                        self.subs_group = Some(id.clone());
                                        self.subs_group_autoload = 0;
                                    }
                                    open_manage_id = Some(id);
                                } else {
                                    next = Some(None);
                                }
                            }
                            Err(e) => {
                                self.toast(e);
                                next = Some(Some(ChannelGroupModal::Create { name, member }));
                            }
                        }
                    } else {
                        next = Some(Some(ChannelGroupModal::Create { name, member }));
                    }
                }
                ChannelGroupModal::Rename { id, mut name } => {
                    ui.label(
                        RichText::new(crate::i18n::t("pages.folders.folder_name"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    let te = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut name)
                            .char_limit(crate::model::CHANNEL_GROUP_NAME_MAX),
                    );
                    ui.add_space(14.0);
                    let mut submit = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut cancel = false;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        submit |= primary_btn(ui, crate::i18n::t("common.save")).clicked();
                        cancel =
                            settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked();
                    });
                    if cancel {
                        next = Some(None);
                    } else if submit {
                        match self.rename_channel_group(&id, &name) {
                            Ok(()) => next = Some(None),
                            Err(e) => {
                                self.toast(e);
                                next = Some(Some(ChannelGroupModal::Rename { id, name }));
                            }
                        }
                    } else {
                        next = Some(Some(ChannelGroupModal::Rename { id, name }));
                    }
                }
                ChannelGroupModal::Manage { id, mut search } => {
                    let Some(group) = self.channel_group(&id).cloned() else {
                        next = Some(None);
                        return;
                    };
                    let candidates = self.collect_assignable_channels(&group);
                    let q = search.trim().to_ascii_lowercase();
                    let filtered: Vec<_> = candidates
                        .into_iter()
                        .filter(|(m, handle)| {
                            q.is_empty()
                                || m.name.to_ascii_lowercase().contains(&q)
                                || handle.to_ascii_lowercase().contains(&q)
                        })
                        .collect();

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&group.name)
                                .font(theme::semibold(15.0))
                                .color(theme::text()),
                        );
                        let sel_count = group.channels.len().to_string();
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "pages.folders.selected_count",
                                &[("count", &sel_count)],
                            ))
                            .font(theme::regular(12.5))
                            .color(theme::text_dim()),
                        );
                        if self.all_subs_loading {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spinner();
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - if search.is_empty() { 0.0 } else { 32.0 })
                            .max(160.0);
                        ui.add_sized(
                            Vec2::new(w, 30.0),
                            egui::TextEdit::singleline(&mut search)
                                .hint_text(crate::i18n::t("pages.folders.filter_subs_hint")),
                        );
                        if !search.is_empty()
                            && crate::ui::cards::icon_circle_button(
                                ui,
                                icon::X,
                                13.0,
                                crate::i18n::t("common.clear"),
                            )
                        {
                            search.clear();
                        }
                    });
                    ui.add_space(8.0);

                    let mut toggle_member: Option<ChannelGroupMember> = None;
                    let mut load_more = false;
                    let mut done = false;

                    let list_h = (modal_h - 155.0).max(260.0);
                    if filtered.is_empty() {
                        ui.allocate_ui(Vec2::new(ui.available_width(), list_h), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new(if self.all_subs_loading {
                                        crate::i18n::t("pages.folders.loading_subs_channels")
                                    } else if !q.is_empty() {
                                        crate::i18n::t("pages.folders.no_matching_channels")
                                    } else {
                                        crate::i18n::t("pages.folders.no_subs_channels")
                                    })
                                    .font(theme::regular(13.0))
                                    .color(theme::text_dim()),
                                );
                            });
                        });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt(("manage_folder_channels", &id))
                            .max_height(list_h)
                            .min_scrolled_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                for (m, handle) in &filtered {
                                    let checked = group.contains_channel(&m.channel_id);
                                    let row_w = ui.available_width();
                                    let (rect, resp) =
                                        ui.allocate_exact_size(Vec2::new(row_w, 40.0), Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    let fill = if resp.hovered() {
                                        Color32::from_white_alpha(18)
                                    } else if checked {
                                        theme::yt_blue().gamma_multiply(0.14)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    if fill != Color32::TRANSPARENT {
                                        ui.painter().rect_filled(rect, 8.0, fill);
                                    }
                                    let av = egui::Rect::from_center_size(
                                        pos2(rect.left() + 20.0, rect.center().y),
                                        Vec2::splat(26.0),
                                    );
                                    let display_name = if m.name.is_empty() {
                                        &m.channel_id
                                    } else {
                                        &m.name
                                    };
                                    crate::ui::cards::paint_avatar_at(
                                        ui,
                                        av,
                                        m.avatar_url.as_deref(),
                                        display_name,
                                    );
                                    let check_box = egui::Rect::from_center_size(
                                        pos2(rect.right() - 18.0, rect.center().y),
                                        Vec2::splat(18.0),
                                    );
                                    let text_w = (check_box.left() - av.right() - 18.0).max(60.0);
                                    let label = if handle.is_empty() {
                                        display_name.to_owned()
                                    } else {
                                        format!("{display_name}  ·  {handle}")
                                    };
                                    let galley = ui.painter().layout(
                                        label,
                                        if checked {
                                            theme::semibold(13.0)
                                        } else {
                                            theme::regular(13.0)
                                        },
                                        if checked { Color32::WHITE } else { theme::text() },
                                        text_w,
                                    );
                                    let row1 = galley
                                        .rows
                                        .first()
                                        .map(|r| r.rect().height())
                                        .unwrap_or(15.0);
                                    ui.painter().galley(
                                        pos2(av.right() + 10.0, rect.center().y - row1 * 0.5),
                                        galley,
                                        Color32::WHITE,
                                    );
                                    ui.painter().rect_filled(
                                        check_box,
                                        5.0,
                                        if checked { theme::yt_blue() } else { theme::chip() },
                                    );
                                    if checked {
                                        theme::draw_icon_centered(
                                            ui.painter(),
                                            check_box.center(),
                                            icon::CHECK,
                                            12.0,
                                            Color32::from_rgb(15, 15, 15),
                                        );
                                    } else {
                                        ui.painter().rect_stroke(
                                            check_box,
                                            5.0,
                                            Stroke::new(1.0, theme::border()),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    if resp.clicked() {
                                        toggle_member = Some(m.clone());
                                    }
                                }
                            });
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if self.all_subs_continuation.is_some() && !self.all_subs_loading {
                            if settings_pill_btn(
                                ui,
                                crate::i18n::t("pages.folders.load_more_channels"),
                                None,
                            )
                            .clicked()
                            {
                                load_more = true;
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_btn(ui, crate::i18n::t("common.done")).clicked() {
                                done = true;
                            }
                        });
                    });

                    if let Some(m) = toggle_member {
                        if let Some(g) = self.channel_groups.iter_mut().find(|g| g.id == id) {
                            g.toggle_channel(m);
                            self.subs_group_autoload = 0;
                            self.persist_channel_groups();
                        }
                    }
                    if load_more {
                        if let Some(tok) = self.all_subs_continuation.clone() {
                            self.all_subs_loading = true;
                            let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                                params: None,
                                continuation: Some(tok),
                                append: true,
                            });
                        }
                    }
                    if done {
                        next = Some(None);
                    } else {
                        next = Some(Some(ChannelGroupModal::Manage { id, search }));
                    }
                }
                ChannelGroupModal::Delete { id, name } => {
                    ui.label(
                        RichText::new(crate::i18n::tf(
                            "pages.folders.delete_confirm",
                            &[("name", &name)],
                        ))
                        .font(theme::regular(13.0))
                        .color(theme::text()),
                    );
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(crate::i18n::t("common.delete"))
                                        .font(theme::semibold(13.0))
                                        .color(theme::text()),
                                )
                                .fill(theme::YT_RED)
                                .corner_radius(16)
                                .min_size(Vec2::new(82.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.delete_channel_group(&id);
                            self.toast(crate::i18n::tf(
                                "pages.folders.deleted_folder",
                                &[("name", &name)],
                            ));
                            next = Some(None);
                        }
                        if settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked() {
                            next = Some(None);
                        }
                    });
                }
            });
        if !open {
            self.channel_group_modal = None;
        } else if let Some(id) = open_manage_id {
            self.open_manage_channel_group(id);
        } else if let Some(n) = next {
            self.channel_group_modal = n;
        }
    }
}

fn primary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(theme::semibold(13.0))
                .color(Color32::from_rgb(15, 15, 15)),
        )
        .fill(theme::yt_blue())
        .corner_radius(16)
        .min_size(Vec2::new(82.0, 32.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}
