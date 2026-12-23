//! Studio Macros façon Logitech G HUB (Once, Held, Toggle, Séquence 3 phases & hold_ms).
use crate::{
    i18n::{Lang, tr, tr_fmt},
    state::{SharedState, macro_phase_key, make_id, new_macro_for},
    widgets::{clear_box, confirm_alert, icon_button, radio_group},
};
use g502_hub::{input, parity};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const MACRO_MODES: &[(&str, &str, &str)] = &[
    ("once", "macros.mode_once", "macros.mode_once_desc"),
    ("while-held", "macros.mode_held", "macros.mode_held_desc"),
    ("toggle", "macros.mode_toggle", "macros.mode_toggle_desc"),
    ("sequence", "macros.mode_seq", "macros.mode_seq_desc"),
];

const MEDIA_KEYS: &[(&str, &str)] = &[
    ("play-pause", "bind.media:play-pause"),
    ("next-track", "bind.media:next-track"),
    ("prev-track", "bind.media:prev-track"),
    ("stop", "bind.media:stop"),
    ("volume-up", "bind.media:volume-up"),
    ("volume-down", "bind.media:volume-down"),
    ("mute", "bind.media:mute"),
];

const KEY_KINDS: &[(&str, &str)] = &[
    ("key", "macros.key_tap"),
    ("key-down", "macros.key_down"),
    ("key-up", "macros.key_up"),
];

const CLICK_BTNS: &[(&str, &str)] = &[
    ("left", "macros.click_left"),
    ("right", "macros.click_right"),
    ("middle", "macros.click_middle"),
];

struct HeaderCtx<'a> {
    lang: Lang,
    m: &'a Value,
    dirty: bool,
    exists_saved: bool,
    can_save: bool,
}

struct TimelineCtx<'a> {
    lang: Lang,
    m: &'a Value,
    phase: usize,
    sel_step: Option<usize>,
    recording: bool,
    cap_step: Option<usize>,
}

struct StepCtx<'a> {
    lang: Lang,
    idx: usize,
    total: usize,
    step: &'a Value,
    capturing: bool,
}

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

        let new_btn = gtk4::Button::with_label(tr(state.borrow().lang, "macros.new_btn"));
        new_btn.add_css_class("suggested-action");
        new_btn.add_css_class("pill");
        {
            let (s, cb) = (state.clone(), on_change.clone());
            new_btn.connect_clicked(move |_| create_new_macro(&s, &cb));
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
        let (lang, macros, sel_id, draft, dirty, phase, sel_step, recording, cap_step, typing) = {
            let st = state.borrow();
            (
                st.lang,
                st.settings["macros"].as_array().cloned().unwrap_or_default(),
                st.selected_macro_id.clone(),
                st.macro_draft.clone(),
                st.macro_dirty,
                st.macro_phase,
                st.selected_macro_step,
                st.recording,
                st.capture_step,
                st.typing.clone(),
            )
        };

        self.new_btn.set_label(tr(lang, "macros.new_btn"));

        // 1. Liste gauche
        let list_sig = format!("{lang:?}|{macros:?}|{sel_id:?}|{dirty}");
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
                let empty = gtk4::Label::new(Some(tr(lang, "macros.empty_list")));
                empty.add_css_class("dim-label");
                empty.set_margin_top(20);
                self.list_box.append(&empty);
            }
        }

        // 2. Studio droite
        let editor_sig =
            format!("{lang:?}|{draft:?}|{dirty}|{phase}|{sel_step:?}|{recording}|{cap_step:?}");
        if *self.last_editor_sig.borrow() == editor_sig {
            return;
        }
        *self.last_editor_sig.borrow_mut() = editor_sig;
        clear_box(&self.editor_box);

        let Some(m) = draft else {
            self.editor_box
                .append(&build_empty_studio(lang, state, on_change));
            return;
        };

        let validation = parity::macro_size(&m, &typing);
        let exists_saved = macros.iter().any(|x| x["id"] == m["id"]);
        let can_save = validation.is_ok() && !recording && cap_step.is_none();
        let active_mode = input::normalize_macro_mode(m["mode"].as_str().unwrap_or("once"));

        self.editor_box.append(&build_editor_header(
            HeaderCtx {
                lang,
                m: &m,
                dirty,
                exists_saved,
                can_save,
            },
            parent,
            state,
            on_change,
        ));
        self.editor_box
            .append(&build_mode_cards(lang, active_mode, state, on_change));
        self.editor_box
            .append(&build_options(lang, &m, &validation, state, on_change));

        if let Err(err_msg) = &validation {
            let banner = adw::Banner::new(&format!("Validation: {err_msg}"));
            banner.set_revealed(true);
            self.editor_box.append(&banner);
        }

        self.editor_box.append(&build_timeline(
            TimelineCtx {
                lang,
                m: &m,
                phase,
                sel_step,
                recording,
                cap_step,
            },
            state,
            on_change,
        ));
    }
}

fn create_new_macro(state: &SharedState, on_change: &Rc<dyn Fn()>) {
    let mut st = state.borrow_mut();
    let m = new_macro_for(st.lang);
    st.selected_macro_id = m["id"].as_str().map(str::to_owned);
    st.macro_draft = Some(m);
    st.macro_dirty = true;
    st.macro_phase = 0;
    st.selected_macro_step = None;
    st.recording = false;
    st.capture_step = None;
    drop(st);
    on_change();
}

fn start_recording(state: &SharedState, on_change: &Rc<dyn Fn()>) {
    let mut st = state.borrow_mut();
    st.recording = true;
    st.capture_step = None;
    st.record_keys.clear();
    st.record_at = None;
    drop(st);
    on_change();
}

fn push_step(state: &SharedState, step: Value) {
    let mut st = state.borrow_mut();
    if let Some(arr) = st.active_macro_steps_mut() {
        arr.push(step);
        let idx = arr.len() - 1;
        st.selected_macro_step = Some(idx);
        st.macro_dirty = true;
    }
}

fn mutate_steps(
    state: &SharedState,
    on_change: Option<&Rc<dyn Fn()>>,
    f: impl FnOnce(&mut Vec<Value>, &mut Option<usize>) -> bool,
) {
    let changed = {
        let mut st = state.borrow_mut();
        let mut sel = st.selected_macro_step;
        let ok = st
            .active_macro_steps_mut()
            .is_some_and(|arr| f(arr, &mut sel));
        if ok {
            st.selected_macro_step = sel;
            st.macro_dirty = true;
        }
        ok
    };
    if changed && let Some(cb) = on_change {
        cb();
    }
}

fn build_empty_studio(
    lang: Lang,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> adw::StatusPage {
    let status = adw::StatusPage::new();
    status.set_icon_name(Some("media-playback-start-symbolic"));
    status.set_title(tr(lang, "macros.studio_title"));
    status.set_description(Some(tr(lang, "macros.studio_desc")));
    let btn = gtk4::Button::with_label(tr(lang, "macros.create_btn"));
    btn.add_css_class("suggested-action");
    btn.add_css_class("pill");
    btn.set_halign(gtk4::Align::Center);
    let (s, cb) = (state.clone(), on_change.clone());
    btn.connect_clicked(move |_| create_new_macro(&s, &cb));
    status.set_child(Some(&btn));
    status
}

fn build_editor_header(
    ctx: HeaderCtx<'_>,
    parent: &gtk4::Widget,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Box {
    let HeaderCtx {
        lang,
        m,
        dirty,
        exists_saved,
        can_save,
    } = ctx;
    let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    let name_e = gtk4::Entry::new();
    name_e.add_css_class("macro-title-entry");
    name_e.set_hexpand(true);
    name_e.set_text(m["name"].as_str().unwrap_or(tr(lang, "macros.default_name")));
    name_e.set_placeholder_text(Some(tr(lang, "macros.name_placeholder")));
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

    let dup_btn = {
        let (s, cb, cur) = (state.clone(), on_change.clone(), m.clone());
        icon_button("edit-copy-symbolic", tr(lang, "macros.duplicate"), move || {
            let mut st = s.borrow_mut();
            let l = st.lang;
            let mut copy = cur.clone();
            copy["id"] = json!(make_id());
            copy["name"] = json!(format!(
                "{} ({})",
                cur["name"].as_str().unwrap_or("Macro"),
                tr(l, "macros.copy_suffix")
            ));
            st.selected_macro_id = copy["id"].as_str().map(str::to_owned);
            st.macro_draft = Some(copy.clone());
            st.macro_dirty = false;
            st.macro_phase = 0;
            st.selected_macro_step = None;
            st.send("save_macro", copy);
            st.notify("success", tr(l, "macros.duplicated"));
            drop(st);
            cb();
        })
    };

    let del_btn = {
        let (s, p, cb) = (state.clone(), parent.clone(), on_change.clone());
        let id_del = m["id"].as_str().unwrap_or("").to_string();
        let mname = m["name"].as_str().unwrap_or("Macro").to_string();
        icon_button("user-trash-symbolic", tr(lang, "macros.delete"), move || {
            let l = s.borrow().lang;
            let (s2, cb2, id2) = (s.clone(), cb.clone(), id_del.clone());
            confirm_alert(
                &p,
                l,
                &tr_fmt(l, "macros.delete_title", &[("name", &mname)]),
                tr(l, "macros.delete_body"),
                tr(l, "macros.delete"),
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
                    st.macro_phase = 0;
                    st.recording = false;
                    st.capture_step = None;
                    st.notify("info", tr(l, "macros.deleted"));
                    drop(st);
                    cb2();
                },
            );
        })
    };

    let save_btn = gtk4::Button::with_label(tr(
        lang,
        if dirty {
            "macros.save_dirty"
        } else {
            "macros.save"
        },
    ));
    save_btn.add_css_class("suggested-action");
    save_btn.add_css_class("pill");
    save_btn.set_sensitive(can_save);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        save_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            let l = st.lang;
            let Some(mut draft_val) = st.macro_draft.clone() else {
                return;
            };
            if draft_val["name"].as_str().unwrap_or("").trim().is_empty() {
                draft_val["name"] = json!("Macro");
            }
            let mode = input::normalize_macro_mode(draft_val["mode"].as_str().unwrap_or("once"))
                .to_string();
            draft_val["mode"] = json!(mode);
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
            st.notify("success", tr_fmt(l, "macros.saved", &[("name", &nm)]));
            drop(st);
            cb();
        });
    }

    hdr.append(&dup_btn);
    hdr.append(&del_btn);
    hdr.append(&save_btn);
    hdr
}

fn build_mode_cards(
    lang: Lang,
    active_mode: &str,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Box {
    let mode_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    mode_row.set_homogeneous(true);
    for &(key, title_k, desc_k) in MACRO_MODES {
        let btn = gtk4::Button::new();
        btn.add_css_class("mode-card");
        if active_mode == key {
            btn.add_css_class("mode-card-active");
        }
        let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        let title = gtk4::Label::new(Some(tr(lang, title_k)));
        title.set_xalign(0.0);
        title.add_css_class("heading");
        let desc = gtk4::Label::new(Some(tr(lang, desc_k)));
        desc.set_xalign(0.0);
        desc.set_wrap(true);
        desc.add_css_class("caption");
        desc.add_css_class("dim-label");
        inner.append(&title);
        inner.append(&desc);
        btn.set_child(Some(&inner));

        let (s, cb) = (state.clone(), on_change.clone());
        btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            if let Some(d) = st.macro_draft.as_mut() {
                d["mode"] = json!(key);
                if key == "sequence" {
                    if !d["hold_steps"].is_array() {
                        d["hold_steps"] = json!([]);
                    }
                    if !d["release_steps"].is_array() {
                        d["release_steps"] = json!([]);
                    }
                }
                st.macro_phase = 0;
                st.selected_macro_step = None;
                st.macro_dirty = true;
            }
            drop(st);
            cb();
        });
        mode_row.append(&btn);
    }
    mode_row
}

fn build_options(
    lang: Lang,
    m: &Value,
    validation: &anyhow::Result<Option<usize>>,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> adw::PreferencesGroup {
    let on_mouse = m["target"] == "mouse";
    let use_std_delay = m["use_standard_delay"].as_bool().unwrap_or(false);
    let std_delay_ms = m["standard_delay_ms"]
        .as_u64()
        .or_else(|| m["repeat_ms"].as_u64())
        .unwrap_or(50)
        .clamp(5, 10000);

    let opts_grp = adw::PreferencesGroup::new();

    let std_row = adw::ActionRow::new();
    std_row.set_title(tr(lang, "macros.std_delays"));
    std_row.set_subtitle(tr(lang, "macros.std_delays_desc"));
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
                if d["use_standard_delay"].as_bool().unwrap_or(false) {
                    for phase_k in ["steps", "hold_steps", "release_steps"] {
                        if let Some(arr) = d[phase_k].as_array_mut() {
                            for step in arr.iter_mut() {
                                if step["kind"] == "delay" {
                                    step["args"]["ms"] = json!(ms);
                                }
                            }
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
        let (s, cb) = (state.clone(), on_change.clone());
        std_sw.connect_state_set(move |_, active| {
            let mut st = s.borrow_mut();
            if let Some(d) = st.macro_draft.as_mut() {
                d["use_standard_delay"] = json!(active);
                if active {
                    let ms = d["standard_delay_ms"].as_u64().unwrap_or(50);
                    for phase_k in ["steps", "hold_steps", "release_steps"] {
                        if let Some(arr) = d[phase_k].as_array_mut() {
                            for step in arr.iter_mut() {
                                if step["kind"] == "delay" {
                                    step["args"]["ms"] = json!(ms);
                                }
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
    mem_row.set_title(tr(lang, "macros.onboard"));
    let mem_sub = match validation {
        Ok(Some(bytes)) if on_mouse => {
            tr_fmt(lang, "macros.onboard_bytes", &[("bytes", &bytes.to_string())])
        }
        Ok(_) => tr(lang, "macros.onboard_desc").to_string(),
        Err(e) => tr_fmt(lang, "macros.onboard_err", &[("err", &e.to_string())]),
    };
    mem_row.set_subtitle(&mem_sub);
    mem_row.set_active(on_mouse);
    {
        let (s, cb) = (state.clone(), on_change.clone());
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
    opts_grp
}

fn build_timeline(
    ctx: TimelineCtx<'_>,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Box {
    let TimelineCtx {
        lang,
        m,
        phase,
        sel_step,
        recording,
        cap_step,
    } = ctx;
    let is_seq = input::normalize_macro_mode(m["mode"].as_str().unwrap_or("once")) == "sequence";
    let phase_key = if is_seq {
        macro_phase_key(phase)
    } else {
        "steps"
    };
    let use_std_delay = m["use_standard_delay"].as_bool().unwrap_or(false);
    let steps = m[phase_key].as_array().cloned().unwrap_or_default();

    let timeline_box = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
    timeline_box.add_css_class("timeline-surface");
    if recording {
        timeline_box.add_css_class("timeline-recording");
    }

    if is_seq {
        let p_cnt = m["steps"].as_array().map_or(0, Vec::len).to_string();
        let h_cnt = m["hold_steps"].as_array().map_or(0, Vec::len).to_string();
        let r_cnt = m["release_steps"].as_array().map_or(0, Vec::len).to_string();
        let labels = [
            tr_fmt(lang, "macros.phase_press", &[("n", &p_cnt)]),
            tr_fmt(lang, "macros.phase_hold", &[("n", &h_cnt)]),
            tr_fmt(lang, "macros.phase_release", &[("n", &r_cnt)]),
        ];
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let (s, cb) = (state.clone(), on_change.clone());
        let phase_bar = radio_group(&refs, phase.min(2), true, move |i| {
            let mut st = s.borrow_mut();
            if st.macro_phase != i {
                st.macro_phase = i;
                st.selected_macro_step = None;
                st.capture_step = None;
                drop(st);
                cb();
            }
        });
        timeline_box.append(&phase_bar);
    }

    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    if recording {
        let stop_btn = gtk4::Button::with_label(tr(lang, "macros.stop_recording"));
        stop_btn.add_css_class("destructive-action");
        stop_btn.add_css_class("pill");
        let (s, cb) = (state.clone(), on_change.clone());
        stop_btn.connect_clicked(move |_| {
            let mut st = s.borrow_mut();
            st.recording = false;
            st.record_keys.clear();
            drop(st);
            cb();
        });
        bar.append(&stop_btn);
    } else {
        bar.append(&build_start_menu(lang, state, on_change));

        let rec_quick = gtk4::Button::with_label(tr(lang, "macros.record_quick"));
        rec_quick.add_css_class("pill");
        let (s, cb) = (state.clone(), on_change.clone());
        rec_quick.connect_clicked(move |_| start_recording(&s, &cb));
        bar.append(&rec_quick);
    }

    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    bar.append(&spacer);

    let count_lbl = gtk4::Label::new(Some(&tr_fmt(
        lang,
        "macros.steps_count",
        &[("n", &steps.len().to_string())],
    )));
    count_lbl.add_css_class("dim-label");
    count_lbl.add_css_class("caption");
    bar.append(&count_lbl);

    if !steps.is_empty() && !recording {
        let clr = gtk4::Button::with_label(tr(lang, "macros.clear"));
        clr.add_css_class("flat");
        let (s, cb) = (state.clone(), on_change.clone());
        clr.connect_clicked(move |_| {
            mutate_steps(&s, Some(&cb), |arr, sel| {
                arr.clear();
                *sel = None;
                true
            });
        });
        bar.append(&clr);
    }
    timeline_box.append(&bar);

    if steps.is_empty() {
        let empty = gtk4::Label::new(Some(tr(
            lang,
            if recording {
                "macros.recording_hint"
            } else {
                "macros.empty_hint"
            },
        )));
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
            let chip = build_step_chip(lang, step, sel_step == Some(idx));
            let (s, cb) = (state.clone(), on_change.clone());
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
        timeline_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        timeline_box.append(&build_step_inspector(
            StepCtx {
                lang,
                idx,
                total: steps.len(),
                step,
                capturing: cap_step == Some(idx),
            },
            state,
            on_change,
        ));
    }

    timeline_box
}

fn build_start_menu(
    lang: Lang,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::MenuButton {
    let start_menu = gtk4::MenuButton::new();
    start_menu.add_css_class("suggested-action");
    start_menu.add_css_class("pill");
    let start_lbl = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    start_lbl.append(&gtk4::Image::from_icon_name("list-add-symbolic"));
    start_lbl.append(&gtk4::Label::new(Some(tr(lang, "macros.start_now"))));
    start_menu.set_child(Some(&start_lbl));

    let pop = gtk4::Popover::new();
    let pbox = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    pbox.set_margin_top(6);
    pbox.set_margin_bottom(6);
    pbox.set_margin_start(6);
    pbox.set_margin_end(6);

    let add_item = |icon: &str, title_k: &str, desc_k: &str, on_act: Box<dyn Fn()>| {
        let b = gtk4::Button::new();
        b.add_css_class("flat");
        let h = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        h.set_margin_top(4);
        h.set_margin_bottom(4);
        h.append(&gtk4::Image::from_icon_name(icon));
        let col = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
        let l = gtk4::Label::new(Some(tr(lang, title_k)));
        l.set_xalign(0.0);
        l.add_css_class("heading");
        let d = gtk4::Label::new(Some(tr(lang, desc_k)));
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
        pbox.append(&b);
    };

    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "media-record-symbolic",
            "macros.record_keys",
            "macros.record_keys_desc",
            Box::new(move || start_recording(&s, &cb)),
        );
    }
    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "input-keyboard-symbolic",
            "macros.add_key",
            "macros.add_key_desc",
            Box::new(move || {
                push_step(&s, json!({"kind": "key", "args": {"combo": "space"}}));
                cb();
            }),
        );
    }
    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "insert-text-symbolic",
            "macros.add_text",
            "macros.add_text_desc",
            Box::new(move || {
                let sample = tr(s.borrow().lang, "macros.sample_text").to_string();
                push_step(&s, json!({"kind": "text", "args": {"text": sample}}));
                cb();
            }),
        );
    }
    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "alarm-symbolic",
            "macros.add_delay",
            "macros.add_delay_desc",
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
        );
    }
    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "input-mouse-symbolic",
            "macros.add_mouse",
            "macros.add_mouse_desc",
            Box::new(move || {
                push_step(&s, json!({"kind": "click", "args": {"button": "left"}}));
                cb();
            }),
        );
    }
    {
        let (s, cb) = (state.clone(), on_change.clone());
        add_item(
            "audio-volume-high-symbolic",
            "macros.add_media",
            "macros.add_media_desc",
            Box::new(move || {
                push_step(&s, json!({"kind": "media", "args": {"key": "play-pause"}}));
                cb();
            }),
        );
    }

    pop.set_child(Some(&pbox));
    start_menu.set_popover(Some(&pop));
    start_menu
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
    let mode = input::normalize_macro_mode(m["mode"].as_str().unwrap_or("once"));
    let count = m["steps"].as_array().map_or(0, Vec::len)
        + if mode == "sequence" {
            m["hold_steps"].as_array().map_or(0, Vec::len)
                + m["release_steps"].as_array().map_or(0, Vec::len)
        } else {
            0
        };
    let on_mouse = m["target"] == "mouse";
    let mode_lbl = tr(
        lang,
        match mode {
            "while-held" => "macros.mode_held_short",
            "toggle" => "macros.mode_toggle_short",
            "sequence" => "macros.mode_seq_short",
            _ => "macros.mode_once_short",
        },
    );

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
        let badge = gtk4::Label::new(Some(tr(lang, "buttons.onboard_badge")));
        badge.add_css_class("pill-badge");
        badge.add_css_class("pill-cyan");
        top.append(&badge);
    }
    let steps_txt = tr_fmt(lang, "macros.steps_count", &[("n", &count.to_string())]);
    let sub = gtk4::Label::new(Some(&format!("{mode_lbl} · {steps_txt}")));
    sub.set_xalign(0.0);
    sub.add_css_class("caption");
    sub.add_css_class("dim-label");

    col.append(&top);
    col.append(&sub);
    btn.set_child(Some(&col));

    let (s, cb, m_val) = (state.clone(), on_change.clone(), m.clone());
    btn.connect_clicked(move |_| {
        let mut st = s.borrow_mut();
        st.selected_macro_id = Some(id.clone());
        st.macro_draft = Some(m_val.clone());
        st.macro_dirty = false;
        st.macro_phase = 0;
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
    let hold_ms = args["hold_ms"].as_u64().unwrap_or(0);
    let hold_suffix = if hold_ms > 0 {
        format!(" · {hold_ms} ms")
    } else {
        String::new()
    };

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
            format!(
                "{}{hold_suffix}",
                args["combo"].as_str().unwrap_or("?").to_uppercase()
            ),
            "macro-chip-down",
        ),
        "text" => {
            let short: String = args["text"].as_str().unwrap_or("").chars().take(16).collect();
            (format!("“{short}”"), "macro-chip-text")
        }
        "click" => {
            let key = match args["button"].as_str().unwrap_or("left") {
                "right" => "bind.right",
                "middle" => "bind.middle",
                "back" => "bind.back",
                "forward" => "bind.forward",
                _ => "bind.left",
            };
            (format!("{}{hold_suffix}", tr(lang, key)), "macro-chip-mouse")
        }
        "scroll" => {
            let dy = args["amount"]
                .as_i64()
                .or_else(|| args["dy"].as_i64())
                .unwrap_or(1);
            let w = tr(lang, "macros.scroll_word");
            let arrow = if dy >= 0 {
                format!("{w} ↑ {dy}")
            } else {
                format!("{w} ↓ {}", -dy)
            };
            (arrow, "macro-chip-mouse")
        }
        "move" => (
            format!(
                "{} ({}, {})",
                tr(lang, "macros.move_word"),
                args["dx"].as_i64().unwrap_or(0),
                args["dy"].as_i64().unwrap_or(0)
            ),
            "macro-chip-mouse",
        ),
        "media" => {
            let raw = args["key"]
                .as_str()
                .or_else(|| args["action"].as_str())
                .unwrap_or("play-pause");
            let act = match raw {
                "play" => "play-pause",
                "next" => "next-track",
                "prev" => "prev-track",
                "vol-up" => "volume-up",
                "vol-down" => "volume-down",
                other => other,
            };
            let name = MEDIA_KEYS
                .iter()
                .find(|&&(k, _)| k == act)
                .map(|&(_, tk)| tr(lang, tk))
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

fn append_hold_spin(
    row: &gtk4::Box,
    lang: Lang,
    idx: usize,
    hold_ms: u64,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) {
    let lbl = gtk4::Label::new(Some(tr(lang, "macros.hold_ms")));
    lbl.add_css_class("dim-label");
    lbl.add_css_class("caption");
    let spin = gtk4::SpinButton::with_range(0.0, 10000.0, 10.0);
    spin.set_value(hold_ms as f64);
    spin.add_css_class("mono");
    let (s, cb) = (state.clone(), on_change.clone());
    spin.connect_value_changed(move |sp| {
        let ms = sp.value().round() as u64;
        mutate_steps(&s, Some(&cb), |arr, _| {
            if idx < arr.len() {
                if ms == 0 {
                    if let Some(obj) = arr[idx]["args"].as_object_mut() {
                        obj.remove("hold_ms");
                    }
                } else {
                    arr[idx]["args"]["hold_ms"] = json!(ms);
                }
                true
            } else {
                false
            }
        });
    });
    let unit = gtk4::Label::new(Some("ms"));
    unit.add_css_class("dim-label");
    row.append(&lbl);
    row.append(&spin);
    row.append(&unit);
}

fn build_step_inspector(
    ctx: StepCtx<'_>,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> gtk4::Box {
    let StepCtx {
        lang,
        idx,
        total,
        step,
        capturing,
    } = ctx;
    let kind = step["kind"].as_str().unwrap_or("key");
    let args = &step["args"];
    let hold_ms = args["hold_ms"].as_u64().unwrap_or(0);

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    row.set_valign(gtk4::Align::Center);

    let title = gtk4::Label::new(Some(&tr_fmt(
        lang,
        "macros.step_n",
        &[("n", &(idx + 1).to_string())],
    )));
    title.add_css_class("heading");
    row.append(&title);

    match kind {
        "delay" => {
            let spin = gtk4::SpinButton::with_range(1.0, 10000.0, 10.0);
            spin.set_value(args["ms"].as_u64().unwrap_or(50) as f64);
            spin.add_css_class("mono");
            let (s, cb) = (state.clone(), on_change.clone());
            spin.connect_value_changed(move |sp| {
                let ms = sp.value().round() as u64;
                mutate_steps(&s, Some(&cb), |arr, _| {
                    if idx < arr.len() {
                        arr[idx]["args"]["ms"] = json!(ms);
                        true
                    } else {
                        false
                    }
                });
            });
            row.append(&spin);
            row.append(&gtk4::Label::new(Some("ms")));
        }
        "key" | "key-down" | "key-up" => {
            let active_k = KEY_KINDS.iter().position(|&(k, _)| k == kind).unwrap_or(0);
            let labels: Vec<&str> = KEY_KINDS.iter().map(|&(_, tk)| tr(lang, tk)).collect();
            let (s, cb) = (state.clone(), on_change.clone());
            row.append(&radio_group(&labels, active_k, false, move |i| {
                let target = KEY_KINDS[i].0;
                mutate_steps(&s, Some(&cb), |arr, _| {
                    if idx < arr.len() && arr[idx]["kind"] != target {
                        arr[idx]["kind"] = json!(target);
                        true
                    } else {
                        false
                    }
                });
            }));

            let cap = gtk4::Button::with_label(tr(
                lang,
                if capturing {
                    "macros.press_key"
                } else {
                    "macros.change_key"
                },
            ));
            cap.add_css_class(if capturing {
                "destructive-action"
            } else {
                "suggested-action"
            });
            let (s, cb) = (state.clone(), on_change.clone());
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

            if kind == "key" {
                append_hold_spin(&row, lang, idx, hold_ms, state, on_change);
            }
        }
        "text" => {
            let entry = gtk4::Entry::new();
            entry.set_hexpand(true);
            entry.set_text(args["text"].as_str().unwrap_or(""));
            let s = state.clone();
            entry.connect_changed(move |e| {
                let txt = e.text().to_string();
                mutate_steps(&s, None, |arr, _| {
                    if idx < arr.len() {
                        arr[idx]["args"]["text"] = json!(txt);
                        true
                    } else {
                        false
                    }
                });
            });
            row.append(&entry);
        }
        "click" => {
            let cur = args["button"].as_str().unwrap_or("left");
            let active_c = CLICK_BTNS.iter().position(|&(k, _)| k == cur).unwrap_or(0);
            let labels: Vec<&str> = CLICK_BTNS.iter().map(|&(_, tk)| tr(lang, tk)).collect();
            let (s, cb) = (state.clone(), on_change.clone());
            row.append(&radio_group(&labels, active_c, false, move |i| {
                let target = CLICK_BTNS[i].0;
                mutate_steps(&s, Some(&cb), |arr, _| {
                    if idx < arr.len() && arr[idx]["args"]["button"] != target {
                        arr[idx]["args"]["button"] = json!(target);
                        true
                    } else {
                        false
                    }
                });
            }));
            append_hold_spin(&row, lang, idx, hold_ms, state, on_change);
        }
        "media" => {
            let raw = args["key"]
                .as_str()
                .or_else(|| args["action"].as_str())
                .unwrap_or("play-pause");
            let cur = match raw {
                "play" => "play-pause",
                "next" => "next-track",
                "prev" => "prev-track",
                "vol-up" => "volume-up",
                "vol-down" => "volume-down",
                other => other,
            };
            let labels: Vec<&str> = MEDIA_KEYS.iter().map(|&(_, tk)| tr(lang, tk)).collect();
            let dd = gtk4::DropDown::from_strings(&labels);
            let sel_pos = MEDIA_KEYS
                .iter()
                .position(|&(k, _)| k == cur)
                .unwrap_or(0) as u32;
            dd.set_selected(sel_pos);
            let (s, cb) = (state.clone(), on_change.clone());
            dd.connect_selected_notify(move |d| {
                if let Some(&(k, _)) = MEDIA_KEYS.get(d.selected() as usize) {
                    mutate_steps(&s, Some(&cb), |arr, _| {
                        if idx < arr.len() {
                            arr[idx]["args"] = json!({"key": k});
                            true
                        } else {
                            false
                        }
                    });
                }
            });
            row.append(&dd);
        }
        _ => {}
    }

    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    row.append(&spacer);

    let left_b = {
        let (s, cb) = (state.clone(), on_change.clone());
        let b = icon_button("go-previous-symbolic", "", move || {
            mutate_steps(&s, Some(&cb), |arr, sel| {
                if idx > 0 && idx < arr.len() {
                    arr.swap(idx - 1, idx);
                    *sel = Some(idx - 1);
                    true
                } else {
                    false
                }
            });
        });
        b.set_sensitive(idx > 0);
        b
    };
    let right_b = {
        let (s, cb) = (state.clone(), on_change.clone());
        let b = icon_button("go-next-symbolic", "", move || {
            mutate_steps(&s, Some(&cb), |arr, sel| {
                if idx + 1 < arr.len() {
                    arr.swap(idx, idx + 1);
                    *sel = Some(idx + 1);
                    true
                } else {
                    false
                }
            });
        });
        b.set_sensitive(idx + 1 < total);
        b
    };
    let dup_b = {
        let (s, cb) = (state.clone(), on_change.clone());
        icon_button("edit-copy-symbolic", tr(lang, "macros.dup_step"), move || {
            mutate_steps(&s, Some(&cb), |arr, sel| {
                if idx < arr.len() {
                    let c = arr[idx].clone();
                    arr.insert(idx + 1, c);
                    *sel = Some(idx + 1);
                    true
                } else {
                    false
                }
            });
        })
    };
    let del_b = {
        let (s, cb) = (state.clone(), on_change.clone());
        icon_button("user-trash-symbolic", tr(lang, "macros.del_step"), move || {
            mutate_steps(&s, Some(&cb), |arr, sel| {
                if idx < arr.len() {
                    arr.remove(idx);
                    *sel = None;
                    true
                } else {
                    false
                }
            });
        })
    };

    row.append(&left_b);
    row.append(&right_b);
    row.append(&dup_b);
    row.append(&del_b);
    row
}
