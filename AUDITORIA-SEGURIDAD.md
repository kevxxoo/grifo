# Auditoría Grifo 1.0.0 (2026-12-26)
- Nativo Rust egui/eframe, sin WebView. GPUI: chequeo cross-compile Windows-GNU no terminó tras ~6 min y cientos de crates (evidencia en reporte); egui es la alternativa nativa GPU.
- Sin telemetría, sin puertos, sin servidor, sin credenciales. Solo red saliente: chequeo de actualización a api.github.com/repos/kevxxoo/grifo.
- Rutas saneadas antes de PowerShell (comillas/;`$&|<> rechazados). Reglas en ~/.grifo.
- Admin solo QoS/firewall, avisado. Actualización solo Releases oficiales, verifica tamaño/MZ (hash publicado en Release).
- Dependencias directas: eframe, serde_json (serde sin uso: quitar). cargo-audit no instalado en la VM: auditoría de vulnerabilidades pendiente de correr antes de publicar.
- Donación USDT BEP20 confirmada por Kevin en Ajustes/README.
