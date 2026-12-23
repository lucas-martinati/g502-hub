//! Onglet Jeux & Apps — Règles automatiques.
use crate::{
    i18n::{Lang, tr},
    state::{SharedState, make_id},
    widgets::{clear_box, icon_button, radio_group},
};
use g502_hub::parity;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const TRIGGERS: &[(&str, &str)] = &[
    ("game", "rules.trig_game"),
    ("app", "rules.trig_app"),
    ("title", "rules.trig_title"),
    ("media", "rules.trig_media"),
];

const LIGHT_OPTS: &[(&str, &str)] = &[
    ("", "rules.light_keep"),
    ("color", "rules.light_color"),
    ("breathing", "rules.light_breathing"),
    ("wave", "rules.light_wave"),
    ("dpi", "rules.light_dpi"),
    ("screen", "rules.light_screen"),
    ("audio", "rules.light_audio"),
    ("art", "rules.light_art"),
    ("game", "rules.light_game"),
];

struct RuleEditorCtx<'a> {
    lang: Lang,
    draft: &'a Value,
    games: &'a [Value],
    seen_apps: &'a [String],
    seen_media: &'a [String],
    profiles_len: usize,
}

pub struct RulesPage {
    pub root: gtk4::ScrolledWindow,
    content: gtk4::Box,
    last_sig: Rc<RefCell<String>>,
}

impl RulesPage {
    pub fn new() -> Self {
        let root = gtk4::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk4::PolicyType::Never);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(900);
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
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

    pub fn refresh(&self, state: &SharedState, on_change: &Rc<dyn Fn()>) {
        let (
            lang,
            editing,
            draft,
            rules,
            active_rule,
            ctx,
            games,
            seen_apps,
            seen_media,
            profiles_len,
        ) = {
            let st = state.borrow();
            (
                st.lang,
                st.editing_rule,
                st.rule_draft.clone(),
                st.settings["rules"].as_array().cloned().unwrap_or_default(),
                st.snap.active_rule.clone(),
                st.snap.context.clone(),
                st.games.clone(),
                st.seen_apps.clone(),
                st.seen_media.clone(),
                st.snap.profiles.len().max(5),
            )
        };

        let sig = format!(
            "{lang:?}|{editing}|{draft}|{rules:?}|{active_rule:?}|{:?}|{:?}|{:?}|{}|{}",
            ctx.app,
            ctx.title,
            ctx.media,
            games.len(),
            seen_apps.len()
        );
        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        clear_box(&self.content);

        if editing {
            self.build_editor(
                state,
                RuleEditorCtx {
                    lang,
                    draft: &draft,
                    games: &games,
                    seen_apps: &seen_apps,
                    seen_media: &seen_media,
                    profiles_len,
                },
                on_change,
            );
            return;
        }

        // Détection en direct
        let live_grp = adw::PreferencesGroup::new();
        live_grp.set_title(tr(lang, "rules.live_title"));
        let live_row = adw::ActionRow::new();
        if let Some(art_path) = live_art_path(&ctx)
            && let Ok(tex) = gtk4::gdk::Texture::from_filename(&art_path)
        {
            let pic = gtk4::Picture::for_paintable(&tex);
            pic.set_size_request(44, 44);
            pic.set_content_fit(gtk4::ContentFit::Cover);
            pic.set_valign(gtk4::Align::Center);
            pic.add_css_class("card");
            live_row.add_prefix(&pic);
        }
        let active_id = active_rule
            .as_ref()
            .and_then(|r| r["id"].as_str())
            .map(str::to_owned);
        let active_name = active_rule
            .as_ref()
            .and_then(|r| r["name"].as_str())
            .or_else(|| {
                active_id.as_deref().and_then(|id| {
                    rules
                        .iter()
                        .find(|r| r["id"].as_str() == Some(id))
                        .and_then(|r| r["name"].as_str())
                })
            });
        live_row.set_title(active_name.unwrap_or(tr(lang, "rules.none_active")));

        let mut details = Vec::new();
        if let Some(g) = ctx.game.as_ref() {
            details.push(format!("{}: {}", tr(lang, "rules.game_prefix"), g.name));
        }
        if !ctx.app.is_empty() {
            details.push(format!("App: {}", ctx.app));
        }
        if let Some(m) = ctx.media.first() {
            let label = if !m.title.is_empty() {
                &m.title
            } else {
                &m.player
            };
            if !label.is_empty() {
                details.push(format!("{}: {label}", tr(lang, "rules.media_prefix")));
            }
        }
        live_row.set_subtitle(&if details.is_empty() {
            tr(lang, "rules.live_empty").to_string()
        } else {
            details.join(" · ")
        });
        if active_name.is_some() {
            let b = gtk4::Label::new(Some(tr(lang, "rules.active")));
            b.add_css_class("pill-badge");
            b.add_css_class("pill-green");
            b.set_valign(gtk4::Align::Center);
            live_row.add_suffix(&b);
        }
        live_grp.add(&live_row);
        self.content.append(&live_grp);

        // Liste des règles prioritaires
        let list_grp = adw::PreferencesGroup::new();
        list_grp.set_title(tr(lang, "rules.list_title"));
        list_grp.set_description(Some(tr(lang, "rules.list_desc")));

        let add_btn = gtk4::Button::with_label(tr(lang, "rules.new_btn"));
        add_btn.add_css_class("suggested-action");
        add_btn.add_css_class("pill");
        {
            let (s, cb) = (state.clone(), on_change.clone());
            add_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let l = st.lang;
                st.rule_draft = json!({
                    "id": make_id(),
                    "name": tr(l, "rules.default_name"),
                    "enabled": true,
                    "trigger": "game",
                    "value": "any",
                    "slot": Value::Null,
                    "lighting": "game",
                });
                st.editing_rule = true;
                drop(st);
                cb();
            });
        }
        list_grp.set_header_suffix(Some(&add_btn));

        if rules.is_empty() {
            let empty_row = adw::ActionRow::new();
            empty_row.set_title(tr(lang, "rules.empty_title"));
            empty_row.set_subtitle(tr(lang, "rules.empty_desc"));
            list_grp.add(&empty_row);
        } else {
            let total = rules.len();
            for (idx, rule) in rules.iter().enumerate() {
                let id = rule["id"].as_str().unwrap_or("").to_string();
                let is_live = active_id.as_deref() == Some(id.as_str());
                list_grp.add(&build_rule_row(
                    RuleRowCtx {
                        lang,
                        rule,
                        idx,
                        total,
                        is_live,
                        games: &games,
                    },
                    state,
                    on_change,
                ));
            }
        }
        self.content.append(&list_grp);

        // Modèles rapides
        let tpl_grp = adw::PreferencesGroup::new();
        tpl_grp.set_title(tr(lang, "rules.templates"));
        let tbox = gtk4::FlowBox::new();
        tbox.set_selection_mode(gtk4::SelectionMode::None);
        tbox.set_column_spacing(8);
        tbox.set_row_spacing(8);
        for tpl in parity::all_templates() {
            let label = tpl["name"]
                .as_str()
                .unwrap_or(tr(lang, "rules.template_fallback"))
                .to_string();
            let b = gtk4::Button::with_label(&format!("+ {label}"));
            b.add_css_class("pill");
            let (s, cb) = (state.clone(), on_change.clone());
            b.connect_clicked(move |_| {
                let mut r = tpl.clone();
                r["id"] = json!(make_id());
                let mut st = s.borrow_mut();
                st.rule_draft = r;
                st.editing_rule = true;
                drop(st);
                cb();
            });
            tbox.insert(&b, -1);
        }
        tpl_grp.add(&tbox);
        self.content.append(&tpl_grp);
    }

    fn build_editor(&self, state: &SharedState, ctx: RuleEditorCtx<'_>, on_change: &Rc<dyn Fn()>) {
        let RuleEditorCtx {
            lang,
            draft,
            games,
            seen_apps,
            seen_media,
            profiles_len,
        } = ctx;
        let trigger = draft["trigger"].as_str().unwrap_or("game").to_string();
        let lighting = draft["lighting"].as_str().unwrap_or("").to_string();
        let slot_val = draft["slot"].as_u64().unwrap_or(0) as usize;

        let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let back = gtk4::Button::with_label(tr(lang, "rules.back"));
        back.add_css_class("flat");
        {
            let (s, cb) = (state.clone(), on_change.clone());
            back.connect_clicked(move |_| {
                s.borrow_mut().editing_rule = false;
                cb();
            });
        }
        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let save = gtk4::Button::with_label(tr(lang, "rules.save"));
        save.add_css_class("suggested-action");
        save.add_css_class("pill");
        {
            let (s, cb) = (state.clone(), on_change.clone());
            save.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let l = st.lang;
                let mut rule = st.rule_draft.clone();
                if rule["name"].as_str().unwrap_or("").trim().is_empty() {
                    rule["name"] = json!(tr(l, "rules.fallback_name"));
                }
                let id = rule["id"].as_str().unwrap_or("").to_string();
                if let Some(arr) = st.settings["rules"].as_array_mut() {
                    if let Some(existing) = arr.iter_mut().find(|r| r["id"].as_str() == Some(&id)) {
                        *existing = rule;
                    } else {
                        arr.push(rule);
                    }
                    st.send_settings_throttled(true);
                }
                st.editing_rule = false;
                st.notify("success", tr(l, "rules.saved"));
                drop(st);
                cb();
            });
        }
        top.append(&back);
        top.append(&spacer);
        top.append(&save);
        self.content.append(&top);

        let trig_grp = adw::PreferencesGroup::new();
        trig_grp.set_title(tr(lang, "rules.trigger"));

        let name_row = adw::EntryRow::new();
        name_row.set_title(tr(lang, "rules.rule_name"));
        name_row.set_text(draft["name"].as_str().unwrap_or(""));
        {
            let s = state.clone();
            name_row.connect_changed(move |e| {
                s.borrow_mut().rule_draft["name"] = json!(e.text().as_str());
            });
        }
        trig_grp.add(&name_row);

        let trig_idx = TRIGGERS
            .iter()
            .position(|&(k, _)| k == trigger)
            .unwrap_or(0);
        let trig_labels: Vec<&str> = TRIGGERS.iter().map(|&(_, tk)| tr(lang, tk)).collect();
        let (s, cb) = (state.clone(), on_change.clone());
        let kind_box = radio_group(&trig_labels, trig_idx, true, move |i| {
            let k = TRIGGERS[i].0;
            let mut st = s.borrow_mut();
            if st.rule_draft["trigger"].as_str() != Some(k) {
                st.rule_draft["trigger"] = json!(k);
                if k == "game" && st.rule_draft["value"].as_str().unwrap_or("").is_empty() {
                    st.rule_draft["value"] = json!("any");
                }
                drop(st);
                cb();
            }
        });
        kind_box.set_margin_top(10);
        trig_grp.add(&kind_box);

        if trigger == "game" {
            let cur_val = draft["value"].as_str().unwrap_or("any").to_string();
            let mut ids = vec!["any".to_string()];
            let mut labels = vec![tr(lang, "rules.any_game").to_string()];
            for g in games {
                let id = g["appid"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| g["appid"].to_string());
                let name = g["name"]
                    .as_str()
                    .unwrap_or(tr(lang, "rules.game_prefix"));
                ids.push(id.clone());
                labels.push(format!("{name} ({id})"));
            }
            let str_refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            let dd = gtk4::DropDown::from_strings(&str_refs);
            dd.set_margin_top(10);
            let pos = ids.iter().position(|x| x == &cur_val).unwrap_or(0) as u32;
            dd.set_selected(pos);
            let s = state.clone();
            dd.connect_selected_notify(move |d| {
                if let Some(id) = ids.get(d.selected() as usize) {
                    s.borrow_mut().rule_draft["value"] = json!(id);
                }
            });
            trig_grp.add(&dd);
        } else {
            let val_row = adw::EntryRow::new();
            val_row.set_title(tr(
                lang,
                match trigger.as_str() {
                    "app" => "rules.hint_app",
                    "title" => "rules.hint_title",
                    _ => "rules.hint_media",
                },
            ));
            val_row.set_text(draft["value"].as_str().unwrap_or(""));
            {
                let s = state.clone();
                val_row.connect_changed(move |e| {
                    s.borrow_mut().rule_draft["value"] = json!(e.text().as_str());
                });
            }
            trig_grp.add(&val_row);

            let recent = match trigger.as_str() {
                "app" => seen_apps,
                "media" => seen_media,
                _ => &[],
            };
            if !recent.is_empty() {
                let flow = gtk4::FlowBox::new();
                flow.set_selection_mode(gtk4::SelectionMode::None);
                flow.set_column_spacing(6);
                flow.set_row_spacing(6);
                flow.set_margin_top(8);
                for val in recent.iter().take(6) {
                    let chip = gtk4::Button::with_label(val);
                    chip.add_css_class("pill");
                    let (s, cb, v) = (state.clone(), on_change.clone(), val.clone());
                    chip.connect_clicked(move |_| {
                        s.borrow_mut().rule_draft["value"] = json!(v);
                        cb();
                    });
                    flow.insert(&chip, -1);
                }
                trig_grp.add(&flow);
            }
        }
        self.content.append(&trig_grp);

        let act_grp = adw::PreferencesGroup::new();
        act_grp.set_title(tr(lang, "rules.actions"));

        let slot_row = adw::ActionRow::new();
        slot_row.set_title(tr(lang, "rules.switch_slot"));
        let mut slot_labels = vec![tr(lang, "rules.none").to_string()];
        for n in 1..=profiles_len {
            slot_labels.push(format!("P{n}"));
        }
        let slot_refs: Vec<&str> = slot_labels.iter().map(|s| s.as_str()).collect();
        let (s, cb) = (state.clone(), on_change.clone());
        let sbox = radio_group(&slot_refs, slot_val.min(profiles_len), false, move |i| {
            let target = if i == 0 { Value::Null } else { json!(i as u64) };
            let mut st = s.borrow_mut();
            if st.rule_draft["slot"] != target {
                st.rule_draft["slot"] = target;
                drop(st);
                cb();
            }
        });
        sbox.set_valign(gtk4::Align::Center);
        slot_row.add_suffix(&sbox);
        act_grp.add(&slot_row);

        let l_labels: Vec<&str> = LIGHT_OPTS.iter().map(|&(_, tk)| tr(lang, tk)).collect();
        let l_row = adw::ActionRow::new();
        l_row.set_title(tr(lang, "rules.override_light"));
        let l_dd = gtk4::DropDown::from_strings(&l_labels);
        l_dd.set_valign(gtk4::Align::Center);
        let l_pos = LIGHT_OPTS
            .iter()
            .position(|&(k, _)| k == lighting)
            .unwrap_or(0) as u32;
        l_dd.set_selected(l_pos);
        {
            let s = state.clone();
            l_dd.connect_selected_notify(move |d| {
                if let Some(&(k, _)) = LIGHT_OPTS.get(d.selected() as usize) {
                    s.borrow_mut().rule_draft["lighting"] = if k.is_empty() {
                        Value::Null
                    } else {
                        json!(k)
                    };
                }
            });
        }
        l_row.add_suffix(&l_dd);
        act_grp.add(&l_row);

        self.content.append(&act_grp);
    }
}

struct RuleRowCtx<'a> {
    lang: Lang,
    rule: &'a Value,
    idx: usize,
    total: usize,
    is_live: bool,
    games: &'a [Value],
}

fn build_rule_row(
    ctx: RuleRowCtx<'_>,
    state: &SharedState,
    on_change: &Rc<dyn Fn()>,
) -> adw::ActionRow {
    let RuleRowCtx {
        lang,
        rule,
        idx,
        total,
        is_live,
        games,
    } = ctx;
    let id = rule["id"].as_str().unwrap_or("").to_string();
    let name = rule["name"]
        .as_str()
        .unwrap_or(tr(lang, "rules.fallback_name"));
    let enabled = rule["enabled"].as_bool().unwrap_or(true);

    let row = adw::ActionRow::new();
    row.set_title(name);
    row.set_subtitle(&format!(
        "{}  →  {}",
        parity::trigger_description(rule, games),
        parity::action_description(rule)
    ));

    if is_live {
        let b = gtk4::Label::new(Some(tr(lang, "rules.active")));
        b.add_css_class("pill-badge");
        b.add_css_class("pill-green");
        b.set_valign(gtk4::Align::Center);
        row.add_suffix(&b);
    }

    let sw = gtk4::Switch::new();
    sw.set_active(enabled);
    sw.set_valign(gtk4::Align::Center);
    {
        let (s, cb) = (state.clone(), on_change.clone());
        sw.connect_state_set(move |_, val| {
            let mut st = s.borrow_mut();
            if let Some(arr) = st.settings["rules"].as_array_mut()
                && idx < arr.len()
            {
                arr[idx]["enabled"] = json!(val);
                st.send_settings_throttled(true);
            }
            drop(st);
            cb();
            gtk4::glib::Propagation::Proceed
        });
    }

    let up = {
        let (s, cb) = (state.clone(), on_change.clone());
        let b = icon_button("go-up-symbolic", "", move || {
            let mut st = s.borrow_mut();
            if let Some(arr) = st.settings["rules"].as_array_mut()
                && idx > 0
            {
                arr.swap(idx - 1, idx);
                st.send_settings_throttled(true);
            }
            drop(st);
            cb();
        });
        b.set_sensitive(idx > 0);
        b
    };

    let dn = {
        let (s, cb) = (state.clone(), on_change.clone());
        let b = icon_button("go-down-symbolic", "", move || {
            let mut st = s.borrow_mut();
            if let Some(arr) = st.settings["rules"].as_array_mut()
                && idx + 1 < arr.len()
            {
                arr.swap(idx, idx + 1);
                st.send_settings_throttled(true);
            }
            drop(st);
            cb();
        });
        b.set_sensitive(idx + 1 < total);
        b
    };

    let edit = {
        let (s, cb, r_val) = (state.clone(), on_change.clone(), rule.clone());
        icon_button("document-edit-symbolic", tr(lang, "rules.edit"), move || {
            let mut st = s.borrow_mut();
            st.rule_draft = r_val.clone();
            st.editing_rule = true;
            drop(st);
            cb();
        })
    };

    let del = {
        let (s, cb, id_d) = (state.clone(), on_change.clone(), id);
        icon_button("user-trash-symbolic", tr(lang, "rules.delete"), move || {
            let mut st = s.borrow_mut();
            let l = st.lang;
            if let Some(arr) = st.settings["rules"].as_array_mut() {
                arr.retain(|r| r["id"].as_str() != Some(id_d.as_str()));
                st.send_settings_throttled(true);
                st.notify("info", tr(l, "rules.deleted"));
            }
            drop(st);
            cb();
        })
    };

    row.add_suffix(&sw);
    row.add_suffix(&up);
    row.add_suffix(&dn);
    row.add_suffix(&edit);
    row.add_suffix(&del);
    row
}

fn live_art_path(ctx: &g502_hub::context::Context) -> Option<std::path::PathBuf> {
    if let Some(path) = ctx.game.as_ref().and_then(|g| g.art.as_ref())
        && path.is_file()
    {
        return Some(path.clone());
    }
    for m in &ctx.media {
        if let Some(raw) = m
            .art_url
            .strip_prefix("file://localhost")
            .or_else(|| m.art_url.strip_prefix("file://"))
        {
            let p = std::path::PathBuf::from(raw.replace("%20", " "));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}
