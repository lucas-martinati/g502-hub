//! Onglet Assignations des boutons (clic direct + glisser-déposer natif GTK4, bilingue FR / EN).
use crate::{
    state::{
        BUTTON_SHORT_TAGS, SharedState, assignment_label, button_name, new_macro_for,
        shortcut_label, t,
    },
    widgets::{clear_box, confirm_alert, keycap_label},
};
use g502_hub::{input, parity};
use gtk4::{gdk, glib, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

type CommandEntry = (&'static str, &'static str, &'static str);
type CommandGroup = (&'static str, &'static str, &'static [CommandEntry]);

const COMMAND_GROUPS: &[CommandGroup] = &[
    (
        "Souris",
        "Mouse",
        &[
            ("left", "Clic gauche", "Left Click"),
            ("right", "Clic droit", "Right Click"),
            ("middle", "Clic molette", "Middle Click"),
            ("back", "Précédent", "Back"),
            ("forward", "Suivant", "Forward"),
        ],
    ),
    (
        "Défilement",
        "Scroll",
        &[
            ("tilt-left", "Défilement gauche", "Scroll Left"),
            ("tilt-right", "Défilement droite", "Scroll Right"),
            ("scroll-up", "Molette haut", "Scroll Up"),
            ("scroll-down", "Molette bas", "Scroll Down"),
        ],
    ),
    (
        "DPI & Sensibilité",
        "DPI & Sensitivity",
        &[
            ("dpi-up", "DPI +", "DPI Up"),
            ("dpi-down", "DPI −", "DPI Down"),
            ("dpi-cycle", "Cycle DPI", "DPI Cycle"),
            ("dpi-default", "DPI par défaut", "Default DPI"),
            ("dpi-shift", "DPI Shift (sniper)", "DPI Shift (Sniper)"),
        ],
    ),
    (
        "Profils & Couches",
        "Profiles & Layers",
        &[
            ("profile-next", "Profil suivant", "Next Profile"),
            ("profile-prev", "Profil précédent", "Previous Profile"),
            ("profile-cycle", "Cycle profils", "Cycle Profiles"),
            ("gshift", "G-Shift (maintenir)", "G-Shift (Hold)"),
        ],
    ),
];

const MEDIA_ITEMS: &[(&str, &str, &str)] = &[
    ("media:play", "Lecture / Pause", "Play / Pause"),
    ("media:next", "Piste suivante", "Next Track"),
    ("media:prev", "Piste précédente", "Previous Track"),
    ("media:stop", "Arrêt", "Stop"),
    ("media:vol-up", "Volume +", "Volume Up"),
    ("media:vol-down", "Volume −", "Volume Down"),
    ("media:mute", "Muet", "Mute"),
];

pub fn assign_binding_to(
    state: &SharedState,
    parent: &impl IsA<gtk4::Widget>,
    btn_idx: usize,
    value: String,
    on_change: &Rc<dyn Fn()>,
) {
    let (is_primary_left, lang) = {
        let st = state.borrow();
        let left_warn = st.layer == 0
            && btn_idx == 0
            && value != "left"
            && st.bindings[0]
                .iter()
                .enumerate()
                .filter(|&(i, b)| i != btn_idx && b == "left")
                .count()
                == 0;
        (left_warn, st.lang)
    };

    if is_primary_left {
        let s = state.clone();
        let cb = on_change.clone();
        let val = value.clone();
        confirm_alert(
            parent,
            lang,
            t(lang, "Réassigner le clic gauche ?", "Reassign Left Click?"),
            t(
                lang,
                "Aucun autre bouton n'est assigné au clic gauche sur ce profil.",
                "No other button is assigned to Left Click on this profile.",
            ),
            t(lang, "Réassigner", "Reassign"),
            true,
            move || {
                commit_assign(&s, btn_idx, val.clone());
                cb();
            },
        );
        return;
    }

    commit_assign(state, btn_idx, value);
    on_change();
}

fn commit_assign(state: &SharedState, btn_idx: usize, value: String) {
    let mut st = state.borrow_mut();
    st.selected_button = btn_idx;
    let layer = st.layer;
    let slot = st.slot;
    let lang = st.lang;

    if let Some(macro_id) = value.strip_prefix("macro:") {
        st.send(
            "assign_macro",
            json!({
                "slot": slot,
                "layer": layer,
                "button": btn_idx,
                "macro_id": macro_id,
            }),
        );
        st.notify(
            "success",
            t(lang, "Macro assignée au bouton", "Macro assigned to button"),
        );
        st.bump();
        return;
    }

    let had_macro = st
        .bindings
        .get(layer)
        .and_then(|v| v.get(btn_idx))
        .is_some_and(|raw| parity::macro_on(&st.settings, slot, layer, btn_idx, raw).is_some());
    if had_macro {
        st.send(
            "assign_macro",
            json!({
                "slot": slot,
                "layer": layer,
                "button": btn_idx,
                "macro_id": serde_json::Value::Null,
            }),
        );
    }

    if let Some(slot_b) = st.bindings[layer].get_mut(btn_idx) {
        *slot_b = value;
        st.mark_dirty();
    }
}

pub struct ButtonsPage {
    pub root: gtk4::Box,
    hero_box: gtk4::Box,
    search: gtk4::SearchEntry,
    body: gtk4::Box,
    last_sig: Rc<RefCell<String>>,
}

impl ButtonsPage {
    pub fn new(state: SharedState, on_change: Rc<dyn Fn()>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        root.set_margin_start(16);
        root.set_margin_end(16);
        root.set_margin_top(16);
        root.set_margin_bottom(20);

        let hero_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);

        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some("Rechercher commande, touche, macro…"));
        {
            let s = state.clone();
            let cb = on_change.clone();
            search.connect_search_changed(move |e| {
                s.borrow_mut().button_search = e.text().to_string();
                cb();
            });
        }

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 12);

        root.append(&hero_box);
        root.append(&search);
        root.append(&body);

        Self {
            root,
            hero_box,
            search,
            body,
            last_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(
        &self,
        state: &SharedState,
        parent: &gtk4::Widget,
        on_change: &Rc<dyn Fn()>,
    ) {
        let st = state.borrow();
        if st.bindings[st.layer].len() <= st.selected_button {
            return;
        }
        let lang = st.lang;
        let layer = st.layer;
        let btn = st.selected_button;
        let cat = st.button_category;
        let query = st.button_search.trim().to_lowercase();
        let capturing = st.capture_binding;
        let current_raw = st.bindings[layer][btn].clone();
        let has_gshift = st.bindings[0].iter().any(|b| b == "gshift");
        let friendly = assignment_label(
            lang,
            &st.settings,
            st.slot,
            layer,
            btn,
            &current_raw,
            &st.typing,
        );
        let macro_sel = parity::macro_on(&st.settings, st.slot, layer, btn, &current_raw);
        let macros = st.settings["macros"].as_array().cloned().unwrap_or_default();
        let typing = st.typing.clone();

        let sig = format!(
            "{:?}|{layer}|{btn}|{cat}|{query}|{capturing}|{current_raw}|{friendly}|{has_gshift}|{:?}|{}",
            lang,
            macro_sel,
            macros.len()
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;

        self.search.set_placeholder_text(Some(t(
            lang,
            "Rechercher commande, touche, macro…",
            "Search commands, keys, media, macros…",
        )));

        // ── Carte Héros du bouton sélectionné ──
        clear_box(&self.hero_box);

        if layer == 1 && !has_gshift {
            let warn = adw::Banner::new(t(
                lang,
                "Aucun bouton n'est assigné à G-Shift sur la couche Standard (G6 recommandé).",
                "No button is assigned to G-Shift on the Primary layer yet (G6 works great).",
            ));
            warn.set_revealed(true);
            self.hero_box.append(&warn);
        }

        let hero = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        hero.add_css_class(if layer == 1 {
            "selected-hero-gshift"
        } else {
            "selected-hero"
        });

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        title_col.set_hexpand(true);

        let tag_lbl = gtk4::Label::new(Some(if layer == 1 {
            t(lang, "COUCHE G-SHIFT", "G-SHIFT LAYER")
        } else {
            t(lang, "BOUTON SÉLECTIONNÉ", "SELECTED BUTTON")
        }));
        tag_lbl.set_xalign(0.0);
        tag_lbl.add_css_class("caption-upper");

        let btn_title = format!(
            "{} · {}",
            BUTTON_SHORT_TAGS.get(btn).copied().unwrap_or(""),
            button_name(lang, btn)
        );
        let name_lbl = gtk4::Label::new(Some(&btn_title));
        name_lbl.set_xalign(0.0);
        name_lbl.add_css_class("title-4");
        title_col.append(&tag_lbl);
        title_col.append(&name_lbl);
        top_row.append(&title_col);

        let reset_btn = gtk4::Button::from_icon_name("edit-undo-symbolic");
        reset_btn.add_css_class("flat");
        reset_btn.add_css_class("circular");
        reset_btn.set_tooltip_text(Some(t(lang, "Rétablir par défaut", "Reset to default")));
        {
            let s = state.clone();
            let p = parent.clone();
            let cb = on_change.clone();
            reset_btn.connect_clicked(move |_| {
                let target_val = {
                    let st = s.borrow();
                    if st.layer == 1 {
                        Some("unassigned".to_string())
                    } else {
                        st.snap
                            .factory
                            .get((st.slot.saturating_sub(1)) % st.snap.factory.len().max(1))
                            .map(|f| input::describe_binding(f.buttons[st.selected_button]))
                    }
                };
                if let Some(val) = target_val {
                    assign_binding_to(&s, &p, btn, val, &cb);
                }
            });
        }
        let disable_btn = gtk4::Button::from_icon_name("action-unavailable-symbolic");
        disable_btn.add_css_class("flat");
        disable_btn.add_css_class("circular");
        disable_btn.set_tooltip_text(Some(if layer == 1 {
            t(lang, "Effacer l'assignation G-Shift", "Clear G-Shift binding")
        } else {
            t(lang, "Désactiver ce bouton", "Disable button")
        }));
        {
            let s = state.clone();
            let p = parent.clone();
            let cb = on_change.clone();
            disable_btn.connect_clicked(move |_| {
                let val = if s.borrow().layer == 1 {
                    "unassigned"
                } else {
                    "disabled"
                };
                assign_binding_to(&s, &p, btn, val.into(), &cb);
            });
        }
        top_row.append(&reset_btn);
        top_row.append(&disable_btn);
        hero.append(&top_row);

        let cur_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let cur_lbl = gtk4::Label::new(Some(t(lang, "Action actuelle", "Current action")));
        cur_lbl.add_css_class("dim-label");
        cur_lbl.set_hexpand(true);
        cur_lbl.set_xalign(0.0);
        cur_row.append(&cur_lbl);
        cur_row.append(&keycap_label(&friendly));
        hero.append(&cur_row);

        let hint = gtk4::Label::new(Some(t(
            lang,
            "Cliquez une action ci-dessous ou glissez-la sur la souris.",
            "Click an action below or drag it directly onto the mouse.",
        )));
        hint.set_xalign(0.0);
        hint.add_css_class("drag-hint");
        hero.append(&hint);

        self.hero_box.append(&hero);

        // ── Corps : Recherche ou Onglets Catégories ──
        clear_box(&self.body);

        let make_draggable_row =
            |label: &str, right_pill: Option<&str>, selected: bool, value: String| {
                let row = gtk4::ListBoxRow::new();
                row.add_css_class("assign-row");
                if selected {
                    row.add_css_class(if layer == 1 {
                        "assign-row-gshift"
                    } else {
                        "assign-row-active"
                    });
                }
                let h = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                h.set_margin_top(4);
                h.set_margin_bottom(4);
                h.set_margin_start(4);
                h.set_margin_end(4);

                let grip = gtk4::Image::from_icon_name("list-drag-handle-symbolic");
                grip.set_opacity(0.35);
                h.append(&grip);

                let l = gtk4::Label::new(Some(label));
                l.set_xalign(0.0);
                l.set_hexpand(true);
                l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                h.append(&l);

                if let Some(rp) = right_pill {
                    h.append(&keycap_label(rp));
                }
                row.set_child(Some(&h));

                let click = gtk4::GestureClick::new();
                {
                    let s = state.clone();
                    let p = parent.clone();
                    let cb = on_change.clone();
                    let v = value.clone();
                    click.connect_released(move |_, _, _, _| {
                        let cur_btn = s.borrow().selected_button;
                        assign_binding_to(&s, &p, cur_btn, v.clone(), &cb);
                    });
                }
                row.add_controller(click);

                let drag = gtk4::DragSource::new();
                drag.set_actions(gdk::DragAction::COPY);
                {
                    let v = value.clone();
                    drag.connect_prepare(move |_, _, _| {
                        Some(gdk::ContentProvider::for_value(&glib::Value::from(&v)))
                    });
                }
                row.add_controller(drag);

                row
            };

        if !query.is_empty() {
            let list = gtk4::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk4::SelectionMode::None);
            let mut found = 0;

            for &(_, _, items) in COMMAND_GROUPS {
                for &(code, l_fr, l_en) in items {
                    let label = t(lang, l_fr, l_en);
                    if l_fr.to_lowercase().contains(&query)
                        || l_en.to_lowercase().contains(&query)
                        || code.contains(&query)
                    {
                        list.append(&make_draggable_row(
                            label,
                            None,
                            macro_sel.is_none() && current_raw == code,
                            code.to_string(),
                        ));
                        found += 1;
                    }
                }
            }
            for &(code, l_fr, l_en) in MEDIA_ITEMS {
                let label = t(lang, l_fr, l_en);
                if l_fr.to_lowercase().contains(&query)
                    || l_en.to_lowercase().contains(&query)
                    || code.contains(&query)
                {
                    list.append(&make_draggable_row(
                        label,
                        None,
                        macro_sel.is_none() && current_raw == code,
                        code.to_string(),
                    ));
                    found += 1;
                }
            }
            for &(combo, en_label) in parity::SHORTCUTS {
                let raw = parity::shortcut_binding(combo, &typing);
                let disp = parity::friendly_binding(&raw, &typing);
                let label = shortcut_label(lang, en_label);
                if label.to_lowercase().contains(&query)
                    || en_label.to_lowercase().contains(&query)
                    || disp.to_lowercase().contains(&query)
                {
                    list.append(&make_draggable_row(
                        label,
                        Some(&disp),
                        macro_sel.is_none() && current_raw == raw,
                        raw,
                    ));
                    found += 1;
                }
            }
            for m in &macros {
                let name = m["name"].as_str().unwrap_or("Macro");
                let id = m["id"].as_str().unwrap_or("");
                if name.to_lowercase().contains(&query) {
                    list.append(&make_draggable_row(
                        &format!("Macro · {name}"),
                        None,
                        macro_sel.as_deref() == Some(id),
                        format!("macro:{id}"),
                    ));
                    found += 1;
                }
            }

            if found == 0 {
                let empty = gtk4::Label::new(Some(t(
                    lang,
                    "Aucune action correspondante.",
                    "No matching actions.",
                )));
                empty.add_css_class("dim-label");
                empty.set_margin_top(16);
                self.body.append(&empty);
            } else {
                self.body.append(&list);
            }
            return;
        }

        // Sélecteur de catégorie segmenté (groupé en radio)
        let cat_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        cat_bar.add_css_class("linked");
        cat_bar.set_homogeneous(true);
        let mut first_cat: Option<gtk4::ToggleButton> = None;
        for (i, (l_fr, l_en)) in [
            ("Commandes", "Commands"),
            ("Touches", "Keys"),
            ("Média", "Media"),
            ("Macros", "Macros"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = gtk4::ToggleButton::with_label(t(lang, l_fr, l_en));
            if let Some(ref g) = first_cat {
                b.set_group(Some(g));
            } else {
                first_cat = Some(b.clone());
            }
            b.set_active(cat == i);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_toggled(move |tb| {
                if tb.is_active() && s.borrow().button_category != i {
                    let mut st = s.borrow_mut();
                    st.button_category = i;
                    st.capture_binding = false;
                    drop(st);
                    cb();
                }
            });
            cat_bar.append(&b);
        }
        self.body.append(&cat_bar);

        match cat {
            0 => {
                for &(g_fr, g_en, items) in COMMAND_GROUPS {
                    let grp = adw::PreferencesGroup::new();
                    grp.set_title(t(lang, g_fr, g_en));
                    let list = gtk4::ListBox::new();
                    list.add_css_class("boxed-list");
                    list.set_selection_mode(gtk4::SelectionMode::None);
                    for &(code, l_fr, l_en) in items {
                        list.append(&make_draggable_row(
                            t(lang, l_fr, l_en),
                            None,
                            macro_sel.is_none() && current_raw == code,
                            code.to_string(),
                        ));
                    }
                    grp.add(&list);
                    self.body.append(&grp);
                }
            }
            1 => {
                let cap_btn = gtk4::Button::with_label(if capturing {
                    t(
                        lang,
                        "Appuyez sur une touche ou un raccourci… (Échap annule)",
                        "Press any key or shortcut… (Esc cancels)",
                    )
                } else {
                    t(lang, "Capturer une touche clavier…", "Record keyboard shortcut…")
                });
                cap_btn.add_css_class(if capturing {
                    "destructive-action"
                } else {
                    "suggested-action"
                });
                cap_btn.add_css_class("pill");
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    cap_btn.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        st.capture_binding = !st.capture_binding;
                        drop(st);
                        cb();
                    });
                }
                self.body.append(&cap_btn);

                let grp = adw::PreferencesGroup::new();
                grp.set_title(t(lang, "Raccourcis courants", "Common shortcuts"));
                let list = gtk4::ListBox::new();
                list.add_css_class("boxed-list");
                list.set_selection_mode(gtk4::SelectionMode::None);
                for &(combo, en_label) in parity::SHORTCUTS {
                    let raw = parity::shortcut_binding(combo, &typing);
                    let disp = parity::friendly_binding(&raw, &typing);
                    list.append(&make_draggable_row(
                        shortcut_label(lang, en_label),
                        Some(&disp),
                        macro_sel.is_none() && current_raw == raw,
                        raw,
                    ));
                }
                grp.add(&list);
                self.body.append(&grp);
            }
            2 => {
                let grp = adw::PreferencesGroup::new();
                grp.set_title(t(lang, "Contrôles multimédia", "Media controls"));
                let list = gtk4::ListBox::new();
                list.add_css_class("boxed-list");
                list.set_selection_mode(gtk4::SelectionMode::None);
                for &(code, l_fr, l_en) in MEDIA_ITEMS {
                    list.append(&make_draggable_row(
                        t(lang, l_fr, l_en),
                        None,
                        macro_sel.is_none() && current_raw == code,
                        code.to_string(),
                    ));
                }
                grp.add(&list);
                self.body.append(&grp);
            }
            _ => {
                let new_b = gtk4::Button::with_label(t(
                    lang,
                    "Créer une nouvelle macro…",
                    "Create new macro…",
                ));
                new_b.add_css_class("pill");
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    new_b.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        let m = new_macro_for(st.lang);
                        st.selected_macro_id = m["id"].as_str().map(str::to_owned);
                        st.macro_draft = Some(m);
                        st.macro_dirty = true;
                        st.selected_macro_step = None;
                        st.tab = "macros".into();
                        drop(st);
                        cb();
                    });
                }
                self.body.append(&new_b);

                if macros.is_empty() {
                    let lbl = gtk4::Label::new(Some(t(
                        lang,
                        "Aucune macro enregistrée. Créez-en une pour l'assigner ou la glisser sur la souris.",
                        "No macros yet. Create one to assign or drag it onto the mouse.",
                    )));
                    lbl.add_css_class("dim-label");
                    lbl.set_wrap(true);
                    lbl.set_margin_top(12);
                    self.body.append(&lbl);
                } else {
                    let grp = adw::PreferencesGroup::new();
                    grp.set_title(t(lang, "Vos macros", "Your macros"));
                    let list = gtk4::ListBox::new();
                    list.add_css_class("boxed-list");
                    list.set_selection_mode(gtk4::SelectionMode::None);
                    for m in &macros {
                        let id = m["id"].as_str().unwrap_or("");
                        let name = m["name"].as_str().unwrap_or("Macro");
                        let badge = if m["target"] == "mouse" {
                            Some(t(lang, "Souris", "Onboard"))
                        } else {
                            None
                        };
                        list.append(&make_draggable_row(
                            name,
                            badge,
                            macro_sel.as_deref() == Some(id),
                            format!("macro:{id}"),
                        ));
                    }
                    grp.add(&list);
                    self.body.append(&grp);
                }
            }
        }
    }
}
