//! Widgets GTK4 + libadwaita + PangoCairo réutilisables (piste DPI, roue chromatique, aides).
use crate::state::{Lang, SharedState, hex_to_rgb, hsv_to_rgb, rgb_to_hex, rgb_to_hsv, t};
use g502_hub::parity;
use gtk4::{cairo, pango, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::{
    cell::Cell,
    f64::consts::TAU,
    rc::Rc,
};

pub fn clear_box(b: &gtk4::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

pub fn keycap_label(text: &str) -> gtk4::Label {
    let l = gtk4::Label::new(Some(text));
    l.add_css_class("keycap");
    l.set_valign(gtk4::Align::Center);
    l
}

pub fn color_dot(rgb: [u8; 3], size: i32) -> gtk4::DrawingArea {
    let da = gtk4::DrawingArea::new();
    da.set_content_width(size);
    da.set_content_height(size);
    da.set_valign(gtk4::Align::Center);
    da.set_draw_func(move |_, cr, w, h| {
        let r = (w.min(h) as f64) / 2.0 - 0.5;
        cr.arc(w as f64 / 2.0, h as f64 / 2.0, r.max(1.0), 0.0, TAU);
        cr.set_source_rgb(
            rgb[0] as f64 / 255.0,
            rgb[1] as f64 / 255.0,
            rgb[2] as f64 / 255.0,
        );
        let _ = cr.fill();
    });
    da
}

/// Texte net PangoCairo (crénage et antialiasing natifs, jamais l'API toy de Cairo).
#[allow(clippy::too_many_arguments)]
pub fn draw_pango(
    cr: &cairo::Context,
    text: &str,
    x: f64,
    y: f64,
    font: &str,
    rgba: (f64, f64, f64, f64),
    align: f64, // 0.0 = gauche, 0.5 = centré, 1.0 = droite
    valign: f64, // 0.0 = haut, 0.5 = centré verticalement, 1.0 = bas
) -> (f64, f64) {
    let layout = pangocairo::functions::create_layout(cr);
    let desc = pango::FontDescription::from_string(font);
    layout.set_font_description(Some(&desc));
    layout.set_text(text);
    let (pw, ph) = layout.pixel_size();
    let (w, h) = (pw as f64, ph as f64);
    let dx = x - w * align;
    let dy = y - h * valign;
    cr.save().ok();
    cr.move_to(dx, dy);
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    pangocairo::functions::show_layout(cr, &layout);
    cr.restore().ok();
    (w, h)
}

/// Texte net PangoCairo avec troncature propre (`max_width_px`) pour ne jamais déborder d'une pastille.
#[allow(clippy::too_many_arguments)]
pub fn draw_pango_clamped(
    cr: &cairo::Context,
    text: &str,
    x: f64,
    y: f64,
    max_width_px: f64,
    font: &str,
    rgba: (f64, f64, f64, f64),
    valign: f64,
) {
    let layout = pangocairo::functions::create_layout(cr);
    let desc = pango::FontDescription::from_string(font);
    layout.set_font_description(Some(&desc));
    layout.set_text(text);
    layout.set_width((max_width_px.max(10.0) * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    let (_, ph) = layout.pixel_size();
    let dy = y - (ph as f64) * valign;
    cr.save().ok();
    cr.move_to(x, dy);
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    pangocairo::functions::show_layout(cr, &layout);
    cr.restore().ok();
}

pub fn rounded_rect_path(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -TAU / 4.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, TAU / 4.0);
    cr.arc(x + r, y + h - r, r, TAU / 4.0, TAU / 2.0);
    cr.arc(x + r, y + r, r, TAU / 2.0, 3.0 * TAU / 4.0);
    cr.close_path();
}

/// Dialogue de confirmation natif libadwaita (non bloquant).
pub fn confirm_alert(
    parent: &impl IsA<gtk4::Widget>,
    lang: Lang,
    heading: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
    on_confirm: impl Fn() + 'static,
) {
    let dlg = adw::AlertDialog::new(Some(heading), Some(body));
    dlg.add_response("cancel", t(lang, "Annuler", "Cancel"));
    dlg.add_response("confirm", confirm_label);
    dlg.set_default_response(Some("cancel"));
    dlg.set_close_response("cancel");
    if destructive {
        dlg.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
    } else {
        dlg.set_response_appearance("confirm", adw::ResponseAppearance::Suggested);
    }
    dlg.connect_response(Some("confirm"), move |_, _| {
        on_confirm();
    });
    dlg.present(Some(parent));
}

pub const COLOR_PRESETS: &[(&str, [u8; 3])] = &[
    ("Cyan G HUB", [0, 184, 252]),
    ("Bleu électrique", [42, 114, 255]),
    ("Violet G-Shift", [155, 107, 255]),
    ("Magenta", [236, 72, 153]),
    ("Rouge", [239, 68, 68]),
    ("Orange", [249, 115, 22]),
    ("Ambre", [245, 197, 66]),
    ("Émeraude", [16, 185, 129]),
    ("Menthe", [45, 212, 191]),
    ("Blanc pur", [255, 255, 255]),
];

/// Sélecteur chromatique fluide (carré Saturation/Luminosité + barre Teinte + presets + Hex).
pub struct ColorPicker {
    pub root: gtk4::Box,
    hsv: Rc<Cell<(f64, f64, f64)>>,
    sv_area: gtk4::DrawingArea,
    hue_area: gtk4::DrawingArea,
    hex_entry: gtk4::Entry,
    swatch_da: gtk4::DrawingArea,
    syncing: Rc<Cell<bool>>,
}

impl ColorPicker {
    pub fn new(initial: [u8; 3], on_change: impl Fn([u8; 3]) + 'static) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        let hsv = Rc::new(Cell::new(rgb_to_hsv(initial)));
        let syncing = Rc::new(Cell::new(false));
        let on_change = Rc::new(on_change);

        // Carré Saturation × Valeur
        let sv_area = gtk4::DrawingArea::new();
        sv_area.set_content_height(132);
        sv_area.set_hexpand(true);
        {
            let hsv_c = hsv.clone();
            sv_area.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let (hue, sat, val) = hsv_c.get();
                let pure = hsv_to_rgb(hue, 1.0, 1.0);
                rounded_rect_path(cr, 0.5, 0.5, w - 1.0, h - 1.0, 10.0);
                cr.clip();

                let grad_s = cairo::LinearGradient::new(0.0, 0.0, w, 0.0);
                grad_s.add_color_stop_rgb(0.0, 1.0, 1.0, 1.0);
                grad_s.add_color_stop_rgb(
                    1.0,
                    pure[0] as f64 / 255.0,
                    pure[1] as f64 / 255.0,
                    pure[2] as f64 / 255.0,
                );
                let _ = cr.set_source(&grad_s);
                let _ = cr.paint();

                let grad_v = cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
                grad_v.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
                grad_v.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 1.0);
                let _ = cr.set_source(&grad_v);
                let _ = cr.paint();

                // Curseur
                let cx = (sat * w).clamp(7.0, w - 7.0);
                let cy = ((1.0 - val) * h).clamp(7.0, h - 7.0);
                cr.arc(cx, cy, 7.0, 0.0, TAU);
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.65);
                cr.set_line_width(3.0);
                let _ = cr.stroke_preserve();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.set_line_width(1.8);
                let _ = cr.stroke();
            });
        }

        // Barre Teinte (Hue)
        let hue_area = gtk4::DrawingArea::new();
        hue_area.set_content_height(16);
        hue_area.set_hexpand(true);
        {
            let hsv_c = hsv.clone();
            hue_area.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let (hue, _, _) = hsv_c.get();
                rounded_rect_path(cr, 0.0, 0.0, w, h, 8.0);
                cr.clip();
                let grad = cairo::LinearGradient::new(0.0, 0.0, w, 0.0);
                for (i, stop) in [
                    (0.0, (1.0, 0.0, 0.0)),
                    (1.0 / 6.0, (1.0, 1.0, 0.0)),
                    (2.0 / 6.0, (0.0, 1.0, 0.0)),
                    (3.0 / 6.0, (0.0, 1.0, 1.0)),
                    (4.0 / 6.0, (0.0, 0.0, 1.0)),
                    (5.0 / 6.0, (1.0, 0.0, 1.0)),
                    (1.0, (1.0, 0.0, 0.0)),
                ]
                .into_iter()
                .enumerate()
                {
                    let _ = i;
                    grad.add_color_stop_rgb(stop.0, stop.1.0, stop.1.1, stop.1.2);
                }
                let _ = cr.set_source(&grad);
                let _ = cr.paint();

                let cx = ((hue / 360.0) * w).clamp(7.0, w - 7.0);
                cr.arc(cx, h / 2.0, 6.5, 0.0, TAU);
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.65);
                cr.set_line_width(2.6);
                let _ = cr.stroke_preserve();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.set_line_width(1.6);
                let _ = cr.stroke();
            });
        }

        // Ligne Aperçu + Hex
        let hex_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let swatch_da = gtk4::DrawingArea::new();
        swatch_da.set_content_width(32);
        swatch_da.set_content_height(32);
        {
            let hsv_c = hsv.clone();
            swatch_da.set_draw_func(move |_, cr, w, h| {
                let (hu, s, v) = hsv_c.get();
                let rgb = hsv_to_rgb(hu, s, v);
                rounded_rect_path(cr, 1.0, 1.0, w as f64 - 2.0, h as f64 - 2.0, 8.0);
                cr.set_source_rgb(
                    rgb[0] as f64 / 255.0,
                    rgb[1] as f64 / 255.0,
                    rgb[2] as f64 / 255.0,
                );
                let _ = cr.fill_preserve();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
            });
        }

        let hex_entry = gtk4::Entry::new();
        hex_entry.add_css_class("mono");
        hex_entry.set_hexpand(true);
        hex_entry.set_text(&rgb_to_hex(initial).to_uppercase());
        hex_entry.set_placeholder_text(Some("#00B8FC"));

        hex_row.append(&swatch_da);
        hex_row.append(&hex_entry);

        let emit = {
            let hsv = hsv.clone();
            let sv = sv_area.clone();
            let hue = hue_area.clone();
            let sw = swatch_da.clone();
            let he = hex_entry.clone();
            let syncing = syncing.clone();
            let cb = on_change.clone();
            Rc::new(move |update_entry: bool| {
                let (h, s, v) = hsv.get();
                let rgb = hsv_to_rgb(h, s, v);
                sv.queue_draw();
                hue.queue_draw();
                sw.queue_draw();
                if update_entry {
                    syncing.set(true);
                    he.set_text(&rgb_to_hex(rgb).to_uppercase());
                    syncing.set(false);
                }
                cb(rgb);
            })
        };

        // Gestes SV
        let sv_start = Rc::new(Cell::new((0.0, 0.0)));
        let sv_drag = gtk4::GestureDrag::new();
        {
            let hsv = hsv.clone();
            let emit = emit.clone();
            let sv_c = sv_area.clone();
            let start = sv_start.clone();
            sv_drag.connect_drag_begin(move |_, x, y| {
                start.set((x, y));
                let w = sv_c.width().max(1) as f64;
                let h = sv_c.height().max(1) as f64;
                let (hu, _, _) = hsv.get();
                hsv.set((hu, (x / w).clamp(0.0, 1.0), (1.0 - y / h).clamp(0.0, 1.0)));
                emit(true);
            });
        }
        {
            let hsv = hsv.clone();
            let emit = emit.clone();
            let sv_c = sv_area.clone();
            let start = sv_start.clone();
            sv_drag.connect_drag_update(move |_, ox, oy| {
                let (sx, sy) = start.get();
                let x = sx + ox;
                let y = sy + oy;
                let w = sv_c.width().max(1) as f64;
                let h = sv_c.height().max(1) as f64;
                let (hu, _, _) = hsv.get();
                hsv.set((hu, (x / w).clamp(0.0, 1.0), (1.0 - y / h).clamp(0.0, 1.0)));
                emit(true);
            });
        }
        sv_area.add_controller(sv_drag);

        // Gestes Hue
        let hue_start = Rc::new(Cell::new(0.0));
        let hue_drag = gtk4::GestureDrag::new();
        {
            let hsv = hsv.clone();
            let emit = emit.clone();
            let hue_c = hue_area.clone();
            let start = hue_start.clone();
            hue_drag.connect_drag_begin(move |_, x, _| {
                start.set(x);
                let w = hue_c.width().max(1) as f64;
                let (_, s, v) = hsv.get();
                hsv.set((((x / w).clamp(0.0, 1.0)) * 359.5, s, v));
                emit(true);
            });
        }
        {
            let hsv = hsv.clone();
            let emit = emit.clone();
            let hue_c = hue_area.clone();
            let start = hue_start.clone();
            hue_drag.connect_drag_update(move |_, ox, _| {
                let x = start.get() + ox;
                let w = hue_c.width().max(1) as f64;
                let (_, s, v) = hsv.get();
                hsv.set((((x / w).clamp(0.0, 1.0)) * 359.5, s, v));
                emit(true);
            });
        }
        hue_area.add_controller(hue_drag);

        // Saisie Hex
        {
            let hsv = hsv.clone();
            let emit = emit.clone();
            let syncing = syncing.clone();
            hex_entry.connect_changed(move |e| {
                if syncing.get() {
                    return;
                }
                if let Some(rgb) = hex_to_rgb(&e.text()) {
                    hsv.set(rgb_to_hsv(rgb));
                    emit(false);
                }
            });
        }

        // Grille de 10 couleurs rapides
        let swatches = gtk4::FlowBox::new();
        swatches.set_selection_mode(gtk4::SelectionMode::None);
        swatches.set_max_children_per_line(10);
        swatches.set_column_spacing(6);
        swatches.set_row_spacing(6);
        for &(name, rgb) in COLOR_PRESETS {
            let btn = gtk4::Button::new();
            btn.add_css_class("color-swatch");
            btn.set_tooltip_text(Some(name));
            btn.set_child(Some(&color_dot(rgb, 20)));
            let hsv_c = hsv.clone();
            let emit_c = emit.clone();
            btn.connect_clicked(move |_| {
                hsv_c.set(rgb_to_hsv(rgb));
                emit_c(true);
            });
            swatches.insert(&btn, -1);
        }

        root.append(&sv_area);
        root.append(&hue_area);
        root.append(&hex_row);
        root.append(&swatches);

        Self {
            root,
            hsv,
            sv_area,
            hue_area,
            hex_entry,
            swatch_da,
            syncing,
        }
    }

    pub fn set_rgb(&self, rgb: [u8; 3]) {
        self.hsv.set(rgb_to_hsv(rgb));
        self.syncing.set(true);
        self.hex_entry.set_text(&rgb_to_hex(rgb).to_uppercase());
        self.syncing.set(false);
        self.sv_area.queue_draw();
        self.hue_area.queue_draw();
        self.swatch_da.queue_draw();
    }
}

/// Piste DPI interactive à losanges façon Logitech G HUB (glisser, cliquer pour sélectionner/ajouter).
pub struct DpiTrack {
    pub area: gtk4::DrawingArea,
}

impl DpiTrack {
    pub fn new(state: SharedState, on_change: Rc<dyn Fn()>) -> Self {
        let area = gtk4::DrawingArea::new();
        area.set_content_height(78);
        area.set_hexpand(true);

        let dragging: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
        let drag_start_x: Rc<Cell<f64>> = Rc::new(Cell::new(0.0));

        let dpi_to_x = |dpi: u16, range: [u16; 3], w: f64| -> f64 {
            let pad = 20.0;
            let span = (w - pad * 2.0).max(1.0);
            let min_l = (range[0].max(100) as f64).ln();
            let max_l = (range[1].max(16000) as f64).ln();
            let v_l = (dpi.clamp(range[0], range[1]) as f64).ln();
            pad + ((v_l - min_l) / (max_l - min_l).max(0.001)).clamp(0.0, 1.0) * span
        };
        let x_to_dpi = |x: f64, range: [u16; 3], w: f64| -> u16 {
            let pad = 20.0;
            let span = (w - pad * 2.0).max(1.0);
            let t = ((x - pad) / span).clamp(0.0, 1.0);
            let min_l = (range[0].max(100) as f64).ln();
            let max_l = (range[1].max(16000) as f64).ln();
            let raw = (min_l + t * (max_l - min_l)).exp() as f32;
            parity::quantize(raw, range)
        };

        {
            let st = state.clone();
            let drag_c = dragging.clone();
            area.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let s = st.borrow();
                let range = s.dpi_range();
                let track_y = 36.0;
                let pad = 20.0;

                // Rail de fond
                rounded_rect_path(cr, pad, track_y - 2.5, (w - pad * 2.0).max(1.0), 5.0, 2.5);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
                let _ = cr.fill();

                // Repères gradués
                for tick in [400u16, 800, 1600, 3200, 6400, 12800, 25600] {
                    if tick < range[0] || tick > range[1] {
                        continue;
                    }
                    let tx = dpi_to_x(tick, range, w);
                    cr.move_to(tx, track_y + 7.0);
                    cr.line_to(tx, track_y + 12.0);
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                    let label = if tick >= 1000 {
                        if tick % 1000 == 0 {
                            format!("{}k", tick / 1000)
                        } else {
                            format!("{:.1}k", tick as f64 / 1000.0)
                        }
                    } else {
                        tick.to_string()
                    };
                    draw_pango(
                        cr,
                        &label,
                        tx,
                        h - 8.0,
                        "Sans 8",
                        (0.75, 0.78, 0.84, 0.55),
                        0.5,
                        0.5,
                    );
                }

                if let Some(p) = s.draft.as_ref() {
                    let act = s.dpi_after_write.unwrap_or(s.snap.dpi_index);
                    let def = p.default_dpi as usize;
                    let shf = p.shift_dpi as usize;

                    for (i, &dpi) in p.dpi.iter().enumerate() {
                        if dpi == 0 || dpi == 65535 {
                            continue;
                        }
                        let cx = dpi_to_x(dpi, range, w);
                        let is_act = i == act;
                        let is_def = i == def;
                        let is_shf = i == shf;
                        let is_drag = drag_c.get() == Some(i);

                        // Losange G HUB
                        let sz = if is_act || is_drag { 9.5 } else { 7.5 };
                        cr.new_path();
                        cr.move_to(cx, track_y - sz);
                        cr.line_to(cx + sz, track_y);
                        cr.line_to(cx, track_y + sz);
                        cr.line_to(cx - sz, track_y);
                        cr.close_path();

                        if is_shf {
                            cr.set_source_rgb(0.96, 0.77, 0.26); // Ambre Shift
                        } else if is_def || is_act {
                            cr.set_source_rgb(0.0, 0.72, 0.99); // Cyan G HUB
                        } else {
                            cr.set_source_rgb(0.45, 0.50, 0.58);
                        }
                        let _ = cr.fill_preserve();

                        if is_act || is_drag {
                            cr.set_source_rgb(1.0, 1.0, 1.0);
                            cr.set_line_width(2.0);
                            let _ = cr.stroke();
                        } else {
                            cr.set_source_rgba(0.05, 0.06, 0.08, 0.85);
                            cr.set_line_width(1.2);
                            let _ = cr.stroke();
                        }

                        if is_act || is_drag {
                            draw_pango(
                                cr,
                                &dpi.to_string(),
                                cx,
                                13.0,
                                "Monospace Bold 9.5",
                                (0.95, 0.97, 1.0, 0.96),
                                0.5,
                                0.5,
                            );
                        }
                    }
                }
            });
        }

        let drag = gtk4::GestureDrag::new();
        {
            let st = state.clone();
            let drag_c = dragging.clone();
            let sx = drag_start_x.clone();
            let area_c = area.clone();
            let cb = on_change.clone();
            drag.connect_drag_begin(move |_, x, _| {
                sx.set(x);
                let w = area_c.width().max(1) as f64;
                let mut s = st.borrow_mut();
                let range = s.dpi_range();
                let hit = s.draft.as_ref().and_then(|p| {
                    p.dpi
                        .iter()
                        .enumerate()
                        .filter(|&(_, &d)| d > 0 && d < 65535)
                        .min_by(|&(_, &a), &(_, &b)| {
                            let da = (dpi_to_x(a, range, w) - x).abs();
                            let db = (dpi_to_x(b, range, w) - x).abs();
                            da.total_cmp(&db)
                        })
                        .and_then(|(i, &d)| {
                            if (dpi_to_x(d, range, w) - x).abs() <= 18.0 {
                                Some(i)
                            } else {
                                None
                            }
                        })
                });
                if let Some(idx) = hit {
                    drag_c.set(Some(idx));
                    s.set_active_dpi_index(idx);
                    area_c.queue_draw();
                    drop(s);
                    cb();
                } else {
                    drag_c.set(None);
                }
            });
        }
        {
            let st = state.clone();
            let drag_c = dragging.clone();
            let sx = drag_start_x.clone();
            let area_c = area.clone();
            let cb = on_change.clone();
            drag.connect_drag_update(move |_, ox, _| {
                let Some(idx) = drag_c.get() else {
                    return;
                };
                let w = area_c.width().max(1) as f64;
                let x = sx.get() + ox;
                let mut s = st.borrow_mut();
                let range = s.dpi_range();
                let val = x_to_dpi(x, range, w);
                if let Some(p) = s.draft.as_mut()
                    && idx < p.dpi.len()
                    && p.dpi[idx] != val
                {
                    p.dpi[idx] = val;
                    s.preview_dpi(val);
                    s.mark_dirty();
                    area_c.queue_draw();
                    drop(s);
                    cb();
                }
            });
        }
        {
            let drag_c = dragging.clone();
            let area_c = area.clone();
            drag.connect_drag_end(move |_, _, _| {
                drag_c.set(None);
                area_c.queue_draw();
            });
        }
        area.add_controller(drag);

        Self { area }
    }
}
