//! Onglet Sensibilité (DPI) & Taux de rapport.
use crate::{
    i18n::{tr, tr_fmt},
    state::SharedState,
    widgets::{DpiTrack, clear_box, icon_button, radio_group},
};
use g502_hub::parity;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::{cell::RefCell, rc::Rc};

const POLLING_RATES: &[(u8, &str)] = &[(8, "125 Hz"), (4, "250 Hz"), (2, "500 Hz"), (1, "1000 Hz")];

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
        let legend_title = gtk4::Label::new(None);
        legend_title.add_css_class("heading");
        legend_title.set_hexpand(true);
        legend_title.set_xalign(0.0);
        let legend_def = gtk4::Label::new(None);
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
        let (lang, range, active, dpis, def_idx, shf_idx, rate_ms) = (
            st.lang,
            st.dpi_range(),
            st.dpi_after_write.unwrap_or(st.snap.dpi_index),
            p.dpi,
            p.default_dpi as usize,
            p.shift_dpi as usize,
            p.rate_ms,
        );
        let sig = format!(
            "{:?}|{:?}|{active}|{def_idx}|{shf_idx}|{rate_ms}|{:?}",
            lang, dpis, range
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        self.legend_title.set_text(tr(lang, "sens.stages_title"));
        self.legend_def.set_text(tr(lang, "sens.default_badge"));
        clear_box(&self.body);

        let enabled: Vec<(usize, u16)> = dpis
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, v)| v > 0 && v < 65535)
            .collect();

        let stages_grp = adw::PreferencesGroup::new();
        stages_grp.set_title(tr(lang, "sens.levels_title"));
        stages_grp.set_description(Some(tr(lang, "sens.levels_desc")));

        if enabled.len() < 5 {
            let add_btn = gtk4::Button::with_label(tr(lang, "sens.add"));
            add_btn.add_css_class("flat");
            let (s, cb) = (state.clone(), on_change.clone());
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
            let row = adw::ActionRow::new();
            row.set_title(&tr_fmt(lang, "sens.stage_n", &[("n", &(ord + 1).to_string())]));
            if idx == active {
                row.set_subtitle(tr(lang, "sens.active_now"));
            }
            row.set_activatable(true);
            {
                let (s, cb) = (state.clone(), on_change.clone());
                row.connect_activated(move |_| {
                    s.borrow_mut().set_active_dpi_index(idx);
                    cb();
                });
            }

            let def_b = gtk4::ToggleButton::with_label(tr(lang, "sens.def_short"));
            def_b.set_active(idx == def_idx);
            def_b.set_valign(gtk4::Align::Center);
            def_b.add_css_class("flat");
            def_b.set_tooltip_text(Some(tr(lang, "sens.def_tooltip")));
            {
                let (s, cb) = (state.clone(), on_change.clone());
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
            shf_b.set_active(idx == shf_idx);
            shf_b.set_valign(gtk4::Align::Center);
            shf_b.add_css_class("flat");
            shf_b.set_tooltip_text(Some(tr(lang, "sens.shift_tooltip")));
            {
                let (s, cb) = (state.clone(), on_change.clone());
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
                let (s, cb) = (state.clone(), on_change.clone());
                spin.connect_value_changed(move |sp| {
                    let mut st = s.borrow_mut();
                    let q = parity::quantize(sp.value() as f32, st.dpi_range());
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
                let (s, cb) = (state.clone(), on_change.clone());
                let del = icon_button("user-trash-symbolic", tr(lang, "sens.remove_stage"), move || {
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

        let rate_grp = adw::PreferencesGroup::new();
        rate_grp.set_title(tr(lang, "sens.polling_title"));
        rate_grp.set_description(Some(tr(lang, "sens.polling_desc")));
        let labels: Vec<&str> = POLLING_RATES.iter().map(|&(_, l)| l).collect();
        let active_rate = POLLING_RATES
            .iter()
            .position(|&(ms, _)| ms == rate_ms)
            .unwrap_or(3);
        let rate_box = {
            let (s, cb) = (state.clone(), on_change.clone());
            radio_group(&labels, active_rate, true, move |i| {
                let ms = POLLING_RATES[i].0;
                let mut st = s.borrow_mut();
                if let Some(p) = st.draft.as_mut()
                    && p.rate_ms != ms
                {
                    p.rate_ms = ms;
                    st.mark_dirty();
                    drop(st);
                    cb();
                }
            })
        };
        rate_grp.add(&rate_box);
        self.body.append(&rate_grp);
    }
}
