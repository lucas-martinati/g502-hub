//! Onglet Éclairage Lightsync RGB (Mémoire interne & Effets dynamiques).
use crate::{
    colors::{hex_to_rgb, rgb_to_hex},
    i18n::{Lang, tr, tr_fmt},
    state::{SharedState, default_led},
    widgets::{ColorPicker, clear_box, color_dot, radio_group, scale_row},
};
use g502_hub::{effects, model::Led};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

const ONBOARD_EFFECTS: &[(u8, &str)] = &[
    (0, "light.eff_off"),
    (1, "light.eff_solid"),
    (10, "light.eff_breathing"),
    (3, "light.eff_cycle"),
];

const LIVE_EFFECTS: &[(&str, &str, &str)] = &[
    ("wave", "light.live_wave", "light.live_wave_desc"),
    ("dpi", "light.live_dpi", "light.live_dpi_desc"),
    ("screen", "light.live_screen", "light.live_screen_desc"),
    ("audio", "light.live_audio", "light.live_audio_desc"),
];

const SCREEN_AREAS: &[(&str, &str)] = &[
    ("screen", "light.area_screen"),
    ("center", "light.area_center"),
    ("top", "light.area_top"),
    ("bottom", "light.area_bottom"),
    ("left", "light.area_left"),
    ("right", "light.area_right"),
];

const AUDIO_STYLES: &[(&str, &str)] = &[
    ("pulse", "light.audio_pulse"),
    ("spectrum", "light.audio_spectrum"),
    ("rainbow", "light.audio_rainbow"),
];

fn set_live_option(state: &SharedState, kind: &str, key: &str, val: Value, force: bool) {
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
}

fn mutate_onboard_leds(state: &SharedState, update: impl Fn(&mut Led), force_preview: bool) {
    let mut st = state.borrow_mut();
    let (same_z, z) = (st.same_zones, st.light_zone.min(1));
    let previews: Vec<(usize, Led)> = if let Some(p) = st.draft.as_mut() {
        let targets: Vec<usize> = if same_z { vec![0, 1] } else { vec![z] };
        for &tz in &targets {
            if let Some(l) = p.leds.get_mut(tz) {
                update(l);
            }
        }
        targets
            .iter()
            .filter_map(|&tz| p.leds.get(tz).cloned().map(|l| (tz, l)))
            .collect()
    } else {
        vec![]
    };
    if !previews.is_empty() {
        for (tz, led) in previews {
            st.preview_led_throttled(tz, led, force_preview);
        }
        st.mark_dirty();
    }
}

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
        let (slot, lang, lmode, zone, same) =
            (st.slot, st.lang, st.light_mode, st.light_zone.min(1), st.same_zones);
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

        let mode_bar = {
            let (s, cb) = (state.clone(), on_change.clone());
            radio_group(
                &[tr(lang, "light.mode_onboard"), tr(lang, "light.mode_live")],
                lmode,
                true,
                move |idx| {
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
                },
            )
        };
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
        led: Led,
        on_change: &Rc<dyn Fn()>,
    ) {
        let zone_grp = adw::PreferencesGroup::new();
        zone_grp.set_title(tr(lang, "light.zones_title"));

        let sync_row = adw::SwitchRow::new();
        sync_row.set_title(tr(lang, "light.sync_zones"));
        sync_row.set_subtitle(tr(lang, "light.sync_zones_desc"));
        sync_row.set_active(same);
        {
            let (s, cb) = (state.clone(), on_change.clone());
            sync_row.connect_active_notify(move |sw| {
                let val = sw.is_active();
                let mut st = s.borrow_mut();
                if st.same_zones == val {
                    return;
                }
                st.same_zones = val;
                let z = st.light_zone.min(1);
                let src = st.draft.as_ref().and_then(|p| p.leds.get(z).cloned());
                if val && let Some(src_led) = src {
                    if let Some(p) = st.draft.as_mut()
                        && p.leds.len() >= 2
                    {
                        p.leds[0] = src_led.clone();
                        p.leds[1] = src_led.clone();
                    }
                    st.preview_led_throttled(0, src_led.clone(), true);
                    st.preview_led_throttled(1, src_led, true);
                    st.mark_dirty();
                }
                drop(st);
                cb();
            });
        }
        zone_grp.add(&sync_row);

        if !same {
            let (s, cb) = (state.clone(), on_change.clone());
            let zbox = radio_group(
                &[tr(lang, "mouse.zone_dpi"), tr(lang, "mouse.zone_logo")],
                zone,
                true,
                move |z| {
                    if s.borrow().light_zone != z {
                        s.borrow_mut().light_zone = z;
                        cb();
                    }
                },
            );
            zbox.set_margin_top(8);
            zone_grp.add(&zbox);
        }
        self.root.append(&zone_grp);

        let eff_grp = adw::PreferencesGroup::new();
        eff_grp.set_title(tr(lang, "light.onboard_effect"));
        let eff_labels: Vec<&str> = ONBOARD_EFFECTS.iter().map(|&(_, k)| tr(lang, k)).collect();
        let active_eff = ONBOARD_EFFECTS
            .iter()
            .position(|&(c, _)| c == led.effect)
            .unwrap_or(1);
        let ebox = {
            let (s, cb) = (state.clone(), on_change.clone());
            radio_group(&eff_labels, active_eff, true, move |i| {
                let code = ONBOARD_EFFECTS[i].0;
                {
                    let mut st = s.borrow_mut();
                    let z = st.light_zone.min(1);
                    if st.draft.as_ref().and_then(|p| p.leds.get(z)).map(|l| l.effect)
                        == Some(code)
                    {
                        return;
                    }
                    if st.settings["live"]["on"].as_bool().unwrap_or(false) {
                        st.set_live_lighting(false, None);
                    }
                }
                mutate_onboard_leds(
                    &s,
                    |l| {
                        l.effect = code;
                        if matches!(code, 1 | 10) && l.color == [0, 0, 0] {
                            l.color = [0, 184, 252];
                        }
                        if matches!(code, 3 | 10) && l.period_ms == 0 {
                            l.period_ms = 5000;
                        }
                        if matches!(code, 3 | 10) && l.intensity == 0 {
                            l.intensity = 100;
                        }
                    },
                    true,
                );
                cb();
            })
        };
        eff_grp.add(&ebox);
        self.root.append(&eff_grp);

        if matches!(led.effect, 1 | 10) {
            let col_grp = adw::PreferencesGroup::new();
            col_grp.set_title(tr(lang, "light.color"));
            let (s, cb) = (state.clone(), on_change.clone());
            let picker = ColorPicker::new(led.color, move |rgb| {
                mutate_onboard_leds(&s, |l| l.color = rgb, false);
                cb();
            });
            picker.set_rgb(led.color);
            col_grp.add(&picker.root);
            self.root.append(&col_grp);
        }

        if matches!(led.effect, 3 | 10) {
            let tune_grp = adw::PreferencesGroup::new();
            tune_grp.set_title(tr(lang, "light.anim_settings"));

            let cur_int = if led.intensity == 0 {
                100
            } else {
                led.intensity
            };
            {
                let s = state.clone();
                tune_grp.add(&scale_row(
                    tr(lang, "light.brightness"),
                    None,
                    cur_int.max(5) as f64,
                    (5.0, 100.0, 1.0),
                    true,
                    move |v| {
                        let b = v.round().clamp(5.0, 100.0) as u8;
                        mutate_onboard_leds(&s, |l| l.intensity = b, false);
                    },
                ));
            }
            {
                let s = state.clone();
                tune_grp.add(&scale_row(
                    tr(lang, "light.cycle_speed"),
                    Some(tr(lang, "light.duration_s")),
                    (led.period_ms as f64 / 1000.0).clamp(1.0, 20.0),
                    (1.0, 20.0, 0.5),
                    true,
                    move |v| {
                        let ms = (v * 1000.0).round().clamp(1000.0, 20000.0) as u16;
                        mutate_onboard_leds(&s, |l| l.period_ms = ms, false);
                    },
                ));
            }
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
        grp.set_title(tr(lang, "light.live_title"));
        grp.set_description(Some(tr(lang, "light.live_desc")));

        let grid = gtk4::Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(8);
        grid.set_column_homogeneous(true);

        for (i, &(code, title_key, desc_key)) in LIVE_EFFECTS.iter().enumerate() {
            let btn = gtk4::Button::new();
            btn.add_css_class("mode-card");
            if live_effect == code {
                btn.add_css_class("mode-card-active");
            }
            let b = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
            let title = gtk4::Label::new(Some(tr(lang, title_key)));
            title.set_xalign(0.0);
            title.add_css_class("heading");
            let d = gtk4::Label::new(Some(tr(lang, desc_key)));
            d.set_xalign(0.0);
            d.set_wrap(true);
            d.add_css_class("caption");
            d.add_css_class("dim-label");
            b.append(&title);
            b.append(&d);
            btn.set_child(Some(&b));

            let (s, cb) = (state.clone(), on_change.clone());
            btn.connect_clicked(move |_| {
                s.borrow_mut().set_live_lighting(true, Some(code));
                cb();
            });
            grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        grp.add(&grid);
        self.root.append(&grp);

        let opt_f64 = |kind: &str, key: &str, fb: f64| -> f64 {
            live_opts[kind][key]
                .as_f64()
                .or_else(|| defaults[kind][key].as_f64())
                .unwrap_or(fb)
        };
        let opt_bool = |kind: &str, key: &str, fb: bool| -> bool {
            live_opts[kind][key]
                .as_bool()
                .or_else(|| defaults[kind][key].as_bool())
                .unwrap_or(fb)
        };
        let opt_str = |kind: &str, key: &str, fb: &str| -> String {
            live_opts[kind][key]
                .as_str()
                .or_else(|| defaults[kind][key].as_str())
                .unwrap_or(fb)
                .to_string()
        };

        match live_effect {
            "wave" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(tr(lang, "light.wave_settings"));
                {
                    let s = state.clone();
                    g.add(&scale_row(
                        tr(lang, "light.cycle_duration"),
                        None,
                        opt_f64("wave", "period", 6.0),
                        (1.0, 20.0, 0.5),
                        true,
                        move |v| set_live_option(&s, "wave", "period", json!(v), false),
                    ));
                }
                {
                    let s = state.clone();
                    g.add(&scale_row(
                        tr(lang, "light.brightness"),
                        None,
                        opt_f64("wave", "brightness", 1.0),
                        (0.1, 1.0, 0.05),
                        false,
                        move |v| set_live_option(&s, "wave", "brightness", json!(v), false),
                    ));
                }
                let rev = adw::SwitchRow::new();
                rev.set_title(tr(lang, "light.reverse"));
                rev.set_active(opt_bool("wave", "reverse", false));
                {
                    let s = state.clone();
                    rev.connect_active_notify(move |sw| {
                        set_live_option(&s, "wave", "reverse", json!(sw.is_active()), true);
                    });
                }
                g.add(&rev);
                self.root.append(&g);
            }
            "dpi" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(tr(lang, "light.dpi_colors_title"));
                g.set_description(Some(tr(lang, "light.dpi_colors_desc")));
                let default_colors = ["#ff2a2a", "#ffd400", "#3ddc84", "#14b4ff", "#a040ff"];
                for i in 0..dpi_levels.len().clamp(1, 5) {
                    let dpi_val = dpi_levels.get(i).copied().unwrap_or(800);
                    let hex = live_opts["dpi"]["colors"][i]
                        .as_str()
                        .unwrap_or(default_colors[i]);
                    let rgb = hex_to_rgb(hex).unwrap_or([0, 184, 252]);

                    let row = adw::ActionRow::new();
                    row.set_title(&tr_fmt(
                        lang,
                        "light.dpi_stage_row",
                        &[("n", &(i + 1).to_string()), ("dpi", &dpi_val.to_string())],
                    ));
                    row.add_prefix(&color_dot(rgb, 14));

                    let mb = gtk4::MenuButton::new();
                    mb.set_label(&hex.to_uppercase());
                    mb.add_css_class("mono");
                    mb.set_valign(gtk4::Align::Center);

                    let pop = gtk4::Popover::new();
                    let (s, mb_c) = (state.clone(), mb.clone());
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
                g.set_title(tr(lang, "light.screen_title"));

                let choose_row = adw::ActionRow::new();
                choose_row.set_title(tr(lang, "light.screen_source"));
                choose_row.set_subtitle(tr(lang, "light.screen_source_desc"));
                let btn = gtk4::Button::with_label(tr(lang, "light.choose"));
                btn.add_css_class("suggested-action");
                btn.set_valign(gtk4::Align::Center);
                {
                    let s = state.clone();
                    btn.connect_clicked(move |_| s.borrow().send("choose_screen", json!({})));
                }
                choose_row.add_suffix(&btn);
                g.add(&choose_row);

                let vivid = adw::SwitchRow::new();
                vivid.set_title(tr(lang, "light.vivid"));
                vivid.set_subtitle(tr(lang, "light.vivid_desc"));
                vivid.set_active(opt_bool("screen", "vivid", true));
                {
                    let s = state.clone();
                    vivid.connect_active_notify(move |sw| {
                        set_live_option(&s, "screen", "vivid", json!(sw.is_active()), true);
                    });
                }
                g.add(&vivid);

                for &(key, label_key, def) in &[
                    ("dpi_area", "light.dpi_area", "screen"),
                    ("logo_area", "light.logo_area", "center"),
                ] {
                    let cur = opt_str("screen", key, def);
                    let row = adw::ActionRow::new();
                    row.set_title(tr(lang, label_key));
                    let labels: Vec<&str> = SCREEN_AREAS.iter().map(|&(_, k)| tr(lang, k)).collect();
                    let dd = gtk4::DropDown::from_strings(&labels);
                    dd.set_valign(gtk4::Align::Center);
                    let pos = SCREEN_AREAS
                        .iter()
                        .position(|&(k, _)| k == cur)
                        .unwrap_or(0) as u32;
                    dd.set_selected(pos);
                    let s = state.clone();
                    dd.connect_selected_notify(move |d| {
                        if let Some(&(k, _)) = SCREEN_AREAS.get(d.selected() as usize) {
                            set_live_option(&s, "screen", key, json!(k), true);
                        }
                    });
                    row.add_suffix(&dd);
                    g.add(&row);
                }

                {
                    let s = state.clone();
                    g.add(&scale_row(
                        tr(lang, "light.smoothing"),
                        None,
                        opt_f64("screen", "smoothing", 0.6),
                        (0.0, 0.95, 0.05),
                        false,
                        move |v| set_live_option(&s, "screen", "smoothing", json!(v), false),
                    ));
                }
                self.root.append(&g);
            }
            "audio" => {
                let g = adw::PreferencesGroup::new();
                g.set_title(tr(lang, "light.audio_title"));

                let style_cur = opt_str("audio", "style", "pulse");
                let labels: Vec<&str> = AUDIO_STYLES.iter().map(|&(_, k)| tr(lang, k)).collect();
                let active_st = AUDIO_STYLES
                    .iter()
                    .position(|&(k, _)| k == style_cur)
                    .unwrap_or(0);
                {
                    let (s, cb) = (state.clone(), on_change.clone());
                    g.add(&radio_group(&labels, active_st, true, move |i| {
                        set_live_option(&s, "audio", "style", json!(AUDIO_STYLES[i].0), true);
                        cb();
                    }));
                }
                {
                    let s = state.clone();
                    g.add(&scale_row(
                        tr(lang, "light.sensitivity"),
                        None,
                        opt_f64("audio", "sensitivity", 1.0),
                        (0.3, 2.5, 0.1),
                        true,
                        move |v| set_live_option(&s, "audio", "sensitivity", json!(v), false),
                    ));
                }
                self.root.append(&g);

                if style_cur == "pulse" {
                    let rgb = hex_to_rgb(&opt_str("audio", "color", "#14b4ff"))
                        .unwrap_or([0, 184, 252]);
                    let col_grp = adw::PreferencesGroup::new();
                    col_grp.set_title(tr(lang, "light.pulse_color"));
                    let s = state.clone();
                    let picker = ColorPicker::new(rgb, move |c| {
                        set_live_option(&s, "audio", "color", json!(rgb_to_hex(c)), false);
                    });
                    col_grp.add(&picker.root);
                    self.root.append(&col_grp);
                }
            }
            _ => {}
        }
    }
}
