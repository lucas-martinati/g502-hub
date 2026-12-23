//! État applicatif et worker IPC non bloquant pour G502 Hub.
use crate::i18n::{Lang, LangPref, tr, tr_fmt};
use g502_hub::{
    config, desktop, input, ipc,
    model::{Led, Profile},
    parity,
    service::Snapshot,
    updater::{self, UpdateInfo},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

pub const BUTTON_SHORT_TAGS: &[&str] = &[
    "G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "›", "‹",
];

#[derive(Clone)]
pub struct UpdateProgress {
    pub detail: String,
    pub fraction: f64,
}

pub enum Reply {
    Snapshot(Box<Result<Snapshot, String>>),
    Action {
        method: String,
        result: Result<Value, String>,
    },
    Photo(Result<String, String>),
    Access(Result<String, String>),
    UpdateProgress(UpdateProgress),
    UpdateDone(Result<PathBuf, String>),
}

pub struct Toast {
    pub tone: &'static str,
    pub text: String,
}

pub struct AppState {
    pub snap: Snapshot,
    pub settings: Value,
    pub typing: HashMap<char, (u8, u16)>,
    pub tx: Sender<(String, Value)>,
    pub rep_tx: Sender<Reply>,
    pub rx: Receiver<Reply>,

    pub tab: String,
    pub lang_pref: LangPref,
    pub lang: Lang,
    pub slot: usize,
    pub draft: Option<Profile>,
    pub bindings: [Vec<String>; 2],
    pub dirty: bool,
    pub dirty_at: Option<Instant>,
    pub pending_write: bool,
    pub write_failed: bool,
    pub dpi_after_write: Option<usize>,

    pub selected_button: usize,
    pub layer: usize,
    pub button_category: usize,
    pub button_search: String,
    pub capture_binding: bool,

    pub light_mode: usize,
    pub light_zone: usize,
    pub same_zones: bool,

    pub selected_macro_id: Option<String>,
    pub macro_draft: Option<Value>,
    pub macro_dirty: bool,
    pub macro_phase: usize,
    pub selected_macro_step: Option<usize>,
    pub recording: bool,
    pub record_keys: HashMap<u32, String>,
    pub record_at: Option<Instant>,
    pub capture_step: Option<usize>,

    pub editing_rule: bool,
    pub rule_draft: Value,
    pub games: Vec<Value>,
    pub prefixes: Vec<Value>,
    pub gsi: Value,
    pub seen_apps: Vec<String>,
    pub seen_media: Vec<String>,
    pub screen_preview: Option<Vec<u8>>,

    pub photo_revision: u64,
    pub photo_job: Option<Instant>,
    pub access_job: bool,
    pub update_checking: bool,
    pub update_checked: Option<UpdateInfo>,
    pub update_error: Option<String>,
    pub update_progress: Option<UpdateProgress>,
    pub update_installing: bool,
    pub status_message: String,
    pub status_failed: bool,
    pub pending_toasts: Vec<Toast>,

    pub last_settings_send: Option<Instant>,
    pub last_led_preview: Option<Instant>,
    pub dpi_preview_pending: Option<u16>,
    pub dpi_preview_sent_at: Option<Instant>,
    pub dpi_live_ok: bool,
    pub last_poll: Instant,
    pub close_after_save: bool,
    pub state_rev: u64,
}

pub type SharedState = Rc<RefCell<AppState>>;

impl AppState {
    pub fn new(initial_tab: String) -> SharedState {
        let (cmd_tx, cmd_rx) = mpsc::channel::<(String, Value)>();
        let (rep_tx, rep_rx) = mpsc::channel::<Reply>();
        let worker_rep = rep_tx.clone();
        thread::spawn(move || {
            for (method, args) in cmd_rx {
                let res = ipc::request(&method, args).map_err(|e| format!("{e:#}"));
                if method == "snapshot" {
                    let parsed = res.and_then(|v| {
                        serde_json::from_value::<Snapshot>(v).map_err(|e| e.to_string())
                    });
                    let _ = worker_rep.send(Reply::Snapshot(Box::new(parsed)));
                } else {
                    let _ = worker_rep.send(Reply::Action {
                        method,
                        result: res,
                    });
                }
            }
        });

        let settings = config::load().unwrap_or_else(|_| json!({}));
        let lang_pref = settings["ui_lang"]
            .as_str()
            .map(LangPref::from_code)
            .unwrap_or(LangPref::Auto);
        let lang = lang_pref.resolve();
        let typing = input::typing_table(&input::layout()).unwrap_or_default();
        let tab = match initial_tab.as_str() {
            "buttons" | "sens" | "light" | "macros" | "profiles" | "rules" => initial_tab,
            _ => "buttons".into(),
        };

        let st = Self {
            snap: Snapshot::default(),
            settings,
            typing,
            tx: cmd_tx,
            rep_tx,
            rx: rep_rx,
            tab,
            lang_pref,
            lang,
            slot: 1,
            draft: None,
            bindings: [vec![], vec![]],
            dirty: false,
            dirty_at: None,
            pending_write: false,
            write_failed: false,
            dpi_after_write: None,
            selected_button: 0,
            layer: 0,
            button_category: 0,
            button_search: String::new(),
            capture_binding: false,
            light_mode: 0,
            light_zone: 1,
            same_zones: false,
            selected_macro_id: None,
            macro_draft: None,
            macro_dirty: false,
            macro_phase: 0,
            selected_macro_step: None,
            recording: false,
            record_keys: HashMap::new(),
            record_at: None,
            capture_step: None,
            editing_rule: false,
            rule_draft: json!({}),
            games: vec![],
            prefixes: vec![],
            gsi: json!({}),
            seen_apps: vec![],
            seen_media: vec![],
            screen_preview: None,
            photo_revision: 0,
            photo_job: None,
            access_job: false,
            update_checking: false,
            update_checked: None,
            update_error: None,
            update_progress: None,
            update_installing: false,
            status_message: tr(lang, "status.connecting").into(),
            status_failed: false,
            pending_toasts: vec![],
            last_settings_send: None,
            last_led_preview: None,
            dpi_preview_pending: None,
            dpi_preview_sent_at: None,
            dpi_live_ok: true,
            last_poll: Instant::now() - Duration::from_secs(5),
            close_after_save: false,
            state_rev: 1,
        };
        st.send("snapshot", json!({}));
        st.send("games", json!({}));
        st.send("bridge_prefixes", json!({}));
        st.send("gsi_status", json!({}));
        Rc::new(RefCell::new(st))
    }

    pub fn set_lang_pref(&mut self, pref: LangPref) {
        if self.lang_pref == pref {
            return;
        }
        self.lang_pref = pref;
        self.lang = pref.resolve();
        self.settings["ui_lang"] = json!(pref.code());
        self.send_settings_throttled(true);
    }

    pub fn bump(&mut self) {
        self.state_rev = self.state_rev.wrapping_add(1);
    }

    pub fn send(&self, method: &str, args: Value) {
        let _ = self.tx.send((method.to_string(), args));
    }

    pub fn notify(&mut self, tone: &'static str, text: impl Into<String>) {
        self.pending_toasts.push(Toast {
            tone,
            text: text.into(),
        });
    }

    pub fn dpi_range(&self) -> [u16; 3] {
        self.snap.dpi_range
    }

    pub fn load_draft(&mut self) {
        let Some(p) = self.snap.profiles.get(self.slot.saturating_sub(1)).cloned() else {
            self.draft = None;
            return;
        };
        self.bindings = [
            p.buttons.iter().map(|&b| input::describe_binding(b)).collect(),
            p.gshift.iter().map(|&b| input::describe_binding(b)).collect(),
        ];
        if p.leds.len() >= 2 && p.leds[0] == p.leds[1] {
            self.same_zones = true;
        }
        self.draft = Some(p);
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.dirty_at = Some(Instant::now());
        self.write_failed = false;
        self.status_failed = false;
        self.status_message = tr(self.lang, "status.saving").into();
        self.bump();
    }

    pub fn apply_profile(&mut self) {
        let Some(mut p) = self.draft.clone() else {
            return;
        };
        for (i, s) in self.bindings[0].iter().enumerate() {
            if i < p.buttons.len()
                && let Ok(raw) = input::binding(s)
            {
                p.buttons[i] = raw;
            }
        }
        for (i, s) in self.bindings[1].iter().enumerate() {
            if i < p.gshift.len()
                && let Ok(raw) = input::binding(s)
            {
                p.gshift[i] = raw;
            }
        }
        self.draft = Some(p.clone());
        self.dirty = false;
        self.dirty_at = None;
        self.pending_write = true;
        self.write_failed = false;
        self.status_failed = false;
        self.status_message = tr(self.lang, "status.writing").into();

        let mut args = json!({
            "slot": self.slot,
            "profile": p,
            "raw_buttons": self.bindings[0],
            "raw_gshift": self.bindings[1],
        });
        if let Some(idx) = self.dpi_after_write {
            args["dpi_index"] = json!(idx);
        }
        self.send("write_profile", args);
        self.bump();
    }

    pub fn send_settings_throttled(&mut self, force: bool) {
        let now = Instant::now();
        if !force
            && self
                .last_settings_send
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(80))
        {
            return;
        }
        self.last_settings_send = Some(now);
        self.send("settings", self.settings.clone());
        self.bump();
    }

    pub fn preview_led_throttled(&mut self, zone: usize, led: Led, force: bool) {
        let now = Instant::now();
        if !force
            && self
                .last_led_preview
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(50))
        {
            return;
        }
        self.last_led_preview = Some(now);
        self.send("preview_led", json!({"zone": zone, "led": led}));
    }

    pub fn preview_dpi(&mut self, dpi: u16) {
        if !self.snap.connected || !self.dpi_live_ok {
            return;
        }
        self.dpi_preview_pending = Some(dpi);
        self.flush_dpi_preview();
    }

    pub fn flush_dpi_preview(&mut self) {
        if !self.snap.connected || !self.dpi_live_ok {
            self.dpi_preview_pending = None;
            return;
        }
        let Some(dpi) = self.dpi_preview_pending else {
            return;
        };
        if self
            .dpi_preview_sent_at
            .is_some_and(|t| t.elapsed() < Duration::from_millis(40))
        {
            return;
        }
        self.dpi_preview_pending = None;
        self.dpi_preview_sent_at = Some(Instant::now());
        self.send("preview_dpi", json!({"dpi": dpi}));
    }

    pub fn active_macro_phase_key(&self) -> &'static str {
        let is_seq = self
            .macro_draft
            .as_ref()
            .and_then(|d| d["mode"].as_str())
            .is_some_and(|m| m == "sequence");
        if !is_seq {
            return "steps";
        }
        macro_phase_key(self.macro_phase)
    }

    pub fn active_macro_steps_mut(&mut self) -> Option<&mut Vec<Value>> {
        let key = self.active_macro_phase_key();
        let d = self.macro_draft.as_mut()?;
        if !d[key].is_array() {
            d[key] = json!([]);
        }
        d[key].as_array_mut()
    }

    pub fn set_active_dpi_index(&mut self, idx: usize) {
        self.dpi_after_write = Some(idx);
        self.send("dpi_index", json!({"index": idx}));
        self.bump();
    }

    pub fn set_live_lighting(&mut self, on: bool, effect: Option<&str>) {
        if !self.settings["live"].is_object() {
            self.settings["live"] = json!({"on": false, "effect": "wave", "options": {}});
        }
        self.settings["live"]["on"] = json!(on);
        let mut payload = json!({"on": on});
        if let Some(eff) = effect {
            self.settings["live"]["effect"] = json!(eff);
            payload["effect"] = json!(eff);
        }
        self.send("lighting", payload);
        self.bump();
    }

    pub fn trigger_photo_download(&mut self) {
        if self.photo_job.is_some() {
            return;
        }
        self.photo_job = Some(Instant::now());
        let rep_tx = self.rep_tx.clone();
        thread::spawn(move || {
            let _ = rep_tx.send(Reply::Photo(
                desktop::download_photo().map_err(|e| format!("{e:#}")),
            ));
        });
    }

    pub fn trigger_fix_access(&mut self) {
        if self.access_job {
            return;
        }
        self.access_job = true;
        let rep_tx = self.rep_tx.clone();
        thread::spawn(move || {
            let _ = rep_tx.send(Reply::Access(
                desktop::fix_access().map_err(|e| format!("{e:#}")),
            ));
        });
    }

    pub fn trigger_install_update(&mut self, info: UpdateInfo) {
        if self.update_installing {
            return;
        }
        self.update_installing = true;
        self.update_error = None;
        self.update_progress = Some(UpdateProgress {
            detail: format!("v{}", info.latest_version),
            fraction: 0.05,
        });
        let rep_tx = self.rep_tx.clone();
        thread::spawn(move || {
            let tx_p = rep_tx.clone();
            let res = updater::download_and_install_update(&info, move |done, total, frac| {
                let detail = match total {
                    Some(t) => format!(
                        "{} / {}",
                        updater::format_size(done),
                        updater::format_size(t)
                    ),
                    None => updater::format_size(done),
                };
                let _ = tx_p.send(Reply::UpdateProgress(UpdateProgress {
                    detail,
                    fraction: frac,
                }));
            })
            .map_err(|e| format!("{e:#}"));
            let _ = rep_tx.send(Reply::UpdateDone(res));
        });
    }

    pub fn service_ahead(&self) -> bool {
        let sv = self.snap.service_version.trim();
        !sv.is_empty() && updater::is_newer_version(sv, env!("CARGO_PKG_VERSION"))
    }

    pub fn effective_update(&self) -> Option<UpdateInfo> {
        let info = self
            .update_checked
            .clone()
            .or_else(|| self.snap.update.clone())?;
        if updater::is_newer_version(&info.latest_version, env!("CARGO_PKG_VERSION")) {
            Some(info)
        } else {
            None
        }
    }

    pub fn poll(&mut self) -> (bool, Option<PathBuf>) {
        let mut changed = false;
        let mut restart_bin = None;

        while let Ok(rep) = self.rx.try_recv() {
            changed = true;
            self.handle_reply(rep, &mut restart_bin);
        }

        if self.dirty
            && !self.pending_write
            && !self.write_failed
            && self
                .dirty_at
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(260))
        {
            self.apply_profile();
            changed = true;
        }

        self.flush_dpi_preview();

        let want_preview = self.tab == "light"
            && self.settings["live"]["on"].as_bool().unwrap_or(false)
            && self.settings["live"]["effect"].as_str() == Some("screen");
        let interval = if !self.snap.connected {
            Duration::from_millis(1600)
        } else if want_preview {
            Duration::from_millis(180)
        } else {
            Duration::from_millis(900)
        };
        if self.last_poll.elapsed() >= interval {
            self.last_poll = Instant::now();
            self.send(
                "snapshot",
                json!({
                    "watch_context": self.tab == "rules",
                    "want_preview": want_preview,
                }),
            );
        }

        (changed, restart_bin)
    }

    fn handle_reply(&mut self, rep: Reply, restart_bin: &mut Option<PathBuf>) {
        match rep {
            Reply::Snapshot(res) => self.handle_snapshot(*res),
            Reply::Action { method, result } => self.handle_action(&method, result),
            Reply::Photo(res) => {
                self.photo_job = None;
                match res {
                    Ok(_) => {
                        self.photo_revision += 1;
                        self.notify("success", tr(self.lang, "status.photo_downloaded"));
                    }
                    Err(e) => self.notify("error", e),
                }
                self.bump();
            }
            Reply::Access(res) => {
                self.access_job = false;
                match res {
                    Ok(msg) => {
                        self.notify("success", msg);
                        self.send("refresh", json!({}));
                    }
                    Err(e) => self.notify("error", e),
                }
                self.bump();
            }
            Reply::UpdateProgress(p) => {
                self.update_progress = Some(p);
                self.bump();
            }
            Reply::UpdateDone(res) => {
                self.update_installing = false;
                self.update_progress = None;
                match res {
                    Ok(bin) => *restart_bin = Some(bin),
                    Err(e) => {
                        self.update_error = Some(e.clone());
                        let msg = tr_fmt(self.lang, "status.update_failed", &[("err", &e)]);
                        self.notify("error", msg);
                    }
                }
                self.bump();
            }
        }
    }

    fn handle_snapshot(&mut self, res: Result<Snapshot, String>) {
        match res {
            Ok(s) => {
                let was_connected = self.snap.connected;
                let slot_changed = s.slot != self.snap.slot;
                if !s.context.app.is_empty() {
                    parity::remember(&mut self.seen_apps, &s.context.app);
                }
                for m in &s.context.media {
                    let label = if !m.title.is_empty() {
                        &m.title
                    } else {
                        &m.player
                    };
                    if !label.is_empty() {
                        parity::remember(&mut self.seen_media, label);
                    }
                }
                if !self.editing_rule && !self.macro_dirty {
                    self.settings = s.settings.clone();
                }
                if !was_connected && s.settings["live"]["on"].as_bool().unwrap_or(false) {
                    self.light_mode = 1;
                }
                if !was_connected && s.connected {
                    self.dpi_live_ok = true;
                }
                self.screen_preview = s
                    .screen_preview
                    .as_deref()
                    .and_then(|hex| g502_hub::model::unhex(hex).ok())
                    .filter(|b| b.len() >= 32 * 18 * 3);
                self.snap = s;
                if self.snap.connected {
                    if !was_connected
                        || (!self.dirty && !self.pending_write && slot_changed)
                        || self.draft.is_none()
                    {
                        self.slot = self.snap.slot.max(1);
                        self.load_draft();
                    }
                    if !self.dirty && !self.pending_write && !self.write_failed {
                        self.status_failed = false;
                        self.status_message = tr(self.lang, "status.ready").into();
                    }
                } else {
                    self.status_message = tr(self.lang, "status.disconnected").into();
                }
            }
            Err(e) => {
                self.snap.connected = false;
                self.status_failed = true;
                self.status_message =
                    tr_fmt(self.lang, "status.service_unavailable", &[("err", &e)]);
            }
        }
        self.bump();
    }

    fn handle_action(&mut self, method: &str, result: Result<Value, String>) {
        match method {
            "write_profile" => {
                self.pending_write = false;
                match result {
                    Ok(_) => {
                        self.write_failed = false;
                        self.status_failed = false;
                        self.dpi_after_write = None;
                        self.status_message = tr(self.lang, "status.saved").into();
                        self.send("snapshot", json!({}));
                    }
                    Err(e) => {
                        self.write_failed = true;
                        self.status_failed = true;
                        let msg = tr_fmt(self.lang, "status.write_failed", &[("err", &e)]);
                        self.status_message = msg.clone();
                        self.notify("error", msg);
                    }
                }
            }
            "games" => {
                if let Ok(v) = result
                    && let Some(arr) = v.as_array()
                {
                    self.games = arr.clone();
                }
            }
            "bridge_prefixes" => {
                if let Ok(v) = result
                    && let Some(arr) = v.as_array()
                {
                    self.prefixes = arr.clone();
                }
            }
            "gsi_status" => {
                if let Ok(v) = result {
                    self.gsi = v;
                }
            }
            "check_update" => {
                self.update_checking = false;
                match result {
                    Ok(v) => {
                        self.update_error = None;
                        if let Ok(info) = serde_json::from_value::<UpdateInfo>(v)
                            && updater::is_newer_version(
                                &info.latest_version,
                                env!("CARGO_PKG_VERSION"),
                            )
                        {
                            let msg = tr_fmt(
                                self.lang,
                                "status.update_available",
                                &[("ver", &info.latest_version)],
                            );
                            self.notify("info", msg);
                            self.update_checked = Some(info);
                        } else {
                            self.update_checked = None;
                            self.notify("success", tr(self.lang, "status.up_to_date"));
                        }
                    }
                    Err(e) => {
                        self.update_error = Some(e.clone());
                        let msg = tr_fmt(self.lang, "status.update_check_failed", &[("err", &e)]);
                        self.notify("error", msg);
                    }
                }
            }
            "save_macro" | "delete_macro" | "assign_macro" | "assign_toggle" | "activate"
            | "copy_profile"
            | "reset_profile" | "profile_enabled" | "import_profile" | "restore" | "refresh" => {
                match result {
                    Ok(_) => self.send("snapshot", json!({})),
                    Err(e) => self.notify("error", e),
                }
            }
            "backup" | "export_profile" => match result {
                Ok(v) => {
                    let p = v.as_str().unwrap_or("");
                    let msg = tr_fmt(self.lang, "status.saved_path", &[("path", p)]);
                    self.notify("success", msg);
                }
                Err(e) => self.notify("error", e),
            },
            "bridge_install" | "bridge_remove" | "install_gsi" | "remove_gsi" => match result {
                Ok(v) => {
                    let msg = v.as_str().unwrap_or(tr(self.lang, "status.done"));
                    self.notify("success", msg);
                    self.send("bridge_prefixes", json!({}));
                    self.send("gsi_status", json!({}));
                }
                Err(e) => self.notify("error", e),
            },
            "preview_dpi" => {
                if let Err(e) = result
                    && e.contains("HID++ error 05")
                {
                    self.dpi_live_ok = false;
                    self.dpi_preview_pending = None;
                }
            }
            _ => {
                if let Err(e) = result {
                    self.notify("error", e);
                }
            }
        }
        self.bump();
    }
}

pub fn macro_phase_key(phase: usize) -> &'static str {
    match phase {
        1 => "hold_steps",
        2 => "release_steps",
        _ => "steps",
    }
}

pub fn make_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("m{:x}", nanos & 0xffff_ffff_ffff)
}

pub fn new_macro_for(lang: Lang) -> Value {
    json!({
        "id": make_id(),
        "name": tr(lang, "macros.default_name"),
        "mode": "once",
        "target": "app",
        "repeat_ms": 50,
        "use_standard_delay": true,
        "standard_delay_ms": 50,
        "steps": []
    })
}

pub fn profile_display_name(lang: Lang, p: &Profile, slot: usize) -> String {
    p.name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| tr_fmt(lang, "profiles.default_name", &[("n", &slot.to_string())]))
}

pub fn default_led(rgb: [u8; 3]) -> Led {
    Led::fixed(rgb)
}
