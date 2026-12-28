//! Límite de BAJADA real por aplicación con WinDivert (driver firmado de
//! terceros, LGPLv3, incluido junto a Grifo.exe y embebido en el portable).
//!
//! QoS de Windows solo regula la subida; para frenar la entrada hace falta
//! interceptar paquetes antes de que lleguen a la app. WinDivert se pone en
//! ese camino: lo ajeno se reinyecta al instante y lo de las apps con límite
//! de bajada pasa por un token bucket (GCRA) por app, con cola acotada.
//!
//! La captura SOLO arranca si hay al menos un límite de bajada activo, el
//! Limitador está encendido (lo decide `core`) y Grifo corre como
//! administrador. Sin límites de bajada: cero captura, cero CPU extra.
//! Si el driver falla (antivirus, sin admin, DLL ausente), Grifo sigue
//! funcionando y la nota lo dice claro. Sin telemetría ni red saliente.
//! Con VPN de adaptador virtual (Wintun/TAP/WireGuard/Lightway sin Turbo)
//! el paquete interno ya descifrado entra por ese adaptador y casa con la
//! tupla de la app real: se frena ahí dentro del túnel, sin tocar el
//! paquete exterior cifrado del proceso túnel y sin frenar dos veces.
//! Diagnóstico de la captura en ~/.grifo/driver-vpn.log. Ver VPN-NOTAS.md.

use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlLimit {
    pub path: String,
    pub app: String,
    pub kbps: u64,
}

/// Adaptador de red tal como lo ve Windows (GetAdaptersAddresses).
#[derive(Clone, Debug, Default)]
pub struct AdapterInfo {
    pub if_idx: u32,
    pub ipv6_if_idx: u32,
    pub name: String,
    pub description: String,
    pub if_type: u32,
    pub oper_up: bool,
    pub ips: Vec<IpKey>,
    pub vpn: bool,
    pub reason: String,
}

/// ¿Es un adaptador virtual de VPN? Devuelve el motivo. Marcas conocidas
/// por nombre/descripción o IfType túnel (131) / virtual propietario (53).
/// Teredo/ISATAP/6to4 son transición IPv6 de Microsoft, no VPN: fuera.
pub fn classify_vpn_adapter(name: &str, description: &str, if_type: u32) -> Option<&'static str> {
    let text = format!("{} {}", name, description).to_lowercase();
    if text.contains("teredo") || text.contains("isatap") || text.contains("6to4") {
        return None;
    }
    const MARKS: &[&str] = &[
        "wintun", "wireguard", "tap-windows", "expressvpn", "lightway", "openvpn",
        "nordlynx", "nordvpn", "mullvad", "tailscale", "zerotier", "hamachi",
        "softether", "anyconnect", "globalprotect", "forticlient", "zscaler",
        "surfshark", "cyberghost", "windscribe", "tunnelbear", "ipvanish",
        "vyprvpn", "astrill", "strongvpn", "protonvpn", "proton vpn", "psiphon",
        "betternet", "hotspot shield", "torguard", "ivpn", "checkpoint",
        "sonicwall", "watchguard", "userspace tunnel", "vpn tunnel", "tun adapter",
        "tap adapter", "tunnel adapter",
    ];
    if MARKS.iter().any(|m| text.contains(m)) {
        return Some("nombre/descripción de VPN");
    }
    let tokens: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
    if tokens.iter().any(|t| matches!(*t, "vpn" | "tun" | "tap" | "warp")) {
        return Some("nombre/descripción de VPN");
    }
    if if_type == 131 {
        return Some("IfType túnel (131)");
    }
    if if_type == 53 && (text.contains("virtual") || text.contains("tunnel")) {
        return Some("IfType virtual (53)");
    }
    None
}

/// Proceso que lleva el túnel cifrado por la interfaz física (exterior).
pub fn is_tunnel_process(path_lower: &str) -> bool {
    let base = path_lower.rsplit(['\\', '/']).next().unwrap_or(path_lower);
    const TUNNEL: &[&str] = &[
        "wgservice", "wireguard", "expressvpn", "lightway", "openvpn", "nordlynx",
        "nordvpn", "mullvad", "tailscale", "zerotier", "surfshark", "protonvpn",
        "cyberghost", "windscribe", "tunnelbear", "ipvanish", "vyprvpn", "astrill",
        "strongvpn", "anyconnect", "globalprotect", "forticlient", "zscaler",
        "warp-svc", "hamachi", "softether", "checkpoint", "sonicwall", "watchguard",
        "psiphon", "betternet", "hotspotshield", "torguard", "ivpn",
        "privateinternetaccess", "pia-service",
    ];
    TUNNEL.iter().any(|t| base.contains(t))
}

/// Anti-doble freno: el paquete exterior del proceso túnel no se frena si
/// ya hay límites a apps normales (esos bytes se frenan dentro del túnel).
/// Si la única regla es al túnel, sí se frena: tope total de la VPN.
pub fn should_shape(inner: bool, tunnel_process: bool, has_app_limit: bool) -> bool {
    inner || !tunnel_process || !has_app_limit
}

pub fn ip_str(k: &IpKey) -> String {
    if k[..10] == [0u8; 10] && k[10] == 0xff && k[11] == 0xff {
        format!("{}.{}.{}.{}", k[12], k[13], k[14], k[15])
    } else {
        let g: Vec<String> = (0..8).map(|i| format!("{:x}", u16::from_be_bytes([k[2 * i], k[2 * i + 1]]))).collect();
        g.join(":")
    }
}

#[derive(Default, Clone)]
pub struct DiagSnapshot {
    pub adapters: Vec<AdapterInfo>,
    /// (ruta, paquetes casados, bytes casados) por app con límite.
    pub matched: Vec<(String, u64, u64)>,
    pub inner_pkts: u64,
    pub inner_bytes: u64,
    pub outer_pkts: u64,
    pub direct_pkts: u64,
    pub shaped_pkts: u64,
    pub dropped_pkts: u64,
    pub skipped_outer_pkts: u64,
    pub unmatched_pkts: u64,
}

pub fn format_diag(elapsed_s: u64, d: &DiagSnapshot) -> String {
    let mut out = format!("[+{elapsed_s}s] adaptadores:\n");
    if d.adapters.is_empty() {
        out += "  (ninguno enumerado)\n";
    }
    for a in &d.adapters {
        let ips: Vec<String> = a.ips.iter().map(ip_str).collect();
        out += &format!(
            "  {} ifIdx={} ipv6IfIdx={} tipo={} {} ips=[{}] desc=\"{}\"{}\n",
            a.name, a.if_idx, a.ipv6_if_idx, a.if_type,
            if a.oper_up { "up" } else { "down" },
            ips.join(", "), a.description,
            if a.vpn { format!(" VPN ({})", a.reason) } else { String::new() },
        );
    }
    let vpn: Vec<&str> = d.adapters.iter().filter(|a| a.vpn && a.oper_up).map(|a| a.name.as_str()).collect();
    out += &format!(
        "  VPN activa detectada: {}\n",
        if vpn.is_empty() { "ninguna (sin VPN o VPN sin adaptador virtual, ej. Lightway Turbo)".into() } else { vpn.join(", ") }
    );
    out += &format!(
        "[+{elapsed_s}s] paquetes: interior VPN {} ({} bytes) · exterior túnel {} · directo {} · frenados {} · descartados cola {} · exterior omitido anti-doble {} · sin casar {}\n",
        d.inner_pkts, d.inner_bytes, d.outer_pkts, d.direct_pkts,
        d.shaped_pkts, d.dropped_pkts, d.skipped_outer_pkts, d.unmatched_pkts,
    );
    for (path, pkts, bytes) in &d.matched {
        out += &format!("  casado {path}: {pkts} paquetes, {bytes} bytes\n");
    }
    out
}

/// WinDivert 2.2.2 oficial (reqrypt.org), sin modificar. SHA256 verificados
/// contra el prototipo: dll c1e060ee…, sys 8da08533… (firmado, Sectigo EV).
pub const WINDIVERT_DLL: &[u8] = include_bytes!("../vendor/windivert/WinDivert.dll");
pub const WINDIVERT_SYS: &[u8] = include_bytes!("../vendor/windivert/WinDivert64.sys");
pub const WINDIVERT_LICENSE: &[u8] = include_bytes!("../vendor/windivert/LICENSE-WinDivert.txt");
pub const WINDIVERT_VERSION: &str = "2.2.2";

// ---------------------------------------------------------------------------
// Núcleo portable (probado con tests en Linux; viene del prototipo)
// ---------------------------------------------------------------------------

/// Dirección IP normalizada a 16 bytes (IPv4 como ::ffff:a.b.c.d).
pub type IpKey = [u8; 16];

pub fn ipv4_key(a: [u8; 4]) -> IpKey {
    let mut k = [0u8; 16];
    k[10] = 0xff;
    k[11] = 0xff;
    k[12..16].copy_from_slice(&a);
    k
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FlowKey {
    pub proto: u8, // 6 TCP, 17 UDP
    pub local: IpKey,
    pub local_port: u16,
    pub remote: IpKey,
    pub remote_port: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub proto: u8,
    pub src: IpKey,
    pub dst: IpKey,
    pub src_port: u16,
    pub dst_port: u16,
}

/// Extrae protocolo, IPs y puertos de un paquete IP crudo (IPv4 o IPv6,
/// TCP o UDP). None para fragmentos, otros protocolos o truncados: esos
/// paquetes pasan sin tocar.
pub fn parse_packet(pkt: &[u8]) -> Option<Parsed> {
    if pkt.is_empty() {
        return None;
    }
    match pkt[0] >> 4 {
        4 => {
            if pkt.len() < 20 {
                return None;
            }
            let ihl = ((pkt[0] & 0x0f) as usize) * 4;
            if ihl < 20 || pkt.len() < ihl + 4 {
                return None;
            }
            let frag = u16::from_be_bytes([pkt[6], pkt[7]]);
            if frag & 0x3fff != 0 {
                return None; // fragmentado (MF u offset): no se toca
            }
            let proto = pkt[9];
            if proto != 6 && proto != 17 {
                return None;
            }
            let src = ipv4_key([pkt[12], pkt[13], pkt[14], pkt[15]]);
            let dst = ipv4_key([pkt[16], pkt[17], pkt[18], pkt[19]]);
            let sport = u16::from_be_bytes([pkt[ihl], pkt[ihl + 1]]);
            let dport = u16::from_be_bytes([pkt[ihl + 2], pkt[ihl + 3]]);
            Some(Parsed { proto, src, dst, src_port: sport, dst_port: dport })
        }
        6 => {
            if pkt.len() < 44 {
                return None;
            }
            let mut next = pkt[6];
            let mut off = 40usize;
            loop {
                match next {
                    6 | 17 => break,
                    0 | 43 | 60 => {
                        if pkt.len() < off + 2 {
                            return None;
                        }
                        let n = pkt[off];
                        let len = ((pkt[off + 1] as usize) + 1) * 8;
                        off += len;
                        next = n;
                        if pkt.len() < off + 4 {
                            return None;
                        }
                    }
                    44 => return None, // Fragment: no se toca
                    _ => return None,
                }
            }
            let mut src = [0u8; 16];
            let mut dst = [0u8; 16];
            src.copy_from_slice(&pkt[8..24]);
            dst.copy_from_slice(&pkt[24..40]);
            let sport = u16::from_be_bytes([pkt[off], pkt[off + 1]]);
            let dport = u16::from_be_bytes([pkt[off + 2], pkt[off + 3]]);
            Some(Parsed { proto: next, src, dst, src_port: sport, dst_port: dport })
        }
        _ => None,
    }
}

/// Token bucket tipo GCRA: cada paquete recibe una hora de salida.
pub struct Bucket {
    rate_bps: u64,        // bytes por segundo
    burst_us: u64,        // ráfaga expresada en microsegundos de crédito
    tat_us: Option<u64>,  // theoretical arrival time
}

impl Bucket {
    pub fn new(rate_bps: u64, burst_bytes: u64) -> Self {
        let rate = rate_bps.max(1);
        Bucket { rate_bps: rate, burst_us: burst_bytes.saturating_mul(1_000_000) / rate, tat_us: None }
    }
    pub fn schedule(&mut self, now_us: u64, len: usize) -> u64 {
        let inc = (len as u64).saturating_mul(1_000_000) / self.rate_bps;
        let tat = match self.tat_us {
            None => now_us,
            Some(t) => t.max(now_us),
        };
        let release = tat.saturating_sub(self.burst_us).max(now_us);
        self.tat_us = Some(tat + inc.max(1));
        release
    }
}

// ---------------------------------------------------------------------------
// Gestor: arranca/para la captura según los límites deseados
// ---------------------------------------------------------------------------

type Sig = Vec<(String, u64)>; // (ruta en minúsculas, kbps) ordenado

#[derive(Default)]
struct Manager {
    #[cfg(windows)]
    engine: Option<win::Engine>,
    current: Sig,
    failed: Option<Sig>,
}

static MANAGER: Mutex<Option<Manager>> = Mutex::new(None);

fn signature(limits: &[DlLimit]) -> Sig {
    let mut sig: Sig = limits
        .iter()
        .filter(|l| l.kbps > 0 && !l.path.is_empty())
        .map(|l| (l.path.to_lowercase(), l.kbps))
        .collect();
    sig.sort();
    sig.dedup();
    sig
}

fn describe(limits: &[DlLimit]) -> String {
    limits
        .iter()
        .filter(|l| l.kbps > 0)
        .map(|l| format!("{} máx. {} kbps", l.app, l.kbps))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Aplica el conjunto deseado de límites de bajada. Devuelve notas para la
/// interfaz solo cuando algo cambia (arranque, actualización, parada o
/// fallo). Con la lista vacía la captura se cierra del todo.
pub fn set_limits(limits: Vec<DlLimit>) -> Vec<String> {
    let sig = signature(&limits);
    let mut guard = MANAGER.lock().unwrap_or_else(|e| e.into_inner());
    let mgr = guard.get_or_insert_with(Manager::default);

    if sig.is_empty() {
        let was = !mgr.current.is_empty();
        mgr.current.clear();
        mgr.failed = None;
        #[cfg(windows)]
        if let Some(engine) = mgr.engine.take() {
            engine.stop();
        }
        return if was {
            vec!["Límite de bajada retirado: captura del driver cerrada, tráfico normal.".into()]
        } else {
            Vec::new()
        };
    }
    if sig == mgr.current {
        return Vec::new(); // ya aplicado (o ya falló con esta misma firma)
    }
    if mgr.failed.as_ref() == Some(&sig) {
        return Vec::new();
    }

    #[cfg(windows)]
    {
        if let Some(engine) = &mgr.engine {
            engine.update(limits.clone());
            mgr.current = sig;
            mgr.failed = None;
            return vec![format!("Bajada actualizada con driver: {}.", describe(&limits))];
        }
        match win::Engine::start(limits.clone()) {
            Ok(engine) => {
                mgr.engine = Some(engine);
                mgr.current = sig;
                mgr.failed = None;
                vec![format!(
                    "Bajada real con driver incluido, también con VPN (se frena dentro del túnel): {}. {} Diagnóstico en ~/.grifo/driver-vpn.log.",
                    describe(&limits),
                    mgr.engine.as_ref().map(|e| e.diag_summary()).unwrap_or_default()
                )]
            }
            Err(e) => {
                mgr.failed = Some(sig);
                vec![format!(
                    "Bajada no aplicada: no pude cargar el driver WinDivert ({e}). Grifo sigue funcionando (subida y bloqueo no se afectan). Revisa administrador y antivirus."
                )]
            }
        }
    }
    #[cfg(not(windows))]
    {
        // Fuera de Windows (demo/pruebas) no hay captura que arrancar.
        mgr.current = sig;
        Vec::new()
    }
}

/// Cierra la captura al salir de Grifo: el tráfico vuelve a la normalidad.
pub fn stop() {
    let mut guard = MANAGER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mgr) = guard.as_mut() {
        mgr.current.clear();
        mgr.failed = None;
        #[cfg(windows)]
        if let Some(engine) = mgr.engine.take() {
            engine.stop();
        }
    }
}

/// ¿Hay captura de bajada activa ahora mismo? (para textos de estado)
pub fn active() -> bool {
    let guard = MANAGER.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map(|m| !m.current.is_empty() && m.failed.is_none()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4_packet(proto: u8, sport: u16, dport: u16) -> Vec<u8> {
        let mut p = vec![0u8; 40];
        p[0] = 0x45;
        p[9] = proto;
        p[12..16].copy_from_slice(&[93, 184, 216, 34]);
        p[16..20].copy_from_slice(&[192, 168, 1, 50]);
        p[20..22].copy_from_slice(&sport.to_be_bytes());
        p[22..24].copy_from_slice(&dport.to_be_bytes());
        p
    }

    #[test]
    fn parse_ipv4_tcp() {
        let p = parse_packet(&v4_packet(6, 443, 51000)).unwrap();
        assert_eq!(p.proto, 6);
        assert_eq!(p.src_port, 443);
        assert_eq!(p.dst_port, 51000);
        assert_eq!(p.src, ipv4_key([93, 184, 216, 34]));
        assert_eq!(p.dst, ipv4_key([192, 168, 1, 50]));
    }

    #[test]
    fn parse_ipv4_udp_y_rechazos() {
        assert_eq!(parse_packet(&v4_packet(17, 53, 53000)).unwrap().proto, 17);
        assert!(parse_packet(&v4_packet(1, 0, 0)).is_none()); // ICMP
        let mut frag = v4_packet(6, 443, 51000);
        frag[6] = 0x20; // MF
        assert!(parse_packet(&frag).is_none());
        assert!(parse_packet(&[0x45, 0, 0]).is_none());
        assert!(parse_packet(&[]).is_none());
    }

    #[test]
    fn parse_ipv6_tcp() {
        let mut p = vec![0u8; 60];
        p[0] = 0x60;
        p[6] = 6;
        p[8] = 0x26;
        p[24] = 0xfe;
        p[25] = 0x80;
        p[40..42].copy_from_slice(&443u16.to_be_bytes());
        p[42..44].copy_from_slice(&51001u16.to_be_bytes());
        let r = parse_packet(&p).unwrap();
        assert_eq!(r.proto, 6);
        assert_eq!(r.src_port, 443);
        assert_eq!(r.dst_port, 51001);
        assert_eq!(r.src[0], 0x26);
        assert_eq!(r.dst[0], 0xfe);
    }

    #[test]
    fn bucket_ritmo_sostenido() {
        let mut b = Bucket::new(64_000, 0);
        let r0 = b.schedule(1_000_000, 1000);
        let r1 = b.schedule(1_000_000, 1000);
        let r2 = b.schedule(1_000_000, 1000);
        assert_eq!(r0, 1_000_000);
        assert_eq!(r1 - r0, 15_625);
        assert_eq!(r2 - r1, 15_625);
        let mut last = r2;
        for _ in 0..61 {
            last = b.schedule(1_000_000, 1000);
        }
        assert!((984_000..=1_000_000).contains(&(last - 1_000_000)));
    }

    #[test]
    fn bucket_rafaga_y_recuperacion() {
        let mut b = Bucket::new(64_000, 16_000);
        for _ in 0..17 {
            assert_eq!(b.schedule(5_000_000, 1000), 5_000_000);
        }
        assert!(b.schedule(5_000_000, 1000) > 5_000_000);
        assert_eq!(b.schedule(7_000_000, 1000), 7_000_000);
    }

    #[test]
    fn firma_y_gestor_sin_limites() {
        let a = DlLimit { path: "C:\\Chrome\\chrome.exe".into(), app: "Chrome".into(), kbps: 512 };
        let b = DlLimit { path: "c:\\chrome\\CHROME.EXE".into(), app: "Chrome".into(), kbps: 512 };
        assert_eq!(signature(&[a]), signature(&[b]));
        assert!(set_limits(Vec::new()).is_empty());
        stop();
        assert!(!active());
    }

    #[test]
    fn clasifica_adaptadores_vpn() {
        assert!(classify_vpn_adapter("ExpressVPN Tunnel", "Wintun Userspace Tunnel", 53).is_some());
        assert!(classify_vpn_adapter("Ethernet 2", "TAP-Windows Adapter V9", 6).is_some());
        assert!(classify_vpn_adapter("wg0", "WireGuard Tunnel", 53).is_some());
        assert!(classify_vpn_adapter("OpenVPN Data Channel Offload for ExpressVPN", "OpenVPN Data Channel Offload", 53).is_some());
        assert!(classify_vpn_adapter("Tailscale", "Tailscale Tunnel", 53).is_some());
        assert!(classify_vpn_adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX201", 71).is_none());
        assert!(classify_vpn_adapter("Ethernet", "Realtek PCIe GbE Family Controller", 6).is_none());
        assert!(classify_vpn_adapter("Teredo Tunneling Pseudo-Interface", "Microsoft Teredo Tunneling Adapter", 131).is_none());
        assert!(classify_vpn_adapter("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter", 6).is_none());
    }

    #[test]
    fn anti_doble_freno() {
        assert!(is_tunnel_process(r"c:\program files (x86)\expressvpn\services\wgservice.exe"));
        assert!(!is_tunnel_process(r"c:\program files\google\chrome\application\chrome.exe"));
        // Interior siempre se frena; exterior del túnel solo si no hay
        // límites a apps normales (tope total); directo siempre.
        assert!(should_shape(true, false, true));
        assert!(!should_shape(false, true, true));
        assert!(should_shape(false, true, false));
        assert!(should_shape(false, false, true));
    }

    #[test]
    fn formato_diagnostico() {
        let d = DiagSnapshot {
            adapters: vec![AdapterInfo {
                if_idx: 21, ipv6_if_idx: 21, name: "ExpressVPN Tunnel".into(),
                description: "Wintun Userspace Tunnel".into(), if_type: 53, oper_up: true,
                ips: vec![ipv4_key([10, 8, 0, 2])], vpn: true, reason: "nombre/descripción de VPN".into(),
            }],
            matched: vec![(r"c:\chrome\chrome.exe".into(), 10, 15000)],
            inner_pkts: 10, inner_bytes: 15000, ..Default::default()
        };
        let t = format_diag(5, &d);
        assert!(t.contains("ExpressVPN Tunnel") && t.contains("VPN activa detectada: ExpressVPN Tunnel"));
        assert!(t.contains("10.8.0.2") && t.contains("casado"));
    }

    #[test]
    fn driver_embebido_es_el_oficial() {
        // Tamaños exactos del paquete oficial WinDivert 2.2.2 x64.
        assert_eq!(WINDIVERT_DLL.len(), 47_616);
        assert_eq!(WINDIVERT_SYS.len(), 94_144);
        assert_eq!(&WINDIVERT_DLL[..2], b"MZ");
        assert_eq!(&WINDIVERT_SYS[..2], b"MZ");
        assert!(String::from_utf8_lossy(WINDIVERT_LICENSE).contains("LGPL"));
    }
}

// ---------------------------------------------------------------------------
// Windows: WinDivert + tablas del sistema (FFI directo, sin crates)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::{BinaryHeap, HashSet, VecDeque};
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, RwLock};
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;
    type Bool = i32;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Addr {
        words: [u64; 10], // WINDIVERT_ADDRESS = 80 bytes
    }
    impl Addr {
        fn zero() -> Self {
            Addr { words: [0; 10] }
        }
        fn byte(&self, off: usize) -> u8 {
            let p = self.words.as_ptr() as *const u8;
            unsafe { *p.add(off) }
        }
        fn u16_at(&self, off: usize) -> u16 {
            u16::from_le_bytes([self.byte(off), self.byte(off + 1)])
        }
        fn u32_at(&self, off: usize) -> u32 {
            u32::from_le_bytes([self.byte(off), self.byte(off + 1), self.byte(off + 2), self.byte(off + 3)])
        }
        fn bytes16(&self, off: usize) -> [u8; 16] {
            let mut b = [0u8; 16];
            for i in 0..16 {
                b[i] = self.byte(off + i);
            }
            b
        }
        fn event(&self) -> u8 {
            self.byte(9)
        }
        /// Network.IfIdx: interfaz por la que entró el paquete (offset 16
        /// en WINDIVERT_ADDRESS, tras Timestamp y los bitfields).
        fn if_idx(&self) -> u32 {
            self.u32_at(16)
        }
    }

    type FnOpen = unsafe extern "system" fn(*const u8, i32, i16, u64) -> Handle;
    type FnRecv = unsafe extern "system" fn(Handle, *mut u8, u32, *mut u32, *mut Addr) -> Bool;
    type FnSend = unsafe extern "system" fn(Handle, *const u8, u32, *mut u32, *const Addr) -> Bool;
    type FnShutdown = unsafe extern "system" fn(Handle, i32) -> Bool;
    type FnClose = unsafe extern "system" fn(Handle) -> Bool;
    type FnSetParam = unsafe extern "system" fn(Handle, i32, u64) -> Bool;

    #[derive(Clone, Copy)]
    struct Divert {
        open: FnOpen,
        recv: FnRecv,
        send: FnSend,
        shutdown: FnShutdown,
        close: FnClose,
        set_param: FnSetParam,
    }
    unsafe impl Send for Divert {}
    unsafe impl Sync for Divert {}

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module_id: u32,
        threads: u32,
        parent_pid: u32,
        pri_base: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetExtendedTcpTable(table: *mut u8, size: *mut u32, order: Bool, af: u32, class: i32, reserved: u32) -> u32;
        fn GetExtendedUdpTable(table: *mut u8, size: *mut u32, order: Bool, af: u32, class: i32, reserved: u32) -> u32;
    }

    extern "system" {
        fn LoadLibraryW(name: *const u16) -> Handle;
        fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snap: Handle, entry: *mut ProcessEntry) -> Bool;
        fn Process32NextW(snap: Handle, entry: *mut ProcessEntry) -> Bool;
        fn OpenProcess(access: u32, inherit: Bool, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> Bool;
        fn CloseHandle(h: Handle) -> Bool;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Carpeta con WinDivert.dll + WinDivert64.sys listos para cargar.
    /// Instalado: junto a Grifo.exe (los deja el instalador). Portable solo:
    /// se extraen los embebidos a %LOCALAPPDATA%\Grifo\driver-2.2.2.
    fn divert_dir() -> Result<PathBuf, String> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let ok = |d: &PathBuf| {
            std::fs::metadata(d.join("WinDivert.dll")).map(|m| m.len() as usize == WINDIVERT_DLL.len()).unwrap_or(false)
                && std::fs::metadata(d.join("WinDivert64.sys")).map(|m| m.len() as usize == WINDIVERT_SYS.len()).unwrap_or(false)
        };
        if ok(&exe_dir) {
            return Ok(exe_dir);
        }
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join("Grifo").join(format!("driver-{WINDIVERT_VERSION}"));
        std::fs::create_dir_all(&dir).map_err(|e| format!("no pude preparar la carpeta del driver: {e}"))?;
        for (name, bytes) in [
            ("WinDivert.dll", WINDIVERT_DLL),
            ("WinDivert64.sys", WINDIVERT_SYS),
            ("LICENSE-WinDivert.txt", WINDIVERT_LICENSE),
        ] {
            let dst = dir.join(name);
            if std::fs::metadata(&dst).map(|m| m.len() as usize == bytes.len()).unwrap_or(false) {
                continue;
            }
            let tmp = dir.join(format!("{name}.new"));
            std::fs::write(&tmp, bytes).map_err(|e| format!("no pude extraer {name}: {e}"))?;
            if std::fs::rename(&tmp, &dst).is_err() {
                let _ = std::fs::remove_file(&tmp);
                if !dst.exists() {
                    return Err(format!("no pude dejar {name} junto al driver"));
                }
            }
        }
        if ok(&dir) {
            Ok(dir)
        } else {
            Err("faltan WinDivert.dll/WinDivert64.sys junto a Grifo.exe".into())
        }
    }

    fn load_divert(dir: &PathBuf) -> Result<Divert, String> {
        unsafe {
            let dll_path = dir.join("WinDivert.dll");
            let module = LoadLibraryW(wide(&dll_path.to_string_lossy()).as_ptr());
            if module.is_null() {
                return Err(format!("Windows no cargó WinDivert.dll (error {})", GetLastError()));
            }
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let p = GetProcAddress(module, concat!($name, "\0").as_ptr());
                    if p.is_null() {
                        return Err(format!("WinDivert.dll no trae {}: versión incompatible", $name));
                    }
                    std::mem::transmute::<*mut c_void, $ty>(p)
                }};
            }
            Ok(Divert {
                open: sym!("WinDivertOpen", FnOpen),
                recv: sym!("WinDivertRecv", FnRecv),
                send: sym!("WinDivertSend", FnSend),
                shutdown: sym!("WinDivertShutdown", FnShutdown),
                close: sym!("WinDivertClose", FnClose),
                set_param: sym!("WinDivertSetParam", FnSetParam),
            })
        }
    }

    #[derive(Default)]
    struct Counters {
        inner_pkts: AtomicU64,
        inner_bytes: AtomicU64,
        outer_pkts: AtomicU64,
        direct_pkts: AtomicU64,
        shaped_pkts: AtomicU64,
        dropped_pkts: AtomicU64,
        skipped_outer_pkts: AtomicU64,
        unmatched_pkts: AtomicU64,
    }

    struct Shared {
        stop: AtomicBool,
        flow_map: RwLock<HashMap<FlowKey, u32>>,
        table_map: RwLock<HashMap<FlowKey, u32>>,
        udp_local: RwLock<HashMap<u16, u32>>,
        /// PID -> (ruta en minúsculas, kbps) según las reglas vigentes.
        pid_limits: RwLock<HashMap<u32, (String, u64)>>,
        limits: RwLock<Vec<DlLimit>>,
        /// Adaptadores enumerados (con la marca VPN) y su refresco.
        adapters: RwLock<Vec<AdapterInfo>>,
        counters: Counters,
        /// ruta -> (paquetes, bytes) casados con límite.
        matched: Mutex<HashMap<String, (u64, u64)>>,
        started: Instant,
    }

    impl Shared {
        fn vpn_active(&self) -> bool {
            self.adapters.read().unwrap().iter().any(|a| a.vpn && a.oper_up)
        }
        /// ¿Entró por el adaptador virtual de la VPN (interior descifrado)?
        /// Por IfIdx del adaptador o por IP destino = IP del túnel.
        fn is_inner(&self, if_idx: u32, dst: &IpKey) -> bool {
            self.adapters.read().unwrap().iter().any(|a| {
                a.vpn && a.oper_up
                    && (a.if_idx == if_idx || a.ipv6_if_idx == if_idx || a.ips.contains(dst))
            })
        }
        fn has_app_limit(&self) -> bool {
            self.limits.read().unwrap().iter().any(|l| l.kbps > 0 && !is_tunnel_process(&l.path.to_lowercase()))
        }
        fn snapshot(&self) -> DiagSnapshot {
            let c = &self.counters;
            let mut matched: Vec<(String, u64, u64)> = self
                .matched.lock().unwrap().iter()
                .map(|(k, v)| (k.clone(), v.0, v.1)).collect();
            matched.sort();
            DiagSnapshot {
                adapters: self.adapters.read().unwrap().clone(),
                matched,
                inner_pkts: c.inner_pkts.load(Ordering::Relaxed),
                inner_bytes: c.inner_bytes.load(Ordering::Relaxed),
                outer_pkts: c.outer_pkts.load(Ordering::Relaxed),
                direct_pkts: c.direct_pkts.load(Ordering::Relaxed),
                shaped_pkts: c.shaped_pkts.load(Ordering::Relaxed),
                dropped_pkts: c.dropped_pkts.load(Ordering::Relaxed),
                skipped_outer_pkts: c.skipped_outer_pkts.load(Ordering::Relaxed),
                unmatched_pkts: c.unmatched_pkts.load(Ordering::Relaxed),
            }
        }
        fn diag_summary(&self) -> String {
            let adapters = self.adapters.read().unwrap();
            let vpn: Vec<&str> = adapters.iter().filter(|a| a.vpn && a.oper_up).map(|a| a.name.as_str()).collect();
            if vpn.is_empty() {
                "Sin adaptador VPN detectado (directo, o VPN sin adaptador virtual).".into()
            } else {
                format!("VPN detectada: {} (se frena dentro del túnel).", vpn.join(", "))
            }
        }
    }

    fn diag_path() -> PathBuf {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        home.join(".grifo").join("driver-vpn.log")
    }

    /// Anexa una foto del diagnóstico a ~/.grifo/driver-vpn.log (con tope).
    fn write_diag(shared: &Shared, header: &str) {
        use std::io::Write;
        let path = diag_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(&path).map(|m| m.len() > 262_144).unwrap_or(false) {
            let _ = std::fs::write(&path, "");
        }
        let elapsed = shared.started.elapsed().as_secs();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = write!(f, "{header}\n{}", format_diag(elapsed, &shared.snapshot()));
        }
    }

    fn pwstr(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        unsafe {
            let mut len = 0usize;
            while len < 512 && *p.add(len) != 0 {
                len += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
        }
    }

    /// Enumera adaptadores con GetAdaptersAddresses y marca los de VPN.
    fn refresh_adapters(shared: &Shared) {
        use windows_sys::Win32::NetworkManagement::IpHelper::{
            GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
            GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
        };
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST
            | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size: u32 = 0;
        unsafe { GetAdaptersAddresses(0, flags, std::ptr::null(), std::ptr::null_mut(), &mut size) };
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetAdaptersAddresses(0, flags, std::ptr::null(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut size)
        };
        if rc != 0 {
            return;
        }
        let mut out: Vec<AdapterInfo> = Vec::new();
        let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !cur.is_null() {
            let a = unsafe { &*cur };
            let name = pwstr(a.FriendlyName);
            let description = pwstr(a.Description);
            let mut ips: Vec<IpKey> = Vec::new();
            let mut uni = a.FirstUnicastAddress;
            while !uni.is_null() {
                let u = unsafe { &*uni };
                let sa = u.Address.lpSockaddr;
                if !sa.is_null() {
                    let family = unsafe { (*sa).sa_family };
                    if family == 2 {
                        let b = unsafe { std::slice::from_raw_parts(sa as *const u8, 8) };
                        ips.push(ipv4_key([b[4], b[5], b[6], b[7]]));
                    } else if family == 23 {
                        let b = unsafe { std::slice::from_raw_parts(sa as *const u8, 24) };
                        let mut k = [0u8; 16];
                        k.copy_from_slice(&b[8..24]);
                        ips.push(k);
                    }
                }
                uni = u.Next;
            }
            let reason = classify_vpn_adapter(&name, &description, a.IfType);
            out.push(AdapterInfo {
                if_idx: unsafe { a.Anonymous1.Anonymous.IfIndex },
                ipv6_if_idx: a.Ipv6IfIndex,
                name,
                description,
                if_type: a.IfType,
                oper_up: a.OperStatus == 1, // IfOperStatusUp
                ips,
                vpn: reason.is_some(),
                reason: reason.unwrap_or("").into(),
            });
            cur = a.Next;
        }
        *shared.adapters.write().unwrap() = out;
    }

    impl Shared {
        fn packet_limit(&self, p: &Parsed) -> Option<(String, u64)> {
            let key = FlowKey { proto: p.proto, local: p.dst, local_port: p.dst_port, remote: p.src, remote_port: p.src_port };
            let pid = self
                .flow_map
                .read()
                .unwrap()
                .get(&key)
                .copied()
                .or_else(|| self.table_map.read().unwrap().get(&key).copied())
                .or_else(|| if p.proto == 17 { self.udp_local.read().unwrap().get(&p.dst_port).copied() } else { None })?;
            self.pid_limits.read().unwrap().get(&pid).cloned()
        }
    }

    fn table_bytes(tcp: bool, af: u32, class: i32) -> Option<Vec<u8>> {
        unsafe {
            let mut size: u32 = 0;
            let f = if tcp { GetExtendedTcpTable } else { GetExtendedUdpTable };
            f(std::ptr::null_mut(), &mut size, 0, af, class, 0);
            if size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if f(buf.as_mut_ptr(), &mut size, 0, af, class, 0) != 0 {
                return None;
            }
            buf.truncate(size as usize);
            Some(buf)
        }
    }

    fn rd_u32(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    }
    fn mib_port(v: u32) -> u16 {
        u16::from_be((v & 0xffff) as u16)
    }

    /// Reconstruye el mapa de flujos desde las tablas del sistema (cubre
    /// conexiones ya abiertas, que la capa FLOW no puede ver).
    fn refresh_tables(shared: &Shared) {
        let mut map: HashMap<FlowKey, u32> = HashMap::new();
        let mut udp: HashMap<u16, u32> = HashMap::new();
        if let Some(b) = table_bytes(true, 2, 5) {
            if b.len() >= 4 {
                let n = rd_u32(&b, 0) as usize;
                for i in 0..n {
                    let o = 4 + i * 24;
                    if o + 24 > b.len() {
                        break;
                    }
                    map.insert(
                        FlowKey {
                            proto: 6,
                            local: ipv4_key(rd_u32(&b, o + 4).to_le_bytes()),
                            local_port: mib_port(rd_u32(&b, o + 8)),
                            remote: ipv4_key(rd_u32(&b, o + 12).to_le_bytes()),
                            remote_port: mib_port(rd_u32(&b, o + 16)),
                        },
                        rd_u32(&b, o + 20),
                    );
                }
            }
        }
        if let Some(b) = table_bytes(true, 23, 5) {
            if b.len() >= 4 {
                let n = rd_u32(&b, 0) as usize;
                for i in 0..n {
                    let o = 4 + i * 56;
                    if o + 56 > b.len() {
                        break;
                    }
                    let mut local = [0u8; 16];
                    let mut remote = [0u8; 16];
                    local.copy_from_slice(&b[o..o + 16]);
                    remote.copy_from_slice(&b[o + 24..o + 40]);
                    map.insert(
                        FlowKey { proto: 6, local, local_port: mib_port(rd_u32(&b, o + 20)), remote, remote_port: mib_port(rd_u32(&b, o + 44)) },
                        rd_u32(&b, o + 52),
                    );
                }
            }
        }
        if let Some(b) = table_bytes(false, 2, 1) {
            if b.len() >= 4 {
                let n = rd_u32(&b, 0) as usize;
                for i in 0..n {
                    let o = 4 + i * 12;
                    if o + 12 > b.len() {
                        break;
                    }
                    udp.insert(mib_port(rd_u32(&b, o + 4)), rd_u32(&b, o + 8));
                }
            }
        }
        if let Some(b) = table_bytes(false, 23, 1) {
            if b.len() >= 4 {
                let n = rd_u32(&b, 0) as usize;
                for i in 0..n {
                    let o = 4 + i * 28;
                    if o + 28 > b.len() {
                        break;
                    }
                    udp.insert(mib_port(rd_u32(&b, o + 20)), rd_u32(&b, o + 24));
                }
            }
        }
        *shared.table_map.write().unwrap() = map;
        *shared.udp_local.write().unwrap() = udp;
    }

    fn addr_variants(raw: [u8; 16]) -> Vec<IpKey> {
        let mut out: Vec<IpKey> = Vec::new();
        let mut swapped = [0u8; 16];
        for w in 0..4 {
            for i in 0..4 {
                swapped[w * 4 + i] = raw[w * 4 + (3 - i)];
            }
        }
        for cand in [raw, swapped] {
            if !out.contains(&cand) {
                out.push(cand);
            }
            if cand[..10] == [0u8; 10] && cand[10] == 0xff && cand[11] == 0xff {
                let k = ipv4_key([cand[12], cand[13], cand[14], cand[15]]);
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            if cand[..12] == [0u8; 12] && cand[12..] != [0u8; 4] {
                let k = ipv4_key([cand[12], cand[13], cand[14], cand[15]]);
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            if cand[4..] == [0u8; 12] && cand[..4] != [0u8; 4] {
                let k = ipv4_key([cand[0], cand[1], cand[2], cand[3]]);
                if !out.contains(&k) {
                    out.push(k);
                }
            }
        }
        out
    }

    fn flow_keys(addr: &Addr) -> (Vec<FlowKey>, u32) {
        let pid = addr.u32_at(32);
        let proto = addr.byte(72);
        let locals = addr_variants(addr.bytes16(36));
        let remotes = addr_variants(addr.bytes16(52));
        let lp = addr.u16_at(68);
        let rp = addr.u16_at(70);
        let mut keys = Vec::new();
        for &local in &locals {
            for &remote in &remotes {
                for lport in [lp, lp.swap_bytes()] {
                    for rport in [rp, rp.swap_bytes()] {
                        let k = FlowKey { proto, local, local_port: lport, remote, remote_port: rport };
                        if !keys.contains(&k) {
                            keys.push(k);
                        }
                    }
                }
            }
        }
        (keys, pid)
    }

    fn list_processes() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(0x0000_0002, 0); // TH32CS_SNAPPROCESS
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut entry: ProcessEntry = std::mem::zeroed();
            entry.size = std::mem::size_of::<ProcessEntry>() as u32;
            let mut ok = Process32FirstW(snap, &mut entry);
            while ok != 0 {
                let end = entry.exe.iter().position(|&c| c == 0).unwrap_or(260);
                out.push((entry.pid, String::from_utf16_lossy(&entry.exe[..end])));
                ok = Process32NextW(snap, &mut entry);
            }
            CloseHandle(snap);
        }
        out
    }

    fn process_path(pid: u32) -> Option<String> {
        unsafe {
            // PROCESS_QUERY_LIMITED_INFORMATION
            let h = OpenProcess(0x1000, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(h);
            if ok == 0 || size == 0 {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..size as usize]))
        }
    }

    /// PID -> límite según las reglas por ruta vigentes. Solo resuelve la
    /// ruta completa de procesos cuyo nombre coincide con alguna regla.
    fn refresh_pid_limits(shared: &Shared, cache: &mut HashMap<u32, (String, Option<String>)>) {
        let limits = shared.limits.read().unwrap().clone();
        let wanted: HashMap<String, u64> = limits.iter().map(|l| (l.path.to_lowercase(), l.kbps)).collect();
        let basenames: HashSet<String> = limits
            .iter()
            .map(|l| l.path.rsplit(['\\', '/']).next().unwrap_or(&l.path).to_lowercase())
            .collect();
        let mut map: HashMap<u32, (String, u64)> = HashMap::new();
        let procs = list_processes();
        let alive: HashSet<u32> = procs.iter().map(|(pid, _)| *pid).collect();
        cache.retain(|pid, _| alive.contains(pid));
        for (pid, name) in procs {
            if !basenames.contains(&name.to_lowercase()) {
                continue;
            }
            let path = match cache.get(&pid) {
                Some((cached_name, path)) if *cached_name == name => path.clone(),
                _ => {
                    let path = process_path(pid);
                    cache.insert(pid, (name.clone(), path.clone()));
                    path
                }
            };
            if let Some(path) = path {
                let lower = path.to_lowercase();
                if let Some(kbps) = wanted.get(&lower) {
                    map.insert(pid, (lower, *kbps));
                }
            }
        }
        *shared.pid_limits.write().unwrap() = map;
    }

    struct Queued {
        release: Instant,
        seq: u64,
        pkt: Vec<u8>,
        addr: Addr,
    }
    impl PartialEq for Queued {
        fn eq(&self, other: &Self) -> bool {
            self.release == other.release && self.seq == other.seq
        }
    }
    impl Eq for Queued {}
    impl PartialOrd for Queued {
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(other))
        }
    }
    impl Ord for Queued {
        // BinaryHeap saca el mayor: invertimos para sacar el más temprano.
        fn cmp(&self, other: &Self) -> std::cmp::Ordering {
            other.release.cmp(&self.release).then(other.seq.cmp(&self.seq))
        }
    }

    pub struct Engine {
        shared: Arc<Shared>,
        divert: Divert,
        flow_h: usize,
        net_h: usize,
        threads: Vec<std::thread::JoinHandle<()>>,
    }

    impl Engine {
        pub fn start(limits: Vec<DlLimit>) -> Result<Engine, String> {
            if !crate::backend::is_admin() {
                return Err("Grifo no corre como administrador".into());
            }
            let dir = divert_dir()?;
            let divert = load_divert(&dir)?;
            let shared = Arc::new(Shared {
                stop: AtomicBool::new(false),
                flow_map: RwLock::new(HashMap::new()),
                table_map: RwLock::new(HashMap::new()),
                udp_local: RwLock::new(HashMap::new()),
                pid_limits: RwLock::new(HashMap::new()),
                limits: RwLock::new(limits),
                adapters: RwLock::new(Vec::new()),
                counters: Counters::default(),
                matched: Mutex::new(HashMap::new()),
                started: Instant::now(),
            });
            refresh_adapters(&shared);
            refresh_tables(&shared);
            refresh_pid_limits(&shared, &mut HashMap::new());

            // El driver se carga solo al abrir el primer handle (admin):
            // no hay servicio que instalar a mano.
            let (flow_handle, net_handle) = unsafe {
                let flow = (divert.open)(b"true\0".as_ptr(), 2, 0, 0);
                let net = (divert.open)(b"inbound and !loopback and (tcp or udp)\0".as_ptr(), 0, 0, 0);
                if net.is_null() {
                    let err = GetLastError();
                    if !flow.is_null() {
                        (divert.close)(flow);
                    }
                    return Err(match err {
                        5 => "acceso denegado al driver (administrador/antivirus)".into(),
                        577 => "Windows rechazó la firma del driver (error 577)".into(),
                        2 => "no se encuentra WinDivert64.sys junto a la DLL".into(),
                        e => format!("WinDivert no abrió la captura (error {e}); revisa antivirus"),
                    });
                }
                (divert.set_param)(net, 0, 8192); // QUEUE_LENGTH
                (divert.set_param)(net, 1, 4000); // QUEUE_TIME ms
                (divert.set_param)(net, 2, 16_777_216); // QUEUE_SIZE
                (flow, net)
            };
            let flow_h = flow_handle as usize;
            let net_h = net_handle as usize;
            let mut threads = Vec::new();

            if flow_h != 0 {
                let sh = shared.clone();
                threads.push(std::thread::spawn(move || {
                    let handle = flow_h as Handle;
                    loop {
                        let mut addr = Addr::zero();
                        let mut len: u32 = 0;
                        let ok = unsafe { (divert.recv)(handle, std::ptr::null_mut(), 0, &mut len, &mut addr) };
                        if ok == 0 {
                            break;
                        }
                        let (keys, pid) = flow_keys(&addr);
                        let mut map = sh.flow_map.write().unwrap();
                        match addr.event() {
                            1 => {
                                for k in keys {
                                    map.insert(k, pid);
                                }
                            }
                            2 => {
                                for k in keys {
                                    map.remove(&k);
                                }
                            }
                            _ => {}
                        }
                    }
                }));
            }

            let (tx, rx) = mpsc::channel::<Queued>();

            // Emisor: suelta cada paquete a su hora; al parar, vacía sin esperar.
            {
                let sh = shared.clone();
                threads.push(std::thread::spawn(move || {
                    let handle = net_h as Handle;
                    let mut heap: BinaryHeap<Queued> = BinaryHeap::new();
                    let mut disconnected = false;
                    loop {
                        if !disconnected {
                            let wait = match heap.peek() {
                                Some(q) if !sh.stop.load(Ordering::SeqCst) => {
                                    q.release.saturating_duration_since(Instant::now()).min(Duration::from_millis(5))
                                }
                                _ => Duration::from_millis(5),
                            };
                            match rx.recv_timeout(wait) {
                                Ok(q) => heap.push(q),
                                Err(mpsc::RecvTimeoutError::Disconnected) => disconnected = true,
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                            }
                        }
                        let now = Instant::now();
                        while let Some(q) = heap.peek() {
                            if !sh.stop.load(Ordering::SeqCst) && q.release > now {
                                break;
                            }
                            let q = heap.pop().unwrap();
                            let mut sent: u32 = 0;
                            unsafe { (divert.send)(handle, q.pkt.as_ptr(), q.pkt.len() as u32, &mut sent, &q.addr) };
                        }
                        if disconnected && heap.is_empty() {
                            break;
                        }
                    }
                }));
            }

            // Receptor: clasifica por app y programa; lo demás pasa al instante.
            {
                let sh = shared.clone();
                threads.push(std::thread::spawn(move || {
                    let handle = net_h as Handle;
                    // ruta -> (kbps, bucket, cola (hora de salida, bytes), bytes en cola)
                    let mut buckets: HashMap<String, (u64, Bucket, VecDeque<(u64, u64)>, u64)> = HashMap::new();
                    let mut seq: u64 = 0;
                    let t0 = Instant::now();
                    let mut buf = vec![0u8; 65_575];
                    loop {
                        let mut addr = Addr::zero();
                        let mut len: u32 = 0;
                        let ok = unsafe { (divert.recv)(handle, buf.as_mut_ptr(), buf.len() as u32, &mut len, &mut addr) };
                        if ok == 0 {
                            break;
                        }
                        let pkt = &buf[..len as usize];
                        let parsed = parse_packet(pkt);
                        let limit = parsed.as_ref().and_then(|p| sh.packet_limit(p));
                        let Some((path, kbps)) = limit else {
                            sh.counters.unmatched_pkts.fetch_add(1, Ordering::Relaxed);
                            let mut sent: u32 = 0;
                            unsafe { (divert.send)(handle, pkt.as_ptr(), len, &mut sent, &addr) };
                            continue;
                        };
                        // Interior (adaptador VPN, ya descifrado) vs exterior
                        // cifrado del túnel vs directo sin VPN.
                        let dst = parsed.map(|p| p.dst).unwrap_or([0u8; 16]);
                        let inner = sh.is_inner(addr.if_idx(), &dst);
                        let tunnel = is_tunnel_process(&path);
                        {
                            let mut m = sh.matched.lock().unwrap();
                            let e = m.entry(path.clone()).or_insert((0, 0));
                            e.0 += 1;
                            e.1 += len as u64;
                        }
                        if inner {
                            sh.counters.inner_pkts.fetch_add(1, Ordering::Relaxed);
                            sh.counters.inner_bytes.fetch_add(len as u64, Ordering::Relaxed);
                        } else if tunnel && sh.vpn_active() {
                            sh.counters.outer_pkts.fetch_add(1, Ordering::Relaxed);
                        } else {
                            sh.counters.direct_pkts.fetch_add(1, Ordering::Relaxed);
                        }
                        if !should_shape(inner, tunnel, sh.has_app_limit()) {
                            // Exterior del túnel con límites a apps: esos
                            // bytes ya se frenan dentro; no frenar dos veces.
                            sh.counters.skipped_outer_pkts.fetch_add(1, Ordering::Relaxed);
                            let mut sent: u32 = 0;
                            unsafe { (divert.send)(handle, pkt.as_ptr(), len, &mut sent, &addr) };
                            continue;
                        }
                        sh.counters.shaped_pkts.fetch_add(1, Ordering::Relaxed);
                        let rate_bps = (kbps.saturating_mul(1000) / 8).max(1);
                        let now_us = t0.elapsed().as_micros() as u64;
                        let entry = buckets.entry(path).or_insert_with(|| {
                            let burst = (rate_bps / 4).clamp(16_384, 262_144);
                            (kbps, Bucket::new(rate_bps, burst), VecDeque::new(), 0)
                        });
                        if entry.0 != kbps {
                            let burst = (rate_bps / 4).clamp(16_384, 262_144);
                            entry.0 = kbps;
                            entry.1 = Bucket::new(rate_bps, burst);
                        }
                        // Lo ya vencido salió de la cola: deja de contar.
                        while let Some(&(release, bytes)) = entry.2.front() {
                            if release > now_us { break; }
                            entry.2.pop_front();
                            entry.3 = entry.3.saturating_sub(bytes);
                        }
                        let queue_cap = (rate_bps * 2).clamp(256_000, 4_000_000);
                        if entry.3 + len as u64 > queue_cap {
                            // Cola llena: descartar (TCP retransmite y baja el ritmo).
                            sh.counters.dropped_pkts.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        let release_us = entry.1.schedule(now_us, len as usize);
                        entry.2.push_back((release_us, len as u64));
                        entry.3 += len as u64;
                        seq += 1;
                        let when = t0 + Duration::from_micros(release_us);
                        if tx.send(Queued { release: when, seq, pkt: pkt.to_vec(), addr }).is_err() {
                            break;
                        }
                    }
                }));
            }

            // Refresco: tablas del sistema y PID -> límite por ruta.
            {
                let sh = shared.clone();
                threads.push(std::thread::spawn(move || {
                    let mut cache: HashMap<u32, (String, Option<String>)> = HashMap::new();
                    let mut tick: u64 = 0;
                    while !sh.stop.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(700));
                        if sh.stop.load(Ordering::SeqCst) {
                            break;
                        }
                        tick += 1;
                        refresh_tables(&sh);
                        refresh_pid_limits(&sh, &mut cache);
                        if tick % 4 == 0 {
                            refresh_adapters(&sh); // la VPN puede conectar después
                        }
                        if tick % 7 == 0 {
                            write_diag(&sh, "--- foto periódica ---");
                        }
                    }
                }));
            }

            write_diag(&shared, "=== Grifo: captura de bajada arrancada ===");
            Ok(Engine { shared, divert, flow_h, net_h, threads })
        }

        pub fn update(&self, limits: Vec<DlLimit>) {
            *self.shared.limits.write().unwrap() = limits;
            refresh_adapters(&self.shared);
            refresh_pid_limits(&self.shared, &mut HashMap::new());
            write_diag(&self.shared, "--- límites actualizados ---");
        }

        pub fn diag_summary(&self) -> String {
            self.shared.diag_summary()
        }

        pub fn stop(mut self) {
            self.shared.stop.store(true, Ordering::SeqCst);
            unsafe {
                if self.flow_h != 0 {
                    (self.divert.shutdown)(self.flow_h as Handle, 3);
                }
                (self.divert.shutdown)(self.net_h as Handle, 1); // solo RECV: el emisor vacía la cola
            }
            for t in self.threads.drain(..) {
                let _ = t.join();
            }
            write_diag(&self.shared, "=== Grifo: captura de bajada cerrada ===");
            unsafe {
                if self.flow_h != 0 {
                    (self.divert.close)(self.flow_h as Handle);
                }
                (self.divert.close)(self.net_h as Handle);
            }
        }
    }
}
