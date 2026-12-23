//! Onglet Profils mémoire interne & Sauvegardes (pleine largeur centrée libadwaita, 100% bilingue FR / EN).
use crate::{
    state::{Lang, SharedState, profile_display_name, profile_led_rgb, t},
    widgets::{clear_box, color_dot, confirm_alert},
};
use gtk4::{gio, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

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
            "{:?}|{connected}|{slot}|{:?}|{:?}",
            lang,
            profiles
                .iter()
                .map(|p| (&p.name, p.dpi, p.rate_ms, p.leds.get(1).map(|l| l.color)))
                .collect::<Vec<_>>(),
            enabled_flags
        );
        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        clear_box(&self.content);

        if !connected || profiles.is_empty() {
            let st_page = adw::StatusPage::new();
            st_page.set_icon_name(Some("input-mouse-symbolic"));
            st_page.set_title(t(lang, "Souris non détectée", "Mouse not detected"));
            st_page.set_description(Some(t(
                lang,
                "Branchez votre G502 HERO pour gérer les profils en mémoire interne.",
                "Plug in your G502 HERO to manage onboard memory profiles.",
            )));
            self.content.append(&st_page);
            return;
        }

        let grp = adw::PreferencesGroup::new();
        grp.set_title(t(
            lang,
            "Mémoire interne de la G502 HERO",
            "G502 HERO Onboard Memory",
        ));
        grp.set_description(Some(t(
            lang,
            "Les profils sont stockés directement dans la souris et fonctionnent sur n'importe quel ordinateur.",
            "Profiles are stored directly inside the mouse and work on any computer.",
        )));

        for (i, p) in profiles.iter().enumerate() {
            let s_num = i + 1;
            let is_active = s_num == slot;
            let is_enabled = enabled_flags.get(i).copied().unwrap_or(true);
            let name = profile_display_name(lang, p, s_num);
            let dpis: Vec<String> = p
                .dpi
                .iter()
                .copied()
                .filter(|&d| d > 0 && d < 65535)
                .map(|d| d.to_string())
                .collect();
            let hz = 1000 / p.rate_ms.max(1) as usize;

            let exp = adw::ExpanderRow::new();
            exp.set_title(&format!(
                "{} {s_num} · {name}",
                t(lang, "Emplacement", "Slot")
            ));
            exp.set_subtitle(&format!("{} DPI · {hz} Hz", dpis.join(" / ")));
            exp.add_prefix(&color_dot(profile_led_rgb(p), 12));

            if is_active {
                let badge = gtk4::Label::new(Some(t(lang, "Actif", "Active")));
                badge.add_css_class("pill-badge");
                badge.add_css_class("pill-cyan");
                badge.set_valign(gtk4::Align::Center);
                exp.add_suffix(&badge);
            } else {
                let act_btn = gtk4::Button::with_label(t(lang, "Activer", "Activate"));
                act_btn.add_css_class("flat");
                act_btn.set_valign(gtk4::Align::Center);
                let s = state.clone();
                let cb = on_change.clone();
                act_btn.connect_clicked(move |_| {
                    let mut st = s.borrow_mut();
                    st.slot = s_num;
                    st.load_draft();
                    st.send("activate", json!({"slot": s_num}));
                    drop(st);
                    cb();
                });
                exp.add_suffix(&act_btn);
            }

            let rename_row = adw::EntryRow::new();
            rename_row.set_title(t(lang, "Nom du profil", "Profile name"));
            rename_row.set_text(&name);
            rename_row.set_show_apply_button(true);
            {
                let s = state.clone();
                let cb = on_change.clone();
                let p_base = p.clone();
                rename_row.connect_apply(move |er| {
                    let next = er.text().trim().to_string();
                    let mut p_edit = p_base.clone();
                    p_edit.name = if next.is_empty() { None } else { Some(next) };
                    let mut st = s.borrow_mut();
                    let l = st.lang;
                    if st.slot == s_num
                        && let Some(d) = st.draft.as_mut()
                    {
                        d.name = p_edit.name.clone();
                        st.mark_dirty();
                    } else {
                        st.send("write_profile", json!({"slot": s_num, "profile": p_edit}));
                    }
                    st.notify(
                        "success",
                        match l {
                            Lang::Fr => format!("Emplacement {s_num} renommé"),
                            Lang::En => format!("Slot {s_num} renamed"),
                        },
                    );
                    drop(st);
                    cb();
                });
            }
            exp.add_row(&rename_row);

            let cyc_row = adw::SwitchRow::new();
            cyc_row.set_title(t(
                lang,
                "Inclus dans le cycle de profils (G9)",
                "Included in profile cycle (G9)",
            ));
            cyc_row.set_active(is_enabled);
            cyc_row.set_sensitive(!is_active);
            {
                let s = state.clone();
                let cb = on_change.clone();
                cyc_row.connect_active_notify(move |sw| {
                    s.borrow().send(
                        "profile_enabled",
                        json!({"slot": s_num, "enabled": sw.is_active()}),
                    );
                    cb();
                });
            }
            exp.add_row(&cyc_row);

            let act_row = adw::ActionRow::new();
            act_row.set_title(t(lang, "Actions sur l'emplacement", "Slot actions"));

            let actions_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            actions_box.set_valign(gtk4::Align::Center);

            let copy_menu = gtk4::MenuButton::new();
            copy_menu.set_label(t(lang, "Copier vers…", "Copy to…"));
            let cpop = gtk4::Popover::new();
            let cpbox = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            cpbox.set_margin_top(6);
            cpbox.set_margin_bottom(6);
            cpbox.set_margin_start(6);
            cpbox.set_margin_end(6);
            for dst in 1..=profiles.len() {
                if dst == s_num {
                    continue;
                }
                let b = gtk4::Button::with_label(&format!(
                    "{} {dst}",
                    t(lang, "Emplacement", "Slot")
                ));
                b.add_css_class("flat");
                let s = state.clone();
                let cp = cpop.clone();
                b.connect_clicked(move |_| {
                    cp.popdown();
                    let mut st = s.borrow_mut();
                    let l = st.lang;
                    st.send("copy_profile", json!({"from": s_num, "to": dst}));
                    st.notify(
                        "success",
                        match l {
                            Lang::Fr => format!("Copié vers l'emplacement {dst}"),
                            Lang::En => format!("Copied to slot {dst}"),
                        },
                    );
                });
                cpbox.append(&b);
            }
            cpop.set_child(Some(&cpbox));
            copy_menu.set_popover(Some(&cpop));
            actions_box.append(&copy_menu);

            let exp_btn = gtk4::Button::with_label(t(lang, "Exporter", "Export"));
            {
                let s = state.clone();
                let win = window.clone();
                exp_btn.connect_clicked(move |_| {
                    let l = s.borrow().lang;
                    let dlg = gtk4::FileDialog::new();
                    dlg.set_title(t(
                        l,
                        "Exporter le profil (.json)",
                        "Export profile (.json)",
                    ));
                    dlg.set_initial_name(Some(&format!("g502-profile-{s_num}.json")));
                    let s2 = s.clone();
                    dlg.save(Some(&win), gio::Cancellable::NONE, move |res| {
                        if let Ok(file) = res
                            && let Some(path) = file.path()
                        {
                            s2.borrow().send(
                                "export_profile",
                                json!({"slot": s_num, "path": path.to_string_lossy()}),
                            );
                        }
                    });
                });
            }
            actions_box.append(&exp_btn);

            let imp_btn = gtk4::Button::with_label(t(lang, "Importer", "Import"));
            {
                let s = state.clone();
                let win = window.clone();
                imp_btn.connect_clicked(move |_| {
                    let l = s.borrow().lang;
                    let dlg = gtk4::FileDialog::new();
                    dlg.set_title(t(
                        l,
                        "Importer un profil (.json)",
                        "Import profile (.json)",
                    ));
                    let s2 = s.clone();
                    dlg.open(Some(&win), gio::Cancellable::NONE, move |res| {
                        if let Ok(file) = res
                            && let Some(path) = file.path()
                        {
                            s2.borrow().send(
                                "import_profile",
                                json!({"slot": s_num, "path": path.to_string_lossy()}),
                            );
                        }
                    });
                });
            }
            actions_box.append(&imp_btn);

            let rst_btn = gtk4::Button::with_label(t(lang, "Usine", "Reset"));
            rst_btn.add_css_class("destructive-action");
            {
                let s = state.clone();
                let win = window.clone();
                let cb = on_change.clone();
                rst_btn.connect_clicked(move |_| {
                    let l = s.borrow().lang;
                    let s2 = s.clone();
                    let cb2 = cb.clone();
                    confirm_alert(
                        &win,
                        l,
                        &match l {
                            Lang::Fr => format!("Réinitialiser l'emplacement {s_num} ?"),
                            Lang::En => format!("Reset slot {s_num} to factory defaults?"),
                        },
                        t(
                            l,
                            "Les réglages d'usine Logitech remplaceront ce profil.",
                            "Logitech factory settings will overwrite this profile.",
                        ),
                        t(l, "Réinitialiser", "Reset"),
                        true,
                        move || {
                            let mut st = s2.borrow_mut();
                            st.send("reset_profile", json!({"slot": s_num}));
                            st.notify(
                                "info",
                                match l {
                                    Lang::Fr => format!("Emplacement {s_num} réinitialisé"),
                                    Lang::En => format!("Slot {s_num} reset to factory defaults"),
                                },
                            );
                            drop(st);
                            cb2();
                        },
                    );
                });
            }
            actions_box.append(&rst_btn);

            act_row.add_suffix(&actions_box);
            exp.add_row(&act_row);
            grp.add(&exp);
        }
        self.content.append(&grp);

        let bkp_grp = adw::PreferencesGroup::new();
        bkp_grp.set_title(t(
            lang,
            "Sauvegardes complètes de la mémoire flash",
            "Full Onboard Memory Backups",
        ));
        bkp_grp.set_description(Some(t(
            lang,
            "Archivez ou restaurez l'ensemble des 5 emplacements et macros internes en un fichier.",
            "Archive or restore all 5 slots and onboard macros in a single file.",
        )));

        let save_row = adw::ActionRow::new();
        save_row.set_title(t(
            lang,
            "Créer une sauvegarde complète",
            "Create Full Backup",
        ));
        save_row.set_subtitle(t(
            lang,
            "Enregistre l'état exact de la mémoire interne de la souris",
            "Saves an exact snapshot of the mouse's onboard memory",
        ));
        let bkp_btn = gtk4::Button::with_label(t(lang, "Sauvegarder…", "Back up…"));
        bkp_btn.add_css_class("suggested-action");
        bkp_btn.set_valign(gtk4::Align::Center);
        {
            let s = state.clone();
            let win = window.clone();
            bkp_btn.connect_clicked(move |_| {
                let l = s.borrow().lang;
                let dlg = gtk4::FileDialog::new();
                dlg.set_title(t(
                    l,
                    "Enregistrer une sauvegarde complète",
                    "Save full backup",
                ));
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
        rest_row.set_title(t(
            lang,
            "Restaurer depuis une sauvegarde",
            "Restore from Backup",
        ));
        rest_row.set_subtitle(t(
            lang,
            "Réécrit les profils depuis un fichier de sauvegarde",
            "Writes saved profiles back to the mouse",
        ));
        let rst_b = gtk4::Button::with_label(t(lang, "Restaurer…", "Restore…"));
        rst_b.set_valign(gtk4::Align::Center);
        {
            let s = state.clone();
            let win = window.clone();
            rst_b.connect_clicked(move |_| {
                let l = s.borrow().lang;
                let dlg = gtk4::FileDialog::new();
                dlg.set_title(t(
                    l,
                    "Choisir une sauvegarde à restaurer",
                    "Choose a backup to restore",
                ));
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

        self.content.append(&bkp_grp);
    }
}
