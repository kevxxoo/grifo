# Grifo 1.3.10 — paquete Microsoft Store (preparado 2026-12-27)

Nada subido a la Store ni a GitHub. Cuenta de Kevin sin tocar.

## Qué hay aquí

- `package/` — carpeta MSIX lista: `AppxManifest.xml` (Desktop Bridge,
  `runFullTrust`, entry point `Grifo.exe`, sin `allowElevation`),
  `Grifo.exe` (portable 1.3.10) y `Assets/` con 98 logos en todos los
  tamaños/escalas/targetsize generados del logo real 1024.
  Faltan solo los 3 placeholders de identidad de Partner Center.
- `build-msix.ps1` — construye el `.msix` en Windows: sustituye identidad,
  pasa el exe a `asInvoker` con mt.exe y empaqueta con makeappx (sin
  firmar; firma la Store).
- `.github/workflows/build-msix.yml` — mismo build en GitHub Actions,
  listo para copiar al repo cuando Kevin autorice. No subido.
- `ELEVACION-Y-CERTIFICACION.md` — por qué no `allowElevation`, riesgos.
- `parche-elevacion-bajo-demanda.patch` — cambio de código propuesto
  (no aplicado): abrir sin UAC, elevar solo al aplicar reglas.
- `ficha/FICHA-STORE.md` — ficha en español lista para pegar.
- `ficha/notas-certificacion.txt` — notas + justificación runFullTrust.
- `ficha/privacidad/index.html` — política de privacidad; copiada también
  a `~/workspace/game-store/cloudflare/grifo/privacidad/index.html`
  SIN desplegar. URL prevista: https://kxxshop.dpdns.org/grifo/privacidad/
- `ficha/StoreLogo-300x300.png` — logo de ficha.
- `capturas/` — 4 capturas PNG ≥1366×768 de la interfaz real
  (datos de demostración; recapturar con datos reales recomendado).
- `GUÍA-PASOS-KEVIN.md` — pasos cortos para Kevin en Partner Center.

## El .msix NO está construido

En esta VM Linux no hay makeappx ni mt.exe (son del Windows SDK) y no hay
vía viable con el SDK de msix-packaging para producir un paquete de Store
fiable aquí. Se construye con `build-msix.ps1` en Windows o con el
workflow en GitHub Actions, en cuanto Kevin pase los 3 valores de
identidad de Partner Center.

## Falta / depende de

1. Kevin: reservar «Grifo» y pasar Identity Name, Publisher CN y
   PublisherDisplayName (guía pasos 1-12).
2. Nosotros: aplicar parche de elevación bajo demanda y recompilar, o
   asumir el riesgo del UAC al abrir (ver ELEVACION-Y-CERTIFICACION.md).
3. Nosotros: desplegar la política de privacidad (URL viva antes de enviar).
4. Nosotros/Kevin: recapturar pantallas con datos reales en su PC.
5. Construir el .msix (Windows o Actions) y que Kevin lo suba.
