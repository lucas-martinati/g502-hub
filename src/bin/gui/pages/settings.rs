//! Dialogues natifs libadwaita : Préférences (Langue Auto/FR/EN, Permissions, Ponts, MAJ) & À propos.
use crate::{
    i18n::{Lang, LangPref, detect_system_lang, tr, tr_fmt},
    state::SharedState,
};
use g502_hub::desktop;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::json;
use std::{path::PathBuf, rc::Rc};

pub fn present_preferences(
    state: &SharedState,
    parent: &adw::ApplicationWindow,
    on_change: &Rc<dyn Fn()>,
    restart_fn: &Rc<dyn Fn(PathBuf, bool)>,
) {
    let (lang, lang_pref) = {
        let st = state.borrow();
        (st.lang, st.lang_pref)
    };

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title(tr(lang, "settings.title"));
    dialog.set_content_width(660);
    dialog.set_content_height(620);

    dialog.add(&build_general_page(
        lang,
        lang_pref,
        state,
        parent,
        &dialog,
        on_change,
        restart_fn,
    ));
    dialog.add(&build_integrations_page(lang, state));
    dialog.present(Some(parent));
}

fn build_general_page(
    lang: Lang,
    lang_pref: LangPref,
    state: &SharedState,
    parent: &adw::ApplicationWindow,
    dialog: &adw::PreferencesDialog,
    on_change: &Rc<dyn Fn()>,
    restart_fn: &Rc<dyn Fn(PathBuf, bool)>,
) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    page.set_title(tr(lang, "settings.general"));
    page.set_icon_name(Some("emblem-system-symbolic"));

    let grp_app = adw::PreferencesGroup::new();
    grp_app.set_title(tr(lang, "settings.app_mouse"));

    // Langue : Auto (détection système) + toutes les langues disponibles
    let sys_name = detect_system_lang().native_name();
    let lang_row = adw::ActionRow::new();
    lang_row.set_title(tr(lang, "settings.language"));
    lang_row.set_subtitle(&tr_fmt(lang, "settings.language_desc", &[("sys", sys_name)]));

    let active_lang_idx = LangPref::ALL
        .iter()
        .position(|&p| p == lang_pref)
        .unwrap_or(0) as u32;
    let lang_labels: Vec<&str> = LangPref::ALL
        .iter()
        .map(|&p| p.display_label(lang))
        .collect();
    let lang_dd = gtk4::DropDown::from_strings(&lang_labels);
    lang_dd.set_selected(active_lang_idx);
    lang_dd.set_valign(gtk4::Align::Center);
    {
        let (s, cb, dlg, par, rf) = (
            state.clone(),
            on_change.clone(),
            dialog.clone(),
            parent.clone(),
            restart_fn.clone(),
        );
        lang_dd.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if let Some(&pref) = LangPref::ALL.get(idx)
                && s.borrow().lang_pref != pref
            {
                s.borrow_mut().set_lang_pref(pref);
                cb();
                dlg.close();
                present_preferences(&s, &par, &cb, &rf);
            }
        });
    }
    lang_row.add_suffix(&lang_dd);
    grp_app.add(&lang_row);

    // Photo produit G502 HERO
    let photo_exists = desktop::photo_path().is_file();
    let photo_row = adw::ActionRow::new();
    photo_row.set_title(tr(lang, "settings.photo_title"));
    photo_row.set_subtitle(tr(
        lang,
        if photo_exists {
            "settings.photo_cached"
        } else {
            "settings.photo_missing"
        },
    ));
    let photo_btn = gtk4::Button::with_label(tr(
        lang,
        if photo_exists {
            "settings.photo_redownload"
        } else {
            "settings.photo_download"
        },
    ));
    photo_btn.set_valign(gtk4::Align::Center);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        photo_btn.connect_clicked(move |_| {
            s.borrow_mut().trigger_photo_download();
            cb();
        });
    }
    photo_row.add_suffix(&photo_btn);
    grp_app.add(&photo_row);

    // Permissions udev
    let udev_status = desktop::access_status();
    let udev_row = adw::ActionRow::new();
    udev_row.set_title(tr(lang, "settings.udev_title"));
    udev_row.set_subtitle(tr(
        lang,
        match udev_status {
            "current" => "settings.udev_ok",
            "old" => "settings.udev_old",
            _ => "settings.udev_missing",
        },
    ));
    let udev_btn = gtk4::Button::with_label(tr(
        lang,
        if udev_status == "current" {
            "settings.reinstall"
        } else {
            "settings.install_rules"
        },
    ));
    if udev_status != "current" {
        udev_btn.add_css_class("suggested-action");
    }
    udev_btn.set_valign(gtk4::Align::Center);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        udev_btn.connect_clicked(move |_| {
            s.borrow_mut().trigger_fix_access();
            cb();
        });
    }
    udev_row.add_suffix(&udev_btn);
    grp_app.add(&udev_row);

    // Rafraîchir détection USB
    let ref_row = adw::ActionRow::new();
    ref_row.set_title(tr(lang, "settings.detect_title"));
    ref_row.set_subtitle(tr(lang, "settings.detect_desc"));
    let ref_btn = gtk4::Button::with_label(tr(lang, "settings.refresh"));
    ref_btn.set_valign(gtk4::Align::Center);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        ref_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            let l = st.lang;
            st.send("refresh", json!({}));
            st.notify("info", tr(l, "settings.refresh_toast"));
            drop(st);
            cb();
        });
    }
    ref_row.add_suffix(&ref_btn);
    grp_app.add(&ref_row);
    page.add(&grp_app);

    // Mises à jour
    let grp_upd = adw::PreferencesGroup::new();
    grp_upd.set_title(tr(lang, "settings.updates"));
    let (service_ahead, service_ver, upd_info, upd_progress) = {
        let st = state.borrow();
        (
            st.service_ahead(),
            st.snap.service_version.clone(),
            st.effective_update(),
            st.update_progress.clone(),
        )
    };

    let upd_row = adw::ActionRow::new();
    upd_row.set_title(&format!("G502 Hub v{}", env!("CARGO_PKG_VERSION")));
    if let Some(prog) = upd_progress {
        let sub = if prog.detail.is_empty() {
            tr(lang, "status.downloading")
        } else {
            &prog.detail
        };
        upd_row.set_subtitle(sub);
        let bar = gtk4::ProgressBar::new();
        bar.set_fraction(prog.fraction.clamp(0.0, 1.0));
        bar.set_size_request(140, -1);
        bar.set_valign(gtk4::Align::Center);
        upd_row.add_suffix(&bar);
    } else if service_ahead {
        upd_row.set_subtitle(&tr_fmt(
            lang,
            "settings.service_ahead",
            &[("ver", &service_ver)],
        ));
        let rst = gtk4::Button::with_label(tr(lang, "settings.restart"));
        rst.add_css_class("suggested-action");
        rst.set_valign(gtk4::Align::Center);
        let (rf, dlg) = (restart_fn.clone(), dialog.clone());
        rst.connect_clicked(move |_| {
            dlg.close();
            rf(g502_hub::updater::install_bin_dir().join("g502-hub"), false);
        });
        upd_row.add_suffix(&rst);
    } else if let Some(info) = upd_info {
        upd_row.set_subtitle(&tr_fmt(
            lang,
            "status.update_available",
            &[("ver", &info.latest_version)],
        ));
        let inst = gtk4::Button::with_label(tr(lang, "settings.install_update"));
        inst.add_css_class("suggested-action");
        inst.set_valign(gtk4::Align::Center);
        let (s, cb) = (state.clone(), on_change.clone());
        inst.connect_clicked(move |_| {
            s.borrow_mut().trigger_install_update(info.clone());
            cb();
        });
        upd_row.add_suffix(&inst);
    } else {
        upd_row.set_subtitle(tr(lang, "settings.check_desc"));
        let chk = gtk4::Button::with_label(tr(lang, "settings.check"));
        chk.set_valign(gtk4::Align::Center);
        let (s, cb) = (state.clone(), on_change.clone());
        chk.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            st.update_checking = true;
            st.send("check_update", json!({}));
            drop(st);
            cb();
        });
        upd_row.add_suffix(&chk);
    }
    grp_upd.add(&upd_row);
    page.add(&grp_upd);
    page
}

fn build_integrations_page(lang: Lang, state: &SharedState) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    page.set_title(tr(lang, "settings.integrations"));
    page.set_icon_name(Some("applications-games-symbolic"));

    let (gsi, prefixes) = {
        let st = state.borrow();
        (st.gsi.clone(), st.prefixes.clone())
    };

    let grp_gsi = adw::PreferencesGroup::new();
    grp_gsi.set_title("Game State Integration (CS2 / Dota 2)");
    grp_gsi.set_description(Some(tr(lang, "settings.gsi_desc")));
    let gsi_row = adw::ActionRow::new();
    let gsi_installed = gsi["installed"].as_bool().unwrap_or(false);
    gsi_row.set_title(tr(lang, "settings.gsi_files"));
    gsi_row.set_subtitle(tr(
        lang,
        if gsi_installed {
            "settings.gsi_installed"
        } else {
            "settings.not_installed"
        },
    ));
    let gsi_btn = gtk4::Button::with_label(tr(
        lang,
        if gsi_installed {
            "settings.remove"
        } else {
            "settings.install"
        },
    ));
    gsi_btn.set_valign(gtk4::Align::Center);
    {
        let s = state.clone();
        gsi_btn.connect_clicked(move |_| {
            s.borrow().send(
                if gsi_installed {
                    "remove_gsi"
                } else {
                    "install_gsi"
                },
                json!({}),
            );
        });
    }
    gsi_row.add_suffix(&gsi_btn);
    grp_gsi.add(&gsi_row);
    page.add(&grp_gsi);

    let grp_br = adw::PreferencesGroup::new();
    grp_br.set_title(tr(lang, "settings.bridge_title"));
    grp_br.set_description(Some(tr(lang, "settings.bridge_desc")));
    if prefixes.is_empty() {
        let empty = adw::ActionRow::new();
        empty.set_title(tr(lang, "settings.no_proton"));
        empty.set_subtitle(tr(lang, "settings.no_proton_desc"));
        grp_br.add(&empty);
    } else {
        for p in prefixes.iter().take(12) {
            let name = p["name"]
                .as_str()
                .unwrap_or(tr(lang, "settings.proton_game"));
            let path = p["path"].as_str().unwrap_or("").to_string();
            let inst = p["installed"].as_bool().unwrap_or(false);
            let row = adw::ActionRow::new();
            row.set_title(name);
            row.set_subtitle(tr(
                lang,
                if inst {
                    "settings.bridge_active"
                } else {
                    "settings.not_installed"
                },
            ));
            let b = gtk4::Button::with_label(tr(
                lang,
                if inst {
                    "settings.remove"
                } else {
                    "settings.install"
                },
            ));
            b.set_valign(gtk4::Align::Center);
            let s = state.clone();
            b.connect_clicked(move |_| {
                s.borrow().send(
                    if inst {
                        "bridge_remove"
                    } else {
                        "bridge_install"
                    },
                    json!({"path": path}),
                );
            });
            row.add_suffix(&b);
            grp_br.add(&row);
        }
    }
    page.add(&grp_br);
    page
}

pub fn present_about(parent: &adw::ApplicationWindow, lang: Lang) {
    let about = adw::AboutDialog::new();
    about.set_application_name(tr(lang, "app.title"));
    about.set_version(env!("CARGO_PKG_VERSION"));
    about.set_developer_name("Lucas Martinati");
    about.set_comments(tr(lang, "app.about_comments"));
    about.set_application_icon("io.github.lucas_martinati.G502Hub");
    about.set_license_type(gtk4::License::Gpl30);
    about.set_debug_info(&desktop::session_info().join("\n"));
    about.present(Some(parent));
}
