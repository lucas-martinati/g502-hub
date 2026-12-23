//! Studio Macros façon Logitech G HUB (100% bilingue FR / EN).
use crate::{
    state::{Lang, SharedState, make_id, new_macro_for, t},
    widgets::{clear_box, confirm_alert},
};
use g502_hub::parity;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const MACRO_MODES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "once",
        "Sans répétition",
        "No Repeat",
        "Exécute la séquence une seule fois",
        "Plays the sequence once on press",
    ),
    (
        "while_held",
        "Répéter tant que maintenu",
        "Repeat While Holding",
        "Boucle tant que le bouton reste enfoncé",
        "Loops while the button stays held",
    ),
    (
        "toggle",
        "Basculer (Toggle)",
        "Toggle",
        "Démarre au premier clic, s'arrête au suivant",
        "Starts on first press, stops on second",
    ),
];

const MEDIA_KEYS: &[(&str, &str, &str)] = &[
    ("play", "Lecture / Pause", "Play / Pause"),
    ("next", "Piste suivante", "Next Track"),
    ("prev", "Piste précédente", "Previous Track"),
    ("stop", "Arrêt", "Stop"),
    ("vol-up", "Volume +", "Volume Up"),
    ("vol-down", "Volume −", "Volume Down"),
    ("mute", "Muet", "Mute"),
];

pub struct MacrosPage {
    pub root: gtk4::Box,
    new_btn: gtk4::Button,
    list_box: gtk4::Box,
    editor_box: gtk4::Box,
    last_list_sig: Rc<RefCell<String>>,
    last_editor_sig: Rc<RefCell<String>>,
}

impl MacrosPage {
    pub fn new(state: SharedState, on_change: Rc<dyn Fn()>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let left = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        left.add_css_class("inspector-pane");
        left.set_size_request(272, -1);

        let left_inner = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        left_inner.set_margin_start(14);
        left_inner.set_margin_end(14);
        left_inner.set_margin_top(16);
        left_inner.set_margin_bottom(16);
        left_inner.set_vexpand(true);

        let init_lang = state.borrow().lang;
        let new_btn = gtk4::Button::with_label(t(
            init_lang,
            "+ Nouvelle macro",
            "+ New Macro",
        ));
        new_btn.add_css_class("suggested-action");
        new_btn.add_css_class("pill");
        {
            let s = state.clone();
            let cb = on_change.clone();
            new_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let m = new_macro_for(st.lang);
                st.selected_macro_id = m["id"].as_str().map(str::to_owned);
                st.macro_draft = Some(m);
                st.macro_dirty = true;
                st.selected_macro_step = None;
                st.recording = false;
                st.capture_step = None;
                drop(st);
                cb();
            });
        }
        left_inner.append(&new_btn);

        let list_scroll = gtk4::ScrolledWindow::new();
        list_scroll.set_hscrollbar_policy(gtk4::PolicyType::Never);
        list_scroll.set_vexpand(true);
        let list_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        list_scroll.set_child(Some(&list_box));
        left_inner.append(&list_scroll);
        left.append(&left_inner);

        let right_scroll = gtk4::ScrolledWindow::new();
        right_scroll.set_hscrollbar_policy(gtk4::PolicyType::Never);
        right_scroll.set_hexpand(true);
        right_scroll.set_vexpand(true);

        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(960);
        clamp.set_tightening_threshold(700);
        let editor_box = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
        editor_box.set_margin_start(28);
        editor_box.set_margin_end(28);
        editor_box.set_margin_top(24);
        editor_box.set_margin_bottom(32);
        clamp.set_child(Some(&editor_box));
        right_scroll.set_child(Some(&clamp));

        root.append(&left);
        root.append(&right_scroll);

        Self {
            root,
            new_btn,
            list_box,
            editor_box,
            last_list_sig: Rc::new(RefCell::new(String::new())),
            last_editor_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(
        &self,
        state: &SharedState,
        parent: &gtk4::Widget,
        on_change: &Rc<dyn Fn()>,
    ) {
        let (lang, macros, sel_id, draft, dirty, sel_step, recording, cap_step, typing) = {
            let st = state.borrow();
            (
                st.lang,
                st.settings["macros"].as_array().cloned().unwrap_or_default(),
                st.selected_macro_id.clone(),
                st.macro_draft.clone(),
                st.macro_dirty,
                st.selected_macro_step,
                st.recording,
                st.capture_step,
                st.typing.clone(),
            )
        };

        self.new_btn
            .set_label(t(lang, "+ Nouvelle macro", "+ New Macro"));

        // 1. Liste gauche
        let list_sig = format!("{:?}|{:?}|{:?}|{dirty}", lang, macros, sel_id);
        if *self.last_list_sig.borrow() != list_sig {
            *self.last_list_sig.borrow_mut() = list_sig;
            clear_box(&self.list_box);

            if let Some(d) = &draft
                && !macros.iter().any(|m| m["id"] == d["id"])
            {
                self.list_box.append(&build_macro_list_card(
                    lang, d, true, true, state, on_change,
                ));
            }
            for m in &macros {
                let id = m["id"].as_str().unwrap_or("");
                let is_sel = sel_id.as_deref() == Some(id);
                let show = if is_sel {
                    draft.as_ref().unwrap_or(m)
                } else {
                    m
                };
                self.list_box.append(&build_macro_list_card(
                    lang,
                    show,
                    is_sel,
                    is_sel && dirty,
                    state,
                    on_change,
                ));
            }
            if macros.is_empty() && draft.is_none() {
                let empty = gtk4::Label::new(Some(t(
                    lang,
                    "Aucune macro pour le moment.",
                    "No macros yet.",
                )));
                empty.add_css_class("dim-label");
                empty.set_margin_top(20);
                self.list_box.append(&empty);
            }
        }

        // 2. Studio droite
        let editor_sig = format!(
            "{:?}|{:?}|{dirty}|{:?}|{recording}|{:?}",
            lang, draft, sel_step, cap_step
        );
        if *self.last_editor_sig.borrow() == editor_sig {
            return;
        }
        *self.last_editor_sig.borrow_mut() = editor_sig;
        clear_box(&self.editor_box);

        let Some(m) = draft else {
            let status = adw::StatusPage::new();
            status.set_icon_name(Some("media-playback-start-symbolic"));
            status.set_title(t(lang, "Studio Macros", "Macro Studio"));
            status.set_description(Some(t(
                lang,
                "Enregistrez des séquences de touches, du texte ou des clics souris, puis glissez vos macros sur les boutons de la G502.",
                "Record keystrokes, text, or mouse clicks, then drag your macros onto any G502 button.",
            )));
            let btn = gtk4::Button::with_label(t(lang, "Créer une macro", "Create a macro"));
            btn.add_css_class("suggested-action");
            btn.add_css_class("pill");
            btn.set_halign(gtk4::Align::Center);
            let s = state.clone();
            let cb = on_change.clone();
            btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let nm = new_macro_for(st.lang);
                st.selected_macro_id = nm["id"].as_str().map(str::to_owned);
                st.macro_draft = Some(nm);
                st.macro_dirty = true;
                st.selected_macro_step = None;
                drop(st);
                cb();
            });
            status.set_child(Some(&btn));
            self.editor_box.append(&status);
            return;
        };

        let macro_id = m["id"].as_str().unwrap_or("").to_string();
        let on_mouse = m["target"] == "mouse";
        let mode = m["mode"].as_str().unwrap_or("once").to_string();
        let use_std_delay = m["use_standard_delay"].as_bool().unwrap_or(false);
        let std_delay_ms = m["standard_delay_ms"]
            .as_u64()
            .or_else(|| m["repeat_ms"].as_u64())
            .unwrap_or(50)
            .clamp(5, 10000);
        let steps = m["steps"].as_array().cloned().unwrap_or_default();
        let validation = parity::macro_size(&m, &typing);
        let exists_saved = macros.iter().any(|x| x["id"] == m["id"]);

        // En-tête
        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let name_e = gtk4::Entry::new();
        name_e.add_css_class("macro-title-entry");
        name_e.set_hexpand(true);
        name_e.set_text(
            m["name"]
                .as_str()
                .unwrap_or(t(lang, "Nouvelle macro", "New Macro")),
        );
        name_e.set_placeholder_text(Some(t(lang, "Nom de la macro", "Macro name")));
        {
            let s = state.clone();
            name_e.connect_changed(move |e| {
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["name"] = json!(e.text().as_str());
                    st.macro_dirty = true;
                }
            });
        }
        hdr.append(&name_e);

        let dup_btn = gtk4::Button::from_icon_name("edit-copy-symbolic");
        dup_btn.add_css_class("flat");
        dup_btn.set_tooltip_text(Some(t(lang, "Dupliquer", "Duplicate")));
        {
            let s = state.clone();
            let cb = on_change.clone();
            let cur = m.clone();
            dup_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let l = st.lang;
                let mut copy = cur.clone();
                copy["id"] = json!(make_id());
                copy["name"] = json!(format!(
                    "{} ({})",
                    cur["name"].as_str().unwrap_or("Macro"),
                    t(l, "copie", "copy")
                ));
                st.selected_macro_id = copy["id"].as_str().map(str::to_owned);
                st.macro_draft = Some(copy.clone());
                st.macro_dirty = false;
                st.selected_macro_step = None;
                st.send("save_macro", copy);
                st.notify("success", t(l, "Macro dupliquée", "Macro duplicated"));
                drop(st);
                cb();
            });
        }

        let del_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
        del_btn.add_css_class("flat");
        del_btn.set_tooltip_text(Some(t(lang, "Supprimer", "Delete")));
        {
            let s = state.clone();
            let p = parent.clone();
            let cb = on_change.clone();
            let id_del = macro_id.clone();
            let mname = m["name"].as_str().unwrap_or("Macro").to_string();
            del_btn.connect_clicked(move |_| {
                let l = s.borrow().lang;
                let s2 = s.clone();
                let cb2 = cb.clone();
                let id2 = id_del.clone();
                confirm_alert(
                    &p,
                    l,
                    &match l {
                        Lang::Fr => format!("Supprimer « {mname} » ?"),
                        Lang::En => format!("Delete “{mname}”?"),
                    },
                    t(
                        l,
                        "Cette macro sera définitivement effacée.",
                        "This macro will be permanently removed.",
                    ),
                    t(l, "Supprimer", "Delete"),
                    true,
                    move || {
                        let mut st = s2.borrow_mut();
                        if exists_saved {
                            st.send("delete_macro", json!({"id": id2}));
                        }
                        st.selected_macro_id = None;
                        st.macro_draft = None;
                        st.selected_macro_step = None;
                        st.macro_dirty = false;
                        st.recording = false;
                        st.capture_step = None;
                        st.notify("info", t(l, "Macro supprimée", "Macro deleted"));
                        drop(st);
                        cb2();
                    },
                );
            });
        }

        let save_btn = gtk4::Button::with_label(if dirty {
            t(lang, "Enregistrer *", "Save *")
        } else {
            t(lang, "Enregistrer", "Save")
        });
        save_btn.add_css_class("suggested-action");
        save_btn.add_css_class("pill");
        save_btn.set_sensitive(validation.is_ok() && !recording && cap_step.is_none());
        {
            let s = state.clone();
            let cb = on_change.clone();
            save_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let l = st.lang;
                let Some(mut draft_val) = st.macro_draft.clone() else {
                    return;
                };
                if draft_val["name"].as_str().unwrap_or("").trim().is_empty() {
                    draft_val["name"] = json!("Macro");
                }
                if let Err(e) = parity::macro_size(&draft_val, &st.typing) {
                    st.notify("error", e.to_string());
                    drop(st);
                    cb();
                    return;
                }
                let nm = draft_val["name"].as_str().unwrap_or("Macro").to_string();
                st.macro_draft = Some(draft_val.clone());
                st.selected_macro_id = draft_val["id"].as_str().map(str::to_owned);
                st.macro_dirty = false;
                st.send("save_macro", draft_val);
                st.notify(
                    "success",
                    match l {
                        Lang::Fr => format!("Macro « {nm} » enregistrée"),
                        Lang::En => format!("Saved macro “{nm}”"),
                    },
                );
                drop(st);
                cb();
            });
        }

        hdr.append(&dup_btn);
        hdr.append(&del_btn);
        hdr.append(&save_btn);
        self.editor_box.append(&hdr);

        // 3 Cartes de type G HUB
        let mode_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        mode_row.set_homogeneous(true);
        for &(key, t_fr, t_en, d_fr, d_en) in MACRO_MODES {
            let btn = gtk4::Button::new();
            btn.add_css_class("mode-card");
            if mode == key {
                btn.add_css_class("mode-card-active");
            }
            let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            let title = gtk4::Label::new(Some(t(lang, t_fr, t_en)));
            title.set_xalign(0.0);
            title.add_css_class("heading");
            let d = gtk4::Label::new(Some(t(lang, d_fr, d_en)));
            d.set_xalign(0.0);
            d.set_wrap(true);
            d.add_css_class("caption");
            d.add_css_class("dim-label");
            inner.append(&title);
            inner.append(&d);
            btn.set_child(Some(&inner));

            let s = state.clone();
            let cb = on_change.clone();
            btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["mode"] = json!(key);
                    st.macro_dirty = true;
                }
                drop(st);
                cb();
            });
            mode_row.append(&btn);
        }
        self.editor_box.append(&mode_row);

        // Options (Délais standard + Mémoire interne)
        let opts_grp = adw::PreferencesGroup::new();

        let std_row = adw::ActionRow::new();
        std_row.set_title(t(
            lang,
            "Utiliser les délais standard",
            "Use standard delays",
        ));
        std_row.set_subtitle(t(
            lang,
            "Applique un délai uniforme propre entre les actions (façon G HUB)",
            "Applies a clean uniform delay between actions (G HUB style)",
        ));
        let std_spin = gtk4::SpinButton::with_range(5.0, 5000.0, 5.0);
        std_spin.set_value(std_delay_ms as f64);
        std_spin.set_valign(gtk4::Align::Center);
        std_spin.add_css_class("mono");
        std_spin.set_sensitive(use_std_delay);
        {
            let s = state.clone();
            std_spin.connect_value_changed(move |sp| {
                let ms = sp.value().round() as u64;
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["standard_delay_ms"] = json!(ms);
                    d["repeat_ms"] = json!(ms);
                    if d["use_standard_delay"].as_bool().unwrap_or(false)
                        && let Some(arr) = d["steps"].as_array_mut()
                    {
                        for step in arr.iter_mut() {
                            if step["kind"] == "delay" {
                                step["args"]["ms"] = json!(ms);
                            }
                        }
                    }
                    st.macro_dirty = true;
                }
            });
        }
        let std_sw = gtk4::Switch::new();
        std_sw.set_active(use_std_delay);
        std_sw.set_valign(gtk4::Align::Center);
        {
            let s = state.clone();
            let cb = on_change.clone();
            std_sw.connect_state_set(move |_, active| {
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["use_standard_delay"] = json!(active);
                    if active {
                        let ms = d["standard_delay_ms"].as_u64().unwrap_or(50);
                        if let Some(arr) = d["steps"].as_array_mut() {
                            for step in arr.iter_mut() {
                                if step["kind"] == "delay" {
                                    step["args"]["ms"] = json!(ms);
                                }
                            }
                        }
                    }
                    st.macro_dirty = true;
                }
                drop(st);
                cb();
                gtk4::glib::Propagation::Proceed
            });
        }
        let ms_lbl = gtk4::Label::new(Some("ms"));
        ms_lbl.add_css_class("dim-label");
        std_row.add_suffix(&std_spin);
        std_row.add_suffix(&ms_lbl);
        std_row.add_suffix(&std_sw);
        opts_grp.add(&std_row);

        let mem_row = adw::SwitchRow::new();
        mem_row.set_title(t(
            lang,
            "Stocker dans la mémoire interne de la souris",
            "Store in mouse onboard memory",
        ));
        mem_row.set_subtitle(&match (&validation, lang) {
            (Ok(Some(bytes)), Lang::Fr) if on_mouse => {
                format!("Fonctionne sans le service · {bytes} / 252 octets")
            }
            (Ok(Some(bytes)), Lang::En) if on_mouse => {
                format!("Works without the service · {bytes} / 252 bytes")
            }
            (Ok(_), _) => t(
                lang,
                "Fonctionne même sur un autre PC sans logiciel",
                "Works even on another PC without software",
            )
            .into(),
            (Err(e), Lang::Fr) => format!("Incompatible mémoire interne : {e}"),
            (Err(e), Lang::En) => format!("Incompatible with onboard memory: {e}"),
        });
        mem_row.set_active(on_mouse);
        {
            let s = state.clone();
            let cb = on_change.clone();
            mem_row.connect_active_notify(move |sw| {
                let val = sw.is_active();
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["target"] = json!(if val { "mouse" } else { "app" });
                    st.macro_dirty = true;
                }
                drop(st);
                cb();
            });
        }
        opts_grp.add(&mem_row);
        self.editor_box.append(&opts_grp);

        if let Err(err_msg) = &validation {
            let banner = adw::Banner::new(&format!("Validation: {err_msg}"));
            banner.set_revealed(true);
            self.editor_box.append(&banner);
        }

        // Zone Timeline visuelle G HUB
        let timeline_box = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        timeline_box.add_css_class("timeline-surface");
        if recording {
            timeline_box.add_css_class("timeline-recording");
        }

        let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);

        if recording {
            let stop_btn = gtk4::Button::with_label(t(
                lang,
                "■ Arrêter l'enregistrement (ou appuyez sur Échap)",
                "■ Stop recording (or press Esc)",
            ));
            stop_btn.add_css_class("destructive-action");
            stop_btn.add_css_class("pill");
            let s = state.clone();
            let cb = on_change.clone();
            stop_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                st.recording = false;
                st.record_keys.clear();
                drop(st);
                cb();
            });
            bar.append(&stop_btn);
        } else {
            let start_menu = gtk4::MenuButton::new();
            start_menu.add_css_class("suggested-action");
            start_menu.add_css_class("pill");
            let start_lbl = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            start_lbl.append(&gtk4::Image::from_icon_name("list-add-symbolic"));
            start_lbl.append(&gtk4::Label::new(Some(t(
                lang,
                "Démarrer maintenant",
                "Start Now",
            ))));
            start_menu.set_child(Some(&start_lbl));

            let pop = gtk4::Popover::new();
            let pbox = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            pbox.set_margin_top(6);
            pbox.set_margin_bottom(6);
            pbox.set_margin_start(6);
            pbox.set_margin_end(6);

            let add_pop_item = |icon: &str, label: &str, sub: &str, on_act: Box<dyn Fn()>| {
                let b = gtk4::Button::new();
                b.add_css_class("flat");
                let h = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
                h.set_margin_top(4);
                h.set_margin_bottom(4);
                h.append(&gtk4::Image::from_icon_name(icon));
                let col = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
                let l = gtk4::Label::new(Some(label));
                l.set_xalign(0.0);
                l.add_css_class("heading");
                let d = gtk4::Label::new(Some(sub));
                d.set_xalign(0.0);
                d.add_css_class("caption");
                d.add_css_class("dim-label");
                col.append(&l);
                col.append(&d);
                h.append(&col);
                b.set_child(Some(&h));
                let p_c = pop.clone();
                b.connect_clicked(move |_| {
                    p_c.popdown();
                    on_act();
                });
                b
            };

            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "media-record-symbolic",
                    t(lang, "Enregistrer les frappes", "Record Keystrokes"),
                    t(
                        lang,
                        "Capture vos touches et timings en direct",
                        "Captures your keystrokes and timing live",
                    ),
                    Box::new(move || {
                        let mut st = s.borrow_mut();
                        st.recording = true;
                        st.capture_step = None;
                        st.record_keys.clear();
                        st.record_at = None;
                        drop(st);
                        cb();
                    }),
                ));
            }
            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "input-keyboard-symbolic",
                    t(lang, "Ajouter une touche / raccourci", "Add Key / Shortcut"),
                    t(
                        lang,
                        "Insère un appui touche modifiable",
                        "Inserts an editable key press step",
                    ),
                    Box::new(move || {
                        push_step(&s, json!({"kind": "key", "args": {"combo": "space"}}));
                        cb();
                    }),
                ));
            }
            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "insert-text-symbolic",
                    t(lang, "Texte et émojis", "Text & Emojis"),
                    t(
                        lang,
                        "Tape automatiquement une chaîne de texte",
                        "Automatically types a string of text",
                    ),
                    Box::new(move || {
                        let sample = t(s.borrow().lang, "Bonjour", "Hello");
                        push_step(&s, json!({"kind": "text", "args": {"text": sample}}));
                        cb();
                    }),
                ));
            }
            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "alarm-symbolic",
                    t(lang, "Délai", "Delay"),
                    t(
                        lang,
                        "Ajoute une pause précise en millisecondes",
                        "Adds a precise pause in milliseconds",
                    ),
                    Box::new(move || {
                        let ms = s
                            .borrow()
                            .macro_draft
                            .as_ref()
                            .and_then(|d| d["standard_delay_ms"].as_u64())
                            .unwrap_or(50);
                        push_step(&s, json!({"kind": "delay", "args": {"ms": ms}}));
                        cb();
                    }),
                ));
            }
            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "input-mouse-symbolic",
                    t(
                        lang,
                        "Action souris (clic / molette / mouvement)",
                        "Mouse Action (click / scroll / move)",
                    ),
                    t(
                        lang,
                        "Insère un clic gauche, droit, molette ou déplacement",
                        "Inserts a left, right, middle click or move",
                    ),
                    Box::new(move || {
                        push_step(&s, json!({"kind": "click", "args": {"button": "left"}}));
                        cb();
                    }),
                ));
            }
            {
                let s = state.clone();
                let cb = on_change.clone();
                pbox.append(&add_pop_item(
                    "audio-volume-high-symbolic",
                    t(lang, "Contrôle multimédia", "Media Control"),
                    t(
                        lang,
                        "Lecture, piste suivante, volume…",
                        "Play, next track, volume…",
                    ),
                    Box::new(move || {
                        push_step(&s, json!({"kind": "media", "args": {"action": "play"}}));
                        cb();
                    }),
                ));
            }

            pop.set_child(Some(&pbox));
            start_menu.set_popover(Some(&pop));
            bar.append(&start_menu);

            let rec_quick = gtk4::Button::with_label(t(lang, "● Enregistrer", "● Record"));
            rec_quick.add_css_class("pill");
            {
                let s = state.clone();
                let cb = on_change.clone();
                rec_quick.connect_clicked(move |_| {
                    let mut st = s.borrow_mut();
                    st.recording = true;
                    st.capture_step = None;
                    st.record_keys.clear();
                    st.record_at = None;
                    drop(st);
                    cb();
                });
            }
            bar.append(&rec_quick);
        }

        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        bar.append(&spacer);

        let count_lbl = gtk4::Label::new(Some(&format!(
            "{} {}",
            steps.len(),
            t(lang, "étapes", "steps")
        )));
        count_lbl.add_css_class("dim-label");
        count_lbl.add_css_class("caption");
        bar.append(&count_lbl);

        if !steps.is_empty() && !recording {
            let clr = gtk4::Button::with_label(t(lang, "Vider", "Clear"));
            clr.add_css_class("flat");
            let s = state.clone();
            let cb = on_change.clone();
            clr.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                if let Some(d) = st.macro_draft.as_mut() {
                    d["steps"] = json!([]);
                    st.selected_macro_step = None;
                    st.macro_dirty = true;
                }
                drop(st);
                cb();
            });
            bar.append(&clr);
        }
        timeline_box.append(&bar);

        if steps.is_empty() {
            let empty = gtk4::Label::new(Some(if recording {
                t(
                    lang,
                    "Enregistrement actif — tapez vos touches maintenant (Échap pour terminer)…",
                    "Recording active — press your keys now (Esc to stop)…",
                )
            } else {
                t(
                    lang,
                    "Cliquez « Démarrer maintenant » ou « ● Enregistrer » pour construire votre séquence.",
                    "Click “Start Now” or “● Record” to build your sequence.",
                )
            }));
            empty.add_css_class("dim-label");
            empty.set_margin_top(24);
            empty.set_margin_bottom(24);
            timeline_box.append(&empty);
        } else {
            let flow = gtk4::FlowBox::new();
            flow.set_selection_mode(gtk4::SelectionMode::None);
            flow.set_column_spacing(8);
            flow.set_row_spacing(10);
            flow.set_homogeneous(false);

            for (idx, step) in steps.iter().enumerate() {
                let kind = step["kind"].as_str().unwrap_or("key");
                if use_std_delay && kind == "delay" {
                    continue;
                }
                let is_sel = sel_step == Some(idx);
                let chip = build_step_chip(lang, step, is_sel);
                let s = state.clone();
                let cb = on_change.clone();
                chip.connect_clicked(move |_| {
                    let mut st = s.borrow_mut();
                    st.selected_macro_step = if st.selected_macro_step == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                    st.capture_step = None;
                    drop(st);
                    cb();
                });
                flow.insert(&chip, -1);
            }
            timeline_box.append(&flow);
        }

        if let Some(idx) = sel_step
            && let Some(step) = steps.get(idx)
        {
            let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
            timeline_box.append(&sep);
            timeline_box.append(&build_step_inspector(
                lang,
                idx,
                steps.len(),
                step,
                cap_step == Some(idx),
                state,
                on_change,
            ));
        }

        self.editor_box.append(&timeline_box);
    }
}

fn push_step(state: &SharedState, step: Value) {
    let mut st = state.borrow_mut();
    if let Some(d) = st.macro_draft.as_mut()
        && let Some(arr) = d["steps"].as_array_mut()
    {
        arr.push(step);
        st.selected_macro_step = Some(arr.len() - 1);
        st.macro_dirty = true;
    }
}

fn build_macro_list_card(
    lang: Lang,
    m: &Value,
    selected: bool,
    dirty: bool,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Button {
    let id = m["id"].as_str().unwrap_or("").to_string();
    let name = m["name"].as_str().unwrap_or("Macro");
    let count = m["steps"].as_array().map(|a| a.len()).unwrap_or(0);
    let on_mouse = m["target"] == "mouse";
    let mode_lbl = match m["mode"].as_str().unwrap_or("once") {
        "while_held" => t(lang, "Maintenu", "Held"),
        "toggle" => t(lang, "Basculer", "Toggle"),
        _ => t(lang, "Unique", "Once"),
    };

    let btn = gtk4::Button::new();
    btn.add_css_class("mode-card");
    if selected {
        btn.add_css_class("mode-card-active");
    }

    let col = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let title = gtk4::Label::new(Some(&if dirty {
        format!("{name} •")
    } else {
        name.to_string()
    }));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    title.add_css_class("heading");
    top.append(&title);
    if on_mouse {
        let badge = gtk4::Label::new(Some(t(lang, "Souris", "Onboard")));
        badge.add_css_class("pill-badge");
        badge.add_css_class("pill-cyan");
        top.append(&badge);
    }
    let sub = gtk4::Label::new(Some(&format!(
        "{mode_lbl} · {count} {}",
        t(lang, "étapes", "steps")
    )));
    sub.set_xalign(0.0);
    sub.add_css_class("caption");
    sub.add_css_class("dim-label");

    col.append(&top);
    col.append(&sub);
    btn.set_child(Some(&col));

    let s = state.clone();
    let cb = on_change.clone();
    let m_val = m.clone();
    btn.connect_clicked(move |_| {
        let mut st = s.borrow_mut();
        st.selected_macro_id = Some(id.clone());
        st.macro_draft = Some(m_val.clone());
        st.macro_dirty = false;
        st.selected_macro_step = None;
        st.recording = false;
        st.capture_step = None;
        drop(st);
        cb();
    });
    btn
}

fn build_step_chip(lang: Lang, step: &Value, selected: bool) -> gtk4::Button {
    let kind = step["kind"].as_str().unwrap_or("key");
    let args = &step["args"];
    let (label, extra_cls) = match kind {
        "delay" => (
            format!("⏱ {} ms", args["ms"].as_u64().unwrap_or(50)),
            "macro-chip-delay",
        ),
        "key-down" => (
            format!("↓ {}", args["combo"].as_str().unwrap_or("?").to_uppercase()),
            "macro-chip-down",
        ),
        "key-up" => (
            format!("↑ {}", args["combo"].as_str().unwrap_or("?").to_uppercase()),
            "macro-chip-up",
        ),
        "key" => (
            args["combo"].as_str().unwrap_or("?").to_uppercase(),
            "macro-chip-down",
        ),
        "text" => {
            let txt = args["text"].as_str().unwrap_or("");
            let short: String = txt.chars().take(16).collect();
            (format!("“{short}”"), "macro-chip-text")
        }
        "click" => {
            let b = match args["button"].as_str().unwrap_or("left") {
                "right" => t(lang, "Clic droit", "Right Click"),
                "middle" => t(lang, "Clic molette", "Middle Click"),
                "back" => t(lang, "Précédent", "Back"),
                "forward" => t(lang, "Suivant", "Forward"),
                _ => t(lang, "Clic gauche", "Left Click"),
            };
            (b.to_string(), "macro-chip-mouse")
        }
        "scroll" => {
            let dy = args["dy"].as_i64().unwrap_or(1);
            let w = t(lang, "Molette", "Scroll");
            (
                if dy >= 0 {
                    format!("{w} ↑ {dy}")
                } else {
                    format!("{w} ↓ {}", -dy)
                },
                "macro-chip-mouse",
            )
        }
        "move" => (
            format!(
                "{} ({}, {})",
                t(lang, "Dépl.", "Move"),
                args["dx"].as_i64().unwrap_or(0),
                args["dy"].as_i64().unwrap_or(0)
            ),
            "macro-chip-mouse",
        ),
        "media" => {
            let act = args["action"].as_str().unwrap_or("play");
            let name = MEDIA_KEYS
                .iter()
                .find(|&&(k, _, _)| k == act)
                .map(|&(_, fr, en)| t(lang, fr, en))
                .unwrap_or(act);
            (format!("♪ {name}"), "macro-chip-media")
        }
        _ => (kind.to_string(), ""),
    };

    let b = gtk4::Button::with_label(&label);
    if kind == "delay" {
        b.add_css_class("macro-chip-delay");
    } else {
        b.add_css_class("macro-chip");
        if !extra_cls.is_empty() {
            b.add_css_class(extra_cls);
        }
    }
    if selected {
        b.add_css_class("macro-chip-selected");
    }
    b
}

#[allow(clippy::too_many_arguments)]
fn build_step_inspector(
    lang: Lang,
    idx: usize,
    total: usize,
    step: &Value,
    capturing: bool,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Box {
    let kind = step["kind"].as_str().unwrap_or("key");
    let args = &step["args"];

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    row.set_valign(gtk4::Align::Center);

    let title = gtk4::Label::new(Some(&format!(
        "{} #{}",
        t(lang, "Étape", "Step"),
        idx + 1
    )));
    title.add_css_class("heading");
    row.append(&title);

    match kind {
        "delay" => {
            let spin = gtk4::SpinButton::with_range(1.0, 10000.0, 10.0);
            spin.set_value(args["ms"].as_u64().unwrap_or(50) as f64);
            spin.add_css_class("mono");
            let s = state.clone();
            let cb = on_change.clone();
            spin.connect_value_changed(move |sp| {
                let mut st = s.borrow_mut();
                if let Some(arr) = st
                    .macro_draft
                    .as_mut()
                    .and_then(|d| d["steps"].as_array_mut())
                    && idx < arr.len()
                {
                    arr[idx]["args"]["ms"] = json!(sp.value().round() as u64);
                    st.macro_dirty = true;
                }
                drop(st);
                cb();
            });
            row.append(&spin);
            row.append(&gtk4::Label::new(Some("ms")));
        }
        "key" | "key-down" | "key-up" => {
            let mode_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            mode_box.add_css_class("linked");
            let mut first_k: Option<gtk4::ToggleButton> = None;
            for &(k, l_fr, l_en) in &[
                ("key", "Tap", "Tap"),
                ("key-down", "Appui ↓", "Down ↓"),
                ("key-up", "Relâch. ↑", "Up ↑"),
            ] {
                let tb = gtk4::ToggleButton::with_label(t(lang, l_fr, l_en));
                if let Some(ref g) = first_k {
                    tb.set_group(Some(g));
                } else {
                    first_k = Some(tb.clone());
                }
                tb.set_active(kind == k);
                let s = state.clone();
                let cb = on_change.clone();
                tb.connect_toggled(move |b| {
                    if b.is_active() {
                        let mut st = s.borrow_mut();
                        if let Some(arr) = st
                            .macro_draft
                            .as_mut()
                            .and_then(|d| d["steps"].as_array_mut())
                            && idx < arr.len()
                            && arr[idx]["kind"] != k
                        {
                            arr[idx]["kind"] = json!(k);
                            st.macro_dirty = true;
                            drop(st);
                            cb();
                        }
                    }
                });
                mode_box.append(&tb);
            }
            row.append(&mode_box);

            let cap = gtk4::Button::with_label(if capturing {
                t(
                    lang,
                    "Appuyez sur une touche… (Échap annule)",
                    "Press a key… (Esc cancels)",
                )
            } else {
                t(lang, "Changer la touche", "Change Key")
            });
            cap.add_css_class(if capturing {
                "destructive-action"
            } else {
                "suggested-action"
            });
            let s = state.clone();
            let cb = on_change.clone();
            cap.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                st.capture_step = if st.capture_step == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
                st.recording = false;
                drop(st);
                cb();
            });
            row.append(&cap);
        }
        "text" => {
            let entry = gtk4::Entry::new();
            entry.set_hexpand(true);
            entry.set_text(args["text"].as_str().unwrap_or(""));
            let s = state.clone();
            entry.connect_changed(move |e| {
                let mut st = s.borrow_mut();
                if let Some(arr) = st
                    .macro_draft
                    .as_mut()
                    .and_then(|d| d["steps"].as_array_mut())
                    && idx < arr.len()
                {
                    arr[idx]["args"]["text"] = json!(e.text().as_str());
                    st.macro_dirty = true;
                }
            });
            row.append(&entry);
        }
        "click" => {
            let cur = args["button"].as_str().unwrap_or("left");
            let linked = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            linked.add_css_class("linked");
            let mut first_c: Option<gtk4::ToggleButton> = None;
            for &(k, l_fr, l_en) in &[
                ("left", "Gauche", "Left"),
                ("right", "Droit", "Right"),
                ("middle", "Molette", "Middle"),
            ] {
                let b = gtk4::ToggleButton::with_label(t(lang, l_fr, l_en));
                if let Some(ref g) = first_c {
                    b.set_group(Some(g));
                } else {
                    first_c = Some(b.clone());
                }
                b.set_active(cur == k);
                let s = state.clone();
                let cb = on_change.clone();
                b.connect_toggled(move |tb| {
                    if tb.is_active() {
                        let mut st = s.borrow_mut();
                        if let Some(arr) = st
                            .macro_draft
                            .as_mut()
                            .and_then(|d| d["steps"].as_array_mut())
                            && idx < arr.len()
                            && arr[idx]["args"]["button"] != k
                        {
                            arr[idx]["args"]["button"] = json!(k);
                            st.macro_dirty = true;
                            drop(st);
                            cb();
                        }
                    }
                });
                linked.append(&b);
            }
            row.append(&linked);
        }
        "media" => {
            let cur = args["action"].as_str().unwrap_or("play");
            let labels: Vec<&str> = MEDIA_KEYS
                .iter()
                .map(|&(_, fr, en)| t(lang, fr, en))
                .collect();
            let dd = gtk4::DropDown::from_strings(&labels);
            let sel_pos = MEDIA_KEYS
                .iter()
                .position(|&(k, _, _)| k == cur)
                .unwrap_or(0) as u32;
            dd.set_selected(sel_pos);
            let s = state.clone();
            let cb = on_change.clone();
            dd.connect_selected_notify(move |d| {
                let pos = d.selected() as usize;
                if let Some(&(k, _, _)) = MEDIA_KEYS.get(pos) {
                    let mut st = s.borrow_mut();
                    if let Some(arr) = st
                        .macro_draft
                        .as_mut()
                        .and_then(|dr| dr["steps"].as_array_mut())
                        && idx < arr.len()
                    {
                        arr[idx]["args"]["action"] = json!(k);
                        st.macro_dirty = true;
                    }
                    drop(st);
                    cb();
                }
            });
            row.append(&dd);
        }
        _ => {}
    }

    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    row.append(&spacer);

    let left_b = gtk4::Button::from_icon_name("go-previous-symbolic");
    left_b.add_css_class("flat");
    left_b.set_sensitive(idx > 0);
    {
        let s = state.clone();
        let cb = on_change.clone();
        left_b.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            if let Some(arr) = st
                .macro_draft
                .as_mut()
                .and_then(|d| d["steps"].as_array_mut())
                && idx > 0
                && idx < arr.len()
            {
                arr.swap(idx - 1, idx);
                st.selected_macro_step = Some(idx - 1);
                st.macro_dirty = true;
            }
            drop(st);
            cb();
        });
    }
    let right_b = gtk4::Button::from_icon_name("go-next-symbolic");
    right_b.add_css_class("flat");
    right_b.set_sensitive(idx + 1 < total);
    {
        let s = state.clone();
        let cb = on_change.clone();
        right_b.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            if let Some(arr) = st
                .macro_draft
                .as_mut()
                .and_then(|d| d["steps"].as_array_mut())
                && idx + 1 < arr.len()
            {
                arr.swap(idx, idx + 1);
                st.selected_macro_step = Some(idx + 1);
                st.macro_dirty = true;
            }
            drop(st);
            cb();
        });
    }
    let dup_b = gtk4::Button::from_icon_name("edit-copy-symbolic");
    dup_b.add_css_class("flat");
    dup_b.set_tooltip_text(Some(t(lang, "Dupliquer cette étape", "Duplicate step")));
    {
        let s = state.clone();
        let cb = on_change.clone();
        dup_b.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            if let Some(arr) = st
                .macro_draft
                .as_mut()
                .and_then(|d| d["steps"].as_array_mut())
                && idx < arr.len()
            {
                let c = arr[idx].clone();
                arr.insert(idx + 1, c);
                st.selected_macro_step = Some(idx + 1);
                st.macro_dirty = true;
            }
            drop(st);
            cb();
        });
    }
    let del_b = gtk4::Button::from_icon_name("user-trash-symbolic");
    del_b.add_css_class("flat");
    del_b.set_tooltip_text(Some(t(lang, "Supprimer cette étape", "Delete step")));
    {
        let s = state.clone();
        let cb = on_change.clone();
        del_b.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            if let Some(arr) = st
                .macro_draft
                .as_mut()
                .and_then(|d| d["steps"].as_array_mut())
                && idx < arr.len()
            {
                arr.remove(idx);
                st.selected_macro_step = None;
                st.macro_dirty = true;
            }
            drop(st);
            cb();
        });
    }

    row.append(&left_b);
    row.append(&right_b);
    row.append(&dup_b);
    row.append(&del_b);
    row
}
