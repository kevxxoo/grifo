## Español

Grifo 1.3.16 — isla flotante, bandeja y animaciones más rápidas.

Novedades:
- **Isla flotante tipo píldora** (issue #13, ¡gracias @ale-alvarado!): bajada y subida en vivo siempre encima, se arrastra a cualquier parte de la pantalla y recuerda su posición. Al pasar el ratón se expande mostrando el total (esta sesión, hoy o desde una fecha); doble clic abre Grifo y clic trae el menú Abrir / Cerrar isla / Salir.
- **Icono en la bandeja** junto al reloj, con velocidades al pasar el ratón y menú rápido.
- **Apartado Widget en Ajustes**: viene apagado por defecto al actualizar; ahí se activa y se ajusta tamaño (50–160 %), opacidad, siempre encima y qué total mostrar.
- Animaciones más rápidas y cambio de idioma instantáneo, letras más limpias en pantallas al 125/150 % y paleta corregida.
- Arreglado: al minimizar y volver a abrir, la ventana ya no se queda negra/gris vacía.

Instala encima de la versión anterior conservando ajustes y reglas. Sin firma digital propia: SmartScreen puede avisar la primera vez (Más información → Ejecutar de todas formas).

Sobre el aviso de antivirus: Grifo pide administrador, crea reglas de firewall y usa el driver WinDivert para limitar la bajada, igual que NetLimiter. Todavía no lleva firma digital, así que Windows Defender puede marcarlo como `Trojan:Script/Wacatac.C!ml`, su detección genérica por IA para archivos nuevos sin firma. Es un falso positivo: el código es abierto en este repo, sin telemetría, y su única conexión es a GitHub para comprobar actualizaciones.

Verifica tu descarga (PowerShell): `Get-FileHash .\Grifo-1.3.16-instalador.exe -Algorithm SHA256`
SHA256 instalador: `5d953a13d02101128cefb9ec266d2e32a3140457f8ba8cfbf1b28edbd6a77e99`
SHA256 portable: `8d0b6e760202be7b548006c0da20252c24d58db51fa33336d628fb2cd484f4e0`

## English

Grifo 1.3.16 — floating island, system tray and faster animations.

What's new:
- **Floating pill island** (issue #13, thanks @ale-alvarado!): live download and upload always on top, drag it anywhere on screen and it remembers its position. Hover expands it showing the total (this session, today, or since a chosen date); double-click opens Grifo and click opens the Open / Close island / Exit menu.
- **System tray icon** next to the clock, with speeds on hover and a quick menu.
- **Widget section in Settings**: off by default when updating; enable it there and adjust size (50–160%), opacity, always-on-top and which total to show.
- Faster animations and instant language switching, cleaner text at 125/150% display scaling, and a corrected palette.
- Fixed: minimizing and reopening no longer leaves an empty black/grey window.

Installs over the previous version keeping settings and rules. Not digitally signed yet: SmartScreen may warn the first time (More info → Run anyway).

About the antivirus warning: Grifo asks for administrator rights, creates firewall rules and uses the WinDivert driver to limit download speed, just like NetLimiter. It is not digitally signed yet, so Windows Defender may flag it as `Trojan:Script/Wacatac.C!ml`, its generic AI detection for new unsigned files. This is a false positive: the code is open source in this repo, with no telemetry, and its only connection is to GitHub to check for updates.

Verify your download (PowerShell): `Get-FileHash .\Grifo-1.3.16-instalador.exe -Algorithm SHA256`
Installer SHA256: `5d953a13d02101128cefb9ec266d2e32a3140457f8ba8cfbf1b28edbd6a77e99`
Portable SHA256: `8d0b6e760202be7b548006c0da20252c24d58db51fa33336d628fb2cd484f4e0`

## 中文

Grifo 1.3.16 — 浮动小岛、系统托盘和更快的动画。

新功能：
- **浮动胶囊小岛**（issue #13，感谢 @ale-alvarado！）：实时下载/上传速度始终置顶，可拖到屏幕任意位置并记住位置。悬停展开显示总量（本次会话、今天或自选日期起）；双击打开 Grifo，单击打开「打开 / 关闭小岛 / 退出」菜单。
- **系统托盘图标**位于时钟旁，悬停显示速度，带快捷菜单。
- **设置中的「小部件」板块**：更新后默认关闭；在此开启并调整大小（50–160%）、不透明度、始终置顶和显示的总量。
- 动画更快、语言切换即时生效、125/150% 缩放下文字更清晰，配色已修正。
- 已修复：最小化后重新打开不再出现空白黑/灰窗口。

可覆盖安装并保留设置和规则。尚未数字签名：SmartScreen 首次可能提示（更多信息 → 仍要运行）。

关于杀毒软件警告：Grifo 需要管理员权限、会创建防火墙规则，并使用 WinDivert 驱动来限制下载速度，和 NetLimiter 一样。它尚未进行数字签名，因此 Windows Defender 可能将其标记为 `Trojan:Script/Wacatac.C!ml`，这是它对未签名新文件的通用 AI 检测。这是误报：代码在本仓库开源，无遥测，唯一连接是 GitHub 检查更新。

验证下载（PowerShell）：`Get-FileHash .\Grifo-1.3.16-instalador.exe -Algorithm SHA256`
安装程序 SHA256：`5d953a13d02101128cefb9ec266d2e32a3140457f8ba8cfbf1b28edbd6a77e99`
便携版 SHA256：`8d0b6e760202be7b548006c0da20252c24d58db51fa33336d628fb2cd484f4e0`
