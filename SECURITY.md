# Seguridad / Security

- Sin telemetría ni envío de datos: todo es local. / No telemetry, all local.
- Sin puertos abiertos ni servidor local. / No open ports, no local server.
- Sin credenciales ni secretos en el repo.
- Reglas guardadas solo en la carpeta del usuario (`~/.grifo/rules.json`).
- Administrador solo para aplicar QoS/firewall, y la app lo avisa antes.
- Rutas de aplicación saneadas antes de cualquier comando; sin interpolación sin validar.
- Actualización solo desde Releases oficiales de `kevxxoo/grifo`, verificando
  tamaño y cabecera MZ antes de instalar; publica el SHA256 en cada Release.
- Dependencias mínimas y auditadas con `cargo audit` antes de publicar.
- Reporta un hueco abriendo un issue privado/security advisory en GitHub.
