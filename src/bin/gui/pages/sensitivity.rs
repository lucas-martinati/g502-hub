//! Onglet Sensibilité (DPI) & Taux de rapport (libadwaita + piste losanges G HUB, bilingue FR / EN).
use crate::{
    state::{SharedState, t},
    widgets::{DpiTrack, clear_box},
};
use g502_hub::parity;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::{cell::RefCell, rc::Rc};

pub struct SensitivityPage {
    pub root: gtk4::Box,
    track: DpiTrack,
    legend_title: gtk4::Label,
    legend_def: gtk4::Label,
    body: gtk4::Box,
    last_sig: Rc<RefCell<String>>,
}

impl SensitivityPage {
    pub fn new(state: SharedState, on_change: Rc<dyn Fn()>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        root.set_margin_top(16);
        root.set_margin_bottom(20);

        let track = DpiTrack::new(state, on_change);
        let track_card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        track_card.add_css_class("card");
        track_card.set_margin_bottom(2);

        let legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        legend.set_margin_start(14);
        legend.set_margin_end(14);
        legend.set_margin_top(10);
        let legend_title = gtk4::Label::new(Some("Paliers DPI"));
        legend_title.add_css_class("heading");
        legend_title.set_hexpand(true);
        legend_title.set_xalign(0.0);
        let legend_def = gtk4::Label::new(Some("◆ Défaut"));
        legend_def.add_css_class("pill-badge");
        legend_def.add_css_class("pill-cyan");
        let l_shf = gtk4::Label::new(Some("◆ Shift"));
        l_shf.add_css_class("pill-badge");
        l_shf.add_css_class("pill-amber");
        legend.append(&legend_title);
        legend.append(&legend_def);
        legend.append(&l_shf);

        track_card.append(&legend);
        track_card.append(&track.area);

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
        root.append(&track_card);
        root.append(&body);

        Self {
            root,
            track,
            legend_title,
            legend_def,
            body,
            last_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(&self, state: &SharedState, on_change: &Rc<dyn Fn()>) {
        self.track.area.queue_draw();
        let st = state.borrow();
        let Some(p) = st.draft.as_ref() else {
            return;
        };
        let lang = st.lang;
        let range = st.dpi_range();
        let active = st.dpi_after_write.unwrap_or(st.snap.dpi_index);
        let dpis = p.dpi;
        let def_idx = p.default_dpi as usize;
        let shf_idx = p.shift_dpi as usize;
        let rate_ms = p.rate_ms;
        let sig = format!(
            "{:?}|{:?}|{active}|{def_idx}|{shf_idx}|{rate_ms}|{:?}",
            lang, dpis, range
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        self.legend_title
            .set_text(t(lang, "Paliers DPI", "DPI Stages"));
        self.legend_def
            .set_text(t(lang, "◆ Défaut", "◆ Default"));
        clear_box(&self.body);

        let enabled: Vec<(usize, u16)> = dpis
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, v)| v > 0 && v < 65535)
            .collect();

        // ── Liste des paliers actifs ──
        let stages_grp = adw::PreferencesGroup::new();
        stages_grp.set_title(t(lang, "Niveaux de sensibilité", "DPI Sensitivity Levels"));
        stages_grp.set_description(Some(t(
            lang,
            "Glissez un losange ci-dessus ou ajustez chaque palier avec précision.",
            "Drag a diamond above or fine-tune each DPI stage below.",
        )));

        if enabled.len() < 5 {
            let add_btn = gtk4::Button::with_label(t(lang, "+ Ajouter", "+ Add"));
            add_btn.add_css_class("flat");
            let s = state.clone();
            let cb = on_change.clone();
            add_btn.connect_clicked(move |_| {
                let mut st = s.borrow_mut();
                let r = st.dpi_range();
                let act = st.dpi_after_write.unwrap_or(st.snap.dpi_index);
                if let Some(p) = st.draft.as_mut() {
                    let mut vals: Vec<(usize, u16)> = p
                        .dpi
                        .iter()
                        .copied()
                        .enumerate()
                        .filter(|&(_, v)| v > 0 && v < 65535)
                        .collect();
                    if vals.len() < 5 {
                        let last = vals.last().map(|&(_, v)| v).unwrap_or(800);
                        let next_dpi = parity::quantize((last as f32 * 1.5).min(r[1] as f32), r);
                        vals.push((99, next_dpi));
                        let new_act = parity::relevel(p, &vals, act);
                        st.dpi_after_write = Some(new_act);
                        st.mark_dirty();
                    }
                }
                drop(st);
                cb();
            });
            stages_grp.set_header_suffix(Some(&add_btn));
        }

        for (ord, &(idx, val)) in enabled.iter().enumerate() {
            let is_act = idx == active;
            let is_def = idx == def_idx;
            let is_shf = idx == shf_idx;

            let row = adw::ActionRow::new();
            row.set_title(&format!("{} {}", t(lang, "Palier", "Stage"), ord + 1));
            if is_act {
                row.set_subtitle(t(lang, "Actif maintenant", "Active now"));
            }
            row.set_activatable(true);
            {
                let s = state.clone();
                let cb = on_change.clone();
                row.connect_activated(move |_| {
                    s.borrow_mut().set_active_dpi_index(idx);
                    cb();
                });
            }

            let def_b = gtk4::ToggleButton::with_label(t(lang, "Déf", "Def"));
            def_b.set_active(is_def);
            def_b.set_valign(gtk4::Align::Center);
            def_b.add_css_class("flat");
            def_b.set_tooltip_text(Some(t(
                lang,
                "Palier par défaut au démarrage",
                "Default stage on startup",
            )));
            {
                let s = state.clone();
                let cb = on_change.clone();
                def_b.connect_clicked(move |tb| {
                    if tb.is_active() {
                        let mut st = s.borrow_mut();
                        if let Some(p) = st.draft.as_mut() {
                            p.default_dpi = idx as u8;
                            st.mark_dirty();
                        }
                        drop(st);
                        cb();
                    }
                });
            }

            let shf_b = gtk4::ToggleButton::with_label("Shift");
            shf_b.set_active(is_shf);
            shf_b.set_valign(gtk4::Align::Center);
            shf_b.add_css_class("flat");
            shf_b.set_tooltip_text(Some(t(
                lang,
                "Palier utilisé par le bouton DPI Shift (G6)",
                "Stage used by the DPI Shift (G6) button",
            )));
            {
                let s = state.clone();
                let cb = on_change.clone();
                shf_b.connect_clicked(move |tb| {
                    if tb.is_active() {
                        let mut st = s.borrow_mut();
                        if let Some(p) = st.draft.as_mut() {
                            p.shift_dpi = idx as u8;
                            st.mark_dirty();
                        }
                        drop(st);
                        cb();
                    }
                });
            }

            let adj = gtk4::Adjustment::new(
                val as f64,
                range[0] as f64,
                range[1] as f64,
                range[2].max(50) as f64,
                200.0,
                0.0,
            );
            let spin = gtk4::SpinButton::new(Some(&adj), range[2].max(50) as f64, 0);
            spin.set_valign(gtk4::Align::Center);
            spin.add_css_class("mono");
            spin.set_width_chars(5);
            {
                let s = state.clone();
                let cb = on_change.clone();
                spin.connect_value_changed(move |sp| {
                    let mut st = s.borrow_mut();
                    let r = st.dpi_range();
                    let q = parity::quantize(sp.value() as f32, r);
                    if let Some(p) = st.draft.as_mut()
                        && p.dpi[idx] != q
                    {
                        p.dpi[idx] = q;
                        st.preview_dpi(q);
                        st.mark_dirty();
                        drop(st);
                        cb();
                    }
                });
            }

            row.add_suffix(&def_b);
            row.add_suffix(&shf_b);
            row.add_suffix(&spin);

            if enabled.len() > 1 {
                let del = gtk4::Button::from_icon_name("user-trash-symbolic");
                del.add_css_class("flat");
                del.set_valign(gtk4::Align::Center);
                del.set_tooltip_text(Some(t(lang, "Supprimer ce palier", "Remove this stage")));
                let s = state.clone();
                let cb = on_change.clone();
                del.connect_clicked(move |_| {
                    let mut st = s.borrow_mut();
                    let act = st.dpi_after_write.unwrap_or(st.snap.dpi_index);
                    if let Some(p) = st.draft.as_mut() {
                        let vals: Vec<(usize, u16)> = p
                            .dpi
                            .iter()
                            .copied()
                            .enumerate()
                            .filter(|&(i, v)| i != idx && v > 0 && v < 65535)
                            .collect();
                        if !vals.is_empty() {
                            let new_act = parity::relevel(p, &vals, act);
                            st.dpi_after_write = Some(new_act);
                            st.mark_dirty();
                        }
                    }
                    drop(st);
                    cb();
                });
                row.add_suffix(&del);
            }

            stages_grp.add(&row);
        }
        self.body.append(&stages_grp);

        // ── Taux de rapport (Polling Rate) ──
        let rate_grp = adw::PreferencesGroup::new();
        rate_grp.set_title(t(lang, "Taux de rapport USB", "USB Polling Rate"));
        rate_grp.set_description(Some(t(
            lang,
            "Fréquence d'envoi de la position au PC (1000 Hz recommandé).",
            "How often the mouse reports position to your PC (1000 Hz recommended).",
        )));

        let rate_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        rate_box.add_css_class("linked");
        rate_box.set_homogeneous(true);
        let mut first_rate: Option<gtk4::ToggleButton> = None;
        for &(ms, label) in &[(8u8, "125 Hz"), (4, "250 Hz"), (2, "500 Hz"), (1, "1000 Hz")] {
            let b = gtk4::ToggleButton::with_label(label);
            if let Some(ref g) = first_rate {
                b.set_group(Some(g));
            } else {
                first_rate = Some(b.clone());
            }
            b.set_active(rate_ms == ms);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_toggled(move |tb| {
                if tb.is_active() {
                    let mut st = s.borrow_mut();
                    if let Some(p) = st.draft.as_mut()
                        && p.rate_ms != ms
                    {
                        p.rate_ms = ms;
                        st.mark_dirty();
                        drop(st);
                        cb();
                    }
                }
            });
            rate_box.append(&b);
        }
        rate_grp.add(&rate_box);
        self.body.append(&rate_grp);
    }
}
