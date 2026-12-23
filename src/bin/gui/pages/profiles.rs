//! Onglet Profils mémoire interne & Sauvegardes.
use crate::{
    colors::profile_led_rgb,
    i18n::{Lang, tr, tr_fmt},
    state::{SharedState, profile_display_name},
    widgets::{clear_box, color_dot, confirm_alert},
};
use g502_hub::model::Profile;
use gtk4::{gio, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

struct SlotRowCtx<'a> {
    lang: Lang,
    slot_num: usize,
    total_slots: usize,
    is_active: bool,
    is_enabled: bool,
    profile: &'a Profile,
}

pub struct ProfilesPage {
    pub root: gtk4::ScrolledWindow,
    content: gtk4::Box,
    last_sig: Rc<RefCell<String>>,
}

impl ProfilesPage {
    pub fn new() -> Self {
        let root = gtk4::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk4::PolicyType::Never);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(900);
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 20);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(22);
        content.set_margin_bottom(32);
        clamp.set_child(Some(&content));
        root.set_child(Some(&clamp));

        Self {
            root,
            content,
            last_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(
        &self,
        state: &SharedState,
        window: &adw::ApplicationWindow,
        on_change: &Rc<dyn Fn()>,
    ) {
        let (lang, connected, slot, profiles, enabled_flags) = {
            let st = state.borrow();
            let enabled_flags: Vec<bool> = st
                .snap
                .directory
                .as_ref()
                .map(|d| d.entries.iter().map(|e| e.enabled).collect())
                .unwrap_or_default();
            (
                st.lang,
                st.snap.connected,
                st.slot,
                st.snap.profiles.clone(),
                enabled_flags,
            )
        };

        let sig = format!(
            "{lang:?}|{connected}|{slot}|{:?}|{enabled_flags:?}",
            profiles
                .iter()
                .map(|p| (&p.name, p.dpi, p.rate_ms, p.leds.get(1).map(|l| l.color)))
                .collect::<Vec<_>>()
        );
        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        clear_box(&self.content);

        if !connected || profiles.is_empty() {
            let st_page = adw::StatusPage::new();
            st_page.set_icon_name(Some("input-mouse-symbolic"));
            st_page.set_title(tr(lang, "profiles.offline_title"));
            st_page.set_description(Some(tr(lang, "profiles.offline_desc")));
            self.content.append(&st_page);
            return;
        }

        let grp = adw::PreferencesGroup::new();
        grp.set_title(tr(lang, "profiles.memory_title"));
        grp.set_description(Some(tr(lang, "profiles.memory_desc")));

        for (i, profile) in profiles.iter().enumerate() {
            grp.add(&build_slot_expander(
                SlotRowCtx {
                    lang,
                    slot_num: i + 1,
                    total_slots: profiles.len(),
                    is_active: i + 1 == slot,
                    is_enabled: enabled_flags.get(i).copied().unwrap_or(true),
                    profile,
                },
                state,
                window,
                on_change,
            ));
        }
        self.content.append(&grp);
        self.content
            .append(&build_backups_group(lang, state, window));
    }
}

fn build_slot_expander(
    ctx: SlotRowCtx<'_>,
    state: &SharedState,
    window: &adw::ApplicationWindow,
    on_change: &Rc<dyn Fn()>,
) -> adw::ExpanderRow {
    let SlotRowCtx {
        lang,
        slot_num,
        total_slots,
        is_active,
        is_enabled,
        profile,
    } = ctx;
    let name = profile_display_name(lang, profile, slot_num);
    let dpis: Vec<String> = profile
        .dpi
        .iter()
        .copied()
        .filter(|&d| d > 0 && d < 65535)
        .map(|d| d.to_string())
        .collect();
    let hz = 1000 / profile.rate_ms.max(1) as usize;

    let exp = adw::ExpanderRow::new();
    exp.set_title(&tr_fmt(
        lang,
        "profiles.slot_title",
        &[("n", &slot_num.to_string()), ("name", &name)],
    ));
    exp.set_subtitle(&format!("{} DPI · {hz} Hz", dpis.join(" / ")));
    exp.add_prefix(&color_dot(profile_led_rgb(profile), 12));

    if is_active {
        let badge = gtk4::Label::new(Some(tr(lang, "profiles.active")));
        badge.add_css_class("pill-badge");
        badge.add_css_class("pill-cyan");
        badge.set_valign(gtk4::Align::Center);
        exp.add_suffix(&badge);
    } else {
        let act_btn = gtk4::Button::with_label(tr(lang, "profiles.activate"));
        act_btn.add_css_class("flat");
        act_btn.set_valign(gtk4::Align::Center);
        let (s, cb) = (state.clone(), on_change.clone());
        act_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            st.slot = slot_num;
            st.load_draft();
            st.send("activate", json!({"slot": slot_num}));
            drop(st);
            cb();
        });
        exp.add_suffix(&act_btn);
    }

    let rename_row = adw::EntryRow::new();
    rename_row.set_title(tr(lang, "profiles.name_label"));
    rename_row.set_text(&name);
    rename_row.set_show_apply_button(true);
    {
        let (s, cb, p_base) = (state.clone(), on_change.clone(), profile.clone());
        rename_row.connect_apply(move |er| {
            let next = er.text().trim().to_string();
            let mut p_edit = p_base.clone();
            p_edit.name = if next.is_empty() { None } else { Some(next) };
            let mut st = s.borrow_mut();
            let l = st.lang;
            if st.slot == slot_num
                && let Some(d) = st.draft.as_mut()
            {
                d.name = p_edit.name.clone();
                st.mark_dirty();
            } else {
                st.send("write_profile", json!({"slot": slot_num, "profile": p_edit}));
            }
            st.notify(
                "success",
                tr_fmt(l, "profiles.renamed", &[("n", &slot_num.to_string())]),
            );
            drop(st);
            cb();
        });
    }
    exp.add_row(&rename_row);

    let cyc_row = adw::SwitchRow::new();
    cyc_row.set_title(tr(lang, "profiles.cycle_g9"));
    cyc_row.set_active(is_enabled);
    cyc_row.set_sensitive(!is_active);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        cyc_row.connect_active_notify(move |sw| {
            s.borrow().send(
                "profile_enabled",
                json!({"slot": slot_num, "enabled": sw.is_active()}),
            );
            cb();
        });
    }
    exp.add_row(&cyc_row);

    let act_row = adw::ActionRow::new();
    act_row.set_title(tr(lang, "profiles.slot_actions"));

    let actions_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    actions_box.set_valign(gtk4::Align::Center);

    actions_box.append(&build_copy_menu(lang, slot_num, total_slots, state));

    let exp_btn = gtk4::Button::with_label(tr(lang, "profiles.export"));
    {
        let (s, win) = (state.clone(), window.clone());
        exp_btn.connect_clicked(move |_| {
            let dlg = gtk4::FileDialog::new();
            dlg.set_title(tr(s.borrow().lang, "profiles.export_dlg"));
            dlg.set_initial_name(Some(&format!("g502-profile-{slot_num}.json")));
            let s2 = s.clone();
            dlg.save(Some(&win), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res
                    && let Some(path) = file.path()
                {
                    s2.borrow().send(
                        "export_profile",
                        json!({"slot": slot_num, "path": path.to_string_lossy()}),
                    );
                }
            });
        });
    }
    actions_box.append(&exp_btn);

    let imp_btn = gtk4::Button::with_label(tr(lang, "profiles.import"));
    {
        let (s, win) = (state.clone(), window.clone());
        imp_btn.connect_clicked(move |_| {
            let dlg = gtk4::FileDialog::new();
            dlg.set_title(tr(s.borrow().lang, "profiles.import_dlg"));
            let s2 = s.clone();
            dlg.open(Some(&win), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res
                    && let Some(path) = file.path()
                {
                    s2.borrow().send(
                        "import_profile",
                        json!({"slot": slot_num, "path": path.to_string_lossy()}),
                    );
                }
            });
        });
    }
    actions_box.append(&imp_btn);

    let rst_btn = gtk4::Button::with_label(tr(lang, "profiles.reset"));
    rst_btn.add_css_class("destructive-action");
    {
        let (s, win, cb) = (state.clone(), window.clone(), on_change.clone());
        rst_btn.connect_clicked(move |_| {
            let l = s.borrow().lang;
            let (s2, cb2) = (s.clone(), cb.clone());
            let n = slot_num.to_string();
            confirm_alert(
                &win,
                l,
                &tr_fmt(l, "profiles.reset_title", &[("n", &n)]),
                tr(l, "profiles.reset_body"),
                tr(l, "profiles.reset"),
                true,
                move || {
                    let mut st = s2.borrow_mut();
                    st.send("reset_profile", json!({"slot": slot_num}));
                    st.notify("info", tr_fmt(l, "profiles.reset_done", &[("n", &n)]));
                    drop(st);
                    cb2();
                },
            );
        });
    }
    actions_box.append(&rst_btn);

    act_row.add_suffix(&actions_box);
    exp.add_row(&act_row);
    exp
}

fn build_copy_menu(
    lang: Lang,
    src_slot: usize,
    total_slots: usize,
    state: &SharedState,
) -> gtk4::MenuButton {
    let copy_menu = gtk4::MenuButton::new();
    copy_menu.set_label(tr(lang, "profiles.copy_to"));
    let cpop = gtk4::Popover::new();
    let cpbox = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    cpbox.set_margin_top(6);
    cpbox.set_margin_bottom(6);
    cpbox.set_margin_start(6);
    cpbox.set_margin_end(6);

    for dst in 1..=total_slots {
        if dst == src_slot {
            continue;
        }
        let b = gtk4::Button::with_label(&tr_fmt(
            lang,
            "profiles.slot_n",
            &[("n", &dst.to_string())],
        ));
        b.add_css_class("flat");
        let (s, cp) = (state.clone(), cpop.clone());
        b.connect_clicked(move |_| {
            cp.popdown();
            let mut st = s.borrow_mut();
            let l = st.lang;
            st.send("copy_profile", json!({"from": src_slot, "to": dst}));
            st.notify(
                "success",
                tr_fmt(l, "profiles.copied", &[("n", &dst.to_string())]),
            );
        });
        cpbox.append(&b);
    }
    cpop.set_child(Some(&cpbox));
    copy_menu.set_popover(Some(&cpop));
    copy_menu
}

fn build_backups_group(
    lang: Lang,
    state: &SharedState,
    window: &adw::ApplicationWindow,
) -> adw::PreferencesGroup {
    let bkp_grp = adw::PreferencesGroup::new();
    bkp_grp.set_title(tr(lang, "profiles.backups_title"));
    bkp_grp.set_description(Some(tr(lang, "profiles.backups_desc")));

    let save_row = adw::ActionRow::new();
    save_row.set_title(tr(lang, "profiles.create_backup"));
    save_row.set_subtitle(tr(lang, "profiles.create_backup_desc"));
    let bkp_btn = gtk4::Button::with_label(tr(lang, "profiles.backup_btn"));
    bkp_btn.add_css_class("suggested-action");
    bkp_btn.set_valign(gtk4::Align::Center);
    {
        let (s, win) = (state.clone(), window.clone());
        bkp_btn.connect_clicked(move |_| {
            let dlg = gtk4::FileDialog::new();
            dlg.set_title(tr(s.borrow().lang, "profiles.backup_dlg"));
            dlg.set_initial_name(Some("g502-backup.json"));
            let s2 = s.clone();
            dlg.save(Some(&win), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res
                    && let Some(path) = file.path()
                {
                    s2.borrow()
                        .send("backup", json!({"path": path.to_string_lossy()}));
                }
            });
        });
    }
    save_row.add_suffix(&bkp_btn);
    bkp_grp.add(&save_row);

    let rest_row = adw::ActionRow::new();
    rest_row.set_title(tr(lang, "profiles.restore_title"));
    rest_row.set_subtitle(tr(lang, "profiles.restore_desc"));
    let rst_b = gtk4::Button::with_label(tr(lang, "profiles.restore_btn"));
    rst_b.set_valign(gtk4::Align::Center);
    {
        let (s, win) = (state.clone(), window.clone());
        rst_b.connect_clicked(move |_| {
            let dlg = gtk4::FileDialog::new();
            dlg.set_title(tr(s.borrow().lang, "profiles.restore_dlg"));
            let s2 = s.clone();
            dlg.open(Some(&win), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res
                    && let Some(path) = file.path()
                {
                    s2.borrow()
                        .send("restore", json!({"path": path.to_string_lossy()}));
                }
            });
        });
    }
    rest_row.add_suffix(&rst_b);
    bkp_grp.add(&rest_row);
    bkp_grp
}
