//! Pruebas del motor (sin interfaz): agrupación de tráfico, claves, versiones, zonas, horarios,
//! fechas, búsqueda difusa, reglas antiguas y DSCP.
use crate::backend::*;
use crate::store::*;
use serde_json::json;
use std::collections::HashMap;

#[test]
fn agrupa() {
    let data = json!({"procs":{"10":{"name":"chrome","path":"C:\\Chrome\\chrome.exe"}},
        "conns":[{"proto":"TCP","local":"192.168.1.5:5000","remote":"142.250.1.1:443","state":"Established","pid":10},
                 {"proto":"UDP","local":"0.0.0.0:5353","remote":"","state":"Bound","pid":10}]});
    let mut traffic = HashMap::new();
    traffic.insert(10u32, [3000u64, 1500, 1000, 0]);
    let (apps, conns) = group_apps(&data, &traffic, 1.5);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].conns, 2);
    assert_eq!(apps[0].dl, 2000);
    assert_eq!(apps[0].lan_rx, 1000);
    assert_eq!(conns.len(), 2);
}

#[test]
fn claves_y_versiones() {
    assert_eq!(policy_key("C:\\Program Files\\chrome.exe"), "chromeexe");
    assert!(version_tuple("1.2.0") > version_tuple("1.1.0"));
    assert_eq!(fmt_speed(2048, 0), "2.0 KB/s");
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
}

#[test]
fn zonas() {
    assert!(remote_is_lan("192.168.1.20:8009"));
    assert!(remote_is_lan("10.0.0.1:53"));
    assert!(remote_is_lan("fe80::1:443"));
    assert!(!remote_is_lan("142.250.72.14:443"));
    assert!(!remote_is_lan("2a00:1450:4003::200e:443"));
}

#[test]
fn horarios() {
    let mut r = Rule { sched_on: true, from: "22:00".into(), to: "06:00".into(), ..Default::default() };
    let at = |h, wd| Now { y: 2026, mo: 12, d: 26, h, mi: 0, s: 0, wd };
    assert!(schedule_active(&r, &at(23, 5)));
    assert!(schedule_active(&r, &at(3, 6)));
    assert!(!schedule_active(&r, &at(12, 5)));
    r.from = "08:00".into(); r.to = "17:00".into(); r.days = [true, true, true, true, true, false, false];
    assert!(schedule_active(&r, &at(9, 0)));
    assert!(!schedule_active(&r, &at(9, 5)));
    r.sched_on = false;
    assert!(schedule_active(&r, &at(3, 6)));
}

#[test]
fn fechas() {
    let n = days_from_civil(2026, 12, 26);
    assert_eq!(civil_from_days(n), (2026, 12, 26));
    assert_eq!(Now::key_of(n - 30), "2026-11-26");
    assert_eq!(Now::parse_day("2026-12-26"), Some(n));
}

#[test]
fn difuso() {
    assert!(crate::fuzzy("act", "Ir a Actividad").is_some());
    assert!(crate::fuzzy("xyz", "Ir a Actividad").is_none());
    assert!(crate::fuzzy("estad", "Ir a Estadísticas").unwrap().0 > crate::fuzzy("estad", "Ajustes › Estadísticas y otras cosas largas").unwrap().0 - 100);
}

#[test]
fn reglas_antiguas_se_leen() {
    let r: Rules = serde_json::from_str(r#"{"C:\\a.exe":{"app":"a","path":"C:\\a.exe","dl_kbps":0,"ul_kbps":512,"blocked":false}}"#).unwrap();
    let a = &r["C:\\a.exe"];
    assert_eq!(a.ul_kbps, 512);
    assert!(a.enabled);
    assert_eq!(a.priority, "Normal");
}

#[test]
fn dscp() {
    assert_eq!(priority_dscp("Crítica"), Some(46));
    assert_eq!(priority_dscp("Normal"), None);
}

#[test]
fn tokens_glint() {
    let light = crate::glint::Tokens::light();
    let dark = crate::glint::Tokens::dark();
    assert!(!light.dark && dark.dark);
    assert_ne!(light.background, dark.background);
    assert_eq!(crate::glint::ACCENTS[0].0, "Agua");
}
