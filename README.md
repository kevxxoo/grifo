# Grifo

[![Descargar Grifo para Windows](https://img.shields.io/badge/%E2%AC%87_Descargar_Grifo_para_Windows-0ea5e9?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/kxxqva/grifo/releases/latest)
[![Donar ☕](https://img.shields.io/badge/%E2%98%95_Donar-c83e2d?style=for-the-badge)](https://kxxshop.dpdns.org/donar/)

**[⬇ Descargar Grifo para Windows](https://github.com/kxxqva/grifo/releases/latest)** · [Todas las versiones](https://github.com/kxxqva/grifo/releases) · **[☕ Donar](https://kxxshop.dpdns.org/donar/)**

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
- **Actualizar dentro de Grifo**: al abrir avisa si hay versión nueva y el botón
  «Actualizar ahora» descarga el instalador (o el zip portable), verifica tamaño
  y firma sha256 contra GitHub e instala encima conservando ajustes y reglas,
  sin abrir el navegador. Si algo falla a mitad, restaura la versión anterior.
- **Visual Glint** opaca de siempre, en claro y oscuro, con el acento
  que elijas solo en los detalles.
- **Isla flotante y bandeja** (issue #13): pastilla de cristal siempre
  encima, estilo Smooth, con bajada y subida en vivo sin abrir Grifo. Se
  arrastra a cualquier parte de la pantalla y recuerda su posición; al
  pasar el ratón se expande con el total (esta sesión, hoy o desde una
  fecha, en Ajustes › Widget, con tamaño con deslizador de 50 % a 160 %, opacidad y cristal
  translúcido). Ventana nativa de Windows
  con transparencia real por píxel: solo la pastilla, sin caja.
  El cristal sigue el tema claro u oscuro. Doble clic abre Grifo; clic
  izquierdo o derecho abre el menú con «Cerrar isla». Icono en la bandeja
  junto al reloj con velocidades y total, y menú para mostrar u ocultar
  la isla.
- **Idiomas**: Español, English y 中文 (chino simplificado) en Ajustes ›
  Apariencia › Idioma. Cambia al instante, se guarda y también traduce el
  instalador y el menú de la bandeja. La primera instalación detecta el
  idioma de Windows; quien ya tenía Grifo se queda en Español.
- **Paleta de comandos** (Ctrl+K) para saltar a secciones, apps y acciones.
- **Ayuda y errores**: reportar un error o sugerir una mejora directo en GitHub.
- Ventana con **borde fino** para no perderse sobre fondos parecidos y tamaño
  visible en «Aplicaciones instaladas» de Windows. Instala encima conservando
  ajustes y reglas; el desinstalador quita también el driver, sin dejar rastro.

## Límites reales (honestidad)
- Subida por app: real, con QoS de Windows (pide administrador).
- Bloqueo entrada/salida: real, con el firewall de Windows (administrador).
- Bajada por app: real, con el driver WinDivert 2.2.2 incluido junto al
  programa (LGPLv3, firmado). Solo captura si hay un límite de bajada
  activo y Grifo corre como administrador; sin límites, cero captura.
  Con VPN de adaptador virtual (WireGuard, Lightway sin Turbo, OpenVPN…)
  frena dentro del túnel, por aplicación, sin frenar el resto de la VPN y
  sin frenar dos veces. Probado con ExpressVPN puesta (84 MB, CPU baja).
  ExpressVPN Lightway Turbo no crea adaptador virtual y puede no mapear
  por app: usa WireGuard o Lightway sin Turbo. Diagnóstico en
  `~/.grifo/driver-vpn.log`.

## Créditos
- Diseño portado de [Glint](https://github.com/shadijhade/glint) (MIT).
- Acabado de cristal de la pastilla de la isla: tinte translúcido
  neutro con brillo y borde de luz, técnica de
  [Muelle](https://github.com/crafter-station/Muelle) (MIT, © 2026
  Muelle contributors) reimplementada en el bitmap de la isla; ver
  `NOTICE`.
- Isla flotante estilo [Smooth](https://github.com/fursonek/smooth): el
  programa es GPL-3.0 y su código de ventana no se copia; sus crates
  `motion`/`shapes`/`compose` son MIT/Apache-2.0 y el muelle de la isla
  sigue ese enfoque, reimplementado en Grifo.
- Driver de bajada: WinDivert 2.2.2 (LGPLv3), firmado, incluido.

## Donar / Donate
Grifo es gratis. Si te sirve, invítame a un café ☕: **[kxxshop.dpdns.org/donar](https://kxxshop.dpdns.org/donar/)**
(pago en USDT BEP20 dentro de la página, con QR y confirmación automática).

USDT (BEP20 / BNB Smart Chain): `0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073`

## English
The interface is available in Spanish, English and Simplified Chinese
(Settings › Appearance › Language). Free, open-source per-application bandwidth control for Windows. Native Rust
(egui, GPU, no WebView), no telemetry, everything local. Upload limits via
Windows QoS, blocking via Windows Firewall and real per-app download
limits via the bundled signed WinDivert driver (LGPLv3, admin required;
capture only while a download limit is active). Donations: [kxxshop.dpdns.org/donar](https://kxxshop.dpdns.org/donar/) (USDT
BEP20): `0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073`

## 中文
界面支持西班牙语、英语和简体中文（设置 › 外观 › 语言），切换立即生效。
免费开源的 Windows 按应用程序带宽控制工具，无遥测。

MIT License. El diseño está portado de [Glint](https://github.com/shadijhade/glint)
(MIT, © 2025-2026 Shadi Sadi): ver `NOTICE`.
