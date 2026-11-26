# Política de Seguridad

## Reportar una vulnerabilidad

Si encuentras un problema de seguridad (por ejemplo, evasión de rutas protegidas, manejo inseguro de enlaces simbólicos/junctions, problemas en la verificación de actualizaciones o ejecución inesperada), por favor **no abras un issue público con detalles explotables**.

En su lugar:
- Usa la pestaña **Security → Advisories → Report a vulnerability** de este repositorio en GitHub, o
- Envía un correo directo a `mat.figueroac@gmail.com` con pasos para reproducirlo y la versión afectada de MyCleaner.

## Garantías de diseño

- La eliminación de archivos en reglas de limpieza utiliza apertura exclusiva con `FILE_FLAG_OPEN_REPARSE_POINT`, verificación de ruta final (`GetFinalPathNameByHandleW`) y `FILE_DISPOSITION_INFO`.
- La API HTTP local escucha únicamente en `127.0.0.1` con puerto aleatorio y exige un token efímero generado con `BCryptGenRandom` además de validación de `Host` y `Origin`.
- El auto-actualizador solo acepta enlaces HTTPS hacia `github.com/matfigueroac/MyCleaner` y hosts oficiales de descarga de GitHub, y exige coincidencia exacta de **SHA-256** antes de iniciar el instalador.
