//! Dialogues natifs libadwaita : Préférences (Paramètres, Permissions, Ponts, Mises à jour) & À propos.
use crate::state::SharedState;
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
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Paramètres");
    dialog.set_content_width(640);
    dialog.set_content_height(600);

    // ── Page 1 : Général & Matériel ──
    let page_gen = adw::PreferencesPage::new();
    page_gen.set_title("Général");
    page_gen.set_icon_name(Some("emblem-system-symbolic"));

    let grp_app = adw::PreferencesGroup::new();
    grp_app.set_title("Application & Souris");

    // ── Langue de l'interface (FR / EN) ──
    let lang_row = adw::ActionRow::new();
    lang_row.set_title("Langue / Language");
    lang_row.set_subtitle("Choisir la langue de l'interface et des noms de boutons");
    let lang_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    lang_box.add_css_class("linked");
    lang_box.set_valign(gtk4::Align::Center);
    let cur_lang = state.borrow().lang;
    let fr_b = gtk4::ToggleButton::with_label("Français");
    let en_b = gtk4::ToggleButton::with_label("English");
    en_b.set_group(Some(&fr_b));
    fr_b.set_active(cur_lang == crate::state::Lang::Fr);
    en_b.set_active(cur_lang == crate::state::Lang::En);
    {
        let s = state.clone();
        let cb = on_change.clone();
        fr_b.connect_toggled(move |tb| {
            if tb.is_active() {
                s.borrow_mut().set_lang(crate::state::Lang::Fr);
                cb();
            }
        });
    }
    {
        let s = state.clone();
        let cb = on_change.clone();
        en_b.connect_toggled(move |tb| {
            if tb.is_active() {
                s.borrow_mut().set_lang(crate::state::Lang::En);
                cb();
            }
        });
    }
    lang_box.append(&fr_b);
    lang_box.append(&en_b);
    lang_row.add_suffix(&lang_box);
    grp_app.add(&lang_row);

    // Photo produit G502 HERO
    let photo_exists = desktop::photo_path().is_file();
    let photo_row = adw::ActionRow::new();
    photo_row.set_title("Photo produit Logitech G502 HERO");
    photo_row.set_subtitle(if photo_exists {
        "Image haute définition en cache local"
    } else {
        "Non téléchargée — cliquez pour la récupérer depuis Logitech"
    });
    let photo_btn = gtk4::Button::with_label(if photo_exists {
        "Retélécharger"
    } else {
        "Télécharger"
    });
    photo_btn.set_valign(gtk4::Align::Center);
    {
        let s = state.clone();
        let cb = on_change.clone();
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
    udev_row.set_title("Permissions matériel (udev / uinput)");
    udev_row.set_subtitle(match udev_status {
        "current" => "Règles udev à jour — accès souris et macros clavier actif",
        "old" => "Ancienne règle détectée — mise à jour recommandée",
        _ => "Règle udev manquante — requise pour écrire dans la souris sans root",
    });
    let udev_btn = gtk4::Button::with_label(if udev_status == "current" {
        "Réinstaller"
    } else {
        "Installer les règles…"
    });
    if udev_status != "current" {
        udev_btn.add_css_class("suggested-action");
    }
    udev_btn.set_valign(gtk4::Align::Center);
    {
        let s = state.clone();
        let cb = on_change.clone();
        udev_btn.connect_clicked(move |_| {
            s.borrow_mut().trigger_fix_access();
            cb();
        });
    }
    udev_row.add_suffix(&udev_btn);
    grp_app.add(&udev_row);

    // Rafraîchir détection USB
    let ref_row = adw::ActionRow::new();
    ref_row.set_title("Détection du périphérique");
    ref_row.set_subtitle("Relance une lecture complète de la G502 HERO via le service");
    let ref_btn = gtk4::Button::with_label("Actualiser");
    ref_btn.set_valign(gtk4::Align::Center);
    {
        let s = state.clone();
        let cb = on_change.clone();
        ref_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            st.send("refresh", json!({}));
            st.notify("info", "Lecture de la souris relancée");
            drop(st);
            cb();
        });
    }
    ref_row.add_suffix(&ref_btn);
    grp_app.add(&ref_row);
    page_gen.add(&grp_app);

    // Mises à jour
    let grp_upd = adw::PreferencesGroup::new();
    grp_upd.set_title("Mises à jour");
    let (service_ahead, service_ver, upd_info) = {
        let st = state.borrow();
        (
            st.service_ahead(),
            st.snap.service_version.clone(),
            st.effective_update(),
        )
    };

    let upd_row = adw::ActionRow::new();
    upd_row.set_title(&format!("G502 Hub v{}", env!("CARGO_PKG_VERSION")));
    if service_ahead {
        upd_row.set_subtitle(&format!(
            "Le service tourne déjà en v{service_ver} — redémarrez l'interface."
        ));
        let rst = gtk4::Button::with_label("Redémarrer");
        rst.add_css_class("suggested-action");
        rst.set_valign(gtk4::Align::Center);
        let rf = restart_fn.clone();
        let dlg = dialog.clone();
        rst.connect_clicked(move |_| {
            dlg.close();
            rf(g502_hub::updater::install_bin_dir().join("g502-hub"), false);
        });
        upd_row.add_suffix(&rst);
    } else if let Some(info) = upd_info {
        upd_row.set_subtitle(&format!("Version {} disponible", info.latest_version));
        let inst = gtk4::Button::with_label("Installer la mise à jour");
        inst.add_css_class("suggested-action");
        inst.set_valign(gtk4::Align::Center);
        let s = state.clone();
        let cb = on_change.clone();
        inst.connect_clicked(move |_| {
            s.borrow_mut().trigger_install_update(info.clone());
            cb();
        });
        upd_row.add_suffix(&inst);
    } else {
        upd_row.set_subtitle("Vérifiez si une nouvelle version est publiée sur GitHub");
        let chk = gtk4::Button::with_label("Vérifier");
        chk.set_valign(gtk4::Align::Center);
        let s = state.clone();
        let cb = on_change.clone();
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
    page_gen.add(&grp_upd);
    dialog.add(&page_gen);

    // ── Page 2 : Intégrations Jeux (GSI / LED Bridge) ──
    let page_int = adw::PreferencesPage::new();
    page_int.set_title("Intégrations");
    page_int.set_icon_name(Some("applications-games-symbolic"));

    let (gsi, prefixes) = {
        let st = state.borrow();
        (st.gsi.clone(), st.prefixes.clone())
    };

    let grp_gsi = adw::PreferencesGroup::new();
    grp_gsi.set_title("Game State Integration (CS2 / Dota 2)");
    grp_gsi.set_description(Some(
        "Permet à l'éclairage Lightsync de réagir aux événements en jeu (vie, bombe, victoire…).",
    ));
    let gsi_row = adw::ActionRow::new();
    let gsi_installed = gsi["installed"].as_bool().unwrap_or(false);
    gsi_row.set_title("Fichiers GSI Steam");
    gsi_row.set_subtitle(if gsi_installed {
        "Installé dans les dossiers de configuration détectés"
    } else {
        "Non installé"
    });
    let gsi_btn = gtk4::Button::with_label(if gsi_installed {
        "Retirer"
    } else {
        "Installer"
    });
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
    page_int.add(&grp_gsi);

    let grp_br = adw::PreferencesGroup::new();
    grp_br.set_title("Pont Logitech LED SDK (Proton / Wine)");
    grp_br.set_description(Some(
        "Relaye les effets RGB des jeux Windows exécutés via Steam Proton vers la G502.",
    ));
    if prefixes.is_empty() {
        let empty = adw::ActionRow::new();
        empty.set_title("Aucun préfixe Proton détecté");
        empty.set_subtitle("Lancez un jeu Steam Proton au moins une fois pour le voir ici.");
        grp_br.add(&empty);
    } else {
        for p in prefixes.iter().take(12) {
            let name = p["name"].as_str().unwrap_or("Jeu Proton");
            let path = p["path"].as_str().unwrap_or("").to_string();
            let inst = p["installed"].as_bool().unwrap_or(false);
            let row = adw::ActionRow::new();
            row.set_title(name);
            row.set_subtitle(if inst { "Pont actif" } else { "Non installé" });
            let b = gtk4::Button::with_label(if inst { "Retirer" } else { "Installer" });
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
    page_int.add(&grp_br);
    dialog.add(&page_int);

    dialog.present(Some(parent));
}

pub fn present_about(parent: &adw::ApplicationWindow) {
    let about = adw::AboutDialog::new();
    about.set_application_name("G502 Hub");
    about.set_version(env!("CARGO_PKG_VERSION"));
    about.set_developer_name("Lucas Martinati");
    about.set_comments(
        "Studio natif Rust + GTK4 / libadwaita pour la souris Logitech G502 HERO sous Linux.",
    );
    about.set_application_icon("input-mouse-symbolic");
    about.set_license_type(gtk4::License::Gpl30);
    about.set_debug_info(&desktop::session_info().join("\n"));
    about.present(Some(parent));
}
