# Grifo

[![Descargar Grifo para Windows](https://img.shields.io/badge/%E2%AC%87_Descargar_Grifo_para_Windows-0ea5e9?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/kxxqva/grifo/releases/latest)

**[⬇ Descargar Grifo para Windows](https://github.com/kxxqva/grifo/releases/latest)** · [Todas las versiones](https://github.com/kxxqva/grifo/releases)

Control de ancho de banda por aplicación para Windows, gratis y de código
abierto. Rust nativo (egui, GPU, sin WebView): rápido, ligero, sin telemetría.

![Grifo, modo oscuro y claro](captura-ambos-modos.png)

## Qué hace
- **Actividad** en vivo por aplicación (ETW), con límites, bloqueo y menú contextual.
  Cabeceras clicables que ordenan por columna y columna **Prioridad** de acceso
  directo entre Lím. subida y Bloqueo: un clic cambia Normal/Alta/Crítica/Baja.
- **Filtros** guardados (nombre, ruta, IP remota, puerto o zona) y apps ocultas.
- **Aplicaciones** conocidas con sus reglas, **Redes** (Internet / red local por separado).
- **Reglas** con programador por horas y días; se reaplican al arrancar.
- **Bloqueador** con modos Permitir / Preguntar / Denegar para apps nuevas.
- **Prioridades** con marcas DSCP (QoS), **Cuotas** diarias o mensuales que limitan, bloquean o avisan.
- **Estadísticas** e **Historial** guardados por día en `~/.grifo` (JSON y CSV).
- **Ajustes** reales en `~/.grifo/settings.json`: tema, acento, unidades, inicio con Windows,
  cerrar a la bandeja (icono con velocidad en vivo), comprobar actualizaciones.
- **Paleta de comandos** (Ctrl+K) para saltar a secciones, apps y acciones.
- **Ayuda y errores**: reportar un error o sugerir una mejora directo en GitHub.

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

MIT License. El diseño está portado de [Glint](https://github.com/shadijhade/glint)
(MIT, © 2025-2026 Shadi Sadi): ver `NOTICE`.
