//! Onglet Éclairage Lightsync RGB (Mémoire interne & Effets dynamiques, 100% bilingue FR / EN).
use crate::{
    state::{Lang, SharedState, default_led, hex_to_rgb, rgb_to_hex, t},
    widgets::{ColorPicker, clear_box, color_dot},
};
use g502_hub::effects;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const LIVE_EFFECTS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "wave",
        "Vague RVB",
        "Color Wave",
        "Dégradé arc-en-ciel fluide entre les deux zones",
        "Smooth rainbow gradient across both zones",
    ),
    (
        "dpi",
        "Couleurs DPI",
        "DPI Colors",
        "Couleur dédiée pour chaque palier de sensibilité",
        "Dedicated color per sensitivity stage",
    ),
    (
        "screen",
        "Écran",
        "Screen Sampler",
        "Échantillonnage en direct des couleurs de l'écran",
        "Samples live colors from your display",
    ),
    (
        "audio",
        "Audio",
        "Audio Visualizer",
        "Réagit en direct au son et aux basses du système",
        "Reacts live to system audio and bass",
    ),
];

const SCREEN_AREAS: &[(&str, &str, &str)] = &[
    ("screen", "Tout l'écran", "Whole screen"),
    ("center", "Centre", "Center"),
    ("top", "Haut", "Top"),
    ("bottom", "Bas", "Bottom"),
    ("left", "Gauche", "Left"),
    ("right", "Droite", "Right"),
];

const AUDIO_STYLES: &[(&str, &str, &str)] = &[
    ("pulse", "Pulsation", "Pulse"),
    ("spectrum", "Spectre", "Spectrum"),
    ("rainbow", "Arc-en-ciel", "Rainbow"),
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
        let slot = st.slot;
        let lang = st.lang;
        let lmode = st.light_mode;
        let zone = st.light_zone.min(1);
        let same = st.same_zones;
        let led = p
            .leds
            .get(zone)
            .cloned()
            .unwrap_or_else(|| default_led([0, 184, 252]));
        let live_on = st.settings["live"]["on"].as_bool().unwrap_or(false);
        let live_effect = st.settings["live"]["effect"]
            .as_str()
            .unwrap_or("wave")
            .to_string();
        let live_opts = st.settings["live"]["options"].clone();
        let dpi_levels: Vec<u16> = p
            .dpi
            .iter()
            .copied()
            .filter(|&d| d > 0 && d < 65535)
            .collect();
        let audio_style = live_opts["audio"]["style"]
            .as_str()
            .unwrap_or("pulse")
            .to_string();

        let sig = format!(
            "{slot}|{:?}|{lmode}|{zone}|{same}|{}|{live_on}|{live_effect}|{audio_style}|{:?}",
            lang, led.effect, dpi_levels
        );
        drop(st);

        if *self.last_sig.borrow() == sig {
            return;
        }
        *self.last_sig.borrow_mut() = sig;
        clear_box(&self.root);

        let mode_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        mode_bar.add_css_class("linked");
        mode_bar.set_homogeneous(true);
        let mut first_mode_btn: Option<gtk4::ToggleButton> = None;
        for (idx, title) in [
            (0usize, t(lang, "Mémoire interne", "Onboard Memory")),
            (1, t(lang, "Effets dynamiques", "Live Effects")),
        ] {
            let b = gtk4::ToggleButton::with_label(title);
            if let Some(ref g) = first_mode_btn {
                b.set_group(Some(g));
            } else {
                first_mode_btn = Some(b.clone());
            }
            b.set_active(lmode == idx);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_toggled(move |tb| {
                if tb.is_active() {
                    let mut st = s.borrow_mut();
                    if st.light_mode != idx {
                        st.light_mode = idx;
                        if idx == 0 {
                            st.set_live_lighting(false, None);
                        } else {
                            let eff = st.settings["live"]["effect"]
                                .as_str()
                                .unwrap_or("wave")
                                .to_string();
                            st.set_live_lighting(true, Some(&eff));
                        }
                        drop(st);
                        cb();
                    }
                }
            });
            mode_bar.append(&b);
        }
        self.root.append(&mode_bar);

        if lmode == 0 {
            self.build_onboard(state, lang, zone, same, led, on_change);
        } else {
            self.build_live(state, lang, &live_effect, &live_opts, &dpi_levels, on_change);
        }
    }

    fn build_onboard(
        &self,
        state: &SharedState,
        lang: Lang,
        zone: usize,
        same: bool,
        led: g502_hub::model::Led,
        on_change: &Rc<dyn Fn()>,
    ) {
        let zone_grp = adw::PreferencesGroup::new();
        zone_grp.set_title(t(lang, "Zones lumineuses", "Lighting Zones"));

        let sync_row = adw::SwitchRow::new();
        sync_row.set_title(t(
            lang,
            "Synchroniser les deux zones",
            "Sync both zones",
        ));
        sync_row.set_subtitle(t(
            lang,
            "Appliquer le même effet aux voyants DPI et au logo G",
            "Apply the same effect to both DPI lights and G logo",
        ));
        sync_row.set_active(same);
        {
            let s = state.clone();
            let cb = on_change.clone();
            sync_row.connect_active_notify(move |sw| {
                let val = sw.is_active();
                let mut st = s.borrow_mut();
                if st.same_zones == val {
                    return;
                }
                st.same_zones = val;
                let z = st.light_zone.min(1);
                if val
                    && let Some(p) = st.draft.as_mut()
                    && p.leds.len() >= 2
                {
                    let src = p.leds[z].clone();
                    p.leds[0] = src.clone();
                    p.leds[1] = src.clone();
                    st.preview_led_throttled(0, src.clone(), true);
                    st.preview_led_throttled(1, src, true);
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
            let mut first_z: Option<gtk4::ToggleButton> = None;
            for (z, name) in [
                (0usize, t(lang, "Voyants DPI", "DPI Lights")),
                (1, t(lang, "Logo G", "G Logo")),
            ] {
                let b = gtk4::ToggleButton::with_label(name);
                if let Some(ref g) = first_z {
                    b.set_group(Some(g));
                } else {
                    first_z = Some(b.clone());
                }
                b.set_active(zone == z);
                let s = state.clone();
                let cb = on_change.clone();
                b.connect_toggled(move |tb| {
                    if tb.is_active() && s.borrow().light_zone != z {
                        s.borrow_mut().light_zone = z;
                        cb();
                    }
                });
                zbox.append(&b);
            }
            zone_grp.add(&zbox);
        }
        self.root.append(&zone_grp);

        let eff_grp = adw::PreferencesGroup::new();
        eff_grp.set_title(t(
            lang,
            "Effet enregistré dans la souris",
            "Onboard Effect",
        ));
        let ebox = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        ebox.add_css_class("linked");
        ebox.set_homogeneous(true);
        let mut first_eff: Option<gtk4::ToggleButton> = None;
        for &(code, l_fr, l_en) in &[
            (0u8, "Éteint", "Off"),
            (1, "Fixe", "Solid"),
            (10, "Respiration", "Breathing"),
            (3, "Cycle", "Cycle"),
        ] {
            let b = gtk4::ToggleButton::with_label(t(lang, l_fr, l_en));
            if let Some(ref g) = first_eff {
                b.set_group(Some(g));
            } else {
                first_eff = Some(b.clone());
            }
            b.set_active(led.effect == code);
            let s = state.clone();
            let cb = on_change.clone();
            b.connect_toggled(move |tb| {
                if !tb.is_active() {
                    return;
                }
                let mut st = s.borrow_mut();
                let same_z = st.same_zones;
                let z = st.light_zone.min(1);
                let cur_eff = st
                    .draft
                    .as_ref()
                    .and_then(|p| p.leds.get(z))
                    .map(|l| l.effect);
                if cur_eff == Some(code) {
                    return;
                }
                if st.settings["live"]["on"].as_bool().unwrap_or(false) {
                    st.set_live_lighting(false, None);
                }
                let previews: Vec<(usize, g502_hub::model::Led)> =
                    if let Some(p) = st.draft.as_mut() {
                        let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                        for &t_z in &targets {
                            if let Some(l) = p.leds.get_mut(t_z) {
                                l.effect = code;
                                if matches!(code, 1 | 10) && l.color == [0, 0, 0] {
                                    l.color = [0, 184, 252];
                                }
                                if matches!(code, 3 | 10) && l.period_ms == 0 {
                                    l.period_ms = 5000;
                                }
                                if l.intensity == 0 && matches!(code, 3 | 10) {
                                    l.intensity = 100;
                                }
                            }
                        }
                        targets
                            .iter()
                            .filter_map(|&t_z| p.leds.get(t_z).cloned().map(|l| (t_z, l)))
                            .collect()
                    } else {
                        vec![]
                    };
                if !previews.is_empty() {
                    for (t_z, preview) in previews {
                        st.preview_led_throttled(t_z, preview, true);
                    }
                    st.mark_dirty();
                }
                drop(st);
                cb();
            });
            ebox.append(&b);
        }
        eff_grp.add(&ebox);
        self.root.append(&eff_grp);

        if matches!(led.effect, 1 | 10) {
            let col_grp = adw::PreferencesGroup::new();
            col_grp.set_title(t(lang, "Couleur", "Color"));
            let s = state.clone();
            let cb = on_change.clone();
            let picker = ColorPicker::new(led.color, move |rgb| {
                let mut st = s.borrow_mut();
                let same_z = st.same_zones;
                let z = st.light_zone.min(1);
                if let Some(p) = st.draft.as_mut() {
                    let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
                    for &t_z in &targets {
                        if let Some(l) = p.leds.get_mut(t_z) {
                            l.color = rgb;
                        }
                    }
                    let preview = p.leds[z].clone();
                    st.preview_led_throttled(z, preview, false);
                    st.mark_dirty();
                }
                drop(st);
                cb();
            });
            picker.set_rgb(led.color);
            col_grp.add(&picker.root);
            self.root.append(&col_grp);
        }

        if matches!(led.effect, 3 | 10) {
            let tune_grp = adw::PreferencesGroup::new();
            tune_grp.set_title(t(lang, "Réglages de l'animation", "Animation Settings"));

            let br_row = adw::ActionRow::new();
            br_row.set_title(t(lang, "Luminosité", "Brightness"));
            let br_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 5.0, 100.0, 1.0);
            let cur_int = if led.intensity == 0 {
                100
            } else {
                led.intensity
            };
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
                        for t_z in targets {
                            if let Some(l) = p.leds.get_mut(t_z) {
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
            sp_row.set_title(t(lang, "Vitesse du cycle", "Cycle Speed"));
            sp_row.set_subtitle(t(lang, "Durée en secondes", "Duration in seconds"));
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
                        for t_z in targets {
                            if let Some(l) = p.leds.get_mut(t_z) {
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
        lang: Lang,
        live_effect: &str,
        live_opts: &Value,
        dpi_levels: &[u16],
        on_change: &Rc<dyn Fn()>,
    ) {
        let defaults = effects::defaults();

        let grp = adw::PreferencesGroup::new();
        grp.set_title(t(
            lang,
            "Effets temps réel (service g502-hubd)",
            "Real-Time Effects (g502-hubd service)",
        ));
        grp.set_description(Some(t(
            lang,
            "Pilotés en direct sans écrire dans la mémoire flash. Pour les couleurs liées aux jeux/apps, utilisez l'onglet Jeux & Apps.",
            "Driven live without writing to flash memory. For per-game/app lighting, use the Games & Apps tab.",
        )));

        let grid = gtk4::Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(8);
        grid.set_column_homogeneous(true);

        for (i, &(code, t_fr, t_en, d_fr, d_en)) in LIVE_EFFECTS.iter().enumerate() {
            let btn = gtk4::Button::new();
            btn.add_css_class("mode-card");
            if live_effect == code {
                btn.add_css_class("mode-card-active");
            }
            let b = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
            let title = gtk4::Label::new(Some(t(lang, t_fr, t_en)));
            title.set_xalign(0.0);
            title.add_css_class("heading");
            let d = gtk4::Label::new(Some(t(lang, d_fr, d_en)));
            d.set_xalign(0.0);
            d.set_wrap(true);
            d.add_css_class("caption");
            d.add_css_class("dim-label");
            b.append(&title);
            b.append(&d);
            btn.set_child(Some(&b));

            let s = state.clone();
            let cb = on_change.clone();
            btn.connect_clicked(move |_| {
                s.borrow_mut().set_live_lighting(true, Some(code));
                cb();
            });
            grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        grp.add(&grid);
        self.root.append(&grp);

        let opt_f64 = |kind: &str, key: &str, fallback: f64| -> f64 {
            live_opts[kind][key]
                .as_f64()
                .or_else(|| defaults[kind][key].as_f64())
                .unwrap_or(fallback)
        };
        let opt_bool = |kind: &str, key: &str, fallback: bool| -> bool {
            live_opts[kind][key]
                .as_bool()
                .or_else(|| defaults[kind][key].as_bool())
                .unwrap_or(fallback)
        };
        let opt_str = |kind: &str, key: &str, fallback: &str| -> String {
            live_opts[kind][key]
                .as_str()
                .or_else(|| defaults[kind][key].as_str())
                .unwrap_or(fallback)
                .to_string()
        };

        let set_live_opt = |state: &SharedState, kind: &str, key: &str, val: Value, force: bool| {
            let mut st = state.borrow_mut();
            if !st.settings["live"].is_object() {
                st.settings["live"] = json!({"on": true, "effect": kind, "options": {}});
            }
            if !st.settings["live"]["options"].is_object() {
                st.settings["live"]["options"] = json!({});
            }
            if !st.settings["live"]["options"][kind].is_object() {
                st.settings["live"]["options"][kind] = json!({});
            }
            st.settings["live"]["options"][kind][key] = val;
            st.send_settings_throttled(force);
        };

        match live_effect {
            "wave" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(t(lang, "Réglages Vague RVB", "Color Wave Settings"));

                let period = opt_f64("wave", "period", 6.0);
                let p_row = adw::ActionRow::new();
                p_row.set_title(t(lang, "Durée du cycle (s)", "Cycle duration (s)"));
                let p_sc = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 1.0, 20.0, 0.5);
                p_sc.set_value(period);
                p_sc.set_size_request(150, -1);
                p_sc.set_draw_value(true);
                p_sc.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    p_sc.connect_value_changed(move |sc| {
                        set_live_opt(&s, "wave", "period", json!(sc.value()), false);
                    });
                }
                p_row.add_suffix(&p_sc);
                g.add(&p_row);

                let br = opt_f64("wave", "brightness", 1.0);
                let b_row = adw::ActionRow::new();
                b_row.set_title(t(lang, "Luminosité", "Brightness"));
                let b_sc = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.1, 1.0, 0.05);
                b_sc.set_value(br);
                b_sc.set_size_request(150, -1);
                b_sc.set_draw_value(false);
                b_sc.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    b_sc.connect_value_changed(move |sc| {
                        set_live_opt(&s, "wave", "brightness", json!(sc.value()), false);
                    });
                }
                b_row.add_suffix(&b_sc);
                g.add(&b_row);

                let rev = adw::SwitchRow::new();
                rev.set_title(t(lang, "Inverser le sens", "Reverse direction"));
                rev.set_active(opt_bool("wave", "reverse", false));
                {
                    let s = state.clone();
                    rev.connect_active_notify(move |sw| {
                        set_live_opt(&s, "wave", "reverse", json!(sw.is_active()), true);
                    });
                }
                g.add(&rev);
                self.root.append(&g);
            }
            "dpi" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(t(lang, "Couleur par palier DPI", "Color per DPI Stage"));
                g.set_description(Some(t(
                    lang,
                    "Cliquez un palier pour choisir sa couleur associée.",
                    "Click a stage to customize its color.",
                )));
                let default_colors = ["#ff2a2a", "#ffd400", "#3ddc84", "#14b4ff", "#a040ff"];
                let count = dpi_levels.len().clamp(1, 5);
                for i in 0..count {
                    let dpi_val = dpi_levels.get(i).copied().unwrap_or(800);
                    let hex = live_opts["dpi"]["colors"][i]
                        .as_str()
                        .unwrap_or(default_colors[i]);
                    let rgb = hex_to_rgb(hex).unwrap_or([0, 184, 252]);

                    let row = adw::ActionRow::new();
                    row.set_title(&format!(
                        "{} {} · {dpi_val} DPI",
                        t(lang, "Palier", "Stage"),
                        i + 1
                    ));
                    row.add_prefix(&color_dot(rgb, 14));

                    let mb = gtk4::MenuButton::new();
                    mb.set_label(&hex.to_uppercase());
                    mb.add_css_class("mono");
                    mb.set_valign(gtk4::Align::Center);

                    let pop = gtk4::Popover::new();
                    let s = state.clone();
                    let mb_c = mb.clone();
                    let picker = ColorPicker::new(rgb, move |c| {
                        let hx = rgb_to_hex(c);
                        mb_c.set_label(&hx.to_uppercase());
                        let mut st = s.borrow_mut();
                        if !st.settings["live"]["options"]["dpi"]["colors"].is_array() {
                            st.settings["live"]["options"]["dpi"]["colors"] =
                                json!(default_colors);
                        }
                        if let Some(arr) =
                            st.settings["live"]["options"]["dpi"]["colors"].as_array_mut()
                            && i < arr.len()
                        {
                            arr[i] = json!(hx);
                            st.send_settings_throttled(false);
                        }
                    });
                    picker.root.set_margin_top(10);
                    picker.root.set_margin_bottom(10);
                    picker.root.set_margin_start(10);
                    picker.root.set_margin_end(10);
                    picker.root.set_size_request(260, -1);
                    pop.set_child(Some(&picker.root));
                    mb.set_popover(Some(&pop));

                    row.add_suffix(&mb);
                    g.add(&row);
                }
                self.root.append(&g);
            }
            "screen" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(t(lang, "Échantillonnage d'écran", "Screen Sampler"));

                let choose_row = adw::ActionRow::new();
                choose_row.set_title(t(
                    lang,
                    "Source écran Wayland / PipeWire",
                    "Wayland / PipeWire Screen Source",
                ));
                choose_row.set_subtitle(t(
                    lang,
                    "Choisir le moniteur ou la fenêtre à analyser",
                    "Select which monitor or window to sample",
                ));
                let btn = gtk4::Button::with_label(t(lang, "Choisir…", "Choose…"));
                btn.add_css_class("suggested-action");
                btn.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    btn.connect_clicked(move |_| {
                        s.borrow().send("choose_screen", json!({}));
                    });
                }
                choose_row.add_suffix(&btn);
                g.add(&choose_row);

                let vivid = adw::SwitchRow::new();
                vivid.set_title(t(lang, "Couleurs vives", "Vivid colors"));
                vivid.set_subtitle(t(
                    lang,
                    "Met en valeur les teintes saturées de l'écran",
                    "Emphasizes saturated highlights on screen",
                ));
                vivid.set_active(opt_bool("screen", "vivid", true));
                {
                    let s = state.clone();
                    vivid.connect_active_notify(move |sw| {
                        set_live_opt(&s, "screen", "vivid", json!(sw.is_active()), true);
                    });
                }
                g.add(&vivid);

                for &(key, l_fr, l_en, def) in &[
                    ("dpi_area", "Zone Voyants DPI", "DPI Lights Area", "screen"),
                    ("logo_area", "Zone Logo G", "G Logo Area", "center"),
                ] {
                    let cur = opt_str("screen", key, def);
                    let row = adw::ActionRow::new();
                    row.set_title(t(lang, l_fr, l_en));
                    let labels: Vec<&str> = SCREEN_AREAS
                        .iter()
                        .map(|&(_, fr, en)| t(lang, fr, en))
                        .collect();
                    let dd = gtk4::DropDown::from_strings(&labels);
                    dd.set_valign(gtk4::Align::Center);
                    let pos = SCREEN_AREAS
                        .iter()
                        .position(|&(k, _, _)| k == cur)
                        .unwrap_or(0) as u32;
                    dd.set_selected(pos);
                    let s = state.clone();
                    dd.connect_selected_notify(move |d| {
                        if let Some(&(k, _, _)) = SCREEN_AREAS.get(d.selected() as usize) {
                            set_live_opt(&s, "screen", key, json!(k), true);
                        }
                    });
                    row.add_suffix(&dd);
                    g.add(&row);
                }

                let sm = opt_f64("screen", "smoothing", 0.6);
                let sm_row = adw::ActionRow::new();
                sm_row.set_title(t(lang, "Lissage des transitions", "Transition smoothing"));
                let sm_sc = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 0.95, 0.05);
                sm_sc.set_value(sm);
                sm_sc.set_size_request(145, -1);
                sm_sc.set_draw_value(false);
                sm_sc.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    sm_sc.connect_value_changed(move |sc| {
                        set_live_opt(&s, "screen", "smoothing", json!(sc.value()), false);
                    });
                }
                sm_row.add_suffix(&sm_sc);
                g.add(&sm_row);

                self.root.append(&g);
            }
            "audio" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(t(lang, "Visualiseur audio", "Audio Visualizer"));

                let style_cur = opt_str("audio", "style", "pulse");
                let sbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                sbox.add_css_class("linked");
                sbox.set_homogeneous(true);
                let mut first_st: Option<gtk4::ToggleButton> = None;
                for &(code, l_fr, l_en) in AUDIO_STYLES {
                    let b = gtk4::ToggleButton::with_label(t(lang, l_fr, l_en));
                    if let Some(ref gr) = first_st {
                        b.set_group(Some(gr));
                    } else {
                        first_st = Some(b.clone());
                    }
                    b.set_active(style_cur == code);
                    let s = state.clone();
                    let cb = on_change.clone();
                    b.connect_toggled(move |tb| {
                        if tb.is_active() {
                            set_live_opt(&s, "audio", "style", json!(code), true);
                            cb();
                        }
                    });
                    sbox.append(&b);
                }
                g.add(&sbox);

                let sens = opt_f64("audio", "sensitivity", 1.0);
                let se_row = adw::ActionRow::new();
                se_row.set_title(t(lang, "Sensibilité", "Sensitivity"));
                let se_sc = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.3, 2.5, 0.1);
                se_sc.set_value(sens);
                se_sc.set_size_request(150, -1);
                se_sc.set_draw_value(true);
                se_sc.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    se_sc.connect_value_changed(move |sc| {
                        set_live_opt(&s, "audio", "sensitivity", json!(sc.value()), false);
                    });
                }
                se_row.add_suffix(&se_sc);
                g.add(&se_row);

                self.root.append(&g);

                if style_cur == "pulse" {
                    let hex = opt_str("audio", "color", "#14b4ff");
                    let rgb = hex_to_rgb(&hex).unwrap_or([0, 184, 252]);
                    let col_grp = adw::PreferencesGroup::new();
                    col_grp.set_title(t(lang, "Couleur de pulsation", "Pulse Color"));
                    let s = state.clone();
                    let picker = ColorPicker::new(rgb, move |c| {
                        set_live_opt(&s, "audio", "color", json!(rgb_to_hex(c)), false);
                    });
                    col_grp.add(&picker.root);
                    self.root.append(&col_grp);
                }
            }
            _ => {}
        }
    }
}
