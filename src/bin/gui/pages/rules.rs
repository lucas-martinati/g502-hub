//! Onglet Jeux & Apps — Règles automatiques par jeu Steam, application, fenêtre ou média.
use crate::{
    state::{SharedState, make_id},
    widgets::clear_box,
};
use g502_hub::parity;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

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
        let (editing, draft, rules, active_rule, ctx, games, seen_apps, seen_media, profiles_len) = {
            let st = state.borrow();
            (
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
            "{editing}|{draft}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}",
            rules,
            active_rule,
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
                &draft,
                &games,
                &seen_apps,
                &seen_media,
                profiles_len,
                on_change,
            );
            return;
        }

        // ── Contexte en direct ──
        let live_grp = adw::PreferencesGroup::new();
        live_grp.set_title("Détection en direct");
        let live_row = adw::ActionRow::new();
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
        live_row.set_title(active_name.unwrap_or("Aucune règle active actuellement"));
        let mut details = Vec::new();
        if let Some(g) = ctx.game.as_ref() {
            details.push(format!("Jeu : {}", g.name));
        }
        if !ctx.app.is_empty() {
            details.push(format!("App : {}", ctx.app));
        }
        if let Some(m) = ctx.media.first() {
            let label = if !m.title.is_empty() {
                &m.title
            } else {
                &m.player
            };
            if !label.is_empty() {
                details.push(format!("Média : {label}"));
            }
        }
        live_row.set_subtitle(&if details.is_empty() {
            "Lancez un jeu ou une application pour tester vos règles.".into()
        } else {
            details.join(" · ")
        });
        if active_name.is_some() {
            let b = gtk4::Label::new(Some("Actif"));
            b.add_css_class("pill-badge");
            b.add_css_class("pill-green");
            b.set_valign(gtk4::Align::Center);
            live_row.add_suffix(&b);
        }
        live_grp.add(&live_row);
        self.content.append(&live_grp);

        // ── Liste des règles prioritaires ──
        let list_grp = adw::PreferencesGroup::new();
        list_grp.set_title("Règles automatiques");
        list_grp.set_description(Some(
            "La première règle correspondante change automatiquement le profil ou l'éclairage.",
        ));

        let add_btn = gtk4::Button::with_label("+ Nouvelle règle");
        add_btn.add_css_class("suggested-action");
        add_btn.add_css_class("pill");
        {
            let s = state.clone();
            let cb = on_change.clone();
            add_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                st.rule_draft = json!({
                    "id": make_id(),
                    "name": "Nouvelle règle",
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
            empty_row.set_title("Aucune règle configurée");
            empty_row.set_subtitle(
                "Ajoutez une règle pour basculer automatiquement de profil en jeu ou lors d'un média.",
            );
            list_grp.add(&empty_row);
        } else {
            let total = rules.len();
            for (idx, rule) in rules.iter().enumerate() {
                let id = rule["id"].as_str().unwrap_or("").to_string();
                let name = rule["name"].as_str().unwrap_or("Règle");
                let enabled = rule["enabled"].as_bool().unwrap_or(true);
                let is_live = active_id.as_deref() == Some(id.as_str());

                let row = adw::ActionRow::new();
                row.set_title(name);
                row.set_subtitle(&format!(
                    "{}  →  {}",
                    parity::trigger_description(rule, &games),
                    parity::action_description(rule)
                ));

                if is_live {
                    let b = gtk4::Label::new(Some("En cours"));
                    b.add_css_class("pill-badge");
                    b.add_css_class("pill-green");
                    b.set_valign(gtk4::Align::Center);
                    row.add_suffix(&b);
                }

                let sw = gtk4::Switch::new();
                sw.set_active(enabled);
                sw.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    let cb = on_change.clone();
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

                let up = gtk4::Button::from_icon_name("go-up-symbolic");
                up.add_css_class("flat");
                up.set_valign(gtk4::Align::Center);
                up.set_sensitive(idx > 0);
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    up.connect_clicked(move |_| {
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
                }

                let dn = gtk4::Button::from_icon_name("go-down-symbolic");
                dn.add_css_class("flat");
                dn.set_valign(gtk4::Align::Center);
                dn.set_sensitive(idx + 1 < total);
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    dn.connect_clicked(move |_| {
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
                }

                let edit = gtk4::Button::from_icon_name("document-edit-symbolic");
                edit.add_css_class("flat");
                edit.set_valign(gtk4::Align::Center);
                edit.set_tooltip_text(Some("Modifier"));
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    let r_val = rule.clone();
                    edit.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        st.rule_draft = r_val.clone();
                        st.editing_rule = true;
                        drop(st);
                        cb();
                    });
                }

                let del = gtk4::Button::from_icon_name("user-trash-symbolic");
                del.add_css_class("flat");
                del.set_valign(gtk4::Align::Center);
                del.set_tooltip_text(Some("Supprimer"));
                {
                    let s = state.clone();
                    let cb = on_change.clone();
                    let id_d = id.clone();
                    del.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        if let Some(arr) = st.settings["rules"].as_array_mut() {
                            arr.retain(|r| r["id"].as_str() != Some(id_d.as_str()));
                            st.send_settings_throttled(true);
                            st.notify("info", "Règle supprimée");
                        }
                        drop(st);
                        cb();
                    });
                }

                row.add_suffix(&sw);
                row.add_suffix(&up);
                row.add_suffix(&dn);
                row.add_suffix(&edit);
                row.add_suffix(&del);
                list_grp.add(&row);
            }
        }
        self.content.append(&list_grp);

        // ── Modèles rapides ──
        let tpl_grp = adw::PreferencesGroup::new();
        tpl_grp.set_title("Modèles rapides");
        let tbox = gtk4::FlowBox::new();
        tbox.set_selection_mode(gtk4::SelectionMode::None);
        tbox.set_column_spacing(8);
        tbox.set_row_spacing(8);
        for tpl in parity::templates() {
            let label = tpl["name"].as_str().unwrap_or("Modèle").to_string();
            let b = gtk4::Button::with_label(&format!("+ {label}"));
            b.add_css_class("pill");
            let s = state.clone();
            let cb = on_change.clone();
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

    #[allow(clippy::too_many_arguments)]
    fn build_editor(
        &self,
        state: &SharedState,
        draft: &Value,
        games: &[Value],
        seen_apps: &[String],
        seen_media: &[String],
        profiles_len: usize,
        on_change: &Rc<dyn Fn()>,
    ) {
        let trigger = draft["trigger"].as_str().unwrap_or("game").to_string();
        let lighting = draft["lighting"].as_str().unwrap_or("").to_string();
        let slot_val = draft["slot"].as_u64().unwrap_or(0);

        let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let back = gtk4::Button::with_label("← Retour aux règles");
        back.add_css_class("flat");
        {
            let s = state.clone();
            let cb = on_change.clone();
            back.connect_clicked(move |_| {
                s.borrow_mut().editing_rule = false;
                cb();
            });
        }
        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let save = gtk4::Button::with_label("Enregistrer la règle");
        save.add_css_class("suggested-action");
        save.add_css_class("pill");
        {
            let s = state.clone();
            let cb = on_change.clone();
            save.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let mut rule = st.rule_draft.clone();
                if rule["name"].as_str().unwrap_or("").trim().is_empty() {
                    rule["name"] = json!("Règle");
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
                st.notify("success", "Règle enregistrée");
                drop(st);
                cb();
            });
        }
        top.append(&back);
        top.append(&spacer);
        top.append(&save);
        self.content.append(&top);

        // Nom & Déclencheur
        let trig_grp = adw::PreferencesGroup::new();
        trig_grp.set_title("Déclencheur");

        let name_row = adw::EntryRow::new();
        name_row.set_title("Nom de la règle");
        name_row.set_text(draft["name"].as_str().unwrap_or(""));
        {
            let s = state.clone();
            name_row.connect_changed(move |e| {
                s.borrow_mut().rule_draft["name"] = json!(e.text().as_str());
            });
        }
        trig_grp.add(&name_row);

        let kind_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        kind_box.add_css_class("linked");
        kind_box.set_homogeneous(true);
        kind_box.set_margin_top(10);
        for &(k, l) in &[
            ("game", "Jeu Steam"),
            ("app", "Application"),
            ("title", "Titre fenêtre"),
            ("media", "Média"),
        ] {
            let b = gtk4::ToggleButton::with_label(l);
            b.set_active(trigger == k);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_clicked(move |tb| {
                if tb.is_active() {
                    let mut st = s.borrow_mut();
                    st.rule_draft["trigger"] = json!(k);
                    if k == "game" && st.rule_draft["value"].as_str().unwrap_or("").is_empty() {
                        st.rule_draft["value"] = json!("any");
                    }
                    drop(st);
                    cb();
                }
            });
            kind_box.append(&b);
        }
        trig_grp.add(&kind_box);

        if trigger == "game" {
            let cur_val = draft["value"].as_str().unwrap_or("any").to_string();
            let mut ids = vec!["any".to_string()];
            let mut labels = vec!["N'importe quel jeu Steam".to_string()];
            for g in games {
                let id = g["appid"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| g["appid"].to_string());
                let name = g["name"].as_str().unwrap_or("Jeu");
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
            val_row.set_title(match trigger.as_str() {
                "app" => "Classe d'application (ex: firefox, mpv)",
                "title" => "Texte du titre (ex: YouTube)",
                _ => "Titre, artiste ou source (ex: spotify)",
            });
            val_row.set_text(draft["value"].as_str().unwrap_or(""));
            {
                let s = state.clone();
                val_row.connect_changed(move |e| {
                    s.borrow_mut().rule_draft["value"] = json!(e.text().as_str());
                });
            }
            trig_grp.add(&val_row);

            let recent = if trigger == "app" {
                seen_apps
            } else if trigger == "media" {
                seen_media
            } else {
                &[]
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
                    let s = state.clone();
                    let cb = on_change.clone();
                    let v = val.clone();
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

        // Action : Profil & Éclairage
        let act_grp = adw::PreferencesGroup::new();
        act_grp.set_title("Actions à appliquer");

        let slot_row = adw::ActionRow::new();
        slot_row.set_title("Basculer sur le profil souris");
        let sbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        sbox.add_css_class("linked");
        sbox.set_valign(gtk4::Align::Center);
        for s_opt in 0..=profiles_len as u64 {
            let lbl = if s_opt == 0 {
                "Aucun".into()
            } else {
                format!("P{s_opt}")
            };
            let b = gtk4::ToggleButton::with_label(&lbl);
            b.set_active(slot_val == s_opt);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_clicked(move |tb| {
                if tb.is_active() {
                    s.borrow_mut().rule_draft["slot"] = if s_opt == 0 {
                        Value::Null
                    } else {
                        json!(s_opt)
                    };
                    cb();
                }
            });
            sbox.append(&b);
        }
        slot_row.add_suffix(&sbox);
        act_grp.add(&slot_row);

        let light_opts = [
            ("", "Ne pas changer"),
            ("color", "Couleur fixe"),
            ("breathing", "Respiration"),
            ("wave", "Vague RVB"),
            ("dpi", "Couleurs DPI"),
            ("screen", "Échantillonnage écran"),
            ("audio", "Visualiseur audio"),
            ("art", "Pochette média"),
            ("game", "Pilote jeu"),
        ];
        let l_labels: Vec<&str> = light_opts.iter().map(|&(_, l)| l).collect();
        let l_row = adw::ActionRow::new();
        l_row.set_title("Remplacer l'éclairage");
        let l_dd = gtk4::DropDown::from_strings(&l_labels);
        l_dd.set_valign(gtk4::Align::Center);
        let l_pos = light_opts
            .iter()
            .position(|&(k, _)| k == lighting)
            .unwrap_or(0) as u32;
        l_dd.set_selected(l_pos);
        {
            let s = state.clone();
            l_dd.connect_selected_notify(move |d| {
                if let Some(&(k, _)) = light_opts.get(d.selected() as usize) {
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
