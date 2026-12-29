//! Idiomas de Grifo: Español (original), English y 中文 (chino simplificado).
//! El español es la clave del catálogo: cada texto de la interfaz se busca
//! tal cual y, si lleva huecos (`{}`, `{n}`, `{app}`…), se casa por plantilla
//! para traducir también los textos ya formateados con números o nombres.
//! Lo que no está en el catálogo (nombres de apps, rutas, datos del sistema)
//! se muestra tal cual.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub const ES: usize = 0;
pub const EN: usize = 1;
pub const ZH: usize = 2;
pub const LANG_NAMES: [&str; 3] = ["Español", "English", "中文"];

static LANG: AtomicUsize = AtomicUsize::new(ES);
pub fn lang() -> usize { LANG.load(Ordering::Relaxed).min(2) }
pub fn set_lang(l: usize) { LANG.store(l.min(2), Ordering::Relaxed); }

include!("i18n_dict.rs");

fn exact() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static MAP: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    MAP.get_or_init(|| DICT.iter().map(|(es, en, zh)| (*es, (*en, *zh))).collect())
}

/// Traduce un texto fijo. En español (o si no está en el catálogo) devuelve el original.
pub fn tr(s: &str) -> &str {
    match lang() {
        EN => exact().get(s).map(|v| v.0).unwrap_or(s),
        ZH => exact().get(s).map(|v| v.1).unwrap_or(s),
        _ => s,
    }
}

/// Traduce un texto ya formateado: primero exacto; si no, casa plantillas del
/// catálogo con huecos y rellena la traducción con los valores capturados.
/// Plantillas con huecos, precalculadas una vez con su prefijo literal:
/// casar contra todo el catálogo en cada fotograma (cientos de textos
/// dinámicos × animación a 60 fps) trababa el cambio de idioma.
fn templates() -> &'static Vec<(&'static str, &'static str, &'static str, usize)> {
    static T: OnceLock<Vec<(&'static str, &'static str, &'static str, usize)>> = OnceLock::new();
    T.get_or_init(|| DICT.iter().filter(|(es, _, _)| es.contains('{'))
        .map(|(es, en, zh)| (*es, *en, *zh, es.split('{').map(|p| p.chars().count()).sum())).collect())
}
/// Caché de textos dinámicos ya traducidos (clave: idioma + texto).
/// Sin esto, cada repintado de la animación re-casaba plantillas.
fn dyn_cache() -> &'static Mutex<HashMap<(usize, String), String>> {
    static C: OnceLock<Mutex<HashMap<(usize, String), String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
pub fn tr_dyn(s: &str) -> String {
    let l = lang();
    if l == ES { return s.to_string(); }
    let e = tr(s);
    if e != s { return e.to_string(); }
    if let Ok(c) = dyn_cache().lock() {
        if let Some(v) = c.get(&(l, s.to_string())) { return v.clone(); }
    }
    // La plantilla más específica (más texto literal) manda: «Bajada {}
    // Subida {}» gana a «Bajada {}» para no dejar media frase en español.
    // Prefiltro barato: el prefijo literal antes del primer hueco debe
    // casar el inicio del texto (o el sufijo el final si empieza por hueco).
    let mut best: Option<(usize, &str, Vec<String>)> = None;
    for (es, en, zh, literal) in templates() {
        let pre = es.split('{').next().unwrap_or("");
        if !pre.is_empty() && !s.starts_with(pre) { continue; }
        if pre.is_empty() {
            let suf = es.rsplit('}').next().unwrap_or("");
            if !suf.is_empty() && !s.ends_with(suf) { continue; }
        }
        if best.as_ref().map(|(b, _, _)| *literal <= *b).unwrap_or(false) { continue; }
        if let Some(vals) = match_template(es, s) {
            best = Some((*literal, if l == EN { en } else { zh }, vals));
        }
    }
    let out = match best {
        Some((_, tpl, vals)) => fill_template(tpl, &vals),
        None => s.to_string(),
    };
    if let Ok(mut c) = dyn_cache().lock() {
        if c.len() > 4096 { c.clear(); }
        c.insert((l, s.to_string()), out.clone());
    }
    out
}

/// Casa `tpl` (con huecos `{...}`) contra `s`; devuelve los valores capturados.
fn match_template(tpl: &str, s: &str) -> Option<Vec<String>> {
    let mut parts: Vec<&str> = Vec::new();
    let mut rest = tpl;
    loop {
        match rest.find('{') {
            Some(i) => {
                let end = rest[i..].find('}')? + i;
                parts.push(&rest[..i]);
                rest = &rest[end + 1..];
            }
            None => { parts.push(rest); break; }
        }
    }
    if parts.len() < 2 { return None; }
    let mut vals = Vec::new();
    let mut pos = 0usize;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            if !s[pos..].starts_with(part) { return None; }
            pos += part.len();
        } else if i == parts.len() - 1 {
            if part.is_empty() {
                vals.push(s[pos..].to_string());
                pos = s.len();
            } else {
                if !s.ends_with(part) || s.len() - part.len() < pos { return None; }
                vals.push(s[pos..s.len() - part.len()].to_string());
                pos = s.len();
            }
        } else if part.is_empty() {
            // Huecos seguidos: captura vacío (no ocurre en el catálogo).
            vals.push(String::new());
        } else {
            let idx = s[pos..].find(part)? + pos;
            vals.push(s[pos..idx].to_string());
            pos = idx + part.len();
        }
    }
    if pos != s.len() { return None; }
    // Un hueco que captura media frase suele ser un falso positivo.
    if vals.iter().any(|v| v.chars().count() > 90) { return None; }
    Some(vals)
}

fn fill_template(tpl: &str, vals: &[String]) -> String {
    let mut out = String::new();
    let mut rest = tpl;
    let mut i = 0;
    loop {
        match rest.find('{') {
            Some(p) => {
                let Some(e) = rest[p..].find('}') else { break };
                out.push_str(&rest[..p]);
                if let Some(v) = vals.get(i) { out.push_str(v); }
                i += 1;
                rest = &rest[p + e + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Idioma de Windows (o del entorno fuera de Windows) para la primera
/// instalación: es/en/zh, con Español de respaldo.
pub fn detect_system_lang() -> usize {
    #[cfg(windows)]
    {
        // GetUserDefaultUILanguage: LANGID, idioma primario en los 10 bits bajos.
        #[link(name = "kernel32")]
        extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        let primary = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
        return match primary { 0x09 => EN, 0x04 => ZH, _ => ES };
    }
    #[cfg(not(windows))]
    {
        let l = std::env::var("LANG").unwrap_or_default().to_lowercase();
        if l.starts_with("en") { EN } else if l.starts_with("zh") { ZH } else { ES }
    }
}
