# Grifo en la Microsoft Store — elevación y certificación

Verificado en web el 2026-12-27 contra Microsoft Learn
(«App capability declarations») y respuestas de Microsoft Q&A.

## El problema

El `Grifo.exe` actual lleva manifiesto incrustado con
`requireAdministrator`: pide UAC al abrir. En MSIX eso solo funciona si el
paquete declara además la capability restringida **`allowElevation`**.

Microsoft dice de `allowElevation`: está pensada para partners de Microsoft
y organizaciones enterprise, y en envíos a la Store está **sujeta a
aprobación bajo criterios estrictos**. En la práctica, para un publicador
individual es muy probable el rechazo. Declararla «por si acaso» es la vía
más rápida a que certificación tumbe el envío.

## Lo que hace Grifo con administrador (código real, 1.3.10)

- Medición de bytes por proceso con ETW (sin admin, la medición por app
  queda en pausa; las conexiones reales sí se listan, `demo: false`).
- Reglas de subida/prioridad con QoS de Windows (`New-NetQosPolicy`).
- Bloqueo entrada/salida con reglas del Firewall de Windows
  (`New-NetFirewallRule`, solo reglas con nombre `Grifo-*`, acotadas a la
  app que el usuario elige).
- Todo se aplica vía PowerShell con rutas saneadas, solo cuando el usuario
  crea/activa una regla. Sin drivers, sin servicios, sin telemetría.
- Red saliente: solo el chequeo de actualización a
  `api.github.com/repos/kxxqva/grifo` (curl, solo avisa; no descarga ni
  ejecuta nada).

## Vía recomendada (la que prepara esta carpeta)

1. **No declarar `allowElevation`.** Solo `runFullTrust`, que es lo normal
   en toda app Win32 empaquetada y se aprueba con la justificación escrita
   en `ficha/notas-certificacion.txt`.
2. **Recompilar/reempaquetar el exe de la Store con `asInvoker`** en vez de
   `requireAdministrator`. El script `build-msix.ps1` y el workflow lo hacen
   con `mt.exe` sobre el portable 1.3.10, sin tocar la fuente.
3. **Cambio de código necesario antes de enviar** (parche propuesto en
   `parche-elevacion-bajo-demanda.patch`, NO aplicado a la fuente): hoy, si
   el exe no lleva manifiesto de admin, `main.rs` se relanza elevado con
   `runas` al abrir. Para la Store debe abrir sin UAC, mostrar la interfaz
   y las conexiones reales, y pedir administrador **solo** cuando el
   usuario aplica una regla QoS/firewall o activa la medición ETW, con un
   botón claro «Abrir como administrador» (ese botón ya existe en Ajustes).
   Si el usuario cancela el UAC, la app sigue usable sin reglas.
   Sin este cambio, el certificador verá un UAC en cada apertura y puede
   rechazar por experiencia de uso aunque no haya `allowElevation`.

## Riesgos de certificación que quedan

- **UAC al abrir** si no se aplica el parche: riesgo medio-alto.
- **Donaciones USDT dentro de la app** (tarjeta «Donar» con dirección y QR):
  la Store exige usar su sistema de pagos para contenido digital; una
  donación voluntaria fuera de la Store puede ser observada. Riesgo medio.
  Mitigación si lo observan: quitar la tarjeta en la build de la Store.
- **Chequeo de actualización a GitHub**: solo avisa y abre la página; no
  descarga código. Declarado en notas. Riesgo bajo. En la Store, lo ideal
  es que actualice la propia Store; se puede desactivar el chequeo en la
  build Store si lo piden.
- **Modificar firewall/QoS**: permitido para apps de red/utilidades si es
  función central, a petición del usuario y se explica. No hay política
  que lo prohíba en sí; el riesgo es la elevación, no la función.
- **Capturas con «Modo demostración»**: las capturas preparadas son de la
  interfaz real pero con datos de demostración y así lo dice la propia
  ventana. Antes de enviar conviene capturar en la PC de Kevin con datos
  reales. Riesgo bajo-medio de observación por representación.
- **Nombre «Grifo»**: puede estar tomado en la Store. Si lo está, probar
  «Grifo — Control de tráfico» u otro nombre reservable.

## Fuentes

- https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations
- https://learn.microsoft.com/en-us/answers/questions/5907620/run-msix-packaged-app-as-admin
- https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images
