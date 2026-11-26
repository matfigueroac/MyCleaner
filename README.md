# MyCleaner

[![CI](https://github.com/matfigueroac/MyCleaner/actions/workflows/ci.yml/badge.svg)](https://github.com/matfigueroac/MyCleaner/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/matfigueroac/MyCleaner)](https://github.com/matfigueroac/MyCleaner/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-x64-blue.svg)](https://github.com/matfigueroac/MyCleaner/releases/latest)

**MyCleaner** es una herramienta nativa de limpieza y mantenimiento local para **Windows 10/11 (x64)** escrita en **Rust** con interfaz moderna sobre **WebView2**, diseñada desde cero **sin anuncios, sin suscripciones y sin telemetría**.

---

## Descarga e instalación

1. Ve a la página de [**Última versión (Releases)**](https://github.com/matfigueroac/MyCleaner/releases/latest).
2. Descarga **`MyCleaner-X.Y.Z-Setup-x64.exe`** (instalador por usuario, no requiere permisos de administrador).
   - También puedes descargar **`MyCleaner-X.Y.Z-Portable-x64.zip`** si prefieres no instalar nada.
3. Ejecuta el instalador. Tus ajustes, exclusiones e historial se guardan en `%LOCALAPPDATA%\MyCleaner\state.json` y se conservan al actualizar.

> **Requisitos:** Windows 10/11 de 64 bits y [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (ya viene preinstalado en Windows 11 y Windows 10 actualizado).

> **Nota sobre Windows SmartScreen:** MyCleaner es software libre compilado automáticamente por GitHub Actions y actualmente no cuenta con un certificado comercial de firma de código. Si Windows muestra un aviso de SmartScreen al ejecutar el instalador, puedes verificar su hash SHA-256 contra `SHA256SUMS.txt` con PowerShell:
> ```powershell
> Get-FileHash .\MyCleaner-0.3.0-Setup-x64.exe -Algorithm SHA256
> ```

---

## Actualizaciones automáticas desde GitHub

MyCleaner incluye un **actualizador integrado** conectado a GitHub Releases:

- Comprueba en segundo plano (desactivable en **Ajustes**) si existe una versión más reciente en `releases/latest/download/latest.json`.
- Cuando hay una nueva versión, aparece un aviso discreto en la barra superior y el panel de actualización en **Ajustes**.
- Antes de instalar cualquier actualización, MyCleaner:
  1. Valida que todos los enlaces y redirecciones HTTPS pertenezcan exclusivamente a `github.com/matfigueroac/MyCleaner` o los servidores oficiales de assets de GitHub.
  2. Comprueba que la versión sea estrictamente superior usando SemVer.
  3. Verifica la huella **SHA-256** completa del instalador descargado antes de ejecutarlo.
  4. Cierra la instancia actual, actualiza los archivos de forma silenciosa y vuelve a abrir la aplicación conservando tu configuración.

---

## Qué incluye

- **Limpieza profunda:** Detecta cachés seguras de navegadores, Windows, GPU/shaders, volcados de fallos y herramientas de desarrollo (`npm`, `pnpm`, `pip`, `uv`, `cargo`, `gradle`, `nuget`, etc.). También permite configurar carpetas de proyectos opcionales en Ajustes para limpiar artefactos regenerables (`target/`, `__pycache__`, `.next/cache`, etc.).
- **Limpieza personalizada:** Selección granular por regla con vista previa antes de borrar y exclusiones con soporte de comodines (`*.log`, `**/keep`).
- **Inicio de Windows y Rendimiento:** Gestiona entradas de inicio (`HKCU`/`HKLM` y carpetas de inicio) usando `StartupApproved` de Windows, con solicitud de elevación puntual solo para entradas compartidas de máquina.
- **Actualizaciones de aplicaciones:** Integración con **WinGet** para consultar y actualizar programas instalados + acceso directo a Windows Update.
- **Desinstalador:** Lista programas registrados y abre sus desinstaladores oficiales.
- **Almacenamiento y duplicados:** Analiza carpetas/unidades y encuentra archivos duplicados reales en 3 etapas usando **BLAKE3** (tamaño → hash parcial → hash completo), impidiendo eliminar la última copia de un grupo.
- **Registro con respaldo:** Busca referencias huérfanas concretas y genera automáticamente un respaldo `.reg` (preservando tipos binarios exactos) en `%LOCALAPPDATA%\MyCleaner\backups` antes de aplicar cambios.
- **Programación de tareas e historial:** Tareas nativas en el Programador de Windows y estadísticas locales.
- **CLI incluida (`mycleaner-cli`):**
  ```powershell
  mycleaner-cli scan
  mycleaner-cli deep-scan --json
  mycleaner-cli clean --mode health-check
  mycleaner-cli duplicates C:\Ruta\Carpeta --min-mb 5
  mycleaner-cli startup
  mycleaner-cli updates
  mycleaner-cli check-update
  ```

---

## Modelo de seguridad

- **Nunca toca carpetas personales** (`Documentos`, `Escritorio`, `Descargas`, `Imágenes`, `Vídeos`, `Música`) ni directorios críticos de Windows (`System32`, `WinSxS`, `Program Files`).
- **Protección anti-TOCTOU y contra enlaces:** Omite symlinks, junctions y hardlinks (`nNumberOfLinks != 1`), revalida la ruta real del identificador abierto (`GetFinalPathNameByHandleW`) y elimina directamente sobre ese handle exclusivo (`FILE_DISPOSITION_INFO`).
- **Cookies, contraseñas e historial:** Desactivados por defecto; exigen selección explícita y confirmación.
- **Ventana aislada:** La interfaz local usa un puerto efímero en `127.0.0.1`, token criptográfico por sesión (`BCryptGenRandom`), verificación de `Host`/`Origin` y CSP estricta (`connect-src 'self'`). Las consultas a GitHub las realiza exclusivamente el backend en Rust mediante WinHTTP.

---

## Compilación y publicación de nuevas versiones

### Compilar localmente

```powershell
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
.\publish.ps1
```

Esto genera en `dist/`:
- `MyCleaner-<version>-Setup-x64.exe`
- `MyCleaner-<version>-Portable-x64.zip`
- `SHA256SUMS.txt`
- `latest.json`

### Publicar una nueva versión en GitHub

1. Actualiza `version` en `Cargo.toml` y agrega notas en `CHANGELOG.md`.
2. Haz commit en `main`, crea el tag y súbelo:
   ```powershell
   git tag v0.3.1
   git push origin main --tags
   ```
3. **GitHub Actions** compilará automáticamente los binarios x64 (MSVC), correrá tests y Clippy, empaquetará el instalador NSIS + ZIP portable + `SHA256SUMS.txt` + `latest.json`, y publicará el Release en GitHub. Los usuarios que ya tengan MyCleaner instalado recibirán el aviso de actualización automáticamente.

---

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
