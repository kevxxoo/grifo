Grifo 1.3.14 — Control de tráfico por aplicación para Windows, gratis y sin telemetría.

Novedades:
- **Actualizar dentro de Grifo**: botón «Actualizar ahora» en el apartado Actualizaciones. Descarga el instalador dentro del programa con progreso y opción de cancelar, verifica el tamaño exacto y la firma sha256 contra GitHub antes de ejecutar nada, instala encima conservando ajustes y reglas y reabre Grifo como administrador. Sin navegador y sin buscar el instalador por fuera. La copia portable se actualiza con su zip en su misma carpeta; si la carpeta no se puede escribir, Grifo lo dice y descarga el instalador ahí mismo.
- Si la descarga no coincide con la firma, se borra y no se instala nada. Si la instalación falla a mitad, se restaura la versión anterior y se reabre: nunca te quedas sin Grifo.
- **Ensayar actualización**: instala encima la última versión publicada aunque sea igual o anterior, para probar el ciclo completo (descarga, verificación, instalación y reapertura) sin esperar a la siguiente versión.
- Se mantiene todo lo de la 1.3.13: límite de bajada real por aplicación con el driver WinDivert incluido, también con VPN puesta frenando dentro del túnel cuando la VPN crea adaptador virtual (ExpressVPN en WireGuard o Lightway sin Turbo; Lightway Turbo no crea adaptador virtual y puede no mapear por aplicación), borde de ventana y tamaño visible en Aplicaciones instaladas.

Instala encima de la versión anterior conservando ajustes y reglas. Pide administrador para aplicar límites y bloqueos. Al desinstalar se para y se borra el servicio del driver y sus archivos, sin dejar rastro. Sin firma digital propia: Windows SmartScreen puede avisar la primera vez (Más información → Ejecutar de todas formas). Red solo contra GitHub para actualizaciones; sin telemetría.
