//! État applicatif, worker IPC non bloquant et traductions françaises pour G502 Hub (GTK4 + libadwaita).
use g502_hub::{
    config, desktop, input, ipc,
    model::{self, Led, Profile},
    parity,
    service::Snapshot,
    updater::{self, UpdateInfo},
};
use gtk4::gdk;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Fr,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangPref {
    Auto,
    Fr,
    En,
}

pub fn detect_system_lang() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("c") || trimmed.eq_ignore_ascii_case("posix") {
                continue;
            }
            let first = trimmed.split(':').next().unwrap_or(trimmed).to_lowercase();
            if first.starts_with("fr") {
                return Lang::Fr;
            }
            return Lang::En;
        }
    }
    Lang::En
}

impl LangPref {
    pub fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fr => "fr",
            Self::En => "en",
        }
    }
    pub fn from_code(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "fr" => Self::Fr,
            "en" => Self::En,
            _ => Self::Auto,
        }
    }
    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => detect_system_lang(),
            Self::Fr => Lang::Fr,
            Self::En => Lang::En,
        }
    }
}

pub fn t<'a>(lang: Lang, fr: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Fr => fr,
        Lang::En => en,
    }
}

pub const BUTTON_NAMES_FR: &[&str] = &[
    "Clic gauche",
    "Clic droit",
    "Clic molette",
    "Précédent (G4)",
    "Suivant (G5)",
    "DPI Shift (G6)",
    "DPI − (G7)",
    "DPI + (G8)",
    "Profil (G9)",
    "Inclinaison droite",
    "Inclinaison gauche",
];

pub const BUTTON_NAMES_EN: &[&str] = &[
    "Left Click",
    "Right Click",
    "Middle Click",
    "Back (G4)",
    "Forward (G5)",
    "DPI Shift (G6)",
    "DPI − (G7)",
    "DPI + (G8)",
    "Profile (G9)",
    "Wheel Right",
    "Wheel Left",
];

pub fn button_name(lang: Lang, idx: usize) -> &'static str {
    match lang {
        Lang::Fr => BUTTON_NAMES_FR.get(idx).copied().unwrap_or("Bouton"),
        Lang::En => BUTTON_NAMES_EN.get(idx).copied().unwrap_or("Button"),
    }
}

pub const BUTTON_SHORT_TAGS: &[&str] = &[
    "G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "›", "‹",
];

pub fn shortcut_label(lang: Lang, en_label: &str) -> &str {
    if lang == Lang::En {
        return en_label;
    }
    match en_label {
        "Copy" => "Copier",
        "Paste" => "Coller",
        "Cut" => "Couper",
        "Undo" => "Annuler",
        "Redo" => "Rétablir",
        "Select all" => "Tout sélectionner",
        "Save" => "Enregistrer",
        "Find" => "Rechercher",
        "New tab" => "Nouvel onglet",
        "Close tab" => "Fermer l'onglet",
        "Reopen tab" => "Rouvrir l'onglet",
        "Next tab" => "Onglet suivant",
        "Previous tab" => "Onglet précédent",
        "Refresh" => "Actualiser",
        "Switch window" => "Changer de fenêtre",
        "Close window" => "Fermer la fenêtre",
        "Minimize" => "Réduire",
        "Screenshot" => "Capture d'écran",
        "Lock screen" => "Verrouiller l'écran",
        "Show desktop" => "Afficher le bureau",
        "Enter" => "Entrée",
        "Escape" => "Échap",
        "Space" => "Espace",
        "Backspace" => "Retour arrière",
        "Delete" => "Supprimer",
        _ => en_label,
    }
}

pub fn binding_label(lang: Lang, raw: &str, typing: &HashMap<char, (u8, u16)>) -> String {
    if lang == Lang::En {
        return match raw {
            "left" => "Left Click".into(),
            "right" => "Right Click".into(),
            "middle" => "Middle Click".into(),
            "back" => "Back".into(),
            "forward" => "Forward".into(),
            "tilt-left" => "Scroll Left".into(),
            "tilt-right" => "Scroll Right".into(),
            "scroll-up" => "Scroll Up".into(),
            "scroll-down" => "Scroll Down".into(),
            "dpi-up" => "DPI Up".into(),
            "dpi-down" => "DPI Down".into(),
            "dpi-cycle" => "DPI Cycle".into(),
            "dpi-default" => "Default DPI".into(),
            "dpi-shift" => "DPI Shift".into(),
            "profile-next" => "Next Profile".into(),
            "profile-prev" => "Previous Profile".into(),
            "profile-cycle" => "Cycle Profiles".into(),
            "gshift" => "G-Shift".into(),
            "disabled" => "Disabled".into(),
            "unassigned" => "Unassigned".into(),
            "media:play" => "Play / Pause".into(),
            "media:next" => "Next Track".into(),
            "media:prev" => "Previous Track".into(),
            "media:stop" => "Stop".into(),
            "media:vol-up" => "Volume Up".into(),
            "media:vol-down" => "Volume Down".into(),
            "media:mute" => "Mute".into(),
            _ => parity::friendly_binding(raw, typing),
        };
    }
    match raw {
        "left" => "Clic gauche".into(),
        "right" => "Clic droit".into(),
        "middle" => "Clic molette".into(),
        "back" => "Précédent".into(),
        "forward" => "Suivant".into(),
        "tilt-left" => "Défilement gauche".into(),
        "tilt-right" => "Défilement droite".into(),
        "scroll-up" => "Molette haut".into(),
        "scroll-down" => "Molette bas".into(),
        "dpi-up" => "DPI +".into(),
        "dpi-down" => "DPI −".into(),
        "dpi-cycle" => "Cycle DPI".into(),
        "dpi-default" => "DPI par défaut".into(),
        "dpi-shift" => "DPI Shift".into(),
        "profile-next" => "Profil suivant".into(),
        "profile-prev" => "Profil précédent".into(),
        "profile-cycle" => "Cycle profils".into(),
        "gshift" => "G-Shift".into(),
        "disabled" => "Désactivé".into(),
        "unassigned" => "Non assigné".into(),
        "media:play" => "Lecture / Pause".into(),
        "media:next" => "Piste suivante".into(),
        "media:prev" => "Piste précédente".into(),
        "media:stop" => "Arrêt".into(),
        "media:vol-up" => "Volume +".into(),
        "media:vol-down" => "Volume −".into(),
        "media:mute" => "Muet".into(),
        _ => parity::friendly_binding(raw, typing),
    }
}

pub fn assignment_label(
    lang: Lang,
    settings: &Value,
    slot: usize,
    layer: usize,
    btn: usize,
    raw: &str,
    typing: &HashMap<char, (u8, u16)>,
) -> String {
    if let Some(mid) = parity::macro_on(settings, slot, layer, btn, raw)
        && let Some(m) = settings["macros"]
            .as_array()
            .and_then(|a| a.iter().find(|m| m["id"].as_str() == Some(mid.as_str())))
    {
        return format!("Macro · {}", m["name"].as_str().unwrap_or("Macro"));
    }
    binding_label(lang, raw, typing)
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct UpdateProgress {
    pub stage: String,
    pub detail: String,
    pub fraction: Option<f64>,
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
            photo_revision: 0,
            photo_job: None,
            access_job: false,
            update_checking: false,
            update_checked: None,
            update_error: None,
            update_progress: None,
            update_installing: false,
            status_message: t(lang, "Connexion au service…", "Connecting to service…").into(),
            status_failed: false,
            pending_toasts: vec![],
            last_settings_send: None,
            last_led_preview: None,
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
        self.status_message = t(self.lang, "Enregistrement…", "Saving…").into();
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
        self.status_message = t(
            self.lang,
            "Enregistrement dans la souris…",
            "Writing to mouse…",
        )
        .into();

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
        self.send(
            "preview_led",
            json!({
                "zone": zone,
                "led": led,
            }),
        );
    }

    pub fn preview_dpi(&mut self, dpi: u16) {
        self.send("preview_dpi", json!({"dpi": dpi}));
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
            stage: "Téléchargement…".into(),
            detail: format!("v{}", info.latest_version),
            fraction: Some(0.05),
        });
        let rep_tx = self.rep_tx.clone();
        thread::spawn(move || {
            let tx_p = rep_tx.clone();
            let res = updater::download_and_install_update(&info, move |done, total, frac| {
                let _ = tx_p.send(Reply::UpdateProgress(UpdateProgress {
                    stage: "Téléchargement…".into(),
                    detail: match total {
                        Some(t) => format!(
                            "{} / {}",
                            updater::format_size(done),
                            updater::format_size(t)
                        ),
                        None => updater::format_size(done),
                    },
                    fraction: Some(frac),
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

    /// Draine les réponses IPC et déclenche le polling / auto-save.
    /// Retourne `(changed, restart_binary_path)`.
    pub fn poll(&mut self) -> (bool, Option<PathBuf>) {
        let mut changed = false;
        let mut restart_bin = None;

        while let Ok(rep) = self.rx.try_recv() {
            changed = true;
            match rep {
                Reply::Snapshot(res) => match *res {
                    Ok(s) => {
                        let was_connected = self.snap.connected;
                        let slot_changed = s.slot != self.snap.slot;
                        if !s.context.app.is_empty() {
                            parity::remember(&mut self.seen_apps, &s.context.app);
                        }
                        for m in &s.context.media {
                            if !m.title.is_empty() {
                                parity::remember(&mut self.seen_media, &m.title);
                            } else if !m.player.is_empty() {
                                parity::remember(&mut self.seen_media, &m.player);
                            }
                        }
                        if !self.editing_rule && !self.macro_dirty {
                            self.settings = s.settings.clone();
                        }
                        let live_on = s.settings["live"]["on"].as_bool().unwrap_or(false);
                        if !was_connected && live_on {
                            self.light_mode = 1;
                        }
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
                                self.status_message = t(self.lang, "Prêt", "Ready").into();
                            }
                        } else {
                            self.status_message =
                                t(self.lang, "Souris déconnectée", "Mouse disconnected").into();
                        }
                        self.bump();
                    }
                    Err(e) => {
                        self.snap.connected = false;
                        self.status_failed = true;
                        self.status_message = format!(
                            "{}: {e}",
                            t(self.lang, "Service indisponible", "Service unavailable")
                        );
                        self.bump();
                    }
                },
                Reply::Action { method, result } => {
                    match method.as_str() {
                        "write_profile" => {
                            self.pending_write = false;
                            match result {
                                Ok(_) => {
                                    self.write_failed = false;
                                    self.status_failed = false;
                                    self.dpi_after_write = None;
                                    self.status_message =
                                        t(self.lang, "Enregistré", "Saved").into();
                                    self.send("snapshot", json!({}));
                                }
                                Err(e) => {
                                    self.write_failed = true;
                                    self.status_failed = true;
                                    let msg = format!(
                                        "{}: {e}",
                                        t(self.lang, "Échec d'écriture", "Write failed")
                                    );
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
                                    if let Ok(info) = serde_json::from_value::<UpdateInfo>(v) {
                                        if updater::is_newer_version(
                                            &info.latest_version,
                                            env!("CARGO_PKG_VERSION"),
                                        ) {
                                            let msg = match self.lang {
                                                Lang::Fr => format!(
                                                    "Version {} disponible",
                                                    info.latest_version
                                                ),
                                                Lang::En => format!(
                                                    "Version {} available",
                                                    info.latest_version
                                                ),
                                            };
                                            self.notify("info", msg);
                                            self.update_checked = Some(info);
                                        } else {
                                            self.update_checked = None;
                                            self.notify(
                                                "success",
                                                t(
                                                    self.lang,
                                                    "G502 Hub est déjà à jour",
                                                    "G502 Hub is up to date",
                                                ),
                                            );
                                        }
                                    } else {
                                        self.notify(
                                            "success",
                                            t(
                                                self.lang,
                                                "G502 Hub est déjà à jour",
                                                "G502 Hub is up to date",
                                            ),
                                        );
                                    }
                                }
                                Err(e) => {
                                    self.update_error = Some(e.clone());
                                    self.notify(
                                        "error",
                                        format!(
                                            "{}: {e}",
                                            t(
                                                self.lang,
                                                "Vérification échouée",
                                                "Update check failed"
                                            )
                                        ),
                                    );
                                }
                            }
                        }
                        "save_macro" | "delete_macro" | "assign_macro" | "activate"
                        | "copy_profile" | "reset_profile" | "profile_enabled"
                        | "import_profile" | "restore" | "refresh" => match result {
                            Ok(_) => {
                                self.send("snapshot", json!({}));
                            }
                            Err(e) => {
                                self.notify("error", e);
                            }
                        },
                        "backup" | "export_profile" => match result {
                            Ok(v) => {
                                let p = v.as_str().unwrap_or("");
                                self.notify(
                                    "success",
                                    format!("{}: {p}", t(self.lang, "Enregistré", "Saved")),
                                );
                            }
                            Err(e) => self.notify("error", e),
                        },
                        "bridge_install" | "bridge_remove" | "install_gsi" | "remove_gsi" => {
                            match result {
                                Ok(v) => {
                                    let msg = v
                                        .as_str()
                                        .unwrap_or(t(self.lang, "Terminé", "Done"));
                                    self.notify("success", msg);
                                    self.send("bridge_prefixes", json!({}));
                                    self.send("gsi_status", json!({}));
                                }
                                Err(e) => self.notify("error", e),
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
                Reply::Photo(res) => {
                    self.photo_job = None;
                    match res {
                        Ok(_) => {
                            self.photo_revision += 1;
                            self.notify(
                                "success",
                                t(
                                    self.lang,
                                    "Photo de la G502 HERO téléchargée",
                                    "G502 HERO photo downloaded",
                                ),
                            );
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
                        Ok(bin) => {
                            restart_bin = Some(bin);
                        }
                        Err(e) => {
                            self.update_error = Some(e.clone());
                            self.notify("error", format!("Mise à jour échouée : {e}"));
                        }
                    }
                    self.bump();
                }
            }
        }

        // Auto-save profil souris (debounce 260 ms)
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

        // Polling périodique du démon
        let interval = if self.snap.connected {
            Duration::from_millis(900)
        } else {
            Duration::from_millis(1600)
        };
        if self.last_poll.elapsed() >= interval {
            self.last_poll = Instant::now();
            self.send("snapshot", json!({}));
        }

        (changed, restart_bin)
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
        "name": t(lang, "Nouvelle macro", "New Macro"),
        "mode": "once",
        "target": "app",
        "repeat_ms": 50,
        "use_standard_delay": true,
        "standard_delay_ms": 50,
        "steps": []
    })
}

pub fn gdk_key_name(keyval: gdk::Key) -> Option<String> {
    let name = keyval.name()?;
    let raw = name.as_str();
    let mapped = match raw {
        "Return" | "KP_Enter" => "enter",
        "Escape" => "esc",
        "BackSpace" => "backspace",
        "Tab" | "ISO_Left_Tab" => "tab",
        "space" => "space",
        "Up" => "up",
        "Down" => "down",
        "Left" => "left",
        "Right" => "right",
        "Home" => "home",
        "End" => "end",
        "Page_Up" => "pageup",
        "Page_Down" => "pagedown",
        "Insert" => "insert",
        "Delete" => "delete",
        "Control_L" | "Control_R" => "ctrl",
        "Shift_L" | "Shift_R" => "shift",
        "Alt_L" | "Alt_R" | "ISO_Level3_Shift" => "alt",
        "Super_L" | "Super_R" => "super",
        "Caps_Lock" => "capslock",
        "Print" => "printscreen",
        "Pause" => "pause",
        "minus" => "-",
        "equal" => "=",
        "bracketleft" => "[",
        "bracketright" => "]",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        s if s.starts_with('F') && s[1..].parse::<u8>().is_ok() => {
            return Some(s.to_lowercase());
        }
        s if s.len() == 1 => return Some(s.to_lowercase()),
        _ => {
            if let Some(c) = keyval.to_unicode()
                && !c.is_control()
            {
                return Some(c.to_lowercase().to_string());
            }
            return None;
        }
    };
    Some(mapped.to_string())
}

pub fn gdk_key_combo(keyval: gdk::Key, state: gdk::ModifierType) -> Option<String> {
    let key = gdk_key_name(keyval)?;
    let is_mod = matches!(key.as_str(), "ctrl" | "shift" | "alt" | "super");
    let mut parts: Vec<String> = Vec::new();
    if !is_mod {
        if state.contains(gdk::ModifierType::CONTROL_MASK) {
            parts.push("ctrl".into());
        }
        if state.contains(gdk::ModifierType::SHIFT_MASK) {
            parts.push("shift".into());
        }
        if state.contains(gdk::ModifierType::ALT_MASK) {
            parts.push("alt".into());
        }
        if state.contains(gdk::ModifierType::SUPER_MASK) {
            parts.push("super".into());
        }
    }
    parts.push(key);
    Some(parts.join("+"))
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn hex_to_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ])
}

pub fn rgb_to_hsv(rgb: [u8; 3]) -> (f64, f64, f64) {
    let (r, g, b) = (
        rgb[0] as f64 / 255.0,
        rgb[1] as f64 / 255.0,
        rgb[2] as f64 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d) % 6.0)
    } else if (max - g).abs() < 1e-6 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [u8; 3] {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub fn profile_led_rgb(p: &Profile) -> [u8; 3] {
    p.leds
        .get(1)
        .or_else(|| p.leds.first())
        .map(|l| match l.effect {
            0 => [70, 76, 88],
            3 => [0, 184, 252],
            _ => l.color,
        })
        .unwrap_or([0, 184, 252])
}

pub fn profile_display_name(lang: Lang, p: &Profile, slot: usize) -> String {
    p.name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{} {slot}", t(lang, "Profil", "Profile")))
}

pub fn default_led(rgb: [u8; 3]) -> Led {
    Led::fixed(rgb)
}

pub fn _keep_model_import(_: &model::Profile) {}
