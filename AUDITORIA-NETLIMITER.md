# Grifo vs NetLimiter — auditoría de apartados (2026-12-26)
Fuente: netlimiter.com/features + capturas NetLimiter 5 + reseña gHacks.
## Apartados y estado
- Actividad: Todo/En línea/Sin conexión/Ocultas, columnas bajada/subida/límites/bloqueador/prioridad/conexiones, interruptores Bloqueador/Limitador/Prioridades, unidades, buscador, panel info (reglas+gráfica 10min+herramientas), menú contextual (añadir regla, crear filtro, ocultar, historial, terminar conexiones). [contextual: añadir]
- Filtros: Internet, Red local, personalizados por ruta/IP/dominio/usuario, editor de filtro. [editor: añadir]
- Aplicaciones: lista con reglas, crear filtro desde selección.
- Redes: zonas Internet/Red local con reglas por zona.
- Reglas: límite/bloqueo/prioridad/cuota/ignorar + programador (scheduler) + editor de regla detallado. [programador/editor: añadir]
- Bloqueador: Permitir/Denegar/Preguntar (Ask interactivo), entrada/salida por separado. [Ask: añadir]
- Prioridades: Crítica/Alta/Normal/Baja + motor que reparte al faltar ancho.
- Cuotas: datos -> activar límite/bloqueo/otra regla, por periodo. [formulario: añadir]
- Estadísticas: histórico hora/día/mes por app, importar/exportar. [periodos: añadir]
- Historial: historial de conexiones agrupado IP/puerto/app + registro (log) permitidas/bloqueadas. [log: añadir]
- Ajustes: General (arranque, bandeja, unidades), Servicio, Bloqueador (modo Ask), Estadísticas (guardar), permisos de usuario, importar/exportar configuración.
- Info/herramientas: WHOIS, traceroute, terminar conexiones, borrar reglas.
- Límite de todo el equipo / usuario / conexión individual.
## Límites técnicos reales de Grifo
- Subida por app: real con QoS de Windows (admin).
- Bloqueo entrada/salida: real con firewall de Windows (admin).
- Bajada por app: QoS no regula entrada; regla guardada y marcada, no aplicada. Sin driver propio no hay límite de bajada real.
- Prioridades/cuotas/Ask sin servicio+driver: se guardan y se aplican donde Windows lo permite (QoS/firewall); el reparto fino tipo NetLimiter exige driver.
