//! Dialogues natifs libadwaita : Préférences (Langue Auto/FR/EN, Permissions, Ponts, MAJ) & À propos.
use crate::state::{Lang, LangPref, SharedState, detect_system_lang, t};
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
    dialog.set_title(t(lang, "Paramètres", "Preferences"));
    dialog.set_content_width(660);
    dialog.set_content_height(620);

    // ── Page 1 : Général & Matériel ──
    let page_gen = adw::PreferencesPage::new();
    page_gen.set_title(t(lang, "Général", "General"));
    page_gen.set_icon_name(Some("emblem-system-symbolic"));

    let grp_app = adw::PreferencesGroup::new();
    grp_app.set_title(t(lang, "Application & Souris", "Application & Mouse"));

    // ── Langue : Auto (détection système) / Français / English ──
    let sys_name = match detect_system_lang() {
        Lang::Fr => "Français",
        Lang::En => "English",
    };
    let lang_row = adw::ActionRow::new();
    lang_row.set_title(t(lang, "Langue de l'interface", "Interface Language"));
    lang_row.set_subtitle(&match lang {
        Lang::Fr => format!("Automatique détecte la langue du système ({sys_name})"),
        Lang::En => format!("Automatic follows your system language ({sys_name})"),
    });

    let lang_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    lang_box.add_css_class("linked");
    lang_box.set_valign(gtk4::Align::Center);

    let mut first_lb: Option<gtk4::ToggleButton> = None;
    for (pref, label) in [
        (LangPref::Auto, t(lang, "Auto", "Auto")),
        (LangPref::Fr, "Français"),
        (LangPref::En, "English"),
    ] {
        let b = gtk4::ToggleButton::with_label(label);
        if let Some(ref g) = first_lb {
            b.set_group(Some(g));
        } else {
            first_lb = Some(b.clone());
        }
        b.set_active(lang_pref == pref);
        let s = state.clone();
        let cb = on_change.clone();
        let dlg = dialog.clone();
        let par = parent.clone();
        let rf = restart_fn.clone();
        b.connect_toggled(move |tb| {
            if tb.is_active() && s.borrow().lang_pref != pref {
                s.borrow_mut().set_lang_pref(pref);
                cb();
                // Rouvre le dialogue dans la nouvelle langue pour un rafraîchissement complet instantané
                dlg.close();
                present_preferences(&s, &par, &cb, &rf);
            }
        });
        lang_box.append(&b);
    }
    lang_row.add_suffix(&lang_box);
    grp_app.add(&lang_row);

    // Photo produit G502 HERO
    let photo_exists = desktop::photo_path().is_file();
    let photo_row = adw::ActionRow::new();
    photo_row.set_title(t(
        lang,
        "Photo produit Logitech G502 HERO",
        "Logitech G502 HERO Product Photo",
    ));
    photo_row.set_subtitle(if photo_exists {
        t(
            lang,
            "Image haute définition en cache local",
            "High-resolution image cached locally",
        )
    } else {
        t(
            lang,
            "Non téléchargée — cliquez pour la récupérer depuis Logitech",
            "Not downloaded — click to fetch from Logitech",
        )
    });
    let photo_btn = gtk4::Button::with_label(if photo_exists {
        t(lang, "Retélécharger", "Re-download")
    } else {
        t(lang, "Télécharger", "Download")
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
    udev_row.set_title(t(
        lang,
        "Permissions matériel (udev / uinput)",
        "Hardware Permissions (udev / uinput)",
    ));
    udev_row.set_subtitle(match udev_status {
        "current" => t(
            lang,
            "Règles udev à jour — accès souris et macros clavier actif",
            "udev rules up to date — mouse and keyboard macro access active",
        ),
        "old" => t(
            lang,
            "Ancienne règle détectée — mise à jour recommandée",
            "Older udev rule detected — update recommended",
        ),
        _ => t(
            lang,
            "Règle udev manquante — requise pour écrire dans la souris sans root",
            "Missing udev rule — required to write to the mouse without root",
        ),
    });
    let udev_btn = gtk4::Button::with_label(if udev_status == "current" {
        t(lang, "Réinstaller", "Reinstall")
    } else {
        t(lang, "Installer les règles…", "Install rules…")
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
    ref_row.set_title(t(lang, "Détection du périphérique", "Device Detection"));
    ref_row.set_subtitle(t(
        lang,
        "Relance une lecture complète de la G502 HERO via le service",
        "Reloads full G502 HERO memory state from the background service",
    ));
    let ref_btn = gtk4::Button::with_label(t(lang, "Actualiser", "Refresh"));
    ref_btn.set_valign(gtk4::Align::Center);
    {
        let s = state.clone();
        let cb = on_change.clone();
        ref_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            let l = st.lang;
            st.send("refresh", json!({}));
            st.notify(
                "info",
                t(
                    l,
                    "Lecture de la souris relancée",
                    "Reloading mouse configuration",
                ),
            );
            drop(st);
            cb();
        });
    }
    ref_row.add_suffix(&ref_btn);
    grp_app.add(&ref_row);
    page_gen.add(&grp_app);

    // Mises à jour
    let grp_upd = adw::PreferencesGroup::new();
    grp_upd.set_title(t(lang, "Mises à jour", "Updates"));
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
        upd_row.set_subtitle(&match lang {
            Lang::Fr => format!(
                "Le service tourne déjà en v{service_ver} — redémarrez l'interface."
            ),
            Lang::En => format!("Service is already running v{service_ver} — restart the app."),
        });
        let rst = gtk4::Button::with_label(t(lang, "Redémarrer", "Restart"));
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
        upd_row.set_subtitle(&match lang {
            Lang::Fr => format!("Version {} disponible", info.latest_version),
            Lang::En => format!("Version {} available", info.latest_version),
        });
        let inst = gtk4::Button::with_label(t(
            lang,
            "Installer la mise à jour",
            "Install update",
        ));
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
        upd_row.set_subtitle(t(
            lang,
            "Vérifiez si une nouvelle version est publiée sur GitHub",
            "Check GitHub Releases for a newer version",
        ));
        let chk = gtk4::Button::with_label(t(lang, "Vérifier", "Check"));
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
    page_int.set_title(t(lang, "Intégrations", "Integrations"));
    page_int.set_icon_name(Some("applications-games-symbolic"));

    let (gsi, prefixes) = {
        let st = state.borrow();
        (st.gsi.clone(), st.prefixes.clone())
    };

    let grp_gsi = adw::PreferencesGroup::new();
    grp_gsi.set_title("Game State Integration (CS2 / Dota 2)");
    grp_gsi.set_description(Some(t(
        lang,
        "Permet à l'éclairage Lightsync de réagir aux événements en jeu (vie, bombe, victoire…).",
        "Lets Lightsync react to live in-game events (health, bomb, round win…).",
    )));
    let gsi_row = adw::ActionRow::new();
    let gsi_installed = gsi["installed"].as_bool().unwrap_or(false);
    gsi_row.set_title(t(lang, "Fichiers GSI Steam", "Steam GSI Config Files"));
    gsi_row.set_subtitle(if gsi_installed {
        t(
            lang,
            "Installé dans les dossiers de configuration détectés",
            "Installed in detected game config folders",
        )
    } else {
        t(lang, "Non installé", "Not installed")
    });
    let gsi_btn = gtk4::Button::with_label(if gsi_installed {
        t(lang, "Retirer", "Remove")
    } else {
        t(lang, "Installer", "Install")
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
    grp_br.set_title(t(
        lang,
        "Pont Logitech LED SDK (Proton / Wine)",
        "Logitech LED SDK Bridge (Proton / Wine)",
    ));
    grp_br.set_description(Some(t(
        lang,
        "Relaye les effets RGB des jeux Windows exécutés via Steam Proton vers la G502.",
        "Forwards RGB effects from Windows games running in Steam Proton to your G502.",
    )));
    if prefixes.is_empty() {
        let empty = adw::ActionRow::new();
        empty.set_title(t(
            lang,
            "Aucun préfixe Proton détecté",
            "No Proton prefixes detected",
        ));
        empty.set_subtitle(t(
            lang,
            "Lancez un jeu Steam Proton au moins une fois pour le voir ici.",
            "Launch a Steam Proton game at least once to see it here.",
        ));
        grp_br.add(&empty);
    } else {
        for p in prefixes.iter().take(12) {
            let name = p["name"]
                .as_str()
                .unwrap_or(t(lang, "Jeu Proton", "Proton Game"));
            let path = p["path"].as_str().unwrap_or("").to_string();
            let inst = p["installed"].as_bool().unwrap_or(false);
            let row = adw::ActionRow::new();
            row.set_title(name);
            row.set_subtitle(if inst {
                t(lang, "Pont actif", "Bridge active")
            } else {
                t(lang, "Non installé", "Not installed")
            });
            let b = gtk4::Button::with_label(if inst {
                t(lang, "Retirer", "Remove")
            } else {
                t(lang, "Installer", "Install")
            });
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

pub fn present_about(parent: &adw::ApplicationWindow, lang: Lang) {
    let about = adw::AboutDialog::new();
    about.set_application_name("G502 Hub");
    about.set_version(env!("CARGO_PKG_VERSION"));
    about.set_developer_name("Lucas Martinati");
    about.set_comments(t(
        lang,
        "Studio natif Rust + GTK4 / libadwaita pour la souris Logitech G502 HERO sous Linux.",
        "Native Rust + GTK4 / libadwaita studio for the Logitech G502 HERO on Linux.",
    ));
    about.set_application_icon("io.github.lucas_martinati.G502Hub");
    about.set_license_type(gtk4::License::Gpl30);
    about.set_debug_info(&desktop::session_info().join("\n"));
    about.present(Some(parent));
}
