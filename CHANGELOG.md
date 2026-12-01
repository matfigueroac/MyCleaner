# Changelog

Todos los cambios notables de **MyCleaner** se documentan en este archivo.

## [0.3.1] - 2026-12-01

### Seguridad
- Expansión de rutas cortas 8.3 (`GetLongPathNameW`) y normalización de sufijos Win32 en `is_safe_path` y exclusiones; bloqueo de subárboles críticos (`System32`, `SysWOW64`, `WinSxS`).
- `remove_empty_subdirs` respeta exclusiones, omite `.git` en limpieza profunda y revalida `plain_path` por directorio antes de eliminar.
- Validación estricta de `FILE_FLAG_OPEN_REPARSE_POINT` y `nNumberOfLinks == 1` en `verified_copy` y `full_blake3`; borrado permanente por handle en `disk_analyzer::delete_files`.
- Verificación obligatoria del retorno de `WinHttpSetTimeouts` y `WinHttpSetOption(WINHTTP_OPTION_REDIRECT_POLICY_NEVER)`, bloqueo de path traversal y lock de concurrencia en `self_update`.

### Corregido
- Unificación de `STARTUP_CHANGES` entre `startup.rs` y `performance.rs`, timeout de 60s en elevación UAC, detección correcta de `requires_admin` y respaldo UAC al eliminar entradas `HKLM`.
- Parsers independientes del idioma del sistema para `winget` (encabezados multipalabra) y `schtasks` (CSV RFC-4180 multilínea + alias en español), con timeouts y resolución explícita en `System32`.
- Expansión de `%VAR%` y fallback a `ShellExecuteExW("runas")` en el desinstalador ante `ERROR_ELEVATION_REQUIRED`.
- Eliminación de doble conteo `win.user_temp` / `win.user_temp_recent`, normalización de raíces de trabajo anidadas y verificación previa de permisos antes de crear respaldos `.reg`.
- Recuperación automática ante `state.json` corrupto (`try_load_or_recover` con respaldo forense) y ejecución en `spawn_blocking` en `api.rs`.

### Mejorado
- Ejecución en lote único para reglas de `cleaner` dentro de `deep_clean`, eliminación de llamadas duplicadas a `metadata()` en `disk_analyzer`.
- Invalidación cruzada de cachés en la UI, corrección de toasts duplicados, indicador de ítems ocultos por filtros, debounce en búsquedas, paginación de tablas (100 filas), accesibilidad (`combobox`, `region`, `:focus-visible`) y contraste consistente en modo oscuro.

## [0.3.0] - 2026-11-26

### Añadido
- **Auto-actualizador desde GitHub Releases** (`src/engine/self_update.rs`): comprobación mediante `latest.json` con respaldo en la API de Releases, lista blanca estricta de hosts HTTPS, comparación SemVer y verificación obligatoria de SHA-256 antes de ejecutar el instalador.
- Interfaz de actualizaciones de MyCleaner en **Ajustes**, aviso discreto en la barra superior cuando hay una nueva versión y comando rápido en la paleta (`Ctrl+K`).
- Subcomando `mycleaner-cli check-update` en la CLI.
- Control de **instancia única** en Windows (`CreateMutexW`) que enfoca la ventana existente si se intenta abrir dos veces.
- Mensaje guiado si falta **Microsoft Edge WebView2 Runtime** en el equipo.
- Configuración opcional (**opt-in**) de carpetas de desarrollo en Ajustes para la Limpieza profunda.
- Workflows de **GitHub Actions** (`ci.yml` y `release.yml`) para compilación automática en MSVC, pruebas, Clippy y publicación de Releases con instalador NSIS, ZIP portable, `SHA256SUMS.txt` y `latest.json`.

### Cambiado
- **Instalador NSIS nativo sin PowerShell** (`packaging/windows.nsi`): elimina la invocación a `powershell.exe -ExecutionPolicy Bypass` para reducir falsos positivos de antivirus, genera `Uninstall.exe` nativo, soporta `/S` y `/LAUNCH`, y espera limpiamente al cierre de `mycleaner.exe` durante actualizaciones.
- Eliminadas heurísticas personales de `deep_clean.rs`; las versiones anteriores en carpetas `dist`/`releases` pasan a ser opcionales (`recommended: false`) y se protegen extensiones de discos virtuales (`.vhdx`, `.vmdk`, `.ova`, `.iso`, etc.).
- Resolución dinámica de la unidad del sistema (`%SystemDrive%`) en lugar de asumir `C:`.
- Formato de fechas y números adaptado automáticamente al idioma del sistema (`navigator.language`).

### Corregido
- Comparación insensible a mayúsculas/minúsculas en `remove_candidate` para evitar omisiones cuando las variables de entorno difieren del casing real en NTFS.
- Decodificación OEM (`CP_OEMCP`) de la salida de `schtasks` para conservar tildes en Windows en español.
- Advertencias de Clippy (`-D warnings`).
