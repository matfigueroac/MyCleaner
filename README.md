<div align="center">

<img src="docs/banner.png" alt="MyCleaner — Limpieza y mantenimiento local para Windows" width="100%" />

<br />

<p>
  <a href="https://github.com/matfigueroac/MyCleaner/releases/latest">
    <img src="https://img.shields.io/github/v/release/matfigueroac/MyCleaner?style=for-the-badge&color=2f5b43&label=Última%20versión" alt="Última versión" />
  </a>
  <a href="https://github.com/matfigueroac/MyCleaner/releases/latest">
    <img src="https://img.shields.io/github/downloads/matfigueroac/MyCleaner/total?style=for-the-badge&color=486353&label=Descargas" alt="Descargas" />
  </a>
  <a href="https://github.com/matfigueroac/MyCleaner/actions/workflows/ci.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/matfigueroac/MyCleaner/ci.yml?style=for-the-badge&label=CI%20Windows" alt="CI Windows" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/Licencia-MIT-c5884a?style=for-the-badge" alt="Licencia MIT" />
  </a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-1f2a22?style=for-the-badge&logo=windows" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Rust-Nativo%20%2B%20WebView2-274636?style=for-the-badge&logo=rust" alt="Rust + WebView2" />
</p>

<h3>
  <a href="https://github.com/matfigueroac/MyCleaner/releases/latest">Descargar para Windows x64 (.exe)</a>
  &nbsp;·&nbsp;
  <a href="#capturas-de-pantalla">Capturas</a>
  &nbsp;·&nbsp;
  <a href="#actualizaciones-automáticas">Auto-actualización</a>
  &nbsp;·&nbsp;
  <a href="#modelo-de-seguridad">Seguridad</a>
  &nbsp;·&nbsp;
  <a href="#uso-por-consola-cli">CLI</a>
</h3>

</div>

---

**MyCleaner** es una aplicación nativa de limpieza y mantenimiento local para **Windows 10/11 (x64)** escrita en **Rust** con interfaz editorial sobre **WebView2**, diseñada desde cero **sin anuncios, sin suscripciones y sin telemetría**.

> [!TIP]
> **Instalación rápida (sin permisos de administrador):** descarga `MyCleaner-X.Y.Z-Setup-x64.exe` desde [**GitHub Releases**](https://github.com/matfigueroac/MyCleaner/releases/latest). También tienes una versión **Portable (`.zip`)** sin instalación.

---

## Capturas de pantalla

La interfaz se adapta al **modo claro** y **modo oscuro**, con paleta de comandos (`Ctrl+K`) y vista previa en vivo del espacio recuperable por unidad antes de borrar un solo archivo.

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/deep-clean-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/deep-clean-light.png" />
    <img src="docs/screenshots/deep-clean-light.png" alt="MyCleaner — Limpieza profunda" width="96%" />
  </picture>
  <p><sub><em>Limpieza profunda: vista previa en tiempo real del espacio recuperable en disco y protección automática de carpetas personales y procesos activos. (Se adapta automáticamente al tema claro u oscuro de GitHub.)</em></sub></p>
</div>

<br />

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/overview-light.png" alt="Resumen y estado del equipo" width="100%" />
      <p align="center"><sub><b>Resumen y actividad</b> · Estado general, memoria RAM y gráfico histórico de espacio liberado.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/deep-clean-dark.png" alt="Modo oscuro editorial" width="100%" />
      <p align="center"><sub><b>Modo oscuro nativo</b> · Interfaz optimizada para sesiones nocturnas sin fatiga visual.</sub></p>
    </td>
  </tr>
  <tr>
    <td colspan="2" valign="top">
      <img src="docs/screenshots/settings-updates.png" alt="Ajustes, auto-actualizador desde GitHub y tareas programadas" width="100%" />
      <p align="center"><sub><b>Ajustes e historial</b> · Actualizador integrado desde GitHub Releases con verificación SHA-256, limpieza programada, exclusiones y carpetas de desarrollo opcionales.</sub></p>
    </td>
  </tr>
</table>

---

## Funcionalidades principales

| Módulo | Qué hace |
| :--- | :--- |
| **Limpieza profunda** | Detecta cachés seguras de navegadores, Windows, GPU/DirectX, volcados de fallos y herramientas de desarrollo (`npm`, `pnpm`, `pip`, `uv`, `cargo`, `gradle`, `nuget`). Incluye soporte opcional (**opt-in**) para carpetas de proyectos (`target/`, `__pycache__`, `.next/cache`). |
| **Limpieza personalizada** | Selección granular por regla con vista previa antes de eliminar y exclusiones personalizables con comodines (`*.log`, `**/keep`). |
| **Inicio y Rendimiento** | Controla apps al inicio de Windows (`HKCU`/`HKLM` y carpetas de inicio) usando `StartupApproved`, solicitando elevación puntual solo cuando editas entradas compartidas. |
| **Actualizaciones de apps** | Consulta y actualiza programas instalados mediante **WinGet** y ofrece acceso directo a Windows Update. |
| **Desinstalador** | Lista las aplicaciones registradas y abre sus desinstaladores oficiales de forma segura. |
| **Almacenamiento y duplicados** | Analiza carpetas/unidades y encuentra duplicados exactos en 3 etapas con **BLAKE3** (tamaño → hash parcial → hash completo), impidiendo borrar la última copia viva. |
| **Registro con respaldo** | Detecta referencias huérfanas concretas y genera automáticamente un respaldo `.reg` (preservando tipos binarios exactos) en `%LOCALAPPDATA%\MyCleaner\backups`. |
| **Tareas programadas e historial** | Registra tareas nativas en el Programador de Windows y guarda estadísticas locales sin salir del equipo. |

---

## Descarga e instalación

1. Abre [**Última versión (Releases)**](https://github.com/matfigueroac/MyCleaner/releases/latest).
2. Descarga **`MyCleaner-X.Y.Z-Setup-x64.exe`** (instalador NSIS nativo por usuario, ~1,7 MB, sin DLLs externas).
   - O elige **`MyCleaner-X.Y.Z-Portable-x64.zip`** si prefieres ejecutarlo sin instalar.
3. Tus ajustes, exclusiones e historial se almacenan en `%LOCALAPPDATA%\MyCleaner\state.json` y se conservan al actualizar.

> [!NOTE]
> **Requisitos:** Windows 10/11 de 64 bits y [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (incluido de fábrica en Windows 11 y Windows 10 actualizado).
>
> **Aviso de Windows SmartScreen:** Al ser un proyecto open source compilado automáticamente en GitHub Actions sin certificado comercial de firma, Windows puede mostrar SmartScreen la primera vez. Puedes verificar la integridad exacta comparando con `SHA256SUMS.txt`:
> ```powershell
> Get-FileHash .\MyCleaner-0.3.0-Setup-x64.exe -Algorithm SHA256
> ```

---

## Actualizaciones automáticas

MyCleaner incorpora un **actualizador integrado desde GitHub Releases**:

1. Comprueba en segundo plano (desactivable en **Ajustes**) el manifiesto `releases/latest/download/latest.json` sin consumir cuota de la API.
2. Cuando publicas una nueva versión, aparece un indicador discreto en la barra superior y el panel de descarga en **Ajustes**.
3. Antes de ejecutar nada, el backend en Rust:
   - Valida que todas las URLs y redirecciones HTTPS pertenezcan exclusivamente a `github.com/matfigueroac/MyCleaner` o los servidores oficiales de assets de GitHub.
   - Comprueba que la versión sea estrictamente mayor (SemVer).
   - Verifica la huella **SHA-256** completa del instalador descargado.
   - Cierra limpiamente la instancia actual, actualiza los binarios en silencio (`/S /LAUNCH`) y vuelve a abrir MyCleaner conservando tus datos.

---

## Modelo de seguridad

- **Carpetas personales blindadas:** nunca toca `Documentos`, `Escritorio`, `Descargas`, `Imágenes`, `Vídeos`, `Música` ni directorios del sistema (`System32`, `WinSxS`, `Program Files`).
- **Protección anti-TOCTOU y contra enlaces:** omite symlinks, junctions y hardlinks (`nNumberOfLinks != 1`), revalida la ruta final del handle abierto (`GetFinalPathNameByHandleW` + soporte 8.3 `GetLongPathNameW`) y elimina directamente sobre ese descriptor exclusivo (`FILE_DISPOSITION_INFO`).
- **Privacidad por defecto:** cookies, contraseñas e historial están desactivados por defecto y exigen selección y confirmación explícita.
- **Interfaz aislada:** el servidor local escucha únicamente en `127.0.0.1` en un puerto efímero, exige token criptográfico por sesión (`BCryptGenRandom`), valida `Host`/`Origin` y aplica CSP estricta (`connect-src 'self'`). Las consultas HTTPS a GitHub las realiza exclusivamente el backend en Rust mediante WinHTTP.

---

## Uso por consola (CLI)

El paquete incluye `mycleaner-cli.exe` para automatización y auditorías rápidas desde terminal:

```powershell
mycleaner-cli scan                              # Análisis en seco (solo lectura)
mycleaner-cli deep-scan --json                  # Escaneo profundo en formato JSON
mycleaner-cli clean --mode health-check         # Limpieza segura con reglas predeterminadas
mycleaner-cli duplicates C:\Ruta --min-mb 5     # Buscador de duplicados BLAKE3
mycleaner-cli startup                           # Listar entradas de inicio de Windows
mycleaner-cli updates                           # Consultar actualizaciones con WinGet
mycleaner-cli check-update                      # Comprobar nueva versión de MyCleaner en GitHub
```

---

## Compilación y publicación

### Compilar localmente

```powershell
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
.\publish.ps1
```

Genera en `dist/`: `MyCleaner-<ver>-Setup-x64.exe`, `MyCleaner-<ver>-Portable-x64.zip`, `SHA256SUMS.txt` y `latest.json`.

### Publicar una nueva versión

```powershell
# 1. Actualiza version en Cargo.toml y notas en CHANGELOG.md
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Release v0.3.1"
git tag -a v0.3.1 -m "MyCleaner v0.3.1"
git push origin main --tags
```

GitHub Actions compila en `windows-latest` (MSVC), ejecuta Clippy y tests, genera todos los artefactos y publica el Release automáticamente.

---

<div align="center">
  <sub>Hecho con Rust · Licencia <a href="LICENSE">MIT</a> · <a href="SECURITY.md">Política de seguridad</a> · <a href="CHANGELOG.md">Changelog</a></sub>
</div>
