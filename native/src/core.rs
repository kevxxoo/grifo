//! Motor de Grifo: vive fuera de la ventana para que estadísticas, cuotas, horarios y bloqueador
//! sigan funcionando aunque Grifo esté oculto en la bandeja. Cada instantánea (1,5 s):
//! acumula bytes por app/día, registra conexiones nuevas, actualiza cuotas, decide el efecto
//! de cada app (reglas + horario + cuotas + bloqueador) y aplica solo lo que cambió.
use crate::backend::{self, AppRow, Eff, Job, Snapshot};
use crate::driver::{self, DlLimit};
use crate::store::{self, DayStats, HistEntry, Known, KnownApps, Now, Quotas, Rule, Rules, Settings};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub static EXIT_REQ: AtomicBool = AtomicBool::new(false);
pub static SHOW_REQ: AtomicBool = AtomicBool::new(false);
pub const RING: usize = 400;

#[derive(Clone, Debug)]
pub struct Notice { pub text: String, pub at: Instant, pub warn: bool }

pub struct Core {
    pub settings: Settings,
    pub rules: Rules,
    pub quotas: Quotas,
    pub known: KnownApps,
    pub snap: Snapshot,
    pub today: DayStats,
    pub ring: VecDeque<(u64, u64)>,
    pub app_ring: HashMap<String, VecDeque<(u64, u64)>>,
    pub notices: Vec<Notice>,
    pub pending: Vec<(String, String)>, // (ruta, nombre) esperando "Preguntar"
    pub balloon: Option<(String, String)>,
    pub tray_tip: String,
    widget_cache: Option<(usize, String, String, Instant, [u64; 2], bool)>,
    applied: HashMap<String, Eff>,
    names: HashMap<String, String>,
    seen: HashSet<String>,
    pub hist_buf: Vec<HistEntry>,
    jobs: Option<Sender<Job>>,
    last_save: Instant,
    last_eval: Instant,
    started_clean: bool,
    dirty_quotas: bool,
    dirty_known: bool,
}

static CORE: OnceLock<Mutex<Core>> = OnceLock::new();
pub fn core() -> MutexGuard<'static, Core> {
    CORE.get_or_init(|| Mutex::new(Core::load())).lock().unwrap_or_else(|e| e.into_inner())
}

impl Core {
    fn load() -> Self {
        let now = store::now();
        let settings = store::load_settings();
        let mut rules = store::load_rules();
        if rules.is_empty() && !cfg!(windows) {
            for (app, path, ul) in [("uTorrent", "C:\\Program Files\\uTorrent\\uTorrent.exe", 512), ("OneDrive", "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe", 256)] {
                rules.insert(path.into(), Rule { app: app.into(), path: path.into(), ul_kbps: ul, ..Default::default() });
            }
        }
        store::prune(settings.history_days, &now);
        Core {
            today: store::load_day(&now.day_key()),
            settings, rules, quotas: store::load_quotas(), known: store::load_known(),
            snap: Snapshot::default(), ring: VecDeque::new(), app_ring: HashMap::new(), notices: Vec::new(), pending: Vec::new(),
            balloon: None, tray_tip: "Grifo".into(), widget_cache: None, applied: HashMap::new(), names: HashMap::new(), seen: HashSet::new(), hist_buf: Vec::new(),
            jobs: None, last_save: Instant::now(), last_eval: Instant::now() - Duration::from_secs(60), started_clean: false,
            dirty_quotas: false, dirty_known: false,
        }
    }
    pub fn notify(&mut self, text: impl Into<String>, warn: bool) {
        self.notices.push(Notice { text: text.into(), at: Instant::now(), warn });
        if self.notices.len() > 40 { self.notices.remove(0); }
    }

    /// Una instantánea nueva del hilo de medición.
    pub fn ingest(&mut self, snap: Snapshot) {
        let now = store::now();
        // Cambio de día: guardar y empezar otro archivo
        if self.today.day != now.day_key() {
            store::save_day(&self.today);
            self.flush_history();
            self.today = store::load_day(&now.day_key());
            self.seen.clear();
            store::prune(self.settings.history_days, &now);
        }
        self.ring.push_back((snap.rx_bps, snap.tx_bps));
        while self.ring.len() > RING { self.ring.pop_front(); }
        let mut live: HashSet<&str> = HashSet::new();
        for a in &snap.apps {
            let key = a.key.clone();
            live.insert(&a.key);
            self.names.insert(key.clone(), a.name.clone());
            let r = self.app_ring.entry(key).or_default();
            r.push_back((a.dl, a.ul));
            while r.len() > 160 { r.pop_front(); }
        }
        // Apps que desaparecen siguen dibujando ceros un rato
        for (k, r) in self.app_ring.iter_mut() { if !live.contains(k.as_str()) { r.push_back((0, 0)); while r.len() > 160 { r.pop_front(); } } }
        self.app_ring.retain(|_, r| r.iter().any(|v| v.0 + v.1 > 0));
        if self.settings.stats_on { self.account(&snap, &now); }
        self.quota_tick(&snap.apps, &now);
        if self.settings.history_on { self.log_connections(&snap, &now); }
        self.blocker_tick(&snap.apps, &now);
        let (tlabel, ttot, _) = self.widget_totals();
        self.tray_tip = format!("Grifo · Bajada {} · Subida {} · {} ↓ {} · ↑ {}",
            backend::fmt_speed(snap.rx_bps, self.settings.units), backend::fmt_speed(snap.tx_bps, self.settings.units),
            tlabel, backend::fmt_bytes(ttot[0]), backend::fmt_bytes(ttot[1]));
        self.snap = snap;
        self.reconcile(&now);
        if self.last_save.elapsed() > Duration::from_secs(30) { self.save_runtime(); }
    }

    fn account(&mut self, snap: &Snapshot, now: &Now) {
        let h = (now.h as usize).min(23);
        self.today.hours[h][0] += snap.interval_rx;
        self.today.hours[h][1] += snap.interval_tx;
        self.today.total[0] += snap.interval_rx;
        self.today.total[1] += snap.interval_tx;
        self.today.lan[0] += snap.interval_lan[0];
        self.today.lan[1] += snap.interval_lan[1];
        for a in &snap.apps {
            if a.rx_bytes + a.tx_bytes == 0 { continue; }
            let key = if a.path.is_empty() { a.name.clone() } else { a.path.clone() };
            let e = self.today.apps.entry(key).or_default();
            e.app = a.name.clone(); e.rx += a.rx_bytes; e.tx += a.tx_bytes;
        }
    }

    fn quota_tick(&mut self, apps: &[AppRow], now: &Now) {
        let mut hits = Vec::new();
        for q in self.quotas.values_mut() {
            let key = if q.period == 0 { now.day_key() } else { now.month_key() };
            if q.period_key != key { q.period_key = key; q.used = 0; q.triggered = false; self.dirty_quotas = true; }
            let add: u64 = apps.iter().filter(|a| a.path == q.path).map(|a| a.rx_bytes + a.tx_bytes).sum();
            if add > 0 { q.used += add; self.dirty_quotas = true; }
            if !q.triggered && q.limit_mb > 0 && q.used >= q.limit_bytes() {
                q.triggered = true;
                hits.push((q.app.clone(), q.action));
            }
        }
        for (app, action) in hits {
            let what = store::QUOTA_ACTIONS[action.min(2)];
            self.notify(format!("Cuota alcanzada: {app}. Acción: {}.", what.to_lowercase()), true);
            if self.settings.notify_quota { self.balloon = Some(("Cuota alcanzada".into(), format!("{app}: {}", what.to_lowercase()))); }
            store::save_quotas(&self.quotas);
            self.dirty_quotas = false;
        }
    }

    fn log_connections(&mut self, snap: &Snapshot, now: &Now) {
        for c in &snap.conns {
            if !backend::meaningful_remote(&c.remote) { continue; }
            let k = format!("{}|{}", c.path, c.remote);
            if self.seen.contains(&k) { continue; }
            self.seen.insert(k);
            let blocked = self.applied.get(&c.path).map(|e| e.blocked).unwrap_or(false);
            self.hist_buf.push(HistEntry { time: now.hms(), app: c.app.clone(), path: c.path.clone(), proto: c.proto.clone(), remote: c.remote.clone(),
                zone: if backend::remote_is_lan(&c.remote) { "Red local".into() } else { "Internet".into() },
                action: if blocked { "bloqueada".into() } else { "permitida".into() } });
        }
        if self.seen.len() > 10_000 { self.seen.clear(); }
    }
    fn flush_history(&mut self) {
        if !self.hist_buf.is_empty() { store::append_history(&self.today.day, &self.hist_buf); self.hist_buf.clear(); }
    }

    /// Bloqueador: apps nuevas según el modo (permitir / preguntar / denegar).
    fn blocker_tick(&mut self, apps: &[AppRow], now: &Now) {
        let seed = self.known.is_empty();
        for a in apps {
            if a.path.is_empty() || self.known.contains_key(&a.path) { continue; }
            if seed || self.settings.blocker_mode == 0 || (self.settings.exempt_system && backend::is_system_path(&a.path)) || is_self(&a.path) {
                self.known.insert(a.path.clone(), Known { app: a.name.clone(), first_seen: now.day_key(), decision: 0 });
            } else if self.settings.blocker_mode == 1 {
                self.known.insert(a.path.clone(), Known { app: a.name.clone(), first_seen: now.day_key(), decision: 2 });
                self.pending.push((a.path.clone(), a.name.clone()));
                self.balloon = Some(("App nueva quiere conectarse".into(), format!("{}: abre Grifo para permitir o bloquear", a.name)));
                self.notify(format!("{} quiere conectarse. Queda en espera hasta que decidas.", a.name), true);
            } else {
                self.known.insert(a.path.clone(), Known { app: a.name.clone(), first_seen: now.day_key(), decision: 1 });
                self.notify(format!("{} bloqueada (modo Denegar).", a.name), true);
                self.hist_buf.push(HistEntry { time: now.hms(), app: a.name.clone(), path: a.path.clone(), proto: "—".into(), remote: "—".into(), zone: "—".into(), action: "bloqueada por el bloqueador".into() });
            }
            self.dirty_known = true;
        }
        // Las pendientes que no están en la lista (p. ej. tras reiniciar) vuelven a preguntarse
        for (p, k) in &self.known {
            if k.decision == 2 && !self.pending.iter().any(|(pp, _)| pp == p) { self.pending.push((p.clone(), k.app.clone())); }
        }
    }
    pub fn decide(&mut self, path: &str, allow: bool) {
        if let Some(k) = self.known.get_mut(path) { k.decision = if allow { 0 } else { 1 }; }
        self.pending.retain(|(p, _)| p != path);
        store::save_known(&self.known);
        self.force_eval();
    }

    /// Efecto deseado para una ruta ahora mismo.
    pub fn desired(&self, path: &str, now: &Now) -> Eff {
        let s = &self.settings;
        let mut e = Eff::default();
        if let Some(r) = self.rules.get(path) {
            if r.enabled && store::schedule_active(r, now) {
                if s.blocker_on && r.blocked { e.blocked = true; }
                if s.limiter_on && r.ul_kbps > 0 { e.ul_kbps = r.ul_kbps; }
                if s.prio_on { e.dscp = backend::priority_dscp(&r.priority); }
            }
        }
        if s.blocker_on { if let Some(k) = self.known.get(path) { if k.decision != 0 { e.blocked = true; } } }
        if let Some(q) = self.quotas.get(path) {
            if q.triggered { match q.action { 0 => e.ul_kbps = if e.ul_kbps == 0 { 512 } else { e.ul_kbps.min(512) }, 1 => e.blocked = true, _ => {} } }
        }
        e
    }
    pub fn force_eval(&mut self) { self.last_eval = Instant::now() - Duration::from_secs(60); let now = store::now(); self.reconcile(&now); }

    /// Aplica lo que cambió (solo en Windows con administrador; si no, se aplicará al tenerlo).
    fn reconcile(&mut self, now: &Now) {
        if self.last_eval.elapsed() < Duration::from_millis(900) { return; }
        self.last_eval = Instant::now();
        // Bajada real con driver incluido: captura solo si hay límites de
        // bajada activos y el Limitador está encendido. Sin límites, el
        // gestor cierra la captura (cero CPU extra). En demo no se captura.
        if !self.snap.demo {
            let dl: Vec<DlLimit> = if self.settings.limiter_on {
                self.rules.values()
                    .filter(|r| r.enabled && r.dl_kbps > 0 && !r.blocked && store::schedule_active(r, now))
                    .map(|r| DlLimit { path: r.path.clone(), app: r.app.clone(), kbps: r.dl_kbps })
                    .collect()
            } else { Vec::new() };
            for note in driver::set_limits(dl) {
                let warn = note.contains("no pude");
                self.notify(note, warn);
            }
        }
        let can = cfg!(not(windows)) || (self.snap.admin && !self.snap.demo);
        if !can || self.jobs.is_none() { return; }
        let jobs = self.jobs.clone().unwrap();
        if !self.started_clean {
            self.started_clean = true;
            let _ = jobs.send(Box::new(|| { backend::clear_all(); Vec::new() }));
        }
        let mut paths: HashSet<String> = self.rules.keys().cloned().collect();
        paths.extend(self.known.iter().filter(|(_, k)| k.decision != 0).map(|(p, _)| p.clone()));
        paths.extend(self.quotas.iter().filter(|(_, q)| q.triggered).map(|(p, _)| p.clone()));
        paths.extend(self.applied.keys().cloned());
        for p in paths {
            let want = self.desired(&p, now);
            let have = self.applied.get(&p).copied().unwrap_or_default();
            if want == have { continue; }
            if want.is_none() { self.applied.remove(&p); } else { self.applied.insert(p.clone(), want); }
            let app = self.rules.get(&p).map(|r| r.app.clone()).or_else(|| self.known.get(&p).map(|k| k.app.clone()))
                .or_else(|| self.names.get(&p).cloned()).unwrap_or_else(|| backend::policy_key(&p));
            let _ = jobs.send(Box::new(move || backend::apply_effect(&app, &p, want)));
        }
    }
    pub fn applied(&self, path: &str) -> Eff { self.applied.get(path).copied().unwrap_or_default() }

    pub fn set_rule(&mut self, rule: Rule) {
        if rule.path.is_empty() { return; }
        self.rules.insert(rule.path.clone(), rule);
        store::save_rules(&self.rules);
        self.force_eval();
    }
    pub fn remove_rule(&mut self, path: &str) {
        self.rules.remove(path);
        store::save_rules(&self.rules);
        self.force_eval();
    }
    pub fn set_quota(&mut self, q: store::Quota) {
        let now = store::now();
        let mut q = q;
        if let Some(old) = self.quotas.get(&q.path) { if old.period == q.period { q.used = old.used; q.period_key = old.period_key.clone(); } }
        if q.period_key.is_empty() { q.period_key = if q.period == 0 { now.day_key() } else { now.month_key() }; }
        q.triggered = q.limit_mb > 0 && q.used >= q.limit_bytes();
        self.quotas.insert(q.path.clone(), q);
        store::save_quotas(&self.quotas);
        self.force_eval();
    }
    pub fn remove_quota(&mut self, path: &str) { self.quotas.remove(path); store::save_quotas(&self.quotas); self.force_eval(); }
    pub fn reset_quota(&mut self, path: &str) {
        if let Some(q) = self.quotas.get_mut(path) { q.used = 0; q.triggered = false; }
        store::save_quotas(&self.quotas);
        self.force_eval();
    }
    /// Total que muestra la isla y la bandeja según Ajustes: esta sesión,
    /// hoy o desde la fecha elegida (suma de los JSON por día guardados).
    /// Devuelve (etiqueta, [bajada, subida], hay datos guardados).
    pub fn widget_totals(&mut self) -> (String, [u64; 2], bool) {
        match self.settings.widget_total {
            0 => ("Esta sesión".into(), [self.snap.session_rx, self.snap.session_tx], true),
            2 => {
                let since = self.settings.widget_since.trim().to_string();
                let today = store::now().day_key();
                if let Some((mode, s0, d0, at, tot, has)) = &self.widget_cache {
                    if *mode == 2 && *s0 == since && *d0 == today && at.elapsed() < Duration::from_secs(30) {
                        return (format!("Desde {since}"), *tot, *has);
                    }
                }
                let (mut tot, mut has) = ([0u64; 2], false);
                if let (Some(a), Some(b)) = (store::Now::parse_day(&since), store::Now::parse_day(&today)) {
                    // Tope de cordura: 10 años de días.
                    for n in a.max(b - 3660)..=b {
                        let key = store::Now::key_of(n);
                        if key == self.today.day {
                            tot[0] += self.today.total[0]; tot[1] += self.today.total[1]; has = true;
                        } else if store::day_exists(&key) {
                            let d = store::load_day(&key);
                            tot[0] += d.total[0]; tot[1] += d.total[1]; has = true;
                        }
                    }
                }
                self.widget_cache = Some((2, since.clone(), today, Instant::now(), tot, has));
                (format!("Desde {since}"), tot, has)
            }
            _ => ("Hoy".into(), self.today.total, true),
        }
    }
    pub fn update_settings(&mut self, s: Settings) {
        let reeval = s.limiter_on != self.settings.limiter_on || s.blocker_on != self.settings.blocker_on || s.prio_on != self.settings.prio_on;
        self.settings = s;
        backend::WIDGET_ON.store(self.settings.widget_on, Ordering::Relaxed);
        crate::i18n::set_lang(self.settings.lang);
        store::save_settings(&self.settings);
        if reeval { self.force_eval(); }
    }
    pub fn save_runtime(&mut self) {
        self.last_save = Instant::now();
        if self.settings.stats_on { store::save_day(&self.today); }
        self.flush_history();
        if self.dirty_quotas { store::save_quotas(&self.quotas); self.dirty_quotas = false; }
        if self.dirty_known { store::save_known(&self.known); self.dirty_known = false; }
    }
    pub fn save_all(&mut self) {
        self.save_runtime();
        store::save_settings(&self.settings);
        store::save_rules(&self.rules);
        store::save_quotas(&self.quotas);
        store::save_known(&self.known);
    }
}
fn is_self(path: &str) -> bool {
    std::env::current_exe().map(|e| e.to_string_lossy().eq_ignore_ascii_case(path)).unwrap_or(false)
}

/// Arranca medición, trabajos y motor. Devuelve el receptor de notas de los trabajos.
pub fn start(repaint: impl Fn() + Send + Sync + 'static) {
    let (jobs, notes): (Sender<Job>, Receiver<Vec<String>>) = backend::spawn_worker();
    core().jobs = Some(jobs);
    let repaint = std::sync::Arc::new(repaint);
    let r2 = repaint.clone();
    std::thread::spawn(move || {
        for n in notes {
            let mut c = core();
            for t in n { let warn = t.contains("no pude") || t.contains("no válida"); c.notify(t, warn); }
            drop(c);
            r2();
        }
    });
    backend::spawn_snapshot_thread(move |snap| {
        core().ingest(snap);
        if EXIT_REQ.load(Ordering::Relaxed) { driver::stop(); core().save_all(); std::process::exit(0); }
        repaint();
    });
}
