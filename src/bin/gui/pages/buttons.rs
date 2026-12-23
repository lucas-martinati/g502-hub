//! Onglet Assignations des boutons (clic direct + glisser-déposer + Toggle + F13–F24).
use crate::{
    i18n::{assignment_label, button_name, shortcut_label, tr},
    state::{BUTTON_SHORT_TAGS, SharedState, new_macro_for},
    widgets::{clear_box, confirm_alert, keycap_label, radio_group},
};
use g502_hub::{input, parity};
use gtk4::{gdk, glib, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

type CommandItem = (&'static str, &'static str);
type CommandGroup = (&'static str, &'static [CommandItem]);

const COMMAND_GROUPS: &[CommandGroup] = &[
    (
        "buttons.group_mouse",
        &[
            ("left", "bind.left"),
            ("right", "bind.right"),
            ("middle", "bind.middle"),
            ("back", "bind.back"),
            ("forward", "bind.forward"),
        ],
    ),
    (
        "buttons.group_scroll",
        &[
            ("tilt-left", "bind.tilt-left"),
            ("tilt-right", "bind.tilt-right"),
            ("scroll-up", "bind.scroll-up"),
            ("scroll-down", "bind.scroll-down"),
        ],
    ),
    (
        "buttons.group_dpi",
        &[
            ("dpi-up", "bind.dpi-up"),
            ("dpi-down", "bind.dpi-down"),
            ("dpi-cycle", "bind.dpi-cycle"),
            ("dpi-default", "bind.dpi-default"),
            ("dpi-shift", "bind.dpi-shift-long"),
        ],
    ),
    (
        "buttons.group_profiles",
        &[
            ("profile-next", "bind.profile-next"),
            ("profile-prev", "bind.profile-prev"),
            ("profile-cycle", "bind.profile-cycle"),
            ("gshift", "bind.gshift-long"),
        ],
    ),
];

const MEDIA_ITEMS: &[CommandItem] = &[
    ("media:play-pause", "bind.media:play-pause"),
    ("media:next-track", "bind.media:next-track"),
    ("media:prev-track", "bind.media:prev-track"),
    ("media:stop", "bind.media:stop"),
    ("media:volume-up", "bind.media:volume-up"),
    ("media:volume-down", "bind.media:volume-down"),
    ("media:mute", "bind.media:mute"),
    ("media:browser-back", "bind.media:browser-back"),
    ("media:browser-forward", "bind.media:browser-forward"),
    ("media:browser-refresh", "bind.media:browser-refresh"),
    ("media:browser-home", "bind.media:browser-home"),
    ("media:browser-search", "bind.media:browser-search"),
    ("media:file-browser", "bind.media:file-browser"),
    ("media:calculator", "bind.media:calculator"),
    ("media:mail", "bind.media:mail"),
    ("media:brightness-up", "bind.media:brightness-up"),
    ("media:brightness-down", "bind.media:brightness-down"),
];

const EXTRA_FKEYS: &[(&str, &str)] = &[
    ("key:f13", "F13"),
    ("key:f14", "F14"),
    ("key:f15", "F15"),
    ("key:f16", "F16"),
    ("key:f17", "F17"),
    ("key:f18", "F18"),
    ("key:f19", "F19"),
    ("key:f20", "F20"),
    ("key:f21", "F21"),
    ("key:f22", "F22"),
    ("key:f23", "F23"),
    ("key:f24", "F24"),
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
        let (s, cb, val) = (state.clone(), on_change.clone(), value);
        confirm_alert(
            parent,
            lang,
            tr(lang, "buttons.reassign_left_title"),
            tr(lang, "buttons.reassign_left_body"),
            tr(lang, "buttons.reassign_left_confirm"),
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
    let (layer, slot, lang) = (st.layer, st.slot, st.lang);

    if let Some(macro_id) = value.strip_prefix("macro:") {
        st.send(
            "assign_macro",
            json!({
                "slot": slot,
                "layer": layer,
                "button": btn_idx,
                "id": macro_id,
            }),
        );
        st.notify("success", tr(lang, "buttons.macro_assigned"));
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
                "id": Value::Null,
            }),
        );
    }
    if parity::toggle_on(&st.settings, slot, layer, btn_idx).is_some() {
        st.send(
            "assign_toggle",
            json!({
                "slot": slot,
                "layer": layer,
                "button": btn_idx,
                "binding": Value::Null,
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
        {
            let (s, cb) = (state.clone(), on_change.clone());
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
        let slot = st.slot;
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
            slot,
            layer,
            btn,
            &current_raw,
            &st.typing,
        );
        let macro_sel = parity::macro_on(&st.settings, slot, layer, btn, &current_raw);
        let toggle_sel = parity::toggle_on(&st.settings, slot, layer, btn);
        let macros = st.settings["macros"].as_array().cloned().unwrap_or_default();
        let typing = st.typing.clone();

        let sig = format!(
            "{lang:?}|{slot}|{layer}|{btn}|{cat}|{query}|{capturing}|{current_raw}|{friendly}|{has_gshift}|{macro_sel:?}|{toggle_sel:?}|{}",
            macros.len()
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        self.search
            .set_placeholder_text(Some(tr(lang, "buttons.search")));

        clear_box(&self.hero_box);
        if layer == 1 && !has_gshift {
            let warn = adw::Banner::new(tr(lang, "buttons.no_gshift_warn"));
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

        let tag_lbl = gtk4::Label::new(Some(tr(
            lang,
            if layer == 1 {
                "buttons.selected_gshift"
            } else {
                "buttons.selected_primary"
            },
        )));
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
        reset_btn.set_tooltip_text(Some(tr(lang, "buttons.reset_default")));
        {
            let (s, p, cb) = (state.clone(), parent.clone(), on_change.clone());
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
        disable_btn.set_tooltip_text(Some(tr(
            lang,
            if layer == 1 {
                "buttons.clear_gshift"
            } else {
                "buttons.disable_btn"
            },
        )));
        {
            let (s, p, cb) = (state.clone(), parent.clone(), on_change.clone());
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
        let cur_lbl = gtk4::Label::new(Some(tr(lang, "buttons.current_action")));
        cur_lbl.add_css_class("dim-label");
        cur_lbl.set_hexpand(true);
        cur_lbl.set_xalign(0.0);
        cur_row.append(&cur_lbl);
        cur_row.append(&keycap_label(&friendly));
        hero.append(&cur_row);

        // Mode Toggle pour n'importe quelle touche ou clic souris (sauf G1 couche principale)
        let effective_binding = toggle_sel.as_deref().unwrap_or(&current_raw);
        let can_toggle = !(layer == 0 && btn == 0)
            && macro_sel.is_none()
            && (toggle_sel.is_some() || input::is_toggleable(effective_binding));
        if can_toggle {
            let t_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
            t_row.set_margin_top(4);
            let t_col = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
            t_col.set_hexpand(true);
            let t_lbl = gtk4::Label::new(Some(tr(lang, "buttons.toggle_label")));
            t_lbl.set_xalign(0.0);
            t_lbl.add_css_class("heading");
            let t_sub = gtk4::Label::new(Some(tr(lang, "buttons.toggle_desc")));
            t_sub.set_xalign(0.0);
            t_sub.set_wrap(true);
            t_sub.add_css_class("caption");
            t_sub.add_css_class("dim-label");
            t_col.append(&t_lbl);
            t_col.append(&t_sub);

            let sw = gtk4::Switch::new();
            sw.set_active(toggle_sel.is_some());
            sw.set_valign(gtk4::Align::Center);
            let (s, cb, bind_str) = (
                state.clone(),
                on_change.clone(),
                effective_binding.to_string(),
            );
            sw.connect_state_set(move |_, active| {
                let mut st = s.borrow_mut();
                let l = st.lang;
                if active {
                    st.send(
                        "assign_toggle",
                        json!({
                            "slot": slot,
                            "layer": layer,
                            "button": btn,
                            "binding": bind_str,
                        }),
                    );
                    st.notify("success", tr(l, "buttons.toggle_on"));
                } else {
                    st.send(
                        "assign_toggle",
                        json!({
                            "slot": slot,
                            "layer": layer,
                            "button": btn,
                            "binding": Value::Null,
                            "restore": bind_str,
                        }),
                    );
                    st.notify("info", tr(l, "buttons.toggle_off"));
                }
                drop(st);
                cb();
                glib::Propagation::Proceed
            });
            t_row.append(&t_col);
            t_row.append(&sw);
            hero.append(&t_row);
        }

        let hint = gtk4::Label::new(Some(tr(lang, "buttons.drag_hint")));
        hint.set_xalign(0.0);
        hint.add_css_class("drag-hint");
        hero.append(&hint);
        self.hero_box.append(&hero);

        clear_box(&self.body);
        let active_binding = toggle_sel.as_deref().unwrap_or(&current_raw);
        let make_row = |label: &str, right_pill: Option<&str>, selected: bool, value: String| {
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
                let (s, p, cb, v) = (
                    state.clone(),
                    parent.clone(),
                    on_change.clone(),
                    value.clone(),
                );
                click.connect_released(move |_, _, _, _| {
                    let cur_btn = s.borrow().selected_button;
                    assign_binding_to(&s, &p, cur_btn, v.clone(), &cb);
                });
            }
            row.add_controller(click);

            let drag = gtk4::DragSource::new();
            drag.set_actions(gdk::DragAction::COPY);
            drag.connect_prepare(move |_, _, _| {
                Some(gdk::ContentProvider::for_value(&glib::Value::from(&value)))
            });
            row.add_controller(drag);
            row
        };

        if !query.is_empty() {
            let list = gtk4::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk4::SelectionMode::None);
            let mut found = 0;

            for &(_, items) in COMMAND_GROUPS {
                for &(code, key) in items {
                    let label = tr(lang, key);
                    if label.to_lowercase().contains(&query) || code.contains(&query) {
                        list.append(&make_row(
                            label,
                            None,
                            macro_sel.is_none() && active_binding == code,
                            code.to_string(),
                        ));
                        found += 1;
                    }
                }
            }
            for &(code, key) in MEDIA_ITEMS {
                let label = tr(lang, key);
                if label.to_lowercase().contains(&query) || code.contains(&query) {
                    list.append(&make_row(
                        label,
                        None,
                        macro_sel.is_none() && active_binding == code,
                        code.to_string(),
                    ));
                    found += 1;
                }
            }
            for &(raw, lbl) in EXTRA_FKEYS {
                if lbl.to_lowercase().contains(&query) || raw.contains(&query) {
                    list.append(&make_row(
                        lbl,
                        Some(lbl),
                        macro_sel.is_none() && active_binding == raw,
                        raw.to_string(),
                    ));
                    found += 1;
                }
            }
            for &(en_label, combo) in parity::SHORTCUTS {
                let raw = parity::shortcut_binding(combo, &typing);
                let disp = parity::friendly_binding(&raw, &typing);
                let label = shortcut_label(lang, en_label);
                if label.to_lowercase().contains(&query)
                    || en_label.to_lowercase().contains(&query)
                    || disp.to_lowercase().contains(&query)
                {
                    list.append(&make_row(
                        &label,
                        Some(&disp),
                        macro_sel.is_none() && active_binding == raw,
                        raw,
                    ));
                    found += 1;
                }
            }
            for m in &macros {
                let name = m["name"].as_str().unwrap_or("Macro");
                let id = m["id"].as_str().unwrap_or("");
                if name.to_lowercase().contains(&query) {
                    list.append(&make_row(
                        &format!("Macro · {name}"),
                        None,
                        macro_sel.as_deref() == Some(id),
                        format!("macro:{id}"),
                    ));
                    found += 1;
                }
            }

            if found == 0 {
                let empty = gtk4::Label::new(Some(tr(lang, "buttons.no_match")));
                empty.add_css_class("dim-label");
                empty.set_margin_top(16);
                self.body.append(&empty);
            } else {
                self.body.append(&list);
            }
            return;
        }

        let cat_labels = [
            tr(lang, "buttons.cat_commands"),
            tr(lang, "buttons.cat_keys"),
            tr(lang, "buttons.cat_media"),
            tr(lang, "buttons.cat_macros"),
        ];
        let cat_bar = {
            let (s, cb) = (state.clone(), on_change.clone());
            radio_group(&cat_labels, cat, true, move |i| {
                let mut st = s.borrow_mut();
                if st.button_category != i {
                    st.button_category = i;
                    st.capture_binding = false;
                    drop(st);
                    cb();
                }
            })
        };
        self.body.append(&cat_bar);

        match cat {
            0 => {
                for &(group_key, items) in COMMAND_GROUPS {
                    let grp = adw::PreferencesGroup::new();
                    grp.set_title(tr(lang, group_key));
                    let list = gtk4::ListBox::new();
                    list.add_css_class("boxed-list");
                    list.set_selection_mode(gtk4::SelectionMode::None);
                    for &(code, key) in items {
                        list.append(&make_row(
                            tr(lang, key),
                            None,
                            macro_sel.is_none() && active_binding == code,
                            code.to_string(),
                        ));
                    }
                    grp.add(&list);
                    self.body.append(&grp);
                }
            }
            1 => {
                let cap_btn = gtk4::Button::with_label(tr(
                    lang,
                    if capturing {
                        "buttons.recording_shortcut"
                    } else {
                        "buttons.record_shortcut"
                    },
                ));
                cap_btn.add_css_class(if capturing {
                    "destructive-action"
                } else {
                    "suggested-action"
                });
                cap_btn.add_css_class("pill");
                {
                    let (s, cb) = (state.clone(), on_change.clone());
                    cap_btn.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        st.capture_binding = !st.capture_binding;
                        drop(st);
                        cb();
                    });
                }
                self.body.append(&cap_btn);

                // Touches fonction étendues F13–F24
                let fgrp = adw::PreferencesGroup::new();
                fgrp.set_title(tr(lang, "buttons.extra_keys"));
                fgrp.set_description(Some(tr(lang, "buttons.extra_keys_hint")));
                let fgrid = gtk4::FlowBox::new();
                fgrid.set_selection_mode(gtk4::SelectionMode::None);
                fgrid.set_min_children_per_line(4);
                fgrid.set_max_children_per_line(4);
                fgrid.set_column_spacing(6);
                fgrid.set_row_spacing(6);
                fgrid.set_homogeneous(true);
                for &(raw, lbl) in EXTRA_FKEYS {
                    let b = gtk4::Button::with_label(lbl);
                    b.add_css_class("mono");
                    if macro_sel.is_none() && active_binding == raw {
                        b.add_css_class("suggested-action");
                    }
                    let (s, p, cb) = (state.clone(), parent.clone(), on_change.clone());
                    b.connect_clicked(move |_| {
                        let cur_btn = s.borrow().selected_button;
                        assign_binding_to(&s, &p, cur_btn, raw.to_string(), &cb);
                    });
                    let drag = gtk4::DragSource::new();
                    drag.set_actions(gdk::DragAction::COPY);
                    drag.connect_prepare(move |_, _, _| {
                        Some(gdk::ContentProvider::for_value(&glib::Value::from(raw)))
                    });
                    b.add_controller(drag);
                    fgrid.insert(&b, -1);
                }
                fgrp.add(&fgrid);
                self.body.append(&fgrp);

                let grp = adw::PreferencesGroup::new();
                grp.set_title(tr(lang, "buttons.common_shortcuts"));
                let list = gtk4::ListBox::new();
                list.add_css_class("boxed-list");
                list.set_selection_mode(gtk4::SelectionMode::None);
                for &(en_label, combo) in parity::SHORTCUTS {
                    let raw = parity::shortcut_binding(combo, &typing);
                    let disp = parity::friendly_binding(&raw, &typing);
                    let label = shortcut_label(lang, en_label);
                    list.append(&make_row(
                        &label,
                        Some(&disp),
                        macro_sel.is_none() && active_binding == raw,
                        raw,
                    ));
                }
                grp.add(&list);
                self.body.append(&grp);
            }
            2 => {
                let grp = adw::PreferencesGroup::new();
                grp.set_title(tr(lang, "buttons.media_controls"));
                let list = gtk4::ListBox::new();
                list.add_css_class("boxed-list");
                list.set_selection_mode(gtk4::SelectionMode::None);
                for &(code, key) in MEDIA_ITEMS {
                    list.append(&make_row(
                        tr(lang, key),
                        None,
                        macro_sel.is_none() && active_binding == code,
                        code.to_string(),
                    ));
                }
                grp.add(&list);
                self.body.append(&grp);
            }
            _ => {
                let new_b = gtk4::Button::with_label(tr(lang, "buttons.new_macro"));
                new_b.add_css_class("pill");
                {
                    let (s, cb) = (state.clone(), on_change.clone());
                    new_b.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        let m = new_macro_for(st.lang);
                        st.selected_macro_id = m["id"].as_str().map(str::to_owned);
                        st.macro_draft = Some(m);
                        st.macro_dirty = true;
                        st.macro_phase = 0;
                        st.selected_macro_step = None;
                        st.tab = "macros".into();
                        drop(st);
                        cb();
                    });
                }
                self.body.append(&new_b);

                if macros.is_empty() {
                    let lbl = gtk4::Label::new(Some(tr(lang, "buttons.no_macros")));
                    lbl.add_css_class("dim-label");
                    lbl.set_wrap(true);
                    lbl.set_margin_top(12);
                    self.body.append(&lbl);
                } else {
                    let grp = adw::PreferencesGroup::new();
                    grp.set_title(tr(lang, "buttons.your_macros"));
                    let list = gtk4::ListBox::new();
                    list.add_css_class("boxed-list");
                    list.set_selection_mode(gtk4::SelectionMode::None);
                    for m in &macros {
                        let id = m["id"].as_str().unwrap_or("");
                        let name = m["name"].as_str().unwrap_or("Macro");
                        let badge = (m["target"] == "mouse")
                            .then(|| tr(lang, "buttons.onboard_badge"));
                        list.append(&make_row(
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
