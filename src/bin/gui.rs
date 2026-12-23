//! Studio natif Rust + GTK4 / libadwaita pour la souris Logitech G502 HERO.
#[path = "gui/colors.rs"]
mod colors;
#[path = "gui/i18n.rs"]
mod i18n;
#[path = "gui/keys.rs"]
mod keys;
#[path = "gui/mouse.rs"]
mod mouse;
#[path = "gui/pages/mod.rs"]
mod pages;
#[path = "gui/state.rs"]
mod state;
#[path = "gui/widgets.rs"]
mod widgets;

use colors::profile_led_rgb;
use g502_hub::{config, ipc, updater};
use gtk4::{gdk, gio, glib, prelude::*};
use i18n::{tr, tr_fmt};
use keys::{gdk_key_combo, gdk_key_name};
use libadwaita as adw;
use libadwaita::prelude::*;
use mouse::MouseStage;
use pages::{
    buttons::{ButtonsPage, assign_binding_to},
    lighting::LightingPage,
    macros::MacrosPage,
    profiles::ProfilesPage,
    rules::RulesPage,
    sensitivity::SensitivityPage,
    settings,
};
use serde_json::json;
use state::{AppState, SharedState, profile_display_name};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use widgets::{clear_box, color_dot};

const CSS: &str = include_str!("gui/style.css");
const APP_ICON_SVG: &[u8] = include_bytes!("../../assets/io.github.lucas_martinati.G502Hub.svg");
const APP_ID: &str = "io.github.lucas_martinati.G502Hub";

const TABS: &[(&str, &str, &str)] = &[
    ("buttons", "tab.buttons", "input-mouse-symbolic"),
    ("sens", "tab.sens", "preferences-other-symbolic"),
    ("light", "tab.light", "display-brightness-symbolic"),
    ("macros", "tab.macros", "media-playback-start-symbolic"),
    ("profiles", "tab.profiles", "drive-harddisk-symbolic"),
    ("rules", "tab.rules", "applications-games-symbolic"),
];

type RefreshFn = Rc<dyn Fn()>;
type RefreshSlot = Rc<RefCell<Option<RefreshFn>>>;
type RestartFn = Rc<dyn Fn(PathBuf, bool)>;

struct HeaderWidgets {
    bar: adw::HeaderBar,
    nav_stack: adw::ViewStack,
    nav_pages: Vec<(&'static str, &'static str, adw::ViewStackPage)>,
    rules_nav_page: Option<adw::ViewStackPage>,
    profile_btn: gtk4::MenuButton,
    profile_btn_box: gtk4::Box,
    profile_pop: gtk4::Popover,
    profile_pop_box: gtk4::Box,
    dpi_pill: gtk4::Button,
    update_pill: gtk4::Button,
    prefs_btn: gtk4::Button,
    menu_btn: gtk4::MenuButton,
    m_ref: gtk4::Button,
    m_prefs: gtk4::Button,
    m_about: gtk4::Button,
}

fn ensure_app_icon(display: &gdk::Display) {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| config::home().join(".local/share"));
    let icons_root = data_home.join("icons");
    let svg_path = icons_root.join(format!("hicolor/scalable/apps/{APP_ID}.svg"));
    if std::fs::read(&svg_path).ok().as_deref() != Some(APP_ICON_SVG)
        && let Some(parent) = svg_path.parent()
        && std::fs::create_dir_all(parent).is_ok()
    {
        let _ = std::fs::write(&svg_path, APP_ICON_SVG);
    }
    gtk4::IconTheme::for_display(display).add_search_path(&icons_root);
    gtk4::Window::set_default_icon_name(APP_ID);
}

fn ensure_daemon() -> anyhow::Result<()> {
    if ipc::request("ping", json!({})).is_ok() {
        return Ok(());
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("g502-hubd"));
    }
    candidates.push(updater::install_bin_dir().join("g502-hubd"));
    candidates.push(config::home().join(".local/bin/g502-hubd"));

    for bin in candidates {
        if bin.is_file() {
            let runtime = config::runtime()?;
            let log = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(runtime.join("service.log"))?;
            use std::os::unix::process::CommandExt;
            let mut cmd = std::process::Command::new(&bin);
            cmd.stdin(std::process::Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log);
            unsafe {
                cmd.pre_exec(|| {
                    if libc::setsid() < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            let _ = cmd.spawn();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(10) {
                if ipc::request("ping", json!({})).is_ok() {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            break;
        }
    }
    ipc::ensure_service()
}

fn print_help() {
    println!(
        "g502-hub {} — Native Rust GTK4 / libadwaita studio for the Logitech G502 HERO\n\n\
         Usage:\n  \
         g502-hub                    Open the settings window\n  \
         g502-hub --background       Ensure the background service is running and exit\n  \
         g502-hub --page <tab>       Open directly on a tab (buttons, sens, light, macros, profiles, rules)\n  \
         g502-hub --check-update     Check GitHub Releases for a newer version\n  \
         g502-hub -u, --update       Download and install the latest release\n  \
         g502-hub --update-demo      Preview the terminal updater animation\n  \
         g502-hub --version          Print version\n  \
         g502-hub --help             Show this help",
        env!("CARGO_PKG_VERSION")
    );
}

fn build_header(
    state: &SharedState,
    window: &adw::ApplicationWindow,
    trigger_refresh: &RefreshFn,
    restart_fn: &RestartFn,
) -> HeaderWidgets {
    let init_lang = state.borrow().lang;
    let bar = adw::HeaderBar::new();

    // Sélecteur de profil à gauche
    let profile_btn = gtk4::MenuButton::new();
    profile_btn.add_css_class("header-pill");
    let profile_btn_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    profile_btn_box.append(&gtk4::Label::new(Some("P1 ▾")));
    profile_btn.set_child(Some(&profile_btn_box));

    let profile_pop = gtk4::Popover::new();
    let profile_pop_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    profile_pop_box.set_margin_top(8);
    profile_pop_box.set_margin_bottom(8);
    profile_pop_box.set_margin_start(8);
    profile_pop_box.set_margin_end(8);
    profile_pop_box.set_size_request(230, -1);
    profile_pop.set_child(Some(&profile_pop_box));
    profile_btn.set_popover(Some(&profile_pop));
    bar.pack_start(&profile_btn);

    // Onglets centraux AdwViewSwitcher
    let nav_stack = adw::ViewStack::new();
    let mut nav_pages = Vec::new();
    let mut rules_nav_page = None;
    for &(key, label_key, icon) in TABS {
        let placeholder = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        let page = nav_stack.add_titled_with_icon(
            &placeholder,
            Some(key),
            tr(init_lang, label_key),
            icon,
        );
        if key == "rules" {
            rules_nav_page = Some(page.clone());
        }
        nav_pages.push((key, label_key, page));
    }
    let switcher = adw::ViewSwitcher::new();
    switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    switcher.set_stack(Some(&nav_stack));
    bar.set_title_widget(Some(&switcher));

    // Contrôles à droite
    let dpi_pill = gtk4::Button::with_label("— DPI");
    dpi_pill.add_css_class("dpi-badge");
    dpi_pill.set_tooltip_text(Some(tr(init_lang, "menu.dpi_tooltip")));
    {
        let (s, tr_cb) = (state.clone(), trigger_refresh.clone());
        dpi_pill.connect_clicked(move |_| {
            s.borrow_mut().tab = "sens".into();
            tr_cb();
        });
    }

    let update_pill = gtk4::Button::new();
    update_pill.add_css_class("suggested-action");
    update_pill.add_css_class("pill");
    update_pill.set_visible(false);
    {
        let (s, win, tr_cb, rf) = (
            state.clone(),
            window.clone(),
            trigger_refresh.clone(),
            restart_fn.clone(),
        );
        update_pill.connect_clicked(move |_| {
            if s.borrow().service_ahead() {
                rf(updater::install_bin_dir().join("g502-hub"), false);
            } else {
                settings::present_preferences(&s, &win, &tr_cb, &rf);
            }
        });
    }

    let prefs_btn = gtk4::Button::from_icon_name("emblem-system-symbolic");
    prefs_btn.set_tooltip_text(Some(tr(init_lang, "menu.prefs_tooltip")));
    {
        let (s, win, tr_cb, rf) = (
            state.clone(),
            window.clone(),
            trigger_refresh.clone(),
            restart_fn.clone(),
        );
        prefs_btn.connect_clicked(move |_| settings::present_preferences(&s, &win, &tr_cb, &rf));
    }

    let menu_btn = gtk4::MenuButton::new();
    menu_btn.set_icon_name("open-menu-symbolic");
    menu_btn.set_tooltip_text(Some(tr(init_lang, "menu.main_tooltip")));
    let menu_pop = gtk4::Popover::new();
    let menu_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    menu_box.set_margin_top(6);
    menu_box.set_margin_bottom(6);
    menu_box.set_margin_start(6);
    menu_box.set_margin_end(6);

    let m_ref = gtk4::Button::with_label(tr(init_lang, "menu.refresh_mouse"));
    m_ref.add_css_class("flat");
    {
        let (s, p, tr_cb) = (state.clone(), menu_pop.clone(), trigger_refresh.clone());
        m_ref.connect_clicked(move |_| {
            p.popdown();
            let mut st = s.borrow_mut();
            let lang = st.lang;
            st.send("refresh", json!({}));
            st.notify("info", tr(lang, "menu.refresh_toast"));
            drop(st);
            tr_cb();
        });
    }
    let m_prefs = gtk4::Button::with_label(tr(init_lang, "menu.preferences"));
    m_prefs.add_css_class("flat");
    {
        let (s, win, p, tr_cb, rf) = (
            state.clone(),
            window.clone(),
            menu_pop.clone(),
            trigger_refresh.clone(),
            restart_fn.clone(),
        );
        m_prefs.connect_clicked(move |_| {
            p.popdown();
            settings::present_preferences(&s, &win, &tr_cb, &rf);
        });
    }
    let m_about = gtk4::Button::with_label(tr(init_lang, "menu.about"));
    m_about.add_css_class("flat");
    {
        let (s, win, p) = (state.clone(), window.clone(), menu_pop.clone());
        m_about.connect_clicked(move |_| {
            p.popdown();
            settings::present_about(&win, s.borrow().lang);
        });
    }
    menu_box.append(&m_ref);
    menu_box.append(&m_prefs);
    menu_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    menu_box.append(&m_about);
    menu_pop.set_child(Some(&menu_box));
    menu_btn.set_popover(Some(&menu_pop));

    bar.pack_end(&menu_btn);
    bar.pack_end(&prefs_btn);
    bar.pack_end(&update_pill);
    bar.pack_end(&dpi_pill);

    HeaderWidgets {
        bar,
        nav_stack,
        nav_pages,
        rules_nav_page,
        profile_btn,
        profile_btn_box,
        profile_pop,
        profile_pop_box,
        dpi_pill,
        update_pill,
        prefs_btn,
        menu_btn,
        m_ref,
        m_prefs,
        m_about,
    }
}

fn attach_keyboard_controller(
    window: &adw::ApplicationWindow,
    state: &SharedState,
    trigger_refresh: &RefreshFn,
) {
    let key_ctrl = gtk4::EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let (st, tr_cb, win) = (state.clone(), trigger_refresh.clone(), window.clone());
        key_ctrl.connect_key_pressed(move |_, keyval, keycode, mods| {
            let (recording, cap_binding, cap_step) = {
                let s = st.borrow();
                (s.recording, s.capture_binding, s.capture_step)
            };

            if !recording && !cap_binding && cap_step.is_none() {
                if keyval == gdk::Key::F11 {
                    if win.is_fullscreen() {
                        win.unfullscreen();
                    } else {
                        win.fullscreen();
                    }
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }

            if keyval == gdk::Key::Escape && mods.is_empty() {
                let mut s = st.borrow_mut();
                s.recording = false;
                s.capture_binding = false;
                s.capture_step = None;
                s.record_keys.clear();
                drop(s);
                tr_cb();
                return glib::Propagation::Stop;
            }

            if cap_binding {
                if let Some(combo) = gdk_key_combo(keyval, mods) {
                    let btn_idx = {
                        let mut s = st.borrow_mut();
                        s.capture_binding = false;
                        s.selected_button
                    };
                    let w: gtk4::Widget = win.clone().upcast();
                    assign_binding_to(&st, &w, btn_idx, format!("key:{combo}"), &tr_cb);
                }
                return glib::Propagation::Stop;
            }

            if let Some(step_i) = cap_step {
                if let Some(combo) = gdk_key_combo(keyval, mods) {
                    let mut s = st.borrow_mut();
                    if let Some(arr) = s.active_macro_steps_mut()
                        && step_i < arr.len()
                    {
                        arr[step_i]["args"]["combo"] = json!(combo);
                        s.macro_dirty = true;
                    }
                    s.capture_step = None;
                    drop(s);
                    tr_cb();
                }
                return glib::Propagation::Stop;
            }

            if recording {
                if let Some(kname) = gdk_key_name(keyval) {
                    let mut s = st.borrow_mut();
                    if let std::collections::hash_map::Entry::Vacant(e) =
                        s.record_keys.entry(keycode)
                    {
                        e.insert(kname.clone());
                        let now = Instant::now();
                        let elapsed_ms = s
                            .record_at
                            .map(|prev| prev.elapsed().as_millis().min(10000) as u64)
                            .unwrap_or(0);
                        s.record_at = Some(now);
                        let (use_std, std_ms) = s
                            .macro_draft
                            .as_ref()
                            .map(|d| {
                                (
                                    d["use_standard_delay"].as_bool().unwrap_or(false),
                                    d["standard_delay_ms"].as_u64().unwrap_or(50),
                                )
                            })
                            .unwrap_or((false, 50));
                        if let Some(arr) = s.active_macro_steps_mut() {
                            if !arr.is_empty() {
                                let delay = if use_std { std_ms } else { elapsed_ms };
                                if delay >= 8 {
                                    arr.push(json!({"kind": "delay", "args": {"ms": delay}}));
                                }
                            }
                            arr.push(json!({"kind": "key-down", "args": {"combo": kname}}));
                            s.macro_dirty = true;
                        }
                        drop(s);
                        tr_cb();
                    }
                }
                return glib::Propagation::Stop;
            }

            glib::Propagation::Proceed
        });
    }
    {
        let (st, tr_cb) = (state.clone(), trigger_refresh.clone());
        key_ctrl.connect_key_released(move |_, _, keycode, _| {
            if !st.borrow().recording {
                return;
            }
            let mut s = st.borrow_mut();
            if let Some(kname) = s.record_keys.remove(&keycode) {
                let now = Instant::now();
                let elapsed_ms = s
                    .record_at
                    .map(|prev| prev.elapsed().as_millis().min(10000) as u64)
                    .unwrap_or(0);
                s.record_at = Some(now);
                let (use_std, std_ms) = s
                    .macro_draft
                    .as_ref()
                    .map(|d| {
                        (
                            d["use_standard_delay"].as_bool().unwrap_or(false),
                            d["standard_delay_ms"].as_u64().unwrap_or(50),
                        )
                    })
                    .unwrap_or((false, 50));
                if let Some(arr) = s.active_macro_steps_mut() {
                    let delay = if use_std { std_ms } else { elapsed_ms };
                    if delay >= 8 {
                        arr.push(json!({"kind": "delay", "args": {"ms": delay}}));
                    }
                    arr.push(json!({"kind": "key-up", "args": {"combo": kname}}));
                    s.macro_dirty = true;
                }
                drop(s);
                tr_cb();
            }
        });
    }
    window.add_controller(key_ctrl);
}

fn build_ui(app: &adw::Application, initial_tab: String) {
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

    let provider = gtk4::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gdk::Display::default() {
        ensure_app_icon(&display);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let state = AppState::new(initial_tab);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("G502 Hub")
        .default_width(1360)
        .default_height(840)
        .width_request(1040)
        .height_request(660)
        .build();

    let toast_overlay = adw::ToastOverlay::new();
    let toolbar_view = adw::ToolbarView::new();
    toast_overlay.set_child(Some(&toolbar_view));
    window.set_content(Some(&toast_overlay));

    let refresh_slot: RefreshSlot = Rc::new(RefCell::new(None));
    let trigger_refresh: RefreshFn = {
        let slot = refresh_slot.clone();
        Rc::new(move || {
            if let Some(f) = slot.borrow().as_ref() {
                f();
            }
        })
    };

    let restart_fn: RestartFn = {
        let (st, win, tr_cb) = (state.clone(), window.clone(), trigger_refresh.clone());
        Rc::new(move |bin: PathBuf, stop_daemon: bool| {
            if stop_daemon {
                let _ = ipc::request("stop", json!({}));
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(2)
                    && ipc::request("ping", json!({})).is_ok()
                {
                    std::thread::sleep(Duration::from_millis(40));
                }
            }
            let (tab, lang) = {
                let s = st.borrow();
                (s.tab.clone(), s.lang)
            };
            if std::process::Command::new(&bin)
                .args(["--page", &tab])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
            {
                win.close();
            } else {
                st.borrow_mut()
                    .notify("info", tr(lang, "app.updated_restart_notice"));
                tr_cb();
            }
        })
    };

    let hdr = build_header(&state, &window, &trigger_refresh, &restart_fn);
    toolbar_view.add_top_bar(&hdr.bar);

    let err_banner = adw::Banner::new("");
    err_banner.set_revealed(false);
    {
        let (s, tr_cb) = (state.clone(), trigger_refresh.clone());
        err_banner.connect_button_clicked(move |_| {
            let mut st = s.borrow_mut();
            st.write_failed = false;
            st.apply_profile();
            drop(st);
            tr_cb();
        });
    }
    toolbar_view.add_top_bar(&err_banner);

    // Espace de travail principal
    let workspace_stack = gtk4::Stack::new();
    workspace_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    workspace_stack.set_transition_duration(140);
    workspace_stack.set_hexpand(true);
    workspace_stack.set_vexpand(true);
    toolbar_view.set_content(Some(&workspace_stack));

    // Vue Split : Inspecteur gauche + Souris G502 à droite
    let split_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    let insp_scroll = gtk4::ScrolledWindow::new();
    insp_scroll.add_css_class("inspector-pane");
    insp_scroll.set_hscrollbar_policy(gtk4::PolicyType::Never);
    insp_scroll.set_size_request(395, -1);
    insp_scroll.set_vexpand(true);

    let insp_stack = gtk4::Stack::new();
    insp_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    insp_stack.set_transition_duration(120);
    insp_scroll.set_child(Some(&insp_stack));

    let buttons_page = Rc::new(ButtonsPage::new(state.clone(), trigger_refresh.clone()));
    let sens_page = Rc::new(SensitivityPage::new(state.clone(), trigger_refresh.clone()));
    let light_page = Rc::new(LightingPage::new());
    let offline_status = adw::StatusPage::new();
    offline_status.set_icon_name(Some(APP_ID));

    insp_stack.add_named(&buttons_page.root, Some("buttons"));
    insp_stack.add_named(&sens_page.root, Some("sens"));
    insp_stack.add_named(&light_page.root, Some("light"));
    insp_stack.add_named(&offline_status, Some("offline"));

    let on_drop_assign: Rc<dyn Fn(usize, String)> = {
        let (s, win, tr_cb) = (
            state.clone(),
            window.clone().upcast::<gtk4::Widget>(),
            trigger_refresh.clone(),
        );
        Rc::new(move |btn_idx, payload| assign_binding_to(&s, &win, btn_idx, payload, &tr_cb))
    };
    let mouse_stage = Rc::new(MouseStage::new(
        state.clone(),
        trigger_refresh.clone(),
        on_drop_assign,
    ));

    split_box.append(&insp_scroll);
    split_box.append(&mouse_stage.root);
    workspace_stack.add_named(&split_box, Some("split"));

    let macros_page = Rc::new(MacrosPage::new(state.clone(), trigger_refresh.clone()));
    let profiles_page = Rc::new(ProfilesPage::new());
    let rules_page = Rc::new(RulesPage::new());
    workspace_stack.add_named(&macros_page.root, Some("macros"));
    workspace_stack.add_named(&profiles_page.root, Some("profiles"));
    workspace_stack.add_named(&rules_page.root, Some("rules"));

    // Synchronisation ViewSwitcher -> state.tab
    let syncing_nav = Rc::new(Cell::new(false));
    {
        let (s, tr_cb, sn) = (state.clone(), trigger_refresh.clone(), syncing_nav.clone());
        hdr.nav_stack
            .connect_visible_child_name_notify(move |ns| {
                if sn.get() {
                    return;
                }
                if let Some(name) = ns.visible_child_name() {
                    let mut st = s.borrow_mut();
                    if st.tab != name.as_str() {
                        st.tab = name.to_string();
                        st.capture_binding = false;
                        st.capture_step = None;
                        st.recording = false;
                        st.editing_rule = false;
                        st.selected_macro_step = None;
                        drop(st);
                        tr_cb();
                    }
                }
            });
    }

    // Rafraîchissement global
    let last_pm_sig: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    let win_widget: gtk4::Widget = window.clone().upcast();
    let do_refresh: RefreshFn = {
        let state = state.clone();
        let tr_cb = trigger_refresh.clone();
        let win = window.clone();
        let mouse_stage = mouse_stage.clone();
        Rc::new(move || {
            let (
                tab,
                lang,
                connected,
                slot,
                snap_slot,
                dpi_idx,
                dirty,
                pending,
                write_failed,
                status_msg,
                profiles,
                service_ahead,
                service_ver,
                upd_info,
                has_active_rule,
                toasts,
            ) = {
                let mut st = state.borrow_mut();
                let toasts = std::mem::take(&mut st.pending_toasts);
                (
                    st.tab.clone(),
                    st.lang,
                    st.snap.connected,
                    st.slot,
                    st.snap.slot,
                    st.dpi_after_write.unwrap_or(st.snap.dpi_index),
                    st.dirty,
                    st.pending_write,
                    st.write_failed,
                    st.status_message.clone(),
                    st.snap.profiles.clone(),
                    st.service_ahead(),
                    st.snap.service_version.clone(),
                    st.effective_update(),
                    st.snap.active_rule.is_some(),
                    toasts,
                )
            };

            for t_msg in toasts {
                let toast = adw::Toast::new(&t_msg.text);
                toast.set_timeout(if t_msg.tone == "error" { 5 } else { 3 });
                toast_overlay.add_toast(toast);
            }

            // Textes dynamiques d'en-tête et onglets
            for &(_, label_key, ref page) in &hdr.nav_pages {
                let want = tr(lang, label_key);
                if page.title().as_deref() != Some(want) {
                    page.set_title(Some(want));
                }
            }
            hdr.dpi_pill
                .set_tooltip_text(Some(tr(lang, "menu.dpi_tooltip")));
            hdr.prefs_btn
                .set_tooltip_text(Some(tr(lang, "menu.prefs_tooltip")));
            hdr.menu_btn
                .set_tooltip_text(Some(tr(lang, "menu.main_tooltip")));
            hdr.m_ref.set_label(tr(lang, "menu.refresh_mouse"));
            hdr.m_prefs.set_label(tr(lang, "menu.preferences"));
            hdr.m_about.set_label(tr(lang, "menu.about"));
            err_banner.set_button_label(Some(tr(lang, "menu.retry")));
            offline_status.set_title(tr(lang, "app.waiting_title"));
            offline_status.set_description(Some(tr(lang, "app.waiting_desc")));

            if hdr.nav_stack.visible_child_name().as_deref() != Some(tab.as_str()) {
                syncing_nav.set(true);
                hdr.nav_stack.set_visible_child_name(&tab);
                syncing_nav.set(false);
            }
            if let Some(rp) = &hdr.rules_nav_page {
                rp.set_needs_attention(has_active_rule);
            }

            if write_failed {
                err_banner.set_title(&status_msg);
                err_banner.set_revealed(true);
            } else {
                err_banner.set_revealed(false);
            }

            if service_ahead {
                hdr.update_pill.set_label(&tr_fmt(
                    lang,
                    "app.restart_version",
                    &[("ver", &service_ver)],
                ));
                hdr.update_pill.set_visible(true);
            } else if let Some(u) = &upd_info {
                hdr.update_pill.set_label(&tr_fmt(
                    lang,
                    "app.update_version",
                    &[("ver", &u.latest_version)],
                ));
                hdr.update_pill.set_visible(true);
            } else {
                hdr.update_pill.set_visible(false);
            }

            if connected && let Some(p) = profiles.get(snap_slot.saturating_sub(1)) {
                let dpi = p.dpi.get(dpi_idx).copied().unwrap_or(800);
                hdr.dpi_pill.set_label(&format!("{dpi} DPI"));
                hdr.dpi_pill.set_visible(true);
            } else {
                hdr.dpi_pill.set_visible(false);
            }

            // Sélecteur de profil
            hdr.profile_btn.set_sensitive(connected && !dirty && !pending);
            let pm_sig = format!(
                "{:?}|{slot}|{connected}|{:?}",
                lang,
                profiles
                    .iter()
                    .map(|p| (&p.name, p.leds.get(1).map(|l| (l.effect, l.color))))
                    .collect::<Vec<_>>()
            );
            if *last_pm_sig.borrow() != pm_sig {
                *last_pm_sig.borrow_mut() = pm_sig;
                clear_box(&hdr.profile_btn_box);
                if connected && let Some(active_p) = profiles.get(slot.saturating_sub(1)) {
                    let pname = profile_display_name(lang, active_p, slot);
                    hdr.profile_btn_box
                        .append(&color_dot(profile_led_rgb(active_p), 9));
                    hdr.profile_btn_box
                        .append(&gtk4::Label::new(Some(&format!("P{slot} · {pname} ▾"))));
                } else {
                    hdr.profile_btn_box
                        .append(&gtk4::Label::new(Some(tr(lang, "app.offline"))));
                }

                clear_box(&hdr.profile_pop_box);
                let pop_title = gtk4::Label::new(Some(tr(lang, "app.onboard_profiles")));
                pop_title.set_xalign(0.0);
                pop_title.add_css_class("caption-upper");
                pop_title.set_margin_start(6);
                pop_title.set_margin_bottom(4);
                hdr.profile_pop_box.append(&pop_title);

                for (i, p) in profiles.iter().enumerate() {
                    let s_num = i + 1;
                    let b = gtk4::Button::new();
                    b.add_css_class("flat");
                    if s_num == slot {
                        b.add_css_class("assign-row-active");
                    }
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    row.append(&color_dot(profile_led_rgb(p), 9));
                    let lbl = gtk4::Label::new(Some(&format!(
                        "P{s_num} · {}",
                        profile_display_name(lang, p, s_num)
                    )));
                    lbl.set_xalign(0.0);
                    lbl.set_hexpand(true);
                    row.append(&lbl);
                    if s_num == slot {
                        row.append(&gtk4::Image::from_icon_name("object-select-symbolic"));
                    }
                    b.set_child(Some(&row));

                    let (s_c, tr_c, pop_c) =
                        (state.clone(), tr_cb.clone(), hdr.profile_pop.clone());
                    b.connect_clicked(move |_| {
                        pop_c.popdown();
                        let mut st = s_c.borrow_mut();
                        st.slot = s_num;
                        st.load_draft();
                        st.send("activate", json!({"slot": s_num}));
                        drop(st);
                        tr_c();
                    });
                    hdr.profile_pop_box.append(&b);
                }
            }

            // Routage espace actif
            match tab.as_str() {
                "macros" => {
                    workspace_stack.set_visible_child_name("macros");
                    macros_page.refresh(&state, &win_widget, &tr_cb);
                }
                "profiles" => {
                    workspace_stack.set_visible_child_name("profiles");
                    profiles_page.refresh(&state, &win, &tr_cb);
                }
                "rules" => {
                    workspace_stack.set_visible_child_name("rules");
                    rules_page.refresh(&state, &tr_cb);
                }
                _ => {
                    workspace_stack.set_visible_child_name("split");
                    if !connected {
                        insp_stack.set_visible_child_name("offline");
                    } else {
                        insp_stack.set_visible_child_name(&tab);
                        match tab.as_str() {
                            "buttons" => buttons_page.refresh(&state, &win_widget, &tr_cb),
                            "sens" => sens_page.refresh(&state, &tr_cb),
                            "light" => light_page.refresh(&state, &tr_cb),
                            _ => {}
                        }
                    }
                    mouse_stage.refresh(&state, &tr_cb);
                }
            }
        })
    };

    *refresh_slot.borrow_mut() = Some(do_refresh.clone());
    attach_keyboard_controller(&window, &state, &trigger_refresh);

    // Fermeture propre
    {
        let (st, tr_cb) = (state.clone(), trigger_refresh.clone());
        window.connect_close_request(move |_| {
            let mut s = st.borrow_mut();
            if s.dirty || s.pending_write {
                s.close_after_save = true;
                if !s.pending_write && !s.write_failed {
                    s.apply_profile();
                }
                drop(s);
                tr_cb();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }

    // Boucle 33 ms (IPC + animations LED)
    {
        let (st, tr_cb, mouse, win, rf) = (
            state.clone(),
            trigger_refresh.clone(),
            mouse_stage.clone(),
            window.clone(),
            restart_fn.clone(),
        );
        glib::timeout_add_local(Duration::from_millis(33), move || {
            let (changed, restart_bin, should_close, animate_canvas) = {
                let mut s = st.borrow_mut();
                let (c, r) = s.poll();
                let close = s.close_after_save && !s.dirty && !s.pending_write && !s.write_failed;
                let anim = s.snap.connected
                    && matches!(s.tab.as_str(), "buttons" | "sens" | "light")
                    && (s.snap.colors.is_some()
                        || s.draft
                            .as_ref()
                            .is_some_and(|p| p.leds.iter().any(|l| [3, 10].contains(&l.effect))));
                (c, r, close, anim)
            };
            if let Some(bin) = restart_bin {
                rf(bin, true);
                return glib::ControlFlow::Break;
            }
            if should_close {
                win.close();
                return glib::ControlFlow::Break;
            }
            if changed {
                tr_cb();
            } else if animate_canvas {
                mouse.canvas.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }

    window.present();
    do_refresh();
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    if args.iter().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("g502-hub {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().skip(1).any(|a| a == "--update-demo") {
        updater::run_cli_demo();
        return;
    }
    if args.iter().skip(1).any(|a| a == "--check-update") {
        if updater::run_cli_check().is_err() {
            std::process::exit(1);
        }
        return;
    }
    if args.iter().skip(1).any(|a| a == "--update" || a == "-u") {
        if let Err(e) = updater::run_cli_update() {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }

    if let Err(e) = ensure_daemon() {
        eprintln!("Warning: could not reach g502-hubd on startup: {e:#}");
    }
    if args.iter().any(|a| a == "--background") {
        return;
    }

    let initial_tab = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "buttons".into());

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| build_ui(app, initial_tab.clone()));
    app.run_with_args(&args[..1]);
}
