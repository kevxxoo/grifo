Grifo 1.3.13 — Control de tráfico por aplicación para Windows, gratis y sin telemetría.

Novedades:
- **Límite de bajada real por aplicación**, como NetLimiter: el driver WinDivert 2.2.2 (firmado, LGPLv3) viene dentro del instalador, nada que bajar ni instalar aparte. Solo captura cuando hay un límite de bajada activo y Grifo corre como administrador; sin límites de bajada, cero captura y cero CPU extra.
- **Funciona también con la VPN puesta**: con VPN de adaptador virtual (ExpressVPN en WireGuard o Lightway sin Turbo, OpenVPN, NordLynx, Mullvad, Tailscale…) Grifo detecta el adaptador VPN y frena el tráfico ya descifrado dentro del túnel, por aplicación, sin frenar el resto de la VPN y sin frenar dos veces. Probado con ExpressVPN puesta: memoria 84 MB y CPU baja. Si tu VPN no crea adaptador virtual (ExpressVPN Lightway Turbo), el límite por app puede no mapear: usa WireGuard o Lightway sin Turbo.
- Diagnóstico de la captura en `%USERPROFILE%\.grifo\driver-vpn.log`: adaptadores detectados como VPN, flujos casados por app y si está frenando dentro del túnel o directo.
- **Borde fino alrededor de la ventana** para que no se pierda sobre fondos parecidos, en tema claro y oscuro, también en el instalador.
- El tamaño de Grifo ya se ve en **Aplicaciones instaladas** de Windows.

Instala encima de la versión anterior conservando ajustes y reglas. Pide administrador para aplicar límites y bloqueos. Al desinstalar se para y se borra el servicio del driver y sus archivos, sin dejar rastro. Sin firma digital propia: Windows SmartScreen puede avisar la primera vez (Más información → Ejecutar de todas formas). Red solo contra GitHub para actualizaciones.
