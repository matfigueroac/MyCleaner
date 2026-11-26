# Changelog

Todos los cambios notables de **MyCleaner** se documentan en este archivo.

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
