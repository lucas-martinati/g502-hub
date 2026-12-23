//! Onglet Éclairage Lightsync RGB (Mémoire interne & Effets dynamiques).
use crate::{
    state::{SharedState, default_led},
    widgets::{ColorPicker, clear_box},
};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

const LIVE_MODES: &[(&str, &str, &str)] = &[
    ("color", "Couleur fixe", "Couleur uniforme pilote logiciel"),
    ("breathing", "Respiration", "Pulsation douce synchronisée"),
    ("wave", "Vague RVB", "Dégradé arc-en-ciel fluide"),
    ("dpi", "Couleurs DPI", "Couleur selon le palier DPI actif"),
    ("screen", "Écran", "Échantillonnage des couleurs de l'écran"),
    ("audio", "Audio", "Réagit en direct au son du système"),
    ("art", "Pochette", "Palette extraite du média en lecture"),
    ("game", "Jeu (SDK)", "Piloté par le jeu (CS2 / Dota 2 / LED)"),
];

pub struct LightingPage {
    pub root: gtk4::Box,
    last_sig: Rc<RefCell<String>>,
}

impl LightingPage {
    pub fn new() -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        root.set_margin_start(16);
        root.set_margin_end(16);
        root.set_margin_top(16);
        root.set_margin_bottom(20);
        Self {
            root,
            last_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(&self, state: &SharedState, on_change: &Rc<dyn Fn()>) {
        let st = state.borrow();
        let Some(p) = st.draft.as_ref() else {
            return;
        };
        let lmode = st.light_mode;
        let zone = st.light_zone.min(1);
        let same = st.same_zones;
        let led = p
            .leds
            .get(zone)
            .cloned()
            .unwrap_or_else(|| default_led([0, 184, 252]));
        let lighting = st.settings["lighting"].clone();
        let live_mode = lighting["mode"].as_str().unwrap_or("onboard").to_string();

        let sig = format!(
            "{lmode}|{zone}|{same}|{}|{:?}|{}|{}|{}",
            led.effect, led.color, led.intensity, led.period_ms, lighting
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        clear_box(&self.root);

        // Sélecteur Mémoire interne / Effets dynamiques
        let mode_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        mode_bar.add_css_class("linked");
        mode_bar.set_homogeneous(true);
        for (idx, title) in [(0usize, "Mémoire interne"), (1, "Effets dynamiques")] {
            let b = gtk4::ToggleButton::with_label(title);
            b.set_active(lmode == idx);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_clicked(move |tb| {
                if tb.is_active() {
                    let mut st = s.borrow_mut();
                    st.light_mode = idx;
                    if idx == 0 && st.settings["lighting"]["mode"] != "onboard" {
                        st.set_lighting_mode("onboard");
                    } else if idx == 1 && st.settings["lighting"]["mode"] == "onboard" {
                        st.set_lighting_mode("wave");
                    }
                    drop(st);
                    cb();
                }
            });
            mode_bar.append(&b);
        }
        self.root.append(&mode_bar);

        if lmode == 0 {
            self.build_onboard(state, zone, same, led, on_change);
        } else {
            self.build_live(state, &live_mode, &lighting, on_change);
        }
    }

    fn build_onboard(
        &self,
        state: &SharedState,
        zone: usize,
        same: bool,
        led: g502_hub::model::Led,
        on_change: &Rc<dyn Fn()>,
    ) {
        // Synchronisation & Zone
        let zone_grp = adw::PreferencesGroup::new();
        zone_grp.set_title("Zones lumineuses");

        let sync_row = adw::SwitchRow::new();
        sync_row.set_title("Synchroniser les deux zones");
        sync_row.set_subtitle("Appliquer le même effet aux voyants DPI et au logo G");
        sync_row.set_active(same);
        {
            let s = state.clone();
            let cb = on_change.clone();
            sync_row.connect_active_notify(move |sw| {
                let val = sw.is_active();
                let mut st = s.borrow_mut();
                st.same_zones = val;
                let z = st.light_zone.min(1);
                if val
                    && let Some(p) = st.draft.as_mut()
                    && p.leds.len() >= 2
                {
                    let src = p.leds[z].clone();
                    p.leds[0] = src.clone();
                    p.leds[1] = src;
                    st.mark_dirty();
                }
                drop(st);
                cb();
            });
        }
        zone_grp.add(&sync_row);

        if !same {
            let zbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            zbox.add_css_class("linked");
            zbox.set_homogeneous(true);
            zbox.set_margin_top(8);
            for (z, name) in [(0usize, "Voyants DPI"), (1, "Logo G")] {
                let b = gtk4::ToggleButton::with_label(name);
                b.set_active(zone == z);
                let s = state.clone();
                let cb = on_change.clone();
                b.connect_clicked(move |tb| {
                    if tb.is_active() {
                        s.borrow_mut().light_zone = z;
                        cb();
                    }
                });
                zbox.append(&b);
            }
            zone_grp.add(&zbox);
        }
        self.root.append(&zone_grp);

        // Effet interne
        let eff_grp = adw::PreferencesGroup::new();
        eff_grp.set_title("Effet enregistré dans la souris");
        let ebox = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        ebox.add_css_class("linked");
        ebox.set_homogeneous(true);
        for &(code, label) in &[(0u8, "Éteint"), (1, "Fixe"), (10, "Respiration"), (3, "Cycle")] {
            let b = gtk4::ToggleButton::with_label(label);
            b.set_active(led.effect == code);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_clicked(move |tb| {
                if tb.is_active() {
                    let mut st = s.borrow_mut();
                    let same_z = st.same_zones;
                    let z = st.light_zone.min(1);
                    if let Some(p) = st.draft.as_mut() {
                        let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                        for t in targets {
                            if let Some(l) = p.leds.get_mut(t) {
                                l.effect = code;
                                if matches!(code, 3 | 10) && l.period_ms == 0 {
                                    l.period_ms = 5000;
                                }
                                if l.intensity == 0 && matches!(code, 3 | 10) {
                                    l.intensity = 100;
                                }
                            }
                        }
                        let preview = p.leds[z].clone();
                        st.preview_led_throttled(z, preview, true);
                        st.mark_dirty();
                    }
                    drop(st);
                    cb();
                }
            });
            ebox.append(&b);
        }
        eff_grp.add(&ebox);
        self.root.append(&eff_grp);

        // Couleur (pour Fixe et Respiration)
        if matches!(led.effect, 1 | 10) {
            let col_grp = adw::PreferencesGroup::new();
            col_grp.set_title("Couleur");
            let s = state.clone();
            let picker = ColorPicker::new(led.color, move |rgb| {
                let mut st = s.borrow_mut();
                let same_z = st.same_zones;
                let z = st.light_zone.min(1);
                if let Some(p) = st.draft.as_mut() {
                    let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                    for t in targets {
                        if let Some(l) = p.leds.get_mut(t) {
                            l.color = rgb;
                        }
                    }
                    let preview = p.leds[z].clone();
                    st.preview_led_throttled(z, preview, false);
                    st.mark_dirty();
                }
            });
            picker.set_rgb(led.color);
            col_grp.add(&picker.root);
            self.root.append(&col_grp);
        }

        // Luminosité & Vitesse (pour Respiration et Cycle)
        if matches!(led.effect, 3 | 10) {
            let tune_grp = adw::PreferencesGroup::new();
            tune_grp.set_title("Réglages");

            let br_row = adw::ActionRow::new();
            br_row.set_title("Luminosité");
            let br_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 5.0, 100.0, 1.0);
            let cur_int = if led.intensity == 0 { 100 } else { led.intensity };
            br_scale.set_value(cur_int.max(5) as f64);
            br_scale.set_size_request(155, -1);
            br_scale.set_draw_value(true);
            br_scale.set_valign(gtk4::Align::Center);
            {
                let s = state.clone();
                br_scale.connect_value_changed(move |sc| {
                    let v = sc.value().round().clamp(5.0, 100.0) as u8;
                    let mut st = s.borrow_mut();
                    let same_z = st.same_zones;
                    let z = st.light_zone.min(1);
                    if let Some(p) = st.draft.as_mut() {
                        let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                        for t in targets {
                            if let Some(l) = p.leds.get_mut(t) {
                                l.intensity = v;
                            }
                        }
                        let preview = p.leds[z].clone();
                        st.preview_led_throttled(z, preview, false);
                        st.mark_dirty();
                    }
                });
            }
            br_row.add_suffix(&br_scale);
            tune_grp.add(&br_row);

            let sp_row = adw::ActionRow::new();
            sp_row.set_title("Vitesse du cycle");
            sp_row.set_subtitle("Durée en secondes");
            let sp_scale =
                gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 1.0, 20.0, 0.5);
            sp_scale.set_value((led.period_ms as f64 / 1000.0).clamp(1.0, 20.0));
            sp_scale.set_size_request(155, -1);
            sp_scale.set_draw_value(true);
            sp_scale.set_valign(gtk4::Align::Center);
            {
                let s = state.clone();
                sp_scale.connect_value_changed(move |sc| {
                    let ms = (sc.value() * 1000.0).round().clamp(1000.0, 20000.0) as u16;
                    let mut st = s.borrow_mut();
                    let same_z = st.same_zones;
                    let z = st.light_zone.min(1);
                    if let Some(p) = st.draft.as_mut() {
                        let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                        for t in targets {
                            if let Some(l) = p.leds.get_mut(t) {
                                l.period_ms = ms;
                            }
                        }
                        let preview = p.leds[z].clone();
                        st.preview_led_throttled(z, preview, false);
                        st.mark_dirty();
                    }
                });
            }
            sp_row.add_suffix(&sp_scale);
            tune_grp.add(&sp_row);

            self.root.append(&tune_grp);
        }
    }

    fn build_live(
        &self,
        state: &SharedState,
        live_mode: &str,
        lighting: &serde_json::Value,
        on_change: &Rc<dyn Fn()>,
    ) {
        let grp = adw::PreferencesGroup::new();
        grp.set_title("Effets temps réel (service en arrière-plan)");
        grp.set_description(Some(
            "Pilotés en direct par g502-hubd sans réécrire la mémoire flash.",
        ));

        let grid = gtk4::Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(8);
        grid.set_column_homogeneous(true);

        for (i, &(code, title, desc)) in LIVE_MODES.iter().enumerate() {
            let btn = gtk4::Button::new();
            btn.add_css_class("mode-card");
            if live_mode == code {
                btn.add_css_class("mode-card-active");
            }
            let b = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
            let t = gtk4::Label::new(Some(title));
            t.set_xalign(0.0);
            t.add_css_class("heading");
            let d = gtk4::Label::new(Some(desc));
            d.set_xalign(0.0);
            d.set_wrap(true);
            d.add_css_class("caption");
            d.add_css_class("dim-label");
            b.append(&t);
            b.append(&d);
            btn.set_child(Some(&b));

            let s = state.clone();
            let cb = on_change.clone();
            btn.connect_clicked(move |_| {
                s.borrow_mut().set_lighting_mode(code);
                cb();
            });
            grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        grp.add(&grid);
        self.root.append(&grp);

        // Options contextuelles selon l'effet
        if matches!(live_mode, "color" | "breathing") {
            let rgb = [
                lighting["color"][0].as_u64().unwrap_or(0) as u8,
                lighting["color"][1].as_u64().unwrap_or(184) as u8,
                lighting["color"][2].as_u64().unwrap_or(252) as u8,
            ];
            let col_grp = adw::PreferencesGroup::new();
            col_grp.set_title("Couleur de l'effet");
            let s = state.clone();
            let picker = ColorPicker::new(rgb, move |c| {
                let mut st = s.borrow_mut();
                st.settings["lighting"]["color"] = json!(c);
                let l = st.settings["lighting"].clone();
                st.send("lighting", l);
            });
            col_grp.add(&picker.root);
            self.root.append(&col_grp);
        }

        if live_mode == "screen" {
            let scr_grp = adw::PreferencesGroup::new();
            scr_grp.set_title("Capture d'écran");
            let choose_row = adw::ActionRow::new();
            choose_row.set_title("Source vidéo Wayland / PipeWire");
            choose_row.set_subtitle("Sélectionner l'écran ou la fenêtre à échantillonner");
            let btn = gtk4::Button::with_label("Choisir…");
            btn.set_valign(gtk4::Align::Center);
            let s = state.clone();
            btn.connect_clicked(move |_| {
                s.borrow().send("choose_screen", json!({}));
            });
            choose_row.add_suffix(&btn);
            scr_grp.add(&choose_row);
            self.root.append(&scr_grp);
        }
    }
}
