//! Actualización dentro de Grifo: comprueba la última release de
//! github.com/kxxqva/grifo, descarga el instalador (o el zip portable)
//! sin abrir el navegador, verifica tamaño exacto y sha256 contra el
//! `digest` de la API de GitHub y solo entonces instala encima.
//! Nada se ejecuta si la verificación no cuadra. Sin telemetría: la
//! única red es api.github.com y la descarga del asset elegido.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::backend::{quiet, version_tuple, VERSION};

pub const REPO: &str = "kxxqva/grifo";

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>, // sha256 en hex, sin el prefijo "sha256:"
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub installer: Option<Asset>,
    pub portable: Option<Asset>,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub text: String,
    pub release: Option<Release>,
    pub newer: bool,
}

/// Solo assets de las releases de este repo. Cualquier otra URL se
/// descarta al parsear, aunque la API devolviera otra cosa.
pub fn url_permitida(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
}

fn asset_de(v: &Value) -> Option<Asset> {
    let name = v["name"].as_str()?.to_string();
    let url = v["browser_download_url"].as_str()?.to_string();
    if !url_permitida(&url) { return None; }
    let size = v["size"].as_u64().unwrap_or(0);
    if size == 0 { return None; }
    let digest = v["digest"].as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|d| d.to_lowercase())
        .filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()));
    Some(Asset { name, url, size, digest })
}

/// Elige instalador (*instalador*.exe) y portable (*portable*.zip) de la
/// release. Si hay varios, el de nombre más corto (el oficial, sin
/// sufijos de copia).
pub fn parse_release(data: &Value) -> Option<Release> {
    let version = data["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if version.is_empty() { return None; }
    let page = data["html_url"].as_str().unwrap_or_default().to_string();
    let mut installer: Option<Asset> = None;
    let mut portable: Option<Asset> = None;
    if let Some(assets) = data["assets"].as_array() {
        for a in assets {
            let Some(asset) = asset_de(a) else { continue };
            let n = asset.name.to_lowercase();
            let slot = if n.contains("instalador") && n.ends_with(".exe") {
                &mut installer
            } else if n.contains("portable") && n.ends_with(".zip") {
                &mut portable
            } else { continue };
            if slot.as_ref().map(|s| asset.name.len() < s.name.len()).unwrap_or(true) {
                *slot = Some(asset);
            }
        }
    }
    Some(Release { version, page, installer, portable })
}

pub fn check_latest() -> Check {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut c = Command::new("curl");
    c.args(["-s", "-m", "8", "-H", "User-Agent: grifo", &url]);
    quiet(&mut c);
    if let Ok(out) = c.output() {
        if let Ok(data) = serde_json::from_slice::<Value>(&out.stdout) {
            if let Some(rel) = parse_release(&data) {
                let newer = version_tuple(&rel.version) > version_tuple(VERSION);
                let text = if newer {
                    format!("Hay versión nueva: v{}.", rel.version)
                } else {
                    "Ya tienes la última versión.".into()
                };
                return Check { text, release: Some(rel), newer };
            }
        }
    }
    Check { text: "No pude consultar GitHub ahora.".into(), release: None, newer: false }
}

// ===== sha256 (sin crates nuevos; verificado con vectores conocidos) =====
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let bitlen = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]); }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].iter().enumerate() { h[i] = h[i].wrapping_add(*v); }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Verifica tamaño exacto y, si la API dio digest, el sha256 completo.
/// Si no cuadra: Err claro y quien llama borra el archivo sin ejecutar.
pub fn verificar(path: &Path, asset: &Asset) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("No pude leer la descarga: {e}"))?;
    if meta.len() != asset.size {
        return Err(format!("La descarga llegó incompleta ({} de {} bytes). No se instaló nada.",
            meta.len(), asset.size));
    }
    if let Some(esperado) = &asset.digest {
        let bytes = std::fs::read(path).map_err(|e| format!("No pude leer la descarga: {e}"))?;
        if &sha256_hex(&bytes) != esperado {
            return Err("La descarga no coincide con la firma sha256 de GitHub. Se borró y no se instaló nada.".into());
        }
    }
    Ok(())
}

// ===== Estado que pinta la interfaz =====
#[derive(Clone, Debug, PartialEq)]
pub enum UpdState {
    Idle,
    Downloading { done: u64, total: u64 },
    Verifying,
    Installing,
    Error(String),
    Cancelled,
}
impl UpdState {
    pub fn busy(&self) -> bool {
        matches!(self, UpdState::Downloading { .. } | UpdState::Verifying | UpdState::Installing)
    }
    pub fn texto(&self) -> String {
        match self {
            UpdState::Idle => String::new(),
            UpdState::Downloading { done, total } => {
                let pct = if *total > 0 { done * 100 / total } else { 0 };
                format!("Descargando… {pct} % ({} de {})",
                    crate::backend::fmt_bytes(*done), crate::backend::fmt_bytes(*total))
            }
            UpdState::Verifying => "Verificando tamaño y firma sha256…".into(),
            UpdState::Installing => "Instalando encima y reabriendo Grifo…".into(),
            UpdState::Error(e) => e.clone(),
            UpdState::Cancelled => "Descarga cancelada. No se instaló nada.".into(),
        }
    }
}

pub enum UpdEvent {
    Progress(u64, u64),
    Verifying,
    Ready(PathBuf),
    Error(String),
    Cancelled,
}

/// Descarga en un hilo con el curl del sistema (Windows 10/11 lo trae),
/// progreso por tamaño del archivo parcial y cancelación real (mata el
/// curl y borra el parcial). Al terminar verifica antes de avisar Ready.
pub fn descargar(asset: Asset, cancel: Arc<AtomicBool>, tx: Sender<UpdEvent>) {
    std::thread::spawn(move || {
        let dir = std::env::temp_dir().join("grifo-actualizacion");
        let _ = std::fs::create_dir_all(&dir);
        let destino = dir.join(&asset.name);
        let parcial = dir.join(format!("{}.part", asset.name));
        let _ = std::fs::remove_file(&parcial);
        let mut cmd = Command::new("curl");
        cmd.args(["-L", "--fail", "--silent", "--show-error", "-m", "900",
                  "-H", "User-Agent: grifo", "-o"])
            .arg(&parcial).arg(&asset.url)
            .stdout(Stdio::null()).stderr(Stdio::piped());
        quiet(&mut cmd);
        let mut child: Child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => { let _ = tx.send(UpdEvent::Error(format!("No pude arrancar la descarga: {e}"))); return; }
        };
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&parcial);
                let _ = tx.send(UpdEvent::Cancelled);
                return;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        let _ = std::fs::remove_file(&parcial);
                        let _ = tx.send(UpdEvent::Error(
                            "GitHub no entregó la descarga (red o enlace). No se instaló nada; inténtalo otra vez.".into()));
                        return;
                    }
                    break;
                }
                Ok(None) => {
                    let done = std::fs::metadata(&parcial).map(|m| m.len()).unwrap_or(0);
                    let _ = tx.send(UpdEvent::Progress(done, asset.size));
                    std::thread::sleep(Duration::from_millis(200));
                }
                Err(e) => {
                    let _ = tx.send(UpdEvent::Error(format!("La descarga se cortó: {e}. No se instaló nada.")));
                    return;
                }
            }
        }
        let _ = tx.send(UpdEvent::Progress(asset.size, asset.size));
        let _ = tx.send(UpdEvent::Verifying);
        if let Err(e) = verificar(&parcial, &asset) {
            let _ = std::fs::remove_file(&parcial);
            let _ = tx.send(UpdEvent::Error(e));
            return;
        }
        let _ = std::fs::remove_file(&destino);
        if let Err(e) = std::fs::rename(&parcial, &destino) {
            let _ = tx.send(UpdEvent::Error(format!("No pude guardar la descarga verificada: {e}")));
            return;
        }
        let _ = tx.send(UpdEvent::Ready(destino));
    });
}

// ===== ¿Instalado o portable? =====
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modo { Instalado, Portable }

pub fn carpeta_actual() -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir)
}
pub fn exe_actual() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("Grifo.exe"))
}

/// Instalado si el registro de desinstalación apunta a esta misma
/// carpeta. Portable en cualquier otro caso (zip, otra carpeta, USB…).
pub fn modo_actual() -> Modo {
    #[cfg(windows)]
    {
        let dir = carpeta_actual().to_string_lossy().to_lowercase();
        for hive in ["HKCU", "HKLM"] {
            let key = format!(r"{hive}\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo");
            let mut c = Command::new("reg");
            c.args(["query", &key, "/v", "InstallLocation"]);
            quiet(&mut c);
            if let Ok(out) = c.output() {
                let s = String::from_utf8_lossy(&out.stdout);
                for line in s.lines() {
                    if let Some((_, v)) = line.split_once("REG_SZ") {
                        if v.trim().trim_end_matches('\\').to_lowercase() == dir.trim_end_matches('\\') {
                            return Modo::Instalado;
                        }
                    }
                }
            }
        }
    }
    Modo::Portable
}

pub fn carpeta_escribible(dir: &Path) -> bool {
    let prueba = dir.join(".grifo-escritura.tmp");
    let ok = std::fs::write(&prueba, b"ok").is_ok();
    let _ = std::fs::remove_file(&prueba);
    ok
}

fn log(msg: &str) {
    use std::io::Write;
    let ruta = std::env::temp_dir().join("grifo-actualizacion.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(ruta) {
        let _ = writeln!(f, "{msg}");
    }
}

/// Reabre un exe como administrador (verbo runas, un solo UAC). Si el
/// usuario cancela, devuelve false y la versión ya instalada se abre a
/// mano desde su acceso directo; nunca se pierde la instalación.
pub fn abrir_como_admin(exe: &Path) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        let w = |t: &str| -> Vec<u16> { t.encode_utf16().chain([0]).collect() };
        let (verb, file) = (w("runas"), w(&exe.to_string_lossy()));
        let dir = w(&exe.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default());
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpDirectory = dir.as_ptr();
        info.nShow = 1;
        if ShellExecuteExW(&mut info) != 0 && !info.hProcess.is_null() {
            CloseHandle(info.hProcess);
            return true;
        }
        false
    }
    #[cfg(not(windows))]
    { let _ = exe; false }
}

/// Lanza la instalación ya descargada y verificada. Quien llama cierra
/// Grifo justo después: el instalador/ayudante espera a que este proceso
/// salga, reemplaza programa+driver con respaldo y reabre Grifo.
/// - Instalado + instalador: el propio instalador en modo --actualizar.
/// - Portable/ensayo + zip: una copia temporal de este Grifo actúa de
///   ayudante (--aplicar-actualizacion), porque el exe en uso no puede
///   reemplazarse a sí mismo.
pub fn lanzar_instalacion(archivo: &Path, es_zip: bool) -> Result<(), String> {
    let pid = std::process::id().to_string();
    let dir = carpeta_actual();
    let exe = exe_actual();
    if es_zip {
        let ayudante = std::env::temp_dir().join(format!("grifo-actualizador-{pid}.exe"));
        std::fs::copy(&exe, &ayudante)
            .map_err(|e| format!("No pude preparar el actualizador temporal: {e}"))?;
        let nombre = exe.file_name().map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Grifo.exe".into());
        let mut c = Command::new(&ayudante);
        c.args(["--aplicar-actualizacion"])
            .arg(archivo).arg(&dir).arg(&nombre).arg(&pid);
        quiet(&mut c);
        c.spawn().map_err(|e| format!("No pude arrancar el actualizador: {e}"))?;
    } else {
        let mut c = Command::new(archivo);
        c.args(["--actualizar", "--esperar-pid", &pid, "--dir"])
            .arg(&dir).arg("--reabrir").arg(&exe);
        quiet(&mut c);
        c.spawn().map_err(|e| format!("No pude arrancar el instalador descargado: {e}"))?;
    }
    Ok(())
}

/// Lanza el instalador descargado en modo normal (ventana de siempre).
/// Solo para el caso portable sin permiso de escritura en su carpeta:
/// la descarga ya se hizo dentro de Grifo, sin navegador.
pub fn lanzar_instalador_normal(archivo: &Path) -> Result<(), String> {
    let mut c = Command::new(archivo);
    quiet(&mut c);
    c.spawn().map(|_| ()).map_err(|e| format!("No pude abrir el instalador descargado: {e}"))
}

fn esperar_pid(pid: u32, limite: Duration) -> bool {
    #[cfg(not(windows))]
    { let _ = (pid, limite); return true; }
    #[allow(unreachable_code)]
    {
    let inicio = Instant::now();
    loop {
        #[cfg(windows)]
        {
            let mut c = Command::new("tasklist");
            c.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
            quiet(&mut c);
            let vivo = c.output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
                .unwrap_or(false);
            if !vivo { return true; }
        }
        if inicio.elapsed() > limite { return false; }
        std::thread::sleep(Duration::from_millis(300));
    }
    }
}

const ARCHIVOS: [&str; 5] = ["WinDivert.dll", "WinDivert64.sys",
    "LICENSE-WinDivert.txt", "LEEME-driver.txt", "uninstall.exe"];

/// Ayudante portable/ensayo: espera a que Grifo cierre, respalda lo
/// actual en %TEMP%, extrae el zip verificado, reemplaza exe+driver y
/// reabre como administrador. Si algo falla a mitad, restaura el
/// respaldo y reabre la versión anterior: nunca queda sin Grifo.
pub fn aplicar_zip(zip: &Path, dir: &Path, exe_nombre: &str, pid: u32) -> i32 {
    log(&format!("aplicar_zip: {} -> {} ({exe_nombre})", zip.display(), dir.display()));
    if !esperar_pid(pid, Duration::from_secs(60)) {
        log("Grifo no cerró a tiempo; no se tocó nada.");
        return 1;
    }
    std::thread::sleep(Duration::from_millis(400));
    let respaldo = std::env::temp_dir().join(format!("grifo-respaldo-{pid}"));
    let _ = std::fs::remove_dir_all(&respaldo);
    if std::fs::create_dir_all(&respaldo).is_err() { return 1; }
    let mut respaldados: Vec<String> = Vec::new();
    for nombre in std::iter::once(exe_nombre).chain(ARCHIVOS.iter().copied()) {
        let origen = dir.join(nombre);
        if origen.exists() && std::fs::copy(&origen, respaldo.join(nombre)).is_ok() {
            respaldados.push(nombre.to_string());
        }
    }
    let restaurar = |dir: &Path, respaldo: &Path, nombres: &[String]| {
        for nombre in nombres {
            let destino = dir.join(nombre);
            let apartado = dir.join(format!("{nombre}.fallido"));
            let _ = std::fs::remove_file(&apartado);
            if destino.exists() { let _ = std::fs::rename(&destino, &apartado); }
            let _ = std::fs::copy(respaldo.join(nombre), &destino);
            let _ = std::fs::remove_file(&apartado);
        }
    };
    // Extraer solo a temporal; del zip se toman únicamente los archivos
    // conocidos por nombre, nada de rutas que traiga el zip.
    let extraido = std::env::temp_dir().join(format!("grifo-extraido-{pid}"));
    let _ = std::fs::remove_dir_all(&extraido);
    let _ = std::fs::create_dir_all(&extraido);
    #[cfg(windows)]
    {
        let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
        let ps = format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            esc(zip), esc(&extraido));
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps]);
        quiet(&mut c);
        if !c.output().map(|o| o.status.success()).unwrap_or(false) {
            log("Expand-Archive falló; no se tocó nada.");
            abrir_como_admin(&dir.join(exe_nombre));
            return 1;
        }
    }
    let nuevo_exe = std::fs::read_dir(&extraido).ok()
        .and_then(|rd| rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false))
            .min_by_key(|p| p.file_name().map(|n| n.len()).unwrap_or(usize::MAX)));
    let Some(nuevo_exe) = nuevo_exe else {
        log("El zip no traía ejecutable; no se tocó nada.");
        abrir_como_admin(&dir.join(exe_nombre));
        return 1;
    };
    let reemplazar = |origen: &Path, nombre: &str| -> Result<(), String> {
        let destino = dir.join(nombre);
        let tmp = dir.join(format!("{nombre}.new"));
        std::fs::copy(origen, &tmp).map_err(|e| e.to_string())?;
        let viejo = dir.join(format!("{nombre}.old"));
        let _ = std::fs::remove_file(&viejo);
        if destino.exists() { let _ = std::fs::rename(&destino, &viejo); }
        match std::fs::rename(&tmp, &destino) {
            Ok(()) => { let _ = std::fs::remove_file(&viejo); Ok(()) }
            Err(e) => Err(e.to_string()),
        }
    };
    let mut resultado = reemplazar(&nuevo_exe, exe_nombre);
    if resultado.is_ok() {
        for nombre in ["WinDivert.dll", "WinDivert64.sys", "LICENSE-WinDivert.txt"] {
            let origen = extraido.join(nombre);
            if origen.exists() {
                if let Err(e) = reemplazar(&origen, nombre) { resultado = Err(e); break; }
            }
        }
    }
    match resultado {
        Ok(()) => {
            log("Actualización aplicada; reabriendo Grifo.");
            let _ = std::fs::remove_dir_all(&respaldo);
            let _ = std::fs::remove_dir_all(&extraido);
            let _ = std::fs::remove_file(zip);
            if !abrir_como_admin(&dir.join(exe_nombre)) {
                log("Instalado, pero el UAC se canceló: abrir Grifo a mano.");
            }
            // El ayudante se borra a sí mismo al salir.
            #[cfg(windows)]
            if let Ok(me) = std::env::current_exe() {
                let cmd = format!("timeout /t 2 /nobreak >nul & del /q \"{}\"", me.display());
                let mut c = Command::new("cmd");
                c.args(["/C", &cmd]);
                quiet(&mut c);
                let _ = c.spawn();
            }
            0
        }
        Err(e) => {
            log(&format!("Falló a mitad ({e}); restaurando la versión anterior."));
            restaurar(dir, &respaldo, &respaldados);
            abrir_como_admin(&dir.join(exe_nombre));
            1
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn release_json() -> Value {
        json!({
            "tag_name": "v1.3.14",
            "html_url": "https://github.com/kxxqva/grifo/releases/tag/v1.3.14",
            "assets": [
                {"name": "Grifo-1.3.14-portable.zip", "size": 3954788,
                 "browser_download_url": "https://github.com/kxxqva/grifo/releases/download/v1.3.14/Grifo-1.3.14-portable.zip",
                 "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                {"name": "Grifo-1.3.14-instalador.exe", "size": 10974208,
                 "browser_download_url": "https://github.com/kxxqva/grifo/releases/download/v1.3.14/Grifo-1.3.14-instalador.exe",
                 "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
                {"name": "otro.exe", "size": 10,
                 "browser_download_url": "https://evil.example/otro.exe"}
            ]
        })
    }

    #[test]
    fn elige_assets_oficiales() {
        let rel = parse_release(&release_json()).unwrap();
        assert_eq!(rel.version, "1.3.14");
        assert_eq!(rel.installer.unwrap().name, "Grifo-1.3.14-instalador.exe");
        assert_eq!(rel.portable.unwrap().name, "Grifo-1.3.14-portable.zip");
        assert!(url_permitida("https://github.com/kxxqva/grifo/releases/download/v1/x.exe"));
        assert!(!url_permitida("https://github.com/otro/grifo/releases/download/v1/x.exe"));
        assert!(!url_permitida("http://github.com/kxxqva/grifo/releases/download/v1/x.exe"));
    }

    #[test]
    fn sha256_vectores() {
        assert_eq!(sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn verificacion_tamano_y_digest() {
        let dir = std::env::temp_dir().join(format!("grifo-upd-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("asset.bin");
        std::fs::write(&f, b"abc").unwrap();
        let bueno = Asset { name: "x".into(), url: String::new(), size: 3,
            digest: Some(sha256_hex(b"abc")) };
        assert!(verificar(&f, &bueno).is_ok());
        let corto = Asset { size: 4, ..bueno.clone() };
        assert!(verificar(&f, &corto).unwrap_err().contains("incompleta"));
        let falso = Asset { digest: Some("0".repeat(64)), ..bueno.clone() };
        assert!(verificar(&f, &falso).unwrap_err().contains("sha256"));
        let sin_digest = Asset { digest: None, ..bueno };
        assert!(verificar(&f, &sin_digest).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn estados_texto() {
        assert!(UpdState::Downloading { done: 50, total: 100 }.texto().contains("50 %"));
        assert!(UpdState::Verifying.texto().contains("sha256"));
        assert!(UpdState::Installing.texto().contains("reabriendo"));
        assert!(UpdState::Cancelled.texto().contains("cancelada"));
        assert!(UpdState::Downloading { done: 1, total: 2 }.busy());
        assert!(!UpdState::Idle.busy());
    }
}
