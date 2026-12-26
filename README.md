# Grifo

Control de ancho de banda por aplicación para Windows, gratis y de código
abierto. Rust nativo (egui, GPU, sin WebView): rápido, ligero, sin telemetría.

![Grifo](captura-ambos-modos.png)

## Qué hace
Actividad en vivo por aplicación, filtros, aplicaciones, redes (Internet/red
local), reglas con programador, bloqueador (permitir/denegar/preguntar),
prioridades, cuotas, estadísticas, historial y ajustes. Actualización dentro
de la app desde GitHub Releases.

## Límites reales (honestidad)
- Subida por app: real, con QoS de Windows (pide administrador).
- Bloqueo entrada/salida: real, con el firewall de Windows (administrador).
- Bajada por app: Windows QoS no regula la entrada; la regla se guarda y se
  marca, pero no se aplica sin un driver propio.

## Donar / Donate
USDT (BEP20 / BNB Smart Chain): `0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073`

## English
Free, open-source per-application bandwidth control for Windows. Native Rust
(egui, GPU, no WebView), no telemetry, everything local. Upload limits via
Windows QoS and blocking via Windows Firewall (admin required); download
limits per app are stored but cannot be enforced by QoS. Donations (USDT
BEP20): `0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073`

MIT License. Visual inspired by modern dark desktop apps; code is original,
no third-party brand assets.
