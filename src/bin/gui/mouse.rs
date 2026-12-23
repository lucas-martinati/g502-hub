//! Scène interactive G502 HERO (GTK4 + Cairo + PangoCairo + Drag & Drop natif).
//! Préserve exactement les polygones photo-space d'origine des 11 boutons et des 2 zones LED.
use crate::{
    colors::{hsv_to_rgb, rgb_to_hex},
    i18n::{assignment_label, tr},
    state::{BUTTON_SHORT_TAGS, SharedState},
    widgets::{TextStyle, clear_box, draw_pango, draw_pango_clamped, rounded_rect_path},
};
use g502_hub::desktop;
use gtk4::{cairo, gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    f64::consts::TAU,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
impl Pt {
    const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn dist(self, o: Self) -> f64 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

#[derive(Clone, Copy)]
pub struct CalloutRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub right_side: bool,
}
impl CalloutRect {
    fn contains(self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
}

pub struct MouseButton {
    pub index: usize,
    pub outline: Vec<Pt>,
    pub anchor: Pt,
    pub callout: CalloutRect,
}

fn poly(pts: &[(f64, f64)]) -> Vec<Pt> {
    pts.iter().map(|&(x, y)| Pt::new(x, y)).collect()
}

fn circle(x: f64, y: f64, r: f64) -> Vec<Pt> {
    (0..64)
        .map(|i| {
            let a = i as f64 * TAU / 64.0;
            Pt::new(x + r * a.cos(), y + r * a.sin())
        })
        .collect()
}

fn rounded_poly(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<Pt> {
    let mut pts = Vec::new();
    for (cx, cy, start) in [
        (x + w - r, y + r, -90.0_f64),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, 90.0),
        (x + r, y + r, 180.0),
    ] {
        for i in 0..=12 {
            let a = (start + i as f64 * 7.5).to_radians();
            pts.push(Pt::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

/// Les 11 boutons tracés exactement sur les coutures physiques de la photo G502 HERO (618×1110).
pub fn buttons() -> Vec<MouseButton> {
    let lw = 248.0;
    let lh = 56.0;
    let lx = -268.0;
    let rx = 638.0;

    let left = |y: f64| CalloutRect {
        x: lx,
        y: y - lh / 2.0,
        w: lw,
        h: lh,
        right_side: false,
    };
    let right = |y: f64| CalloutRect {
        x: rx,
        y: y - lh / 2.0,
        w: lw,
        h: lh,
        right_side: true,
    };

    // Ordre de hit-test : petits boutons / flèches molette en premier, puis grands clics G1/G2
    vec![
        MouseButton {
            index: 10, // Inclinaison gauche (triangle ◀ imprimé sur la souris)
            outline: poly(&[(265., 319.), (283., 304.), (283., 334.)]),
            anchor: Pt::new(275., 319.),
            callout: left(195.),
        },
        MouseButton {
            index: 9, // Inclinaison droite (triangle ▶ imprimé sur la souris)
            outline: poly(&[(443., 319.), (425., 304.), (425., 334.)]),
            anchor: Pt::new(433., 319.),
            callout: right(430.),
        },
        MouseButton {
            index: 2, // G3 Molette
            outline: rounded_poly(327., 240., 54., 154., 14.),
            anchor: Pt::new(354., 317.),
            callout: right(295.),
        },
        MouseButton {
            index: 8, // G9 Profil (trapèze exact)
            outline: poly(&[(335., 515.), (387., 515.), (380., 578.), (342., 578.)]),
            anchor: Pt::new(361., 546.),
            callout: right(565.),
        },
        MouseButton {
            index: 7, // G8 DPI + (contour exact du biseau supérieur gauche)
            outline: poly(&[
                (164., 163.),
                (149., 176.),
                (131., 224.),
                (111., 284.),
                (101., 314.),
                (158., 330.),
                (162., 245.),
            ]),
            anchor: Pt::new(136., 278.),
            callout: left(305.),
        },
        MouseButton {
            index: 6, // G7 DPI - (long biseau symétrique de G8 jusqu'à la pointe inférieure)
            outline: poly(&[
                (158., 336.),
                (122., 346.),
                (87., 357.),
                (99., 388.),
                (114., 428.),
                (129., 472.),
                (141., 510.),
                (155., 502.),
                (156., 420.),
            ]),
            anchor: Pt::new(134., 392.),
            callout: left(415.),
        },
        MouseButton {
            index: 5, // G6 DPI Shift (sniper)
            outline: poly(&[(85., 400.), (98., 395.), (102., 432.), (92., 440.), (84., 435.)]),
            anchor: Pt::new(93., 418.),
            callout: left(525.),
        },
        MouseButton {
            index: 4, // G5 Suivant (bouton pouce avant)
            outline: poly(&[
                (80., 452.),
                (92., 440.),
                (104., 440.),
                (112., 520.),
                (122., 608.),
                (104., 610.),
                (96., 598.),
                (87., 525.),
            ]),
            anchor: Pt::new(100., 525.),
            callout: left(640.),
        },
        MouseButton {
            index: 3, // G4 Précédent (bouton pouce arrière)
            outline: poly(&[
                (103., 628.),
                (117., 622.),
                (122., 624.),
                (137., 695.),
                (149., 765.),
                (138., 772.),
                (125., 755.),
                (111., 695.),
            ]),
            anchor: Pt::new(125., 698.),
            callout: left(755.),
        },
        MouseButton {
            index: 0, // G1 Clic gauche (suit exactement la courbe et la diagonale LED)
            outline: poly(&[
                (301., 86.),
                (252., 111.),
                (205., 138.),
                (169., 161.),
                (164., 250.),
                (160., 360.),
                (158., 505.),
                (174., 570.),
                (188., 627.),
                (250., 603.),
                (308., 576.),
                (302., 470.),
                (297., 350.),
                (297., 220.),
            ]),
            anchor: Pt::new(232., 210.),
            callout: left(85.),
        },
        MouseButton {
            index: 1, // G2 Clic droit (suit exactement la pointe haute et le biseau droit)
            outline: poly(&[
                (383., 62.),
                (435., 90.),
                (482., 118.),
                (520., 146.),
                (540., 210.),
                (551., 290.),
                (556., 390.),
                (556., 495.),
                (553., 592.),
                (408., 535.),
                (411., 425.),
                (410., 320.),
                (402., 200.),
                (392., 115.),
            ]),
            anchor: Pt::new(482., 230.),
            callout: right(155.),
        },
    ]
}

pub fn led_outline(zone: usize) -> Vec<Pt> {
    if zone == 0 {
        rounded_poly(110., 527., 45., 120., 12.)
    } else {
        circle(251., 754., 56.)
    }
}

fn led_callout(zone: usize) -> CalloutRect {
    if zone == 0 {
        CalloutRect {
            x: -240.0,
            y: 552.0,
            w: 230.0,
            h: 64.0,
            right_side: false,
        }
    } else {
        CalloutRect {
            x: 625.0,
            y: 722.0,
            w: 230.0,
            h: 64.0,
            right_side: true,
        }
    }
}

fn cross(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

pub fn contains(path: &[Pt], p: Pt) -> bool {
    let mut inside = false;
    for i in 0..path.len() {
        let a = path[i];
        let b = path[(i + 1) % path.len()];
        let dot = (p.x - a.x) * (p.x - b.x) + (p.y - a.y) * (p.y - b.y);
        if cross(a, b, p).abs() < 0.001 && dot <= 0.0 {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

pub fn hit(all: &[MouseButton], p: Pt) -> Option<usize> {
    all.iter()
        .find(|b| b.callout.contains(p) || contains(&b.outline, p) || p.dist(b.anchor) <= 14.0)
        .map(|b| b.index)
}

fn trace_path(cr: &cairo::Context, path: &[Pt], ox: f64, oy: f64, scale: f64) {
    if path.is_empty() {
        return;
    }
    cr.new_path();
    cr.move_to(ox + path[0].x * scale, oy + path[0].y * scale);
    for p in &path[1..] {
        cr.line_to(ox + p.x * scale, oy + p.y * scale);
    }
    cr.close_path();
}

struct PhotoSurfaces {
    revision: u64,
    photo: cairo::ImageSurface,
    masks: [cairo::ImageSurface; 2],
}

fn rgba_to_cairo_surface(img: &image::RgbaImage) -> Option<cairo::ImageSurface> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let stride = cairo::Format::ARgb32.stride_for_width(w as u32).ok()? as usize;
    let mut buf = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let row = &mut buf[y * stride..];
        for x in 0..w as usize {
            let px = img.get_pixel(x as u32, y as u32).0;
            let a = px[3] as u32;
            let r = (px[0] as u32 * a + 127) / 255;
            let g = (px[1] as u32 * a + 127) / 255;
            let b = (px[2] as u32 * a + 127) / 255;
            let off = x * 4;
            row[off] = b as u8;
            row[off + 1] = g as u8;
            row[off + 2] = r as u8;
            row[off + 3] = a as u8;
        }
    }
    cairo::ImageSurface::create_for_data(buf, cairo::Format::ARgb32, w, h, stride as i32).ok()
}

fn load_photo_surfaces(revision: u64) -> Option<PhotoSurfaces> {
    let path = desktop::photo_path();
    let img = image::open(&path).ok()?.to_rgba8();
    let photo = rgba_to_cairo_surface(&img)?;

    let make_mask = |rx: u32, ry: u32, rw: u32, rh: u32| -> Option<cairo::ImageSurface> {
        let mut mask = image::RgbaImage::new(rw, rh);
        for y in 0..rh {
            for x in 0..rw {
                if rx + x < img.width() && ry + y < img.height() {
                    let px = img.get_pixel(rx + x, ry + y).0;
                    let c = px[2] as i32 - px[0] as i32;
                    let a = ((c - 22).max(0) * 255 / 115).min(255) as u8;
                    mask.put_pixel(x, y, image::Rgba([255, 255, 255, a]));
                }
            }
        }
        rgba_to_cairo_surface(&mask)
    };

    let m0 = make_mask(112, 529, 44, 114)?;
    let m1 = make_mask(202, 704, 102, 104)?;
    Some(PhotoSurfaces {
        revision,
        photo,
        masks: [m0, m1],
    })
}

fn zone_rgb(st: &crate::state::AppState, zone: usize) -> [u8; 3] {
    if let Some(cols) = st.snap.colors
        && let Some(&rgb) = cols.get(zone)
    {
        return rgb;
    }
    let Some(led) = st.draft.as_ref().and_then(|p| p.leds.get(zone)) else {
        return [0, 184, 252];
    };
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let br = if led.intensity == 0 {
        1.0
    } else {
        (led.intensity as f64 / 100.0).clamp(0.05, 1.0)
    };
    match led.effect {
        0 => [0, 0, 0],
        1 => led.color,
        3 => {
            let period = (led.period_ms as f64 / 1000.0).clamp(1.0, 20.0);
            let hue = ((t / period) * 360.0) % 360.0;
            hsv_to_rgb(hue, 1.0, br)
        }
        10 => {
            let period = (led.period_ms as f64 / 1000.0).clamp(1.0, 20.0);
            let wave = 0.5 - 0.5 * (t * TAU / period).cos();
            let k = br * (0.15 + 0.85 * wave);
            [
                (led.color[0] as f64 * k) as u8,
                (led.color[1] as f64 * k) as u8,
                (led.color[2] as f64 * k) as u8,
            ]
        }
        _ => led.color,
    }
}

pub struct MouseStage {
    pub root: gtk4::Overlay,
    pub canvas: gtk4::DrawingArea,
    hud_box: gtk4::Box,
    hud_sig: Rc<RefCell<String>>,
}

impl MouseStage {
    pub fn new(
        state: SharedState,
        on_change: Rc<dyn Fn()>,
        on_drop_assign: Rc<dyn Fn(usize, String)>,
    ) -> Self {
        let root = gtk4::Overlay::new();
        root.add_css_class("mouse-stage");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let canvas = gtk4::DrawingArea::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);
        canvas.set_content_width(560);
        canvas.set_content_height(520);
        root.set_child(Some(&canvas));

        let hud_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        hud_box.add_css_class("stage-hud");
        hud_box.set_halign(gtk4::Align::Center);
        hud_box.set_valign(gtk4::Align::End);
        hud_box.set_margin_bottom(18);
        root.add_overlay(&hud_box);

        let surfaces = Rc::new(RefCell::new(load_photo_surfaces(0)));
        let hovered_btn: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
        let drag_target_btn: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
        let hovered_zone: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
        let all_buttons = Rc::new(buttons());

        let transform = |w: f64, h: f64, tab: &str| -> (f64, f64, f64) {
            let (need_w, need_h) = match tab {
                "buttons" => (1220.0, 1140.0),
                "light" => (1160.0, 1140.0),
                "sens" => (760.0, 1240.0),
                _ => (740.0, 1140.0),
            };
            let usable_h = (h - 68.0).max(200.0);
            let scale = (w / need_w).min(usable_h / need_h) * 0.94;
            let ox = w / 2.0 - 309.0 * scale;
            let oy = (h - 44.0) / 2.0 - 555.0 * scale + if tab == "sens" { 34.0 } else { 0.0 };
            (ox, oy, scale)
        };

        // ── Rendu Cairo + PangoCairo ──
        {
            let state = state.clone();
            let surfaces = surfaces.clone();
            let hovered_btn = hovered_btn.clone();
            let drag_target_btn = drag_target_btn.clone();
            let hovered_zone = hovered_zone.clone();
            let all_buttons = all_buttons.clone();

            canvas.set_draw_func(move |_, cr, wi, hi| {
                let (w, h) = (wi as f64, hi as f64);
                let st = state.borrow();

                // Fond studio sombre uniforme
                cr.set_source_rgb(0.043, 0.051, 0.067);
                let _ = cr.paint();

                let (ox, oy, scale) = transform(w, h, &st.tab);
                let at = |x: f64, y: f64| (ox + x * scale, oy + y * scale);

                // Halo studio très subtil derrière la souris
                let (hx, hy) = at(309.0, 540.0);
                let halo = cairo::RadialGradient::new(hx, hy, 10.0, hx, hy, 560.0 * scale);
                halo.add_color_stop_rgba(0.0, 0.08, 0.14, 0.21, 0.38);
                halo.add_color_stop_rgba(0.55, 0.05, 0.07, 0.10, 0.15);
                halo.add_color_stop_rgba(1.0, 0.043, 0.051, 0.067, 0.0);
                let _ = cr.set_source(&halo);
                let _ = cr.paint();

                // Compteur DPI géant (onglet Sensibilité)
                if st.tab == "sens"
                    && let Some(p) = st.draft.as_ref()
                {
                    let act = st.dpi_after_write.unwrap_or(st.snap.dpi_index);
                    let dpi = p.dpi.get(act).copied().unwrap_or(800);
                    let hz = 1000 / p.rate_ms.max(1) as usize;
                    let cx = w / 2.0;
                    draw_pango(
                        cr,
                        &format!("{dpi}"),
                        (cx - 26.0, 42.0),
                        TextStyle {
                            font: "Sans Bold 30",
                            rgba: (0.95, 0.97, 1.0, 0.98),
                            align: 1.0,
                            valign: 0.5,
                        },
                    );
                    draw_pango(
                        cr,
                        "DPI",
                        (cx - 14.0, 32.0),
                        TextStyle {
                            font: "Sans Bold 11",
                            rgba: (0.0, 0.72, 0.99, 1.0),
                            align: 0.0,
                            valign: 0.5,
                        },
                    );
                    draw_pango(
                        cr,
                        &format!("{hz} Hz"),
                        (cx - 14.0, 50.0),
                        TextStyle {
                            font: "Monospace Bold 9.5",
                            rgba: (0.65, 0.70, 0.78, 0.78),
                            align: 0.0,
                            valign: 0.5,
                        },
                    );
                }

                // Rechargement photo si mise à jour
                if surfaces
                    .borrow()
                    .as_ref()
                    .is_none_or(|s| s.revision != st.photo_revision)
                {
                    *surfaces.borrow_mut() = load_photo_surfaces(st.photo_revision);
                }

                if let Some(surf) = surfaces.borrow().as_ref() {
                    let _ = cr.save();
                    cr.translate(ox, oy);
                    cr.scale(scale, scale);
                    let _ = cr.set_source_surface(&surf.photo, 0.0, 0.0);
                    let _ = cr.paint();
                    let _ = cr.restore();

                    // Masques LED dynamiques + halo discret
                    for (zone, &(mx, my, gx, gy, gr)) in [
                        (112.0, 529.0, 132.0, 586.0, 68.0),
                        (202.0, 704.0, 251.0, 754.0, 118.0),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let rgb = zone_rgb(&st, zone);
                        if rgb == [0, 0, 0] {
                            continue;
                        }
                        let (r, g, b) = (
                            rgb[0] as f64 / 255.0,
                            rgb[1] as f64 / 255.0,
                            rgb[2] as f64 / 255.0,
                        );
                        let _ = cr.save();
                        cr.set_operator(cairo::Operator::Add);
                        let (cx, cy) = at(gx, gy);
                        let glow = cairo::RadialGradient::new(cx, cy, 0.0, cx, cy, gr * scale);
                        glow.add_color_stop_rgba(0.0, r, g, b, 0.38);
                        glow.add_color_stop_rgba(0.5, r, g, b, 0.12);
                        glow.add_color_stop_rgba(1.0, r, g, b, 0.0);
                        let _ = cr.set_source(&glow);
                        let _ = cr.paint();

                        cr.translate(ox + mx * scale, oy + my * scale);
                        cr.scale(scale, scale);
                        cr.set_source_rgb(r, g, b);
                        let _ = cr.mask_surface(&surf.masks[zone], 0.0, 0.0);
                        let _ = cr.restore();
                    }
                } else {
                    draw_pango(
                        cr,
                        "G502 HERO",
                        (w / 2.0, h / 2.0 - 12.0),
                        TextStyle {
                            font: "Sans Bold 18",
                            rgba: (0.85, 0.88, 0.94, 0.9),
                            align: 0.5,
                            valign: 0.5,
                        },
                    );
                    let msg = if st.photo_job.is_some() {
                        tr(st.lang, "mouse.downloading_photo")
                    } else {
                        tr(st.lang, "mouse.click_to_download")
                    };
                    draw_pango(
                        cr,
                        msg,
                        (w / 2.0, h / 2.0 + 18.0),
                        TextStyle {
                            font: "Sans 10",
                            rgba: (0.58, 0.63, 0.70, 0.85),
                            align: 0.5,
                            valign: 0.5,
                        },
                    );
                }

                // ── Mode Éclairage : Zones LED & pastilles ──
                if st.tab == "light" {
                    let hz = hovered_zone.get();
                    let z0_lbl = tr(st.lang, "mouse.zone_dpi");
                    let z1_lbl = tr(st.lang, "mouse.zone_logo");
                    for (zone, label, ax, ay) in [
                        (0usize, z0_lbl, 110.0, 586.0),
                        (1usize, z1_lbl, 308.0, 754.0),
                    ] {
                        let outline = led_outline(zone);
                        let active = st.light_zone == zone || st.same_zones;
                        let hov = hz == Some(zone);
                        let rgb = zone_rgb(&st, zone);
                        let hex = rgb_to_hex(rgb).to_uppercase();

                        trace_path(cr, &outline, ox, oy, scale);
                        if active || hov {
                            cr.set_source_rgba(0.0, 0.72, 0.99, 0.14);
                            let _ = cr.fill_preserve();
                            cr.set_source_rgb(0.0, 0.72, 0.99);
                        } else {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.22);
                        }
                        cr.set_line_width(if active { 2.0 } else { 1.2 });
                        let _ = cr.stroke();

                        let c = led_callout(zone);
                        let (bx, by) = at(c.x, c.y);
                        let (bw, bh) = (c.w * scale, c.h * scale);
                        let (px, py) = at(ax, ay);
                        let edge_x = if c.right_side { bx } else { bx + bw };
                        let mid_y = by + bh / 2.0;

                        cr.set_source_rgba(
                            if active || hov { 0.0 } else { 0.6 },
                            if active || hov { 0.72 } else { 0.65 },
                            if active || hov { 0.99 } else { 0.75 },
                            if active || hov { 0.9 } else { 0.3 },
                        );
                        cr.set_line_width(1.2);
                        cr.move_to(px, py);
                        cr.line_to(edge_x, mid_y);
                        let _ = cr.stroke();
                        cr.arc(px, py, 3.2, 0.0, TAU);
                        let _ = cr.fill();

                        rounded_rect_path(cr, bx, by, bw, bh, 10.0);
                        if active {
                            cr.set_source_rgba(0.04, 0.16, 0.24, 0.94);
                        } else if hov {
                            cr.set_source_rgba(0.12, 0.15, 0.20, 0.94);
                        } else {
                            cr.set_source_rgba(0.09, 0.11, 0.15, 0.90);
                        }
                        let _ = cr.fill_preserve();
                        if active || hov {
                            cr.set_source_rgb(0.0, 0.72, 0.99);
                        } else {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
                        }
                        cr.set_line_width(1.2);
                        let _ = cr.stroke();

                        let dot_x = bx + 16.0;
                        cr.arc(dot_x, mid_y, 6.0, 0.0, TAU);
                        cr.set_source_rgb(
                            rgb[0] as f64 / 255.0,
                            rgb[1] as f64 / 255.0,
                            rgb[2] as f64 / 255.0,
                        );
                        let _ = cr.fill();

                        draw_pango(
                            cr,
                            label,
                            (bx + 30.0, mid_y - 7.0),
                            TextStyle {
                                font: "Sans Bold 9.5",
                                rgba: (0.95, 0.97, 1.0, 0.96),
                                align: 0.0,
                                valign: 0.5,
                            },
                        );
                        draw_pango(
                            cr,
                            &hex,
                            (bx + 30.0, mid_y + 8.0),
                            TextStyle {
                                font: "Monospace 8.5",
                                rgba: (0.62, 0.68, 0.76, 0.85),
                                align: 0.0,
                                valign: 0.5,
                            },
                        );
                    }
                }

                // ── Mode Boutons : Contours exacts + étiquettes éclatées Pango ──
                if st.tab == "buttons" {
                    let hb = hovered_btn.get();
                    let dt = drag_target_btn.get();
                    let (ar, ag, ab) = if st.layer == 1 {
                        (0.61, 0.42, 1.0) // Violet G-Shift
                    } else {
                        (0.0, 0.72, 0.99) // Cyan G HUB
                    };

                    // 1. Contours des 11 boutons sur la souris
                    for b in all_buttons.iter() {
                        let is_drop = dt == Some(b.index);
                        let is_sel = st.selected_button == b.index;
                        let is_hov = hb == Some(b.index);
                        trace_path(cr, &b.outline, ox, oy, scale);
                        if is_drop {
                            cr.set_source_rgba(ar, ag, ab, 0.34);
                            let _ = cr.fill_preserve();
                            cr.set_source_rgba(ar, ag, ab, 1.0);
                            cr.set_line_width(2.6);
                            let _ = cr.stroke();
                        } else if is_sel {
                            cr.set_source_rgba(ar, ag, ab, 0.22);
                            let _ = cr.fill_preserve();
                            cr.set_source_rgba(ar, ag, ab, 0.95);
                            cr.set_line_width(2.0);
                            let _ = cr.stroke();
                        } else if is_hov {
                            cr.set_source_rgba(ar, ag, ab, 0.12);
                            let _ = cr.fill_preserve();
                            cr.set_source_rgba(ar, ag, ab, 0.65);
                            cr.set_line_width(1.4);
                            let _ = cr.stroke();
                        } else {
                            cr.set_source_rgba(ar, ag, ab, 0.045);
                            let _ = cr.fill_preserve();
                            cr.set_source_rgba(0.65, 0.82, 0.96, 0.28);
                            cr.set_line_width(1.1);
                            let _ = cr.stroke();
                        }
                    }

                    // 2. Lignes fines + pastilles d'action nettes en Pango
                    for b in all_buttons.iter() {
                        let is_drop = dt == Some(b.index);
                        let is_sel = st.selected_button == b.index;
                        let is_hov = hb == Some(b.index);
                        let active = is_sel || is_hov || is_drop;

                        let (bx, by) = at(b.callout.x, b.callout.y);
                        let (bw, bh) = (b.callout.w * scale, b.callout.h * scale);
                        let (ax, ay) = at(b.anchor.x, b.anchor.y);
                        let edge_x = if b.callout.right_side { bx } else { bx + bw };
                        let mid_y = by + bh / 2.0;
                        let knee_x = if b.callout.right_side {
                            edge_x - 14.0
                        } else {
                            edge_x + 14.0
                        };

                        // Ligne coudée fine
                        if active {
                            cr.set_source_rgba(ar, ag, ab, 0.92);
                            cr.set_line_width(if is_drop { 2.0 } else { 1.4 });
                        } else {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                            cr.set_line_width(1.0);
                        }
                        cr.move_to(ax, ay);
                        cr.line_to(knee_x, mid_y);
                        cr.line_to(edge_x, mid_y);
                        let _ = cr.stroke();

                        // Point d'ancrage sur le bouton
                        cr.arc(ax, ay, if active { 3.5 } else { 2.3 }, 0.0, TAU);
                        if active {
                            cr.set_source_rgba(ar, ag, ab, 1.0);
                        } else {
                            cr.set_source_rgba(0.8, 0.85, 0.92, 0.45);
                        }
                        let _ = cr.fill();

                        // Fond de la pastille
                        rounded_rect_path(cr, bx, by, bw, bh, 8.0);
                        if is_drop {
                            cr.set_source_rgba(ar * 0.25, ag * 0.25, ab * 0.28, 0.96);
                        } else if is_sel {
                            cr.set_source_rgba(ar * 0.16, ag * 0.16, ab * 0.20, 0.95);
                        } else if is_hov {
                            cr.set_source_rgba(0.12, 0.14, 0.19, 0.94);
                        } else {
                            cr.set_source_rgba(0.085, 0.10, 0.13, 0.88);
                        }
                        let _ = cr.fill_preserve();

                        if is_drop {
                            cr.set_source_rgba(ar, ag, ab, 1.0);
                            cr.set_line_width(2.0);
                        } else if is_sel {
                            cr.set_source_rgba(ar, ag, ab, 0.95);
                            cr.set_line_width(1.4);
                        } else if is_hov {
                            cr.set_source_rgba(ar, ag, ab, 0.55);
                            cr.set_line_width(1.1);
                        } else {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
                            cr.set_line_width(1.0);
                        }
                        let _ = cr.stroke();

                        // Micro-badge bouton (G1..G9)
                        let tag = BUTTON_SHORT_TAGS.get(b.index).copied().unwrap_or("");
                        let tag_w = 24.0;
                        let tag_h = (bh - 10.0).max(16.0);
                        let tag_x = bx + 6.0;
                        let tag_y = mid_y - tag_h / 2.0;
                        rounded_rect_path(cr, tag_x, tag_y, tag_w, tag_h, 5.0);
                        if active {
                            cr.set_source_rgba(ar, ag, ab, 0.22);
                        } else {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.06);
                        }
                        let _ = cr.fill();

                        draw_pango(
                            cr,
                            tag,
                            (tag_x + tag_w / 2.0, mid_y),
                            TextStyle {
                                font: "Monospace Bold 8",
                                rgba: if active {
                                    (ar.max(0.35), ag.max(0.72), ab.max(0.95), 1.0)
                                } else {
                                    (0.68, 0.72, 0.80, 0.85)
                                },
                                align: 0.5,
                                valign: 0.5,
                            },
                        );

                        // Nom de l'action assignée
                        let raw_opt = st.bindings.get(st.layer).and_then(|v| v.get(b.index));
                        let action_text = raw_opt
                            .map(|raw| {
                                assignment_label(
                                    st.lang,
                                    &st.settings,
                                    st.slot,
                                    st.layer,
                                    b.index,
                                    raw,
                                    &st.typing,
                                )
                            })
                            .unwrap_or_else(|| "—".into());
                        let is_muted = raw_opt
                            .is_some_and(|r| matches!(r.as_str(), "disabled" | "unassigned"));
                        let avail_w = (bx + bw - (tag_x + tag_w + 14.0)).max(20.0);
                        draw_pango_clamped(
                            cr,
                            &action_text,
                            (tag_x + tag_w + 8.0, mid_y),
                            avail_w,
                            TextStyle {
                                font: if is_sel || is_drop {
                                    "Sans Bold 8.5"
                                } else {
                                    "Sans 8.5"
                                },
                                rgba: if is_sel || is_drop {
                                    (0.98, 0.99, 1.0, 1.0)
                                } else if is_muted {
                                    (0.50, 0.54, 0.62, 0.72)
                                } else {
                                    (0.86, 0.89, 0.94, 0.92)
                                },
                                align: 0.0,
                                valign: 0.5,
                            },
                        );
                    }
                }
            });
        }

        // ── Survol souris (EventControllerMotion) ──
        let motion = gtk4::EventControllerMotion::new();
        {
            let state = state.clone();
            let hovered_btn = hovered_btn.clone();
            let hovered_zone = hovered_zone.clone();
            let all_buttons = all_buttons.clone();
            let canvas_c = canvas.clone();
            motion.connect_motion(move |_, x, y| {
                let tab = state.borrow().tab.clone();
                let (ox, oy, scale) =
                    transform(canvas_c.width() as f64, canvas_c.height() as f64, &tab);
                let pt = Pt::new((x - ox) / scale, (y - oy) / scale);
                let mut redraw = false;
                if tab == "buttons" {
                    let next = hit(&all_buttons, pt);
                    if hovered_btn.get() != next {
                        hovered_btn.set(next);
                        canvas_c.set_cursor_from_name(if next.is_some() {
                            Some("pointer")
                        } else {
                            None
                        });
                        redraw = true;
                    }
                } else if tab == "light" {
                    let next = [0usize, 1].into_iter().find(|&z| {
                        contains(&led_outline(z), pt) || led_callout(z).contains(pt)
                    });
                    if hovered_zone.get() != next {
                        hovered_zone.set(next);
                        canvas_c.set_cursor_from_name(if next.is_some() {
                            Some("pointer")
                        } else {
                            None
                        });
                        redraw = true;
                    }
                } else if hovered_btn.get().is_some() || hovered_zone.get().is_some() {
                    hovered_btn.set(None);
                    hovered_zone.set(None);
                    canvas_c.set_cursor_from_name(None);
                    redraw = true;
                }
                if redraw {
                    canvas_c.queue_draw();
                }
            });
        }
        {
            let hovered_btn = hovered_btn.clone();
            let hovered_zone = hovered_zone.clone();
            let canvas_c = canvas.clone();
            motion.connect_leave(move |_| {
                hovered_btn.set(None);
                hovered_zone.set(None);
                canvas_c.set_cursor_from_name(None);
                canvas_c.queue_draw();
            });
        }
        canvas.add_controller(motion);

        // ── Clic sur bouton / zone LED / photo manquante ──
        let click = gtk4::GestureClick::new();
        {
            let state = state.clone();
            let surfaces = surfaces.clone();
            let all_buttons = all_buttons.clone();
            let canvas_c = canvas.clone();
            let on_change = on_change.clone();
            click.connect_pressed(move |_, _, x, y| {
                if surfaces.borrow().is_none() {
                    state.borrow_mut().trigger_photo_download();
                    canvas_c.queue_draw();
                    on_change();
                    return;
                }
                let tab = state.borrow().tab.clone();
                let (ox, oy, scale) =
                    transform(canvas_c.width() as f64, canvas_c.height() as f64, &tab);
                let pt = Pt::new((x - ox) / scale, (y - oy) / scale);
                if tab == "buttons" {
                    if let Some(idx) = hit(&all_buttons, pt) {
                        let mut st = state.borrow_mut();
                        st.selected_button = idx;
                        st.capture_binding = false;
                        st.bump();
                        drop(st);
                        canvas_c.queue_draw();
                        on_change();
                    }
                } else if tab == "light"
                    && let Some(z) = [0usize, 1]
                        .into_iter()
                        .find(|&z| contains(&led_outline(z), pt) || led_callout(z).contains(pt))
                {
                    let mut st = state.borrow_mut();
                    st.light_zone = z;
                    st.same_zones = false;
                    if st.light_mode != 0 {
                        st.light_mode = 0;
                        st.set_live_lighting(false, None);
                    }
                    st.bump();
                    drop(st);
                    canvas_c.queue_draw();
                    on_change();
                }
            });
        }
        canvas.add_controller(click);

        // ── Glisser-déposer natif GTK4 sur la souris (façon Logitech G HUB) ──
        let drop_target = gtk4::DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);
        {
            let state = state.clone();
            let drag_target_btn = drag_target_btn.clone();
            let all_buttons = all_buttons.clone();
            let canvas_c = canvas.clone();
            drop_target.connect_motion(move |_, x, y| {
                let tab = state.borrow().tab.clone();
                if tab != "buttons" {
                    return gdk::DragAction::empty();
                }
                let (ox, oy, scale) =
                    transform(canvas_c.width() as f64, canvas_c.height() as f64, &tab);
                let pt = Pt::new((x - ox) / scale, (y - oy) / scale);
                let target = hit(&all_buttons, pt);
                if drag_target_btn.get() != target {
                    drag_target_btn.set(target);
                    canvas_c.queue_draw();
                }
                if target.is_some() {
                    gdk::DragAction::COPY
                } else {
                    gdk::DragAction::empty()
                }
            });
        }
        {
            let drag_target_btn = drag_target_btn.clone();
            let canvas_c = canvas.clone();
            drop_target.connect_leave(move |_| {
                drag_target_btn.set(None);
                canvas_c.queue_draw();
            });
        }
        {
            let state = state.clone();
            let drag_target_btn = drag_target_btn.clone();
            let all_buttons = all_buttons.clone();
            let canvas_c = canvas.clone();
            let on_drop_assign = on_drop_assign.clone();
            drop_target.connect_drop(move |_, value, x, y| {
                drag_target_btn.set(None);
                canvas_c.queue_draw();
                let tab = state.borrow().tab.clone();
                if tab != "buttons" {
                    return false;
                }
                let Ok(payload) = value.get::<String>() else {
                    return false;
                };
                let (ox, oy, scale) =
                    transform(canvas_c.width() as f64, canvas_c.height() as f64, &tab);
                let pt = Pt::new((x - ox) / scale, (y - oy) / scale);
                if let Some(btn_idx) = hit(&all_buttons, pt) {
                    on_drop_assign(btn_idx, payload);
                    true
                } else {
                    false
                }
            });
        }
        canvas.add_controller(drop_target);

        Self {
            root,
            canvas,
            hud_box,
            hud_sig: Rc::new(RefCell::new(String::new())),
        }
    }

    pub fn refresh(&self, state: &SharedState, on_change: &Rc<dyn Fn()>) {
        self.canvas.queue_draw();
        let st = state.borrow();
        let tab = st.tab.clone();
        let lang = st.lang;
        let layer = st.layer;
        let active_dpi = st.dpi_after_write.unwrap_or(st.snap.dpi_index);
        let shift_dpi = st.draft.as_ref().map(|p| p.shift_dpi as usize).unwrap_or(0);
        let dpis: Vec<(usize, u16)> = st
            .draft
            .as_ref()
            .map(|p| {
                p.dpi
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|&(_, d)| d > 0 && d < 65535)
                    .collect()
            })
            .unwrap_or_default();
        let sig = format!("{tab}|{:?}|{layer}|{active_dpi}|{shift_dpi}|{:?}", lang, dpis);
        drop(st);

        if *self.hud_sig.borrow() == sig {
            return;
        }
        *self.hud_sig.borrow_mut() = sig;
        clear_box(&self.hud_box);

        match tab.as_str() {
            "buttons" => {
                self.hud_box.set_visible(true);
                let std_lbl = tr(lang, "mouse.layer_primary");
                let gsh_lbl = tr(lang, "mouse.layer_gshift");
                for (idx, label) in [(0usize, std_lbl), (1, gsh_lbl)] {
                    let b = gtk4::Button::with_label(label);
                    b.add_css_class("flat");
                    b.add_css_class("hud-seg");
                    if layer == idx {
                        b.add_css_class(if idx == 1 {
                            "hud-seg-gshift"
                        } else {
                            "hud-seg-active"
                        });
                    }
                    let s = state.clone();
                    let cb = on_change.clone();
                    b.connect_clicked(move |_| {
                        let mut st = s.borrow_mut();
                        st.layer = idx;
                        st.capture_binding = false;
                        st.bump();
                        drop(st);
                        cb();
                    });
                    self.hud_box.append(&b);
                }
            }
            "sens" => {
                self.hud_box.set_visible(!dpis.is_empty());
                for (i, d) in dpis {
                    let b = gtk4::Button::with_label(&format!("{d}"));
                    b.add_css_class("flat");
                    b.add_css_class("hud-seg");
                    b.add_css_class("mono");
                    if i == active_dpi {
                        b.add_css_class("hud-seg-active");
                    } else if i == shift_dpi {
                        b.add_css_class("hud-seg-amber");
                    }
                    let s = state.clone();
                    let cb = on_change.clone();
                    b.connect_clicked(move |_| {
                        s.borrow_mut().set_active_dpi_index(i);
                        cb();
                    });
                    self.hud_box.append(&b);
                }
            }
            _ => {
                self.hud_box.set_visible(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_responds_on_its_body_and_callout() {
        let all = buttons();
        for b in &all {
            let center = Pt::new(
                b.callout.x + b.callout.w / 2.0,
                b.callout.y + b.callout.h / 2.0,
            );
            assert_eq!(hit(&all, center), Some(b.index));
            assert_eq!(hit(&all, b.anchor), Some(b.index));
        }
        assert_eq!(hit(&all, Pt::new(220., 180.)), Some(0));
        assert_eq!(hit(&all, Pt::new(500., 450.)), Some(1));
        assert_eq!(hit(&all, Pt::new(350., 250.)), Some(2));
    }
}
