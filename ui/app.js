"use strict";

const $ = id => document.getElementById(id);
const escapeHtml = value => String(value ?? "").replace(/[&<>"']/g, s => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[s]));
const userLocale = navigator.language || "es";
const number = new Intl.NumberFormat(userLocale, {maximumFractionDigits: 1});
function bytes(value) {
  let size = Number(value) || 0;
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let i = 0;
  while (size >= 1024 && i < units.length - 1) { size /= 1024; i++; }
  return `${number.format(size)} ${units[i]}`;
}
function progressLevel(ratio) {
  if (!Number.isFinite(ratio)) return "";
  if (ratio >= 0.9) return "high";
  if (ratio >= 0.75) return "warn";
  return "";
}
function progressClass(ratio) {
  const lvl = progressLevel(ratio);
  return lvl ? ` class="progress-${lvl}"` : "";
}

const icons = {
  overview: '<rect x="3.5" y="3.5" width="7" height="7" rx="2"/><rect x="13.5" y="3.5" width="7" height="7" rx="2"/><rect x="3.5" y="13.5" width="7" height="7" rx="2"/><rect x="13.5" y="13.5" width="7" height="7" rx="2"/>',
  clean: '<path d="M19.5 4.5 13 11"/><path d="M11.6 9.6c-2.6 1.4-4.7 3.7-6.6 6.4l3 3c2.7-1.9 5-4 6.4-6.6"/><path d="m11 10 3 3"/><path d="M6.5 14.5 9.5 17.5"/>',
  deep: '<path d="M12 3.2c.8 4.4 2.4 6 6.8 6.8-4.4.8-6 2.4-6.8 6.8-.8-4.4-2.4-6-6.8-6.8 4.4-.8 6-2.4 6.8-6.8Z"/><path d="M18.5 3.5v3M17 5h3M5.5 17.5v3M4 19h3"/>',
  activity: '<path d="M3 12h4.2l2.6-6.5 4.4 13 2.6-6.5H21"/>',
  power: '<path d="M12 3.5v8"/><path d="M7.1 6.3a7.5 7.5 0 1 0 9.8 0"/>',
  update: '<path d="M4.5 10.5a7.5 7.5 0 0 1 13.4-3.7L20 9"/><path d="M20 4.5V9h-4.5"/><path d="M19.5 13.5a7.5 7.5 0 0 1-13.4 3.7L4 15"/><path d="M4 19.5V15h4.5"/>',
  apps: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M3.5 9.5h17"/><circle cx="7" cy="7" r=".6" fill="currentColor"/><circle cx="10" cy="7" r=".6" fill="currentColor"/>',
  disk: '<rect x="3.5" y="13.5" width="17" height="6.5" rx="2"/><path d="M4 14.5 6.4 6a1.6 1.6 0 0 1 1.5-1.2h8.2a1.6 1.6 0 0 1 1.5 1.2l2.4 8.5"/><circle cx="16.8" cy="16.8" r=".75" fill="currentColor"/>',
  registry: '<path d="M12 3 4.8 5.8v5.5c0 4.7 3.1 8.1 7.2 9.7 4.1-1.6 7.2-5 7.2-9.7V5.8L12 3Z"/><path d="m9 12 2.1 2.1 4.1-4.3"/>',
  settings: '<path d="M4 6.5h6m5 0h5M4 12h2.5m5 0H20M4 17.5h10m5 0h1"/><circle cx="12.5" cy="6.5" r="2.2"/><circle cx="9" cy="12" r="2.2"/><circle cx="16.5" cy="17.5" r="2.2"/>',
  device: '<rect x="3.5" y="4.5" width="17" height="12" rx="2.2"/><path d="M8.5 20h7M12 16.5V20"/>',
  moon: '<path d="M19.5 14.2A7.5 7.5 0 0 1 9.8 4.5a7.5 7.5 0 1 0 9.7 9.7Z"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3.5v2M12 18.5v2M5.9 5.9l1.4 1.4M16.7 16.7l1.4 1.4M3.5 12h2M18.5 12h2M5.9 18.1l1.4-1.4M16.7 7.3l1.4-1.4"/>',
  arrow: '<path d="M5 12h14m-5-5 5 5-5 5"/>',
  scan: '<path d="M4.5 9V5.8A1.3 1.3 0 0 1 5.8 4.5H9m6 0h3.2a1.3 1.3 0 0 1 1.3 1.3V9m0 6v3.2a1.3 1.3 0 0 1-1.3 1.3H15m-6 0H5.8a1.3 1.3 0 0 1-1.3-1.3V15M7 12h10"/>',
  search: '<circle cx="10.8" cy="10.8" r="6.3"/><path d="m15.6 15.6 4.4 4.4"/>',
  folder: '<path d="M3.5 7.5v-1a1.5 1.5 0 0 1 1.5-1.5h4.6l2.2 2.2H19a1.5 1.5 0 0 1 1.5 1.5v8.8A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5v-10Z"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 1.8"/>',
  collapse: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15"/><path d="m15.5 9.5-2.5 2.5 2.5 2.5"/>',
  expand: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15"/><path d="m13 9.5 2.5 2.5-2.5 2.5"/>',
  chevronUp: '<path d="m7 14 5-5 5 5"/>',
  close: '<path d="m7 7 10 10M17 7 7 17"/>',
  refresh: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3L20 9.2"/><path d="M20 4.5v4.7h-4.7"/>',
  shield: '<path d="M12 3 5.5 5.5v5c0 4.2 2.8 7.4 6.5 8.9 3.7-1.5 6.5-4.7 6.5-8.9v-5L12 3Z"/>',
};
function icon(name, extraClass = "") {
  return `<svg class="icon${extraClass ? " " + extraClass : ""}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[name] || ""}</svg>`;
}

let landscapeSeq = 0;
function heroLandscape() {
  const n = ++landscapeSeq;
  return `<div aria-hidden="true" class="landscape">
    <svg class="landscape-svg" viewBox="0 0 480 240" preserveAspectRatio="xMaxYMid slice" fill="none">
      <defs>
        <linearGradient id="sky-${n}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--sky-top)"/>
          <stop offset="100%" stop-color="var(--sky-bottom)"/>
        </linearGradient>
        <radialGradient id="halo-${n}" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stop-color="var(--sun-halo)" stop-opacity="0.52"/>
          <stop offset="55%" stop-color="var(--sun-halo)" stop-opacity="0.18"/>
          <stop offset="100%" stop-color="var(--sun-halo)" stop-opacity="0"/>
        </radialGradient>
        <linearGradient id="sun-${n}" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stop-color="var(--sun-halo)"/>
          <stop offset="100%" stop-color="var(--sun-core)"/>
        </linearGradient>
        <linearGradient id="hfar-${n}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--hill-far)"/>
          <stop offset="100%" stop-color="var(--hill-far-deep)"/>
        </linearGradient>
        <linearGradient id="hmid-${n}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--hill-mid)"/>
          <stop offset="100%" stop-color="var(--hill-mid-deep)"/>
        </linearGradient>
        <linearGradient id="hnear-${n}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--hill-near)"/>
          <stop offset="100%" stop-color="var(--hill-near-deep)"/>
        </linearGradient>
      </defs>
      <rect width="480" height="240" fill="url(#sky-${n})"/>
      <g class="landscape-sun-group">
        <circle class="landscape-sun-halo" cx="356" cy="76" r="82" fill="url(#halo-${n})"/>
        <circle cx="356" cy="76" r="35" fill="url(#sun-${n})"/>
      </g>
      <path class="hill-far" d="M-20 208 C 85 162, 195 166, 300 132 C 378 106, 434 102, 505 118 L 505 256 L -20 256 Z" fill="url(#hfar-${n})"/>
      <path class="hill-mid" d="M-20 176 C 72 152, 162 170, 266 202 C 344 226, 424 198, 505 170 L 505 256 L -20 256 Z" fill="url(#hmid-${n})" opacity="0.92"/>
      <path class="hill-near" d="M180 256 C 254 210, 344 156, 505 138 L 505 256 Z" fill="url(#hnear-${n})"/>
    </svg>
  </div>`;
}

const pages = {
  "health-check": ["Resumen","Mi equipo","overview","Una vista de tu almacenamiento y de la actividad de MyCleaner."],
  "deep-clean": ["Limpieza profunda","Mantenimiento","deep","Detecta automáticamente cachés, temporales, compilaciones y versiones anteriores sin tocar tus aplicaciones ni archivos."],
  "custom-clean": ["Limpieza","Mantenimiento","clean","Elige qué revisar y comprueba el resultado antes de limpiar."],
  performance: ["Rendimiento","Mantenimiento","activity","Consulta los recursos de las aplicaciones con inicio automático."],
  startup: ["Inicio de Windows","Mantenimiento","power","Decide qué aplicaciones se abren al iniciar sesión."],
  updater: ["Actualizaciones","Aplicaciones","update","Consulta los paquetes que WinGet puede actualizar."],
  uninstaller: ["Desinstalación","Aplicaciones","apps","Revisa los programas instalados y sus opciones de desinstalación."],
  disk: ["Almacenamiento","Herramientas","disk","Explora tus carpetas, archivos grandes y copias idénticas."],
  registry: ["Registro","Herramientas","registry","Revisa referencias de Windows y selecciona las que quieras reparar."],
  settings: ["Ajustes e historial","Herramientas","settings","Gestiona tareas, exclusiones y limpiezas anteriores."],
};
const labels = {
  "Browsers":"Navegadores","Windows System":"Sistema Windows","Applications & Dev":"Aplicaciones y desarrollo",
  "Applications":"Aplicaciones","Temporary Files":"Archivos temporales","System Storage":"Almacenamiento",
  "Explorer":"Explorador","Diagnostics & Logs":"Diagnósticos","Network":"Red","Communication":"Comunicación",
  "Media":"Multimedia","Gaming":"Juegos","Developer Tools":"Desarrollo","Graphics & Shaders":"Gráficos y shaders","Low":"Bajo","Medium":"Medio","High":"Alto",
  "Current User":"Usuario actual","All Users":"Todos los usuarios","User Startup Folder":"Carpeta de inicio del usuario",
  "Common Startup Folder":"Carpeta de inicio común","Registry":"Registro","Document":"Documentos","Image":"Imágenes",
  "Video":"Vídeos","Archive":"Comprimidos","Code":"Código","Executable":"Ejecutables","Other":"Otros",
  "health-check":"Limpieza general","custom-clean":"Limpieza personalizada","deep-clean":"Limpieza profunda","disk-analyzer":"Almacenamiento",
  "system_caches":"Sistema, navegadores y GPU","dev_caches":"Cachés de desarrollo","build_artifacts":"Compilaciones regenerables",
  "old_versions":"Versiones anteriores y temporales","old_logs":"Sesiones y logs antiguos",
};
const translate = x => labels[x] || x || "—";
const data = {
  page:"deep-clean", system:null, prefs:null, health:null, rules:null, cleanAnalysis:null, cleanIds:new Set(),
  deepReport:null, deepIds:new Set(),
  perf:null, startup:null, updates:null, apps:null, drives:null, disk:null, duplicates:null, issues:null, schedules:null,
  diskIds:new Set(), regIds:new Set(), updateIds:new Set(), filters:{}, sorts:{}, tableLimits:{}, closedGroups:new Set(),
  openDetails:new Set(), confirmMode:null,
  path:"", minMb:"1", busy:{}, errors:{}, results:{}, initFailed:false,
  profileOpen:false, refreshingSys:false, leftoverPending:false, autoUpdatePending:false,
  appUpdate:null, checkingAppUpdate:false, installingAppUpdate:false, workspaceDraft:undefined,
};
let handlers = [];
let dialogPending = false;
let lastRenderedPage = null;
let sparkSeq = 0;
let sysPollTimer = null;
let searchTimer = null;
const cacheRequests = new Map();
const cmdState = { query: "", index: 0, items: [] };
function invalidateCaches(...keys) { for (const k of keys) data[k] = null; }

const WIN_ICON_MAX = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" aria-hidden="true"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1.2"/></svg>';
const WIN_ICON_RESTORE = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="3.6" width="6.4" height="6.4" rx="1"/><path d="M4 3.6V2.6A.9.9 0 0 1 4.9 1.7h4.5a.9.9 0 0 1 .9.9v4.5a.9.9 0 0 1-.9.9h-1"/></svg>';

function hasNativeChrome() {
  return Boolean(window.myCleanerNativeChrome && window.ipc?.postMessage);
}

window.__setWindowMaximized = function (isMax) {
  const btn = $("win-max");
  if (!btn) return;
  const label = isMax ? "Restaurar ventana" : "Maximizar ventana";
  btn.innerHTML = isMax ? WIN_ICON_RESTORE : WIN_ICON_MAX;
  btn.setAttribute("aria-label", label);
  btn.title = isMax ? "Restaurar" : "Maximizar";
  document.documentElement.classList.toggle("window-maximized", Boolean(isMax));
};

window.__setWindowFocused = function (focused) {
  document.documentElement.classList.toggle("window-unfocused", !focused);
};

function normalizeSearch(value) {
  return String(value ?? "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

function normalizeDriveKey(path) {
  const s = String(path || "").trim();
  const m = s.match(/^(?:\\\\[?.]\\)?([A-Za-z]):/);
  return m ? `${m[1].toUpperCase()}:\\` : "";
}

function defaultDriveKey(drives) {
  const list = drives || [];
  const cDrive = list.find(d => normalizeDriveKey(d.mount_point) === "C:\\");
  return normalizeDriveKey(cDrive?.mount_point || list[0]?.mount_point || "C:\\");
}

function itemDriveKey(item, fallbackKey) {
  const fromPath = normalizeDriveKey(item?.path);
  if (fromPath) return fromPath;
  const fromSample = normalizeDriveKey(item?.sample_files?.[0]);
  return fromSample || fallbackKey;
}

function computeDriveReclaimMap(drives, items, sel) {
  const map = new Map();
  const fallback = defaultDriveKey(drives);
  for (const item of items || []) {
    if (!sel.has(item.id) || (item.blocked_by_processes || []).length) continue;
    const key = itemDriveKey(item, fallback);
    if (!key) continue;
    map.set(key, (map.get(key) || 0) + (Number(item.total_bytes) || 0));
  }
  return map;
}

function computeDriveMetrics(d, reclaimRaw) {
  const total = Number(d.total_bytes) || 0;
  const used = Number(d.used_bytes) || 0;
  const available = Number(d.available_bytes) || 0;
  const reclaim = Math.min(used, Math.max(0, Number(reclaimRaw) || 0));
  const usedAfter = Math.max(0, used - reclaim);
  const freeAfter = Math.min(total || (available + reclaim), available + reclaim);
  const usedPct = total ? Math.min(100, Math.max(0, (usedAfter / total) * 100)) : 0;
  const reclaimPct = total ? Math.min(100 - usedPct, Math.max(0, (reclaim / total) * 100)) : 0;
  const freePct = total ? Math.round((available / total) * 1000) / 10 : 0;
  const freeAfterPct = total ? Math.round((freeAfter / total) * 1000) / 10 : 0;
  const ratioAfter = total ? usedAfter / total : 0;
  const lvl = progressLevel(ratioAfter);
  return { total, used, available, reclaim, usedAfter, freeAfter, usedPct, reclaimPct, freePct, freeAfterPct, lvl };
}

function driveSubHtml(m) {
  if (m.reclaim > 0) {
    return `<span class="drive-preview-row"><span>${bytes(m.available)}</span><span class="drive-arrow" aria-hidden="true">→</span><span class="drive-projected">${bytes(m.freeAfter)} libres</span><span class="drive-delta">(+${bytes(m.reclaim)})</span></span><span class="drive-cap">${number.format(m.freeAfterPct)}% libres de ${bytes(m.total)}</span>`;
  }
  return `<span>${bytes(m.available)} libres (${number.format(m.freePct)}%) de ${bytes(m.total)}</span>`;
}

function drivePreviewCardHtml(d, reclaimRaw) {
  const key = normalizeDriveKey(d.mount_point) || d.mount_point;
  const m = computeDriveMetrics(d, reclaimRaw);
  const valueText = m.reclaim > 0
    ? `${bytes(m.available)} a ${bytes(m.freeAfter)} libres (+${bytes(m.reclaim)}) de ${bytes(m.total)}`
    : `${bytes(m.available)} libres de ${bytes(m.total)}`;
  return `<div class="drive${m.reclaim > 0 ? " drive-previewing" : ""}" data-drive-card="${escapeHtml(key)}">
    <strong>${icon("disk")}${escapeHtml(d.mount_point)}<span class="drive-gain-pill"${m.reclaim > 0 ? "" : " hidden"}>+${escapeHtml(bytes(m.reclaim))}</span><small>${escapeHtml(d.name || d.file_system)}</small></strong>
    <div class="drive-bar" role="progressbar" aria-label="Espacio utilizado en ${escapeHtml(d.mount_point)}" aria-valuemin="0" aria-valuemax="${m.total || 1}" aria-valuenow="${m.usedAfter}" aria-valuetext="${escapeHtml(valueText)}">
      <span class="drive-bar-used${m.lvl ? " " + m.lvl : ""}${m.reclaim <= 0 ? " full-cap" : ""}" style="width:${m.usedPct.toFixed(3)}%"></span>
      <span class="drive-bar-reclaim${m.reclaim > 0 ? " active" : ""}" style="width:${m.reclaimPct.toFixed(3)}%"></span>
    </div>
    <div class="drive-sub">${driveSubHtml(m)}</div>
  </div>`;
}

function shortDateEs(timestamp) {
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleDateString(userLocale, { day: "2-digit", month: "short" });
}

function buildMonotonePath(pts, minY, maxY) {
  if (!pts.length) return "";
  if (pts.length === 1) return `M ${pts[0].x.toFixed(2)} ${pts[0].y.toFixed(2)}`;
  const n = pts.length;
  const dx = [];
  const dy = [];
  const slopes = [];
  for (let i = 0; i < n - 1; i++) {
    dx.push(pts[i + 1].x - pts[i].x);
    dy.push(pts[i + 1].y - pts[i].y);
    slopes.push(dx[i] ? dy[i] / dx[i] : 0);
  }
  const tangents = new Array(n).fill(0);
  tangents[0] = slopes[0];
  tangents[n - 1] = slopes[n - 2];
  for (let i = 1; i < n - 1; i++) {
    if (slopes[i - 1] * slopes[i] <= 0) {
      tangents[i] = 0;
    } else {
      tangents[i] = (slopes[i - 1] + slopes[i]) / 2;
    }
  }
  for (let i = 0; i < n - 1; i++) {
    if (slopes[i] === 0) {
      tangents[i] = 0;
      tangents[i + 1] = 0;
    } else {
      const a = tangents[i] / slopes[i];
      const b = tangents[i + 1] / slopes[i];
      const mag = Math.hypot(a, b);
      if (mag > 3) {
        const s = 3 / mag;
        tangents[i] = s * a * slopes[i];
        tangents[i + 1] = s * b * slopes[i];
      }
    }
  }
  const clampY = y => Math.min(maxY, Math.max(minY, y));
  let d = `M ${pts[0].x.toFixed(2)} ${pts[0].y.toFixed(2)}`;
  for (let i = 0; i < n - 1; i++) {
    const step = dx[i] / 3;
    const c1x = pts[i].x + step;
    const c1y = clampY(pts[i].y + tangents[i] * step);
    const c2x = pts[i + 1].x - step;
    const c2y = clampY(pts[i + 1].y - tangents[i + 1] * step);
    d += ` C ${c1x.toFixed(2)} ${c1y.toFixed(2)}, ${c2x.toFixed(2)} ${c2y.toFixed(2)}, ${pts[i + 1].x.toFixed(2)} ${pts[i + 1].y.toFixed(2)}`;
  }
  return d;
}

function historySparkline(history, { detailed = false, maxPoints = 14 } = {}) {
  const all = Array.isArray(history) ? history : [];
  const series = all.slice(0, maxPoints).reverse();
  const id = ++sparkSeq;
  const W = 360;
  const H = detailed ? 96 : 66;
  const padX = 10;
  const padTop = 10;
  const padBottom = 10;
  const baseY = H - padBottom;
  const usableH = baseY - padTop;

  const totalAll = all.reduce((s, e) => s + (Number(e.bytes_freed) || 0), 0);
  const peakAll = all.reduce((m, e) => Math.max(m, Number(e.bytes_freed) || 0), 0);
  const avgAll = all.length ? totalAll / all.length : 0;

  const kpisHtml = detailed ? `<div class="spark-kpis">
    <div class="spark-kpi"><small>Total liberado</small><strong>${bytes(totalAll)}</strong></div>
    <div class="spark-kpi"><small>Promedio por sesión</small><strong>${all.length ? bytes(avgAll) : "—"}</strong></div>
    <div class="spark-kpi"><small>Mayor limpieza</small><strong>${peakAll > 0 ? bytes(peakAll) : "—"}</strong></div>
  </div>` : "";

  if (!series.length) {
    return `<div class="spark-block${detailed ? " spark-detailed" : ""}">
      ${kpisHtml}
      <div class="spark-head">
        <span class="spark-title">Espacio liberado</span>
        <span class="spark-readout">Sin sesiones aún</span>
      </div>
      <svg class="spark-svg" viewBox="0 0 ${W} ${H}" height="${H}" role="img" aria-label="Sin datos de limpiezas todavía">
        <line class="spark-grid" x1="${padX}" y1="${baseY}" x2="${W - padX}" y2="${baseY}"/>
      </svg>
      <p class="spark-empty-note">El gráfico editorial reflejará los GiB liberados en cada limpieza completada.</p>
    </div>`;
  }

  const maxBytes = Math.max(...series.map(e => Number(e.bytes_freed) || 0), 0);
  const spanX = W - padX * 2;
  const pts = series.map((entry, idx) => {
    const val = Number(entry.bytes_freed) || 0;
    const x = series.length === 1 ? W / 2 : padX + (idx / (series.length - 1)) * spanX;
    const ratio = maxBytes > 0 ? val / maxBytes : 0;
    const y = baseY - ratio * usableH;
    const label = `${shortDateEs(entry.timestamp)} · ${translate(entry.mode)} · ${bytes(val)}`;
    return { x, y, val, label, entry };
  });

  const latest = pts[pts.length - 1];
  const defaultReadout = maxBytes > 0
    ? `Última: ${bytes(latest.val)} · Máx. ${bytes(maxBytes)}`
    : `${series.length} ${series.length === 1 ? "sesión" : "sesiones"} · 0 B liberados`;

  let linePath = "";
  let areaPath = "";
  if (pts.length >= 2) {
    linePath = buildMonotonePath(pts, padTop, baseY);
    areaPath = `${linePath} L ${pts[pts.length - 1].x.toFixed(2)} ${baseY.toFixed(2)} L ${pts[0].x.toFixed(2)} ${baseY.toFixed(2)} Z`;
  } else {
    linePath = `M ${padX} ${pts[0].y.toFixed(2)} L ${W - padX} ${pts[0].y.toFixed(2)}`;
    areaPath = `M ${padX} ${pts[0].y.toFixed(2)} L ${W - padX} ${pts[0].y.toFixed(2)} L ${W - padX} ${baseY.toFixed(2)} L ${padX} ${baseY.toFixed(2)} Z`;
  }

  const midY = (padTop + baseY) / 2;
  const dotsHtml = pts.map((p, idx) => {
    const isLast = idx === pts.length - 1;
    return `<circle class="spark-dot${isLast ? " latest" : ""}" data-spark-dot="${idx}" cx="${p.x.toFixed(2)}" cy="${p.y.toFixed(2)}" r="${isLast ? 3.8 : 2.6}"/>
      <circle class="spark-hit" tabindex="0" cx="${p.x.toFixed(2)}" cy="${p.y.toFixed(2)}" r="11" data-spark-idx="${idx}" data-spark-label="${escapeHtml(p.label)}" aria-label="${escapeHtml(p.label)}"><title>${escapeHtml(p.label)}</title></circle>`;
  }).join("");

  const firstLabel = shortDateEs(series[0].timestamp);
  const lastLabel = shortDateEs(series[series.length - 1].timestamp);
  const ariaSummary = `Historial de espacio liberado en las últimas ${series.length} limpiezas. Máximo ${bytes(maxBytes)}. Última sesión ${bytes(latest.val)}.`;

  return `<div class="spark-block${detailed ? " spark-detailed" : ""}">
    ${kpisHtml}
    <div class="spark-head">
      <span class="spark-title">GiB liberados · Últimas ${series.length} ${series.length === 1 ? "limpieza" : "limpiezas"}</span>
      <span class="spark-readout" data-spark-readout data-default="${escapeHtml(defaultReadout)}">${escapeHtml(defaultReadout)}</span>
    </div>
    <svg class="spark-svg" viewBox="0 0 ${W} ${H}" height="${H}" role="img" aria-label="${escapeHtml(ariaSummary)}">
      <defs>
        <linearGradient id="spark-fill-${id}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--green)" stop-opacity="0.24"/>
          <stop offset="100%" stop-color="var(--green)" stop-opacity="0.01"/>
        </linearGradient>
      </defs>
      <line class="spark-grid" x1="${padX}" y1="${midY.toFixed(1)}" x2="${W - padX}" y2="${midY.toFixed(1)}" opacity="0.55"/>
      <line class="spark-grid" x1="${padX}" y1="${baseY}" x2="${W - padX}" y2="${baseY}"/>
      <path d="${areaPath}" fill="url(#spark-fill-${id})"/>
      <path class="spark-line" d="${linePath}"/>
      ${dotsHtml}
    </svg>
    <div class="spark-axis">
      <span>${escapeHtml(firstLabel)}</span>
      <span>Máx. ${escapeHtml(bytes(maxBytes))}</span>
      <span>${escapeHtml(series.length > 1 ? lastLabel : "Reciente")}</span>
    </div>
  </div>`;
}

async function api(path, body) {
  const response = await fetch(`/api/${path}`, {
    method: body === undefined ? "GET" : "POST",
    headers: {"X-MyCleaner-Session":window.myCleanerSession || "", ...(body === undefined ? {} : {"Content-Type":"application/json"})},
    ...(body === undefined ? {} : {body:JSON.stringify(body)}),
  });
  if (response.status === 401 || response.status === 403) {
    if (sysPollTimer !== null) { clearInterval(sysPollTimer); sysPollTimer = null; }
  }
  const result = await response.json().catch(() => null);
  if (response.status === 401 || response.status === 403) {
    throw new Error(result?.error || "La sesión local de MyCleaner expiró o no es válida. Reinicia la aplicación.");
  }
  if (!response.ok || result === null) throw new Error(result?.error || `El servicio local respondió con el código ${response.status}.`);
  return result;
}
function loadOnce(key, path) {
  if (data[key] !== null) return Promise.resolve(data[key]);
  if (!cacheRequests.has(key)) cacheRequests.set(key, api(path).then(value => data[key] = value).finally(() => cacheRequests.delete(key)));
  return cacheRequests.get(key);
}
function notice(message, error=false) {
  const item = document.createElement("div");
  item.className = `toast${error ? " error" : ""}`;
  item.textContent = message;
  $("notices").append(item);
  const ttl = error ? 10000 : 5600;
  setTimeout(() => {
    item.classList.add("leaving");
    setTimeout(() => item.remove(), 240);
  }, ttl);
}
async function work(page, label, task) {
  if (data.busy[page]) return;
  data.busy[page] = label;
  delete data.errors[page];
  renderDevice();
  redraw();
  try { await task(); }
  catch (error) { data.errors[page] = error.message; if (page !== data.page) notice(error.message,true); }
  finally { delete data.busy[page]; renderDevice(); redraw(); }
}
function bind(fn) { handlers.push(fn); return handlers.length-1; }
function button(text, fn, kind="", opts={}) {
  return `<button type="button" class="button ${kind}" data-action="${bind(fn)}"${opts.id ? ` id="${opts.id}"` : ""}${opts.title ? ` title="${escapeHtml(opts.title)}"` : ""}${opts.disabled ? " disabled" : ""}>${opts.icon ? icon(opts.icon) : ""}${escapeHtml(text)}</button>`;
}
function checkbox(label,checked,fn,disabled=false) { return `<input type="checkbox" aria-label="${escapeHtml(label)}" ${checked ? "checked" : ""} ${disabled ? "disabled" : ""} data-change="${bind(input=>fn(input.checked))}">`; }
function toggle(set, key, enabled) { if (enabled) set.add(key); else set.delete(key); }
function list(items) {
  return `<div class="structured-list">${items.map(raw => {
    const text = String(raw ?? "");
    const splitIdx = text.indexOf(" — ");
    if (splitIdx > 0) {
      const main = text.slice(0, splitIdx);
      const val = text.slice(splitIdx + 3);
      return `<div class="structured-row"><span class="structured-row-main">${escapeHtml(main)}</span><span class="structured-row-val">${escapeHtml(val)}</span></div>`;
    }
    return `<div class="structured-row"><span class="structured-row-main">${escapeHtml(text)}</span></div>`;
  }).join("")}</div>`;
}
function dialog(title, html, accept, danger=false, opts={}) {
  const dlg=$("dialog");
  if (dialogPending) return Promise.resolve(false);
  dialogPending=true;
  dlg.classList.toggle("is-danger", Boolean(danger));
  const iconEl=$("dialog-icon");
  if (iconEl) iconEl.innerHTML=icon(opts.icon || (danger ? "registry" : "overview"));
  const eyeEl=$("dialog-eyebrow");
  if (eyeEl) eyeEl.textContent=opts.eyebrow || (accept ? (danger ? "Confirmación requerida" : "Confirmación") : "Información");
  $("dialog-title").textContent=title; $("dialog-body").innerHTML=html;
  $("dialog-cancel").hidden=!accept;
  $("dialog-ok").textContent=accept || "Cerrar"; $("dialog-ok").className=`button ${danger ? "danger":"primary"}`;
  dlg.returnValue="cancel"; dlg.showModal();
  if (!accept) $("dialog-ok").focus();
  return new Promise(resolve=>dlg.addEventListener("close",()=>{
    dialogPending=false;
    resolve(dlg.returnValue==="accept");
  },{once:true}));
}
function report(html, warning=false, onDismiss=null) {
  const dismissBtn = onDismiss ? `<button type="button" class="notice-close" aria-label="Cerrar aviso" title="Cerrar aviso" data-action="${bind(onDismiss)}">${icon("close")}</button>` : "";
  return `<div class="notice${warning ? " warn" : ""}" role="status"><div class="notice-content">${html}</div>${dismissBtn}</div>`;
}
function empty(message){return `<p class="empty">${escapeHtml(message)}</p>`;}
function panel(title,body,extra=""){return `<section class="panel"><div class="panel-heading"><h2 class="card-heading">${escapeHtml(title)}</h2>${extra}</div>${body}</section>`;}
function formatterDate(timestamp) {
  const date=new Date(timestamp); return Number.isNaN(date.getTime()) ? "—" : date.toLocaleString(userLocale,{dateStyle:"short",timeStyle:"short"});
}
function filter(key) {return data.filters[key] ||= {query:"", group:"all"};}
function search(key, placeholder) {
  const f=filter(key);
  return `<label class="search">${icon("search")}<span class="sr-only">${escapeHtml(placeholder)}</span><input type="search" id="search-${key}" value="${escapeHtml(f.query)}" placeholder="${escapeHtml(placeholder)}" data-input="${bind(input=>{f.query=input.value;delete data.tableLimits[key];clearTimeout(searchTimer);searchTimer=setTimeout(()=>redraw(),120);})}"></label>`;
}
function chips(key, options) {
  const f=filter(key);
  return `<div class="filters">${options.map(([id,title])=>`<button type="button" class="chip" aria-pressed="${f.group===id}" data-action="${bind(()=>{f.group=id;delete data.tableLimits[key];redraw();})}">${escapeHtml(title)}</button>`).join("")}</div>`;
}
function matches(key,...values) { const q=filter(key).query.trim().toLocaleLowerCase(); return !q || values.some(v=>String(v??"").toLocaleLowerCase().includes(q)); }
function table(key,rows,columns,defaultSort,none="No hay resultados para esta selección.") {
  if (!rows.length) return empty(none);
  const sort=data.sorts[key] ||= [...defaultSort], accessor=columns[sort[0]]?.[1];
  const ordered=accessor ? [...rows].sort((a,b)=>{
    const x=accessor(a), y=accessor(b);
    return (typeof x==="number" && typeof y==="number" ? x-y : String(x??"").localeCompare(String(y??""),userLocale,{numeric:true,sensitivity:"base"}))*sort[1];
  }) : rows;
  const limit = data.tableLimits[key] || 100;
  const shown = ordered.slice(0, limit);
  const moreBtn = ordered.length > limit
    ? `<div class="section-gap">${button(`Mostrar más (${shown.length} de ${ordered.length})`, () => { data.tableLimits[key] = limit + 100; redraw(); }, "small")}</div>`
    : "";
  return `<div class="table-scroll"><table><thead><tr>${columns.map(([title,get,,cls],i)=>{const c=cls?` class="${cls}"`:"";return get ? `<th scope="col"${c} aria-sort="${sort[0]===i ? (sort[1]>0 ? "ascending":"descending") : "none"}"><button type="button" data-action="${bind(()=>{data.sorts[key]=[i,i===sort[0]?-sort[1]:1];redraw();})}">${escapeHtml(title)} ${sort[0]===i?(sort[1]===1?"↑":"↓"):"↕"}</button></th>` : `<th scope="col"${c}>${escapeHtml(title)}</th>`;}).join("")}</tr></thead><tbody>${shown.map(r=>`<tr>${columns.map(([,get,cell,cls])=>`<td class="${cls || "col-wrap"}">${cell ? cell(r) : escapeHtml(get(r))}</td>`).join("")}</tr>`).join("")}</tbody></table></div>${moreBtn}`;
}
function named(name,info) {return `<strong>${escapeHtml(name)}</strong>${info ? `<div class="meta">${escapeHtml(info)}</div>` : ""}`;}
function badge(value,tone=""){
  const cls = tone === true ? " warn" : tone ? ` ${tone}` : "";
  return `<span class="badge${cls}">${escapeHtml(value)}</span>`;
}
function impactBadge(level) {
  if (!level) return "—";
  const tone = level === "High" ? "high" : level === "Medium" ? "warn" : "muted";
  return badge(translate(level), tone);
}
function remember(page,message){data.results[page]=message;notice(message);}
async function prefs(){data.prefs=await api("state");setTheme(data.prefs.theme);renderDevice();}
function refreshPage(key,path,title="Actualizar lista"){return button(title,()=>work(data.page,"Actualizando la lista…",async()=>{data[key]=await api(path);}),"",{icon:"update"});}

function setTheme(theme) {
  const light = theme !== "dark";
  document.documentElement.dataset.theme = light ? "light" : "dark";
  const label = light ? "Cambiar a modo oscuro" : "Cambiar a modo claro";
  $("theme-toggle").innerHTML = icon(light ? "moon" : "sun") + `<span class="nav-label">${light ? "Modo oscuro" : "Modo claro"}</span>`;
  $("theme-toggle").title = label;
  $("theme-toggle").setAttribute("aria-label", label);
  try { window.ipc?.postMessage?.(light ? "theme:light" : "theme:dark"); } catch {}
}

async function toggleTheme() {
  const btn = $("theme-toggle");
  if (btn.disabled) return;
  btn.disabled = true;
  const theme = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  try {
    const r = await api("settings/theme", { theme });
    setTheme(r.theme);
    if (data.prefs) data.prefs.theme = r.theme;
  } catch (e) {
    notice(e.message, true);
  } finally {
    btn.disabled = false;
  }
}

function toggleSidebarCompact() {
  const compact = $("app-shell").classList.toggle("compact");
  updateCollapseButton(compact);
  try { localStorage.setItem("mycleaner.sidebarCompact", compact ? "1" : "0"); } catch {}
}

function updateCollapseButton(compact) {
  const btn = $("sidebar-collapse");
  const label = compact ? "Expandir menú" : "Contraer menú";
  btn.innerHTML = icon(compact ? "expand" : "collapse");
  btn.setAttribute("aria-label", label);
  btn.title = label;
}

function renderNav() {
  const groups = [...new Set(Object.values(pages).map(p => p[1]))];
  $("navigation").innerHTML = groups.map(group => `<div class="nav-group"><div class="nav-caption">${group}</div>${Object.entries(pages).filter(([,meta]) => meta[1] === group).map(([id,[title,,symbol]]) => `<button type="button" class="nav-item" data-view="${id}" title="${title}" aria-label="${title}">${icon(symbol)}<span class="nav-label">${title}</span></button>`).join("")}</div>`).join("");
  updateCollapseButton($("app-shell").classList.contains("compact"));
}

function initialsForHost(hostname) {
  const clean = String(hostname || "").replace(/[^A-Za-z0-9ÁÉÍÓÚÑáéíóúñ ]/g, "").trim();
  if (!clean) return "";
  const parts = clean.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return clean.slice(0, 2).toUpperCase();
}

function renderDevice() {
  const s = data.system;
  const stats = data.prefs?.stats;
  const isBusy = Object.keys(data.busy).length > 0;
  const ramRatio = s && s.total_memory_bytes ? Math.min(1, Math.max(0, s.used_memory_bytes / s.total_memory_bytes)) : 0;
  const ramPct = Math.round(ramRatio * 100);
  const lvl = progressLevel(ramRatio);
  const radius = 16.5;
  const circ = 2 * Math.PI * radius;
  const dashOffset = circ * (1 - ramRatio);
  const host = s?.hostname || "Este equipo";
  const initials = initialsForHost(s?.hostname);
  const freed = stats?.total_bytes_freed || 0;
  const subText = isBusy
    ? "En curso…"
    : freed > 0
      ? `${bytes(freed)} liberados`
      : s ? `MyCleaner ${s.version}` : "Consultando…";
  const pillText = isBusy ? "Activo" : s ? `${ramPct}%` : "…";
  const tooltip = s
    ? `${host} · RAM ${ramPct}% (${bytes(s.used_memory_bytes)} / ${bytes(s.total_memory_bytes)}) · MyCleaner ${s.version}`
    : "Estado del equipo";

  const btn = $("sys-mini");
  btn.title = tooltip;
  btn.setAttribute("aria-expanded", String(data.profileOpen));
  btn.innerHTML = `
    <span class="profile-avatar" aria-hidden="true">
      <svg class="profile-ring" viewBox="0 0 38 38">
        <circle class="profile-ring-track" cx="19" cy="19" r="${radius}"/>
        <circle class="profile-ring-fill ${lvl}" cx="19" cy="19" r="${radius}" stroke-dasharray="${circ.toFixed(1)}" stroke-dashoffset="${dashOffset.toFixed(1)}"/>
      </svg>
      <span class="profile-core">${initials ? escapeHtml(initials) : icon("device")}</span>
      <span class="profile-dot${isBusy ? " busy" : ""}"></span>
    </span>
    <span class="device-text">
      <span class="device-head">
        <strong>${escapeHtml(host)}</strong>
        <span class="device-pill ${isBusy ? "warn" : lvl}">${escapeHtml(pillText)}</span>
      </span>
      <span class="device-sub">${escapeHtml(subText)}</span>
      <span class="device-meter" aria-hidden="true"><i class="${lvl}" style="width:${s ? ramPct : 0}%"></i></span>
    </span>
    ${icon("chevronUp", "device-chevron")}`;

  renderProfilePopover();
}

function renderProfilePopover() {
  const pop = $("profile-popover");
  if (!pop) return;
  pop.hidden = !data.profileOpen;
  if (!data.profileOpen) return;
  if (pop.contains(document.activeElement)) return;

  const s = data.system;
  const stats = data.prefs?.stats;
  const ramRatio = s && s.total_memory_bytes ? Math.min(1, Math.max(0, s.used_memory_bytes / s.total_memory_bytes)) : 0;
  const ramPct = number.format(ramRatio * 100);
  const lastClean = stats?.history?.length ? formatterDate(stats.history[0].timestamp) : "Sin limpiezas";

  pop.innerHTML = `
    <div class="pop-header">
      <div>
        <div class="pop-title">${escapeHtml(s?.hostname || "Este equipo")}</div>
        <div class="pop-sub">${s ? `${escapeHtml(s.os_name)} · ${number.format(s.cpu_count)} hilos` : "Consultando sistema…"}</div>
      </div>
      <button type="button" class="icon-button" data-pop="refresh" aria-label="Actualizar estado del equipo" title="Actualizar estado" ${data.refreshingSys ? "disabled" : ""}>${icon("refresh")}</button>
    </div>
    <div class="pop-section">
      <div class="pop-row">
        <span>Memoria RAM</span>
        <strong>${s ? `${ramPct}% en uso` : "—"}</strong>
      </div>
      <progress${progressClass(ramRatio)} aria-label="Memoria RAM en uso" max="${Number(s?.total_memory_bytes) || 1}" value="${Number(s?.used_memory_bytes) || 0}"></progress>
      <div class="pop-row">
        <span>${s ? `${bytes(s.used_memory_bytes)} usados` : "—"}</span>
        <span>${s ? `${bytes(s.total_memory_bytes)} total` : ""}</span>
      </div>
    </div>
    <div class="pop-kpis">
      <div class="pop-kpi"><small>Espacio liberado</small><strong>${stats ? bytes(stats.total_bytes_freed) : "—"}</strong></div>
      <div class="pop-kpi"><small>Análisis totales</small><strong>${stats ? number.format(stats.total_scans) : "—"}</strong></div>
    </div>
    <div class="pop-actions">
      <button type="button" class="button small" data-pop="overview">${icon("overview")}Resumen</button>
      <button type="button" class="button small" data-pop="settings">${icon("settings")}Ajustes</button>
    </div>
    <div class="pop-foot">
      <span>Última: ${escapeHtml(lastClean)}</span>
      <span>v${escapeHtml(s?.version || "—")}</span>
    </div>`;
}

function renderAppUpdatePill() {
  const pill = $("app-update-pill");
  const text = $("app-update-pill-text");
  if (!pill || !text) return;
  const info = data.appUpdate;
  if (info?.update_available && info.latest_version) {
    text.textContent = `Actualización v${info.latest_version}`;
    pill.hidden = false;
  } else {
    pill.hidden = true;
  }
}

async function checkAppUpdate(quiet = false) {
  if (data.checkingAppUpdate) return;
  data.checkingAppUpdate = true;
  if (!quiet) redraw();
  try {
    const info = await api("app-update/check");
    data.appUpdate = info;
    renderAppUpdatePill();
    if (!quiet) {
      remember("settings", info.message);
    }
  } catch (e) {
    if (!quiet) notice(e.message, true);
  } finally {
    data.checkingAppUpdate = false;
    redraw();
  }
}

async function installAppUpdate() {
  const info = data.appUpdate;
  if (!info?.update_available || !info.can_install_in_app || data.installingAppUpdate) return;
  const ok = await dialog(
    `Actualizar a MyCleaner v${info.latest_version}`,
    `<p>Se descargará <strong>${escapeHtml(info.installer_name || "el instalador oficial")}</strong> desde GitHub Releases y se verificará su huella <strong>SHA-256</strong> antes de ejecutarlo.</p>
     <p>MyCleaner se cerrará unos segundos para actualizar los archivos y volverá a abrirse automáticamente. Tus ajustes e historial se conservarán.</p>`,
    "Descargar e instalar"
  );
  if (!ok) return;
  data.installingAppUpdate = true;
  redraw();
  try {
    const res = await api("app-update/install", {});
    remember("settings", res.message);
    setTimeout(() => {
      if (data.installingAppUpdate) {
        data.installingAppUpdate = false;
        redraw();
      }
    }, 4000);
  } catch (e) {
    data.installingAppUpdate = false;
    notice(e.message, true);
    redraw();
  }
}

async function openAppReleasePage(url) {
  try {
    await api("app-update/open-release", { url: url || null });
  } catch (e) {
    notice(e.message, true);
  }
}

async function refreshSystemInfo(quiet = true) {
  if (data.refreshingSys) return false;
  data.refreshingSys = true;
  if (data.profileOpen) renderProfilePopover();
  let ok = false;
  try {
    data.system = await api("system-info");
    ok = true;
  } catch (e) {
    if (!quiet) notice(e.message, true);
  } finally {
    data.refreshingSys = false;
    renderDevice();
  }
  return ok;
}

async function loadPage(page) {
  const loaders={
    "deep-clean": async()=>{
      if(data.deepReport===null) await scanDeepCleanData();
    },
    "custom-clean": async()=>{
      const first=data.rules===null;
      const rules=await loadOnce("rules","cleaner/rules");
      if(first) data.cleanIds=new Set(rules.filter(r=>r.default_enabled).map(r=>r.id));
    },
    performance:()=>loadOnce("perf","performance/scan"),startup:()=>loadOnce("startup","startup/list"),
    updater:()=>loadOnce("updates","updater/scan"),uninstaller:()=>loadOnce("apps","uninstaller/list"),
    disk:async()=>{const drives=await loadOnce("drives","disk/drives"); if(!data.path)data.path=drives[0]?.mount_point||"";},
    settings:async()=>{await Promise.all([prefs(),loadOnce("schedules","schedules/list")]);},
  };
  if(loaders[page]) await work(page,page==="updater"?"Consultando paquetes en WinGet…":page==="deep-clean"?"Escaneando el equipo en busca de cachés, temporales y versiones anteriores…":"Consultando los datos del equipo…",loaders[page]);
}
async function scanDeepCleanData() {
  const rep=await api("deep-clean/scan");
  data.deepReport=rep;
  data.confirmMode=null;
  data.openDetails.clear();
  data.deepIds=new Set((rep.items||[]).filter(i=>i.recommended && !(i.blocked_by_processes||[]).length).map(i=>i.id));
  await prefs();
}
async function runDeepScan() {
  await work("deep-clean","Escaneando el equipo en busca de cachés, temporales y versiones anteriores…",scanDeepCleanData);
}
function navigate(page,focus=true) {
  if(!pages[page]) return;
  data.page=page;
  data.profileOpen=false;
  data.confirmMode=null;
  renderDevice();
  const [title,section,,subtitle]=pages[page];
  $("page-title").textContent=title; $("page-subtitle").textContent=subtitle; document.title=`MyCleaner · ${title}`;
  $("breadcrumb").innerHTML=`${section}<span aria-hidden="true">/</span><b>${title}</b>`;
  document.querySelectorAll("[data-view]").forEach(el=>{if(el.dataset.view===page)el.setAttribute("aria-current","page");else el.removeAttribute("aria-current");});
  if(focus){$("main").scrollTo({top:0,behavior:"smooth"});$("page-title").focus({preventScroll:true});}
  redraw(); void loadPage(page);
}
async function scanHealth() {
  await work("health-check","Analizando las reglas de limpieza, el inicio y el registro…",async()=>{
    data.health=await api("health-check/scan"); await prefs();
  });
}
function cleanSummary(rep) {
  return `Se liberaron ${bytes(rep.bytes_freed)}. Archivos eliminados: ${number.format(rep.files_deleted)}. Omitidos: ${number.format(rep.files_skipped)}.${rep.skipped_rules?.length ? " Reglas omitidas: "+rep.skipped_rules.join(" · "):""}`;
}
function activeWarning(names, closable, page, rescan) {
  if (!names?.length) return "";
  return report(`Procesos activos: <strong>${escapeHtml(names.join(", "))}</strong>. Se omiten las reglas asociadas.
    ${closable?.length ? button("Revisar cierre",async()=>{
      if (!await dialog("Cerrar aplicaciones",`<p>Guarda tu trabajo antes de solicitar el cierre de estas aplicaciones.</p>${list(closable)}`,"Solicitar cierre",true)) return;
      await work(page,"Solicitando el cierre de aplicaciones…",async()=>{
        const result=await api("cleaner/close-processes",{names:closable});
        remember(page,result.closed.length?`Windows aceptó cerrar ${result.closed.length} aplicaciones.`:"Windows no confirmó ningún cierre.");
        await rescan();
      });
    },"small") : ""}`,true);
}
function overview() {
  const h=data.health, total=h ? h.privacy_bytes+h.junk_bytes : 0;
  const scan=button(h?"Volver a analizar":"Analizar equipo",()=>{data.confirmMode=null;void scanHealth();},"primary",{icon:"scan",id:"hc-scan-btn"});
  const runOverviewClean = async () => {
    data.confirmMode = null;
    await work("health-check","Limpiando los archivos revisados…",async()=>{
      const rep=await api("health-check/fix",{}); invalidateCaches("health","cleanAnalysis","deepReport","drives");
      remember("health-check",cleanSummary(rep));await prefs();
    });
  };
  const clean=h && total>0 ? button("Limpiar archivos",()=>{
    data.confirmMode = data.confirmMode === "health-check" ? null : "health-check";
    redraw();
  },"",{id:"hc-fix-btn"}):"";
  const confirmStrip = h && total>0 && data.confirmMode === "health-check" ? `<section class="inline-confirm" id="hc-confirm" role="region" aria-label="Confirmar limpieza general">
    <div class="inline-confirm-head">
      <div class="inline-confirm-title">
        <span class="icon-well">${icon("clean")}</span>
        <div><h3>Confirmar limpieza general</h3><small>${bytes(total)} detectados en ${number.format(h.privacy_files+h.junk_files)} archivos</small></div>
      </div>
      <button type="button" class="icon-button" aria-label="Cerrar confirmación" data-action="${bind(()=>{data.confirmMode=null;redraw();})}">${icon("close")}</button>
    </div>
    <div class="inline-confirm-body">
      <div class="inline-confirm-note">Se aplicarán solo las reglas predeterminadas respetando tus exclusiones y los procesos activos.</div>
    </div>
    <div class="inline-confirm-foot">
      <span class="meta">La limpieza se ejecutará dentro de esta vista sin ventanas emergentes.</span>
      <div class="actions">
        ${button("Cancelar",()=>{data.confirmMode=null;redraw();},"small")}
        ${button(`Confirmar y limpiar (${bytes(total)})`,runOverviewClean,"small danger",{icon:"clean"})}
      </div>
    </div>
  </section>` : "";
  const metrics=[
    ["Caché de navegadores","folder",h?bytes(h.privacy_bytes):"—","custom-clean"],
    ["Temporales y cachés","clean",h?bytes(h.junk_bytes):"—","custom-clean"],
    ["Inicio automático","power",h?number.format(h.enabled_startup_count):"—","startup"],
    ["Referencias del registro","registry",h?number.format(h.registry_issue_count):"—","registry"],
  ];
  const s=data.system,stats=data.prefs?.stats;
  const ramRatio = s && s.total_memory_bytes ? s.used_memory_bytes / s.total_memory_bytes : 0;
  return `<section class="hero"><div class="hero-copy"><div class="eyebrow">Análisis general</div>
    <h2>${h ? `${bytes(total)} para revisar` : "Revisa tu equipo"}</h2>
    <p>${h ? `${number.format(h.privacy_files+h.junk_files)} archivos encontrados en ${number.format(h.elapsed_ms/1000)} s. Puedes revisar las categorías antes de limpiar.` : "Encuentra archivos temporales y cachés, y revisa qué se inicia con Windows."}</p><div class="buttons">${scan}${clean}${button("Abrir limpieza profunda",()=>navigate("deep-clean"),"",{icon:"deep"})}</div></div>
    ${heroLandscape()}</section>
    ${confirmStrip}
    ${activeWarning(h?.running_apps,h?.closable_processes??h?.running_browsers,"health-check",async()=>{data.health=await api("health-check/scan");await prefs();})}
    <section><div class="section-heading"><h2>Estado del equipo</h2><span class="meta">${h?"Último análisis de esta sesión":"Pendiente de análisis"}</span></div>
    <div class="metrics">${metrics.map(([name,symbol,value,page])=>`<button class="metric" type="button" data-action="${bind(()=>navigate(page))}"><span class="metric-top"><span class="icon-well">${icon(symbol)}</span>${icon("arrow","metric-arrow")}</span><strong>${value}</strong><span>${name}</span></button>`).join("")}</div></section>
    <div class="summary-main">${panel("Actividad de limpieza",stats?`${historySparkline(stats.history,{detailed:false,maxPoints:12})}<div class="status-line"><span>Espacio liberado</span><strong>${bytes(stats.total_bytes_freed)}</strong></div>
    <div class="status-line"><span>Análisis realizados</span><strong>${number.format(stats.total_scans)}</strong></div>
    <div class="status-line"><span>Última limpieza</span><strong>${stats.history.length?escapeHtml(formatterDate(stats.history[0].timestamp)):"Sin limpiezas"}</strong></div>`:empty("Historial no disponible."),button("Ver historial",()=>navigate("settings"),"small"))}
    ${panel("Este equipo",s?`<p class="meta">${escapeHtml(s.os_name)} · ${number.format(s.cpu_count)} procesadores lógicos</p>
    <div class="status-line"><span>Memoria en uso</span><strong>${bytes(s.used_memory_bytes)}</strong></div>
    <progress${progressClass(ramRatio)} aria-label="Memoria en uso" max="${Number(s.total_memory_bytes)||1}" value="${Number(s.used_memory_bytes)||0}"></progress><small class="muted">${bytes(s.total_memory_bytes)} instalados</small>`:empty("Información del sistema no disponible."))}</div>`;
}
function syncDeepCleanPreview() {
  const r = data.deepReport;
  if (!r || data.page !== "deep-clean") return;
  const items = r.items || [];
  const sel = data.deepIds;
  const selectedItems = items.filter(i => sel.has(i.id) && !(i.blocked_by_processes || []).length);
  const selectedBytes = selectedItems.reduce((sum, i) => sum + (Number(i.total_bytes) || 0), 0);
  const selectedFiles = selectedItems.reduce((sum, i) => sum + (Number(i.file_count) || 0), 0);

  const drives = r.system_health?.drives || [];
  const reclaimMap = computeDriveReclaimMap(drives, items, sel);
  for (const d of drives) {
    const key = normalizeDriveKey(d.mount_point) || d.mount_point;
    const card = document.querySelector(`[data-drive-card="${CSS.escape(key)}"]`);
    if (!card) continue;
    const m = computeDriveMetrics(d, reclaimMap.get(key) || 0);
    card.classList.toggle("drive-previewing", m.reclaim > 0);
    const pill = card.querySelector(".drive-gain-pill");
    if (pill) {
      pill.hidden = m.reclaim <= 0;
      if (m.reclaim > 0) pill.textContent = `+${bytes(m.reclaim)}`;
    }
    const bar = card.querySelector(".drive-bar");
    if (bar) {
      bar.setAttribute("aria-valuenow", String(m.usedAfter));
      bar.setAttribute("aria-valuetext", m.reclaim > 0
        ? `${bytes(m.available)} a ${bytes(m.freeAfter)} libres (+${bytes(m.reclaim)}) de ${bytes(m.total)}`
        : `${bytes(m.available)} libres de ${bytes(m.total)}`);
    }
    const usedEl = card.querySelector(".drive-bar-used");
    if (usedEl) {
      usedEl.style.width = `${m.usedPct.toFixed(3)}%`;
      usedEl.className = `drive-bar-used${m.lvl ? " " + m.lvl : ""}${m.reclaim <= 0 ? " full-cap" : ""}`;
    }
    const recEl = card.querySelector(".drive-bar-reclaim");
    if (recEl) {
      recEl.style.width = `${m.reclaimPct.toFixed(3)}%`;
      recEl.classList.toggle("active", m.reclaim > 0);
    }
    const subEl = card.querySelector(".drive-sub");
    if (subEl) subEl.innerHTML = driveSubHtml(m);
  }

  const heroBtn = $("dc-hero-clean");
  if (heroBtn) {
    heroBtn.disabled = !selectedItems.length;
    heroBtn.innerHTML = `${icon("deep")}${escapeHtml(`Limpiar seleccionados (${bytes(selectedBytes)})`)}`;
  }
  const cleanBtn = $("dc-clean");
  if (cleanBtn) cleanBtn.disabled = !selectedItems.length;
  const summaryEl = $("dc-summary");
  if (summaryEl) {
    const f = filter("deep");
    const shownIds = new Set(items.filter(i =>
      (f.group === "all" || f.group === i.phase) &&
      matches("deep", i.name, i.description, i.path, i.phase_label, i.safety_label)
    ).map(i => i.id));
    const hiddenSel = selectedItems.filter(i => !shownIds.has(i.id)).length;
    const hiddenNote = hiddenSel ? ` <span class="meta">(+${hiddenSel} ocultos por el filtro)</span>` : "";
    summaryEl.innerHTML = `<strong>${selectedItems.length}</strong> elementos marcados · <strong>${bytes(selectedBytes)}</strong> en ${number.format(selectedFiles)} archivos${hiddenNote}`;
  }

  document.querySelectorAll("[data-deep-item]").forEach(cb => {
    if (!cb.disabled) cb.checked = sel.has(cb.dataset.deepItem);
  });
  document.querySelectorAll("[data-deep-phase]").forEach(cb => {
    const phase = cb.dataset.deepPhase;
    const phaseCbs = [...document.querySelectorAll(`[data-deep-item-phase="${CSS.escape(phase)}"]:not(:disabled)`)];
    cb.checked = !!phaseCbs.length && phaseCbs.every(x => sel.has(x.dataset.deepItem));
  });

  if (data.confirmMode === "deep-clean") {
    if (!selectedItems.length) data.confirmMode = null;
    redraw();
  }
}

function deepCleanView() {
  const r = data.deepReport;
  if (!r) {
    return panel("Escaneo inteligente del equipo", `<p class="muted">Analiza cachés del sistema, navegadores, GPU, herramientas de desarrollo, compilaciones regenerables, versiones anteriores y logs antiguos.</p><div class="buttons section-gap">${button("Iniciar escaneo profundo", runDeepScan, "primary", {icon:"deep"})}</div>`);
  }
  const key = "deep", f = filter(key), sel = data.deepIds;
  const phaseOrder = ["system_caches", "dev_caches", "build_artifacts", "old_versions", "old_logs"];
  const items = r.items || [];
  const shown = items.filter(i =>
    (f.group === "all" || f.group === i.phase) &&
    matches(key, i.name, i.description, i.path, i.phase_label, i.safety_label)
  );
  const shownSet = new Set(shown.map(i => i.id));
  const selectableShown = shown.filter(i => !(i.blocked_by_processes || []).length);
  const selectedItems = items.filter(i => sel.has(i.id) && !(i.blocked_by_processes || []).length);
  const hiddenSelected = selectedItems.filter(i => !shownSet.has(i.id)).length;
  const selectedBytes = selectedItems.reduce((sum, i) => sum + (Number(i.total_bytes) || 0), 0);
  const selectedFiles = selectedItems.reduce((sum, i) => sum + (Number(i.file_count) || 0), 0);

  const openDeepConfirm = () => {
    const currentSelected = items.filter(i => data.deepIds.has(i.id) && !(i.blocked_by_processes || []).length);
    if (!currentSelected.length) return;
    data.confirmMode = data.confirmMode === "deep-clean" ? null : "deep-clean";
    redraw();
    if (data.confirmMode === "deep-clean") {
      requestAnimationFrame(() => $("dc-confirm")?.scrollIntoView({ behavior: "smooth", block: "nearest" }));
    }
  };

  const executeDeepClean = async () => {
    const currentSelected = items.filter(i => data.deepIds.has(i.id) && !(i.blocked_by_processes || []).length);
    if (!currentSelected.length) return;
    data.confirmMode = null;
    await work("deep-clean", "Ejecutando limpieza profunda segura…", async () => {
      const rep = await api("deep-clean/clean", { item_ids: currentSelected.map(i => i.id) });
      invalidateCaches("health", "cleanAnalysis", "drives");
      const cBefore = rep.drive_c_before_free || 0;
      const cAfter = rep.drive_c_after_free || 0;
      const cInfo = rep.drive_c_total ? ` Disco C: ${bytes(cBefore)} → ${bytes(cAfter)} libres.` : "";
      const notes = [...new Set((rep.results || []).map(x => x.note).filter(Boolean))];
      remember("deep-clean", `Limpieza profunda completada: ${bytes(rep.bytes_freed)} liberados (${number.format(rep.files_deleted)} archivos eliminados, ${number.format(rep.files_skipped)} omitidos).${cInfo}${notes.length ? " " + notes.join(" · ") : ""}`);
      await scanDeepCleanData();
      void refreshSystemInfo(true);
    });
  };

  const confirmPanel = data.confirmMode === "deep-clean" && selectedItems.length ? `<div class="inline-confirm" id="dc-confirm" role="region" aria-label="Confirmar limpieza profunda">
    <div class="inline-confirm-head">
      <div class="inline-confirm-title">
        <span class="icon-well">${icon("deep")}</span>
        <div>
          <h3>Confirmar limpieza profunda</h3>
          <small>${selectedItems.length} elementos marcados · aprox. ${bytes(selectedBytes)} en ${number.format(selectedFiles)} archivos</small>
        </div>
      </div>
      <button type="button" class="icon-button" aria-label="Cancelar confirmación" title="Cerrar" data-action="${bind(() => { data.confirmMode = null; redraw(); })}">${icon("close")}</button>
    </div>
    <div class="inline-confirm-body">
      <div class="inline-confirm-note">Se protegen automáticamente tus carpetas personales, código fuente, repositorios .git, certificados, cookies y la versión más reciente de cada app.</div>
      <div class="structured-list">
        ${selectedItems.map(i => `<div class="structured-row">
          <span class="structured-row-main">${escapeHtml(i.name)}<span class="structured-row-sub">${escapeHtml(i.path)}</span></span>
          <span class="structured-row-val">${escapeHtml(bytes(i.total_bytes))} · ${escapeHtml(number.format(i.file_count))} arch.</span>
        </div>`).join("")}
      </div>
    </div>
    <div class="inline-confirm-foot">
      <span class="meta">Revisa la lista o ajusta las casillas abajo antes de confirmar.</span>
      <div class="actions">
        ${button("Cancelar", () => { data.confirmMode = null; redraw(); }, "small")}
        ${button(`Confirmar limpieza (${bytes(selectedBytes)})`, executeDeepClean, "small danger", { icon: "deep" })}
      </div>
    </div>
  </div>` : "";

  const sh = r.system_health;
  const drives = sh?.drives || [];
  const reclaimMap = computeDriveReclaimMap(drives, items, sel);
  const driveCards = drives.map(d => {
    const driveKey = normalizeDriveKey(d.mount_point) || d.mount_point;
    return drivePreviewCardHtml(d, reclaimMap.get(driveKey) || 0);
  }).join("");

  const ramRatio = sh && sh.ram_total_bytes ? sh.ram_used_bytes / sh.ram_total_bytes : 0;
  const ramBlock = sh ? `<div class="drive"><strong>${icon("activity")}Memoria RAM <small>${number.format(sh.ram_used_pct)}% en uso</small></strong><progress${progressClass(ramRatio)} aria-label="Uso de RAM" value="${Number(sh.ram_used_bytes)}" max="${Number(sh.ram_total_bytes) || 1}"></progress><small>${bytes(sh.ram_used_bytes)} usados · ${bytes(sh.ram_free_bytes)} libres de ${bytes(sh.ram_total_bytes)}</small>${sh.top_ram_processes?.length ? `<details class="mini-details"><summary>Top 5 procesos RAM</summary><ul class="mini-list">${sh.top_ram_processes.map(p => `<li><span>${escapeHtml(p.name)} <small class="muted">(PID ${p.pid})</small></span><strong>${bytes(p.memory_bytes)}</strong></li>`).join("")}</ul></details>` : ""}</div>` : "";

  const groups = phaseOrder.map(phase => {
    const groupItems = shown.filter(i => i.phase === phase);
    if (!groupItems.length) return "";
    const selectable = groupItems.filter(i => !(i.blocked_by_processes || []).length);
    const allChecked = !!selectable.length && selectable.every(i => sel.has(i.id));
    const phaseBytes = groupItems.reduce((sum, i) => sum + (Number(i.total_bytes) || 0), 0);
    return `<details class="group" data-cat="deep-${escapeHtml(phase)}" ${data.closedGroups.has(`deep-${phase}`) ? "" : "open"}>
      <summary>${escapeHtml(translate(phase))} · ${groupItems.length} elementos · ${bytes(phaseBytes)}</summary>
      ${selectable.length ? `<div class="rule-row"><label class="choice"><input type="checkbox" aria-label="${escapeHtml(`Seleccionar ${translate(phase)}`)}" data-deep-phase="${escapeHtml(phase)}" ${allChecked ? "checked" : ""} data-change="${bind(input => { selectable.forEach(i => toggle(data.deepIds, i.id, input.checked)); syncDeepCleanPreview(); })}">Seleccionar este bloque</label><span class="meta">${bytes(phaseBytes)} en este bloque</span></div>` : ""}
      ${groupItems.map(i => {
        const blocked = (i.blocked_by_processes || []).length > 0;
        const detailKey = `deep:${i.id}`;
        const detailOpen = data.openDetails.has(detailKey);
        return `<div class="rule-entry">
          <div class="rule-row">
            <label class="choice">
              <input type="checkbox" aria-label="${escapeHtml(i.name)}" data-deep-item="${escapeHtml(i.id)}" data-deep-item-phase="${escapeHtml(phase)}" ${!blocked && data.deepIds.has(i.id) ? "checked" : ""} ${blocked ? "disabled" : ""} data-change="${bind(input => { toggle(data.deepIds, i.id, input.checked); syncDeepCleanPreview(); })}">
              <span>
                ${named(i.name, i.description)}
                <small class="path">${escapeHtml(i.path)}</small>
                ${i.warning ? `<small>${escapeHtml(i.warning)}</small>` : ""}
                ${blocked ? `<small>Protegido mientras esté abierto: ${escapeHtml(i.blocked_by_processes.join(", "))}</small>` : ""}
              </span>
            </label>
            <div class="actions">
              ${badge(i.safety_label, blocked)}
              ${badge(`${bytes(i.total_bytes)} · ${number.format(i.file_count)} arch.`)}
              ${button(detailOpen ? "Ocultar" : "Detalle", () => { toggle(data.openDetails, detailKey, !detailOpen); redraw(); }, "small")}
            </div>
          </div>
          ${detailOpen ? `<div class="inline-detail">
            <div class="inline-detail-meta">
              <span><strong>Ruta:</strong> ${escapeHtml(i.path)}</span>
              <span><strong>Protección:</strong> ${escapeHtml(i.safety_label)}</span>
            </div>
            ${i.sample_files?.length
              ? `<div class="inline-detail-files">${i.sample_files.map(sf => `<div class="inline-detail-file">${escapeHtml(sf)}</div>`).join("")}</div>`
              : `<span class="meta">Sin archivos de muestra disponibles.</span>`}
          </div>` : ""}
        </div>`;
      }).join("")}
    </details>`;
  }).join("");

  const presentPhases = phaseOrder.filter(p => items.some(i => i.phase === p));

  return `<section class="hero">
    <div class="hero-copy">
      <div class="eyebrow">Flujo automatizado de limpieza profunda</div>
      <h2>${items.length ? `${bytes(r.total_bytes)} limpiables detectados` : "Tu equipo está limpio y ordenado"}</h2>
      <p>${items.length ? `${number.format(r.total_items)} elementos (${number.format(r.total_files)} archivos) hallados en ${number.format(r.elapsed_ms / 1000)} s. Marca con clics exactamente qué deseas limpiar.` : `Escaneo completado en ${number.format(r.elapsed_ms / 1000)} s. No se encontraron cachés pesadas ni versiones obsoletas pendientes.`}</p>
      <div class="buttons">
        ${button("Volver a escanear", runDeepScan, "", {icon:"scan"})}
        ${items.length ? button(`Limpiar seleccionados (${bytes(selectedBytes)})`, openDeepConfirm, "primary", {id:"dc-hero-clean", icon:"deep", disabled:!selectedItems.length}) : ""}
      </div>
    </div>
    ${heroLandscape()}
  </section>
  <div class="drives">${driveCards}${ramBlock}</div>
  ${r.protected_notes?.length ? `<details class="group"><summary>Protecciones activas (${r.protected_notes.length}) — Qué nunca se toca</summary><div class="rule-row">${list(r.protected_notes)}</div></details>` : ""}
  <section class="panel">
    <div class="panel-heading"><h2 class="card-heading">Elementos detectados para limpiar</h2><span class="meta">${number.format(items.length)} elementos · ${bytes(r.recommended_bytes)} recomendados seguros</span></div>
    <div class="toolbar">
      ${search(key, "Buscar por nombre, carpeta o categoría")}
      ${button("Recomendados seguros", () => { data.deepIds.clear(); items.filter(i => i.recommended && !(i.blocked_by_processes || []).length).forEach(i => data.deepIds.add(i.id)); syncDeepCleanPreview(); }, "small")}
      ${button("Seleccionar visibles", () => { data.deepIds.clear(); selectableShown.forEach(i => data.deepIds.add(i.id)); syncDeepCleanPreview(); }, "small")}
      ${button("Quitar selección", () => { data.deepIds.clear(); syncDeepCleanPreview(); }, "small")}
    </div>
    ${chips(key, [["all", "Todas"], ...presentPhases.map(p => [p, translate(p)])])}
    <div class="selection">
      <span id="dc-summary"><strong>${selectedItems.length}</strong> elementos marcados · <strong>${bytes(selectedBytes)}</strong> en ${number.format(selectedFiles)} archivos${hiddenSelected ? ` <span class="meta">(+${hiddenSelected} ocultos por el filtro)</span>` : ""}</span>
      <div class="actions">
        ${button("Limpiar seleccionados", openDeepConfirm, "primary", {id:"dc-clean", disabled:!selectedItems.length, icon:"deep"})}
      </div>
    </div>
    ${confirmPanel}
    ${groups || empty("No hay elementos limpiables para este filtro.")}
  </section>`;
}
function changeRules(fn){fn();data.cleanAnalysis=null;data.confirmMode=null;redraw();}
function cleanView(){
  if(!data.rules) return "";
  const all=data.rules,sel=data.cleanIds,res=data.cleanAnalysis, key="rules",f=filter(key), cats=[...new Set(all.map(r=>r.category))];
  const shown=all.filter(r=>(f.group==="all"||f.group===r.category||f.group==="detected"&&r.detected)&&matches(key,r.group,r.name,r.description,translate(r.category)));
  const analyzed=new Map((res?.rules||[]).map(r=>[r.id,r]));
  async function analyze(ids){data.confirmMode=null;data.cleanAnalysis=await api("cleaner/analyze",{rule_ids:ids});await prefs();}
  const groups=cats.map(cat=>{
    const rules=shown.filter(r=>r.category===cat); if(!rules.length)return "";
    const selected=rules.every(r=>sel.has(r.id));
    return `<details class="group" data-cat="${escapeHtml(cat)}" ${data.closedGroups.has(cat)?"":"open"}><summary>${escapeHtml(translate(cat))} · ${rules.length}</summary>
      <div class="rule-row"><label class="choice">${checkbox(`Seleccionar ${translate(cat)}`,selected,v=>changeRules(()=>rules.forEach(r=>toggle(sel,r.id,v))))}Seleccionar este grupo</label></div>
      ${rules.map(r=>{const row=analyzed.get(r.id);const dKey=`rule:${r.id}`;const dOpen=data.openDetails.has(dKey);return `<div class="rule-entry"><div class="rule-row"><label class="choice">${checkbox(r.name,sel.has(r.id),v=>changeRules(()=>toggle(sel,r.id,v)))}<span>${named(r.name,`${translate(r.group)} · ${r.description}`)}${r.warning?`<small>${escapeHtml(r.warning)}</small>`:""}</span></label>
      <div class="actions">${row?badge(`${bytes(row.total_bytes)} · ${row.file_count} archivos`):`<span class="meta">${r.detected?"Detectado":"Sin detectar"}</span>`}${row?.sample_files?.length?button(dOpen?"Ocultar":"Muestra",()=>{toggle(data.openDetails,dKey,!dOpen);redraw();},"small"):""}</div></div>${dOpen&&row?.sample_files?.length?`<div class="inline-detail"><div class="inline-detail-files">${row.sample_files.map(sf=>`<div class="inline-detail-file">${escapeHtml(sf)}</div>`).join("")}</div></div>`:""}</div>`;}).join("")}</details>`;
  }).join("");
  const executeClean = async () => {
    const ids=[...sel];
    data.confirmMode=null;
    await work("custom-clean","Limpiando la selección…",async()=>{
      const rep=await api("cleaner/clean",{rule_ids:ids});invalidateCaches("health","cleanAnalysis","deepReport","drives");
      const notes=[...new Set((rep.results||[]).map(r=>r.note).filter(Boolean))];
      remember("custom-clean",`${cleanSummary(rep)}${notes.length?" "+notes.join(" · "):""}`);await prefs();
    });
  };
  const shownSet = new Set(shown.map(r=>r.id));
  const hiddenSelected = [...sel].filter(id=>!shownSet.has(id)).length;
  const selectedRules = all.filter(r=>sel.has(r.id));
  const effects = selectedRules.filter(r=>r.warning).map(r=>`${r.name} — ${r.warning}`);
  const confirmCleanPanel = res && sel.size && data.confirmMode === "custom-clean" ? `<div class="inline-confirm" id="cc-confirm" role="region" aria-label="Confirmar limpieza personalizada">
    <div class="inline-confirm-head">
      <div class="inline-confirm-title">
        <span class="icon-well">${icon("clean")}</span>
        <div><h3>Confirmar limpieza personalizada</h3><small>${sel.size} reglas${hiddenSelected?` (+${hiddenSelected} ocultas por el filtro)`:""} · ${bytes(res.total_bytes)} en ${number.format(res.total_files)} archivos</small></div>
      </div>
      <button type="button" class="icon-button" aria-label="Cancelar confirmación" data-action="${bind(()=>{data.confirmMode=null;redraw();})}">${icon("close")}</button>
    </div>
    <div class="inline-confirm-body">
      <div class="inline-confirm-note${effects.length?" warn":""}">Se volverán a comprobar las reglas y exclusiones al limpiar.${effects.length?" Algunas reglas seleccionadas tienen avisos importantes:":""}</div>
      ${effects.length?list(effects):""}
    </div>
    <div class="inline-confirm-foot">
      <span class="meta">Confirmación integrada sin ventanas emergentes.</span>
      <div class="actions">
        ${button("Cancelar",()=>{data.confirmMode=null;redraw();},"small")}
        ${button(`Confirmar limpieza (${bytes(res.total_bytes)})`,executeClean,"small danger",{icon:"clean"})}
      </div>
    </div>
  </div>` : "";
  return `<section class="panel"><div class="panel-heading"><h2 class="card-heading">Reglas de limpieza</h2><span class="meta">${all.length} reglas disponibles</span></div>
    <div class="toolbar">${search(key,"Buscar una regla o aplicación")}${button("Predeterminadas",()=>changeRules(()=>{data.cleanIds=new Set(all.filter(r=>r.default_enabled).map(r=>r.id));}),"small")}
    ${button("Seleccionar todas",()=>changeRules(()=>{data.cleanIds=new Set(all.map(r=>r.id));}),"small")}${button("Quitar selección",()=>changeRules(()=>sel.clear()),"small")}</div>
    ${chips(key,[["all","Todas"],["detected","Detectadas"],...cats.map(c=>[c,translate(c)])])}
    <div class="selection"><span><strong>${sel.size}</strong> reglas seleccionadas${hiddenSelected?` <span class="meta">(+${hiddenSelected} ocultas por el filtro)</span>`:""}${res?` · ${bytes(res.total_bytes)} en ${number.format(res.total_files)} archivos`:""}</span><div class="actions">
    ${button("Analizar selección",()=>work("custom-clean","Analizando las reglas seleccionadas…",()=>analyze([...sel])),res?"":"primary",{id:"cc-analyze",disabled:!sel.size,icon:"scan"})}
    ${button("Limpiar selección",()=>{data.confirmMode=data.confirmMode==="custom-clean"?null:"custom-clean";redraw();},"primary",{id:"cc-clean",disabled:!res||!sel.size})}</div></div>
    ${confirmCleanPanel}${activeWarning(res?.running_processes,res?.closable_processes,"custom-clean",()=>analyze([...sel]))}${groups||empty("No se encontraron reglas para este filtro.")}</section>`;
}
function performance(){
  const r=data.perf;if(!r)return "";
  const key="perf",f=filter(key);
  const rows=r.apps.filter(a=>matches(key,a.name,a.process_name)&&(f.group==="all"||f.group==="running"&&a.running||f.group==="paused"&&a.asleep||f.group==="enabled"&&!a.asleep&&!a.missing||f.group==="high"&&a.impact_score==="High"&&!a.missing));
  const refresh=async()=>{data.perf=await api("performance/scan");data.startup=null;data.health=null;};
  const adminNote="<p>Windows solicitará autorización de administrador para esta entrada compartida.</p>";
  async function toggleApp(a){
    const verb=a.asleep?"Restaurar inicio":"Pausar inicio";
    const effect=a.asleep?"Esta entrada volverá a ejecutarse al iniciar sesión.":"Esta entrada quedará pausada al iniciar sesión. Tu sesión actual continúa.";
    const duplicate=!a.asleep&&a.other_active_entries?"<p>Hay otras entradas activas para el mismo ejecutable.</p>":"";
    if(!await dialog(verb,`<p><strong>${escapeHtml(a.name)}</strong></p><p>${effect}</p>${duplicate}${a.requires_admin?adminNote:""}`,verb))return;
    await work("performance","Actualizando el inicio automático…",async()=>{const result=await api(`performance/${a.asleep?"wake":"sleep"}`,{id:a.id});await refresh();remember("performance",result.message);});
  }
  const restoresShared=r.apps.some(a=>a.asleep&&a.can_toggle&&a.requires_admin);
  return panel("Aplicaciones de inicio",`<div class="toolbar">${search(key,"Buscar aplicaciones o procesos")}${refreshPage("perf","performance/scan")}
    ${button("Restaurar pausas",async()=>{
      const note=restoresShared?"<p>Windows solicitará autorización para cada entrada compartida.</p>":"";
      if(await dialog("Restaurar pausas de MyCleaner",`<p>Se volverán a activar ${r.restorable_count} entradas de inicio.</p>${note}`,"Restaurar")) await work("performance","Restaurando el inicio…",async()=>{
        let report;
        try { report=await api("performance/revert-all",{}); }
        catch(error) { await refresh().catch(()=>{}); throw error; }
        await refresh();
        remember("performance",`Inicios restaurados: ${report.restored}.`);
      });
    },"",{disabled:!r.restorable_count})}</div>
    ${chips(key,[["all","Todas"],["running","En ejecución"],["enabled","Inicio activo"],["paused","Inicio pausado"],["high","Impacto alto"]])}
    ${table(key,rows,[
      ["Aplicación",a=>a.name,a=>named(a.name,a.process_name),"col-wrap"],
      ["Memoria",a=>a.memory_bytes,a=>a.running?bytes(a.memory_bytes):"—","col-nowrap col-num"],
      ["CPU",a=>a.cpu_percent,a=>a.running?`${number.format(a.cpu_percent)} %`:"—","col-nowrap col-num"],
      ["Impacto",a=>["Low","Medium","High"].indexOf(a.impact_score),a=>a.missing?"—":impactBadge(a.impact_score),"col-nowrap"],
      ["Inicio",a=>a.asleep,a=>badge(a.missing?"Ausente":a.asleep?"Pausado":"Activo",a.missing||a.asleep?"muted":""),"col-nowrap"],
      ["Acción",null,a=>a.can_toggle?`<div class="actions">${button(a.asleep?"Restaurar":"Pausar",()=>toggleApp(a),"small",{icon:a.requires_admin?"shield":"",title:a.requires_admin?"Requiere autorización de administrador":""})}</div>`:a.asleep?`<span class="meta">Pausado fuera</span>`:"—","col-actions"],
    ],[1,-1])}`,
    badge(`${bytes(r.total_background_ram)} en uso`));
}
function startup(){
  if(!data.startup)return "";
  const key="startup",f=filter(key),rows=data.startup.filter(a=>matches(key,a.name,a.command,a.source)&&(f.group==="all"||f.group==="enabled"&&a.enabled||f.group==="disabled"&&!a.enabled||f.group==="high"&&a.impact==="High"));
  async function update(a,remove){
    const title=remove?"Eliminar entrada":a.enabled?"Desactivar inicio":"Activar inicio";
    const desc=remove?"Se eliminará la entrada de inicio de Windows.":"El cambio se aplica la próxima vez que corresponda ejecutar esta entrada.";
    const admin=!remove&&a.requires_admin?"<p>Windows solicitará autorización de administrador para esta entrada compartida.</p>":"";
    if(!await dialog(title,`<p><strong>${escapeHtml(a.name)}</strong></p><p>${desc}</p>${admin}`,title,remove))return;
    await work("startup","Actualizando la entrada de inicio…",async()=>{
      await api(`startup/${remove?"delete":"toggle"}`,remove?{id:a.id}:{id:a.id,enable:!a.enabled});data.perf=null;data.health=null;
      data.startup=await api("startup/list");remember("startup",remove?"Entrada de inicio eliminada.":"Inicio automático actualizado.");
    });
  }
  return panel("Entradas de inicio",`<div class="toolbar">${search(key,"Buscar entrada de inicio")}${refreshPage("startup","startup/list")}</div>
    ${chips(key,[["all","Todas"],["enabled","Activas"],["disabled","Inactivas"],["high","Impacto alto"]])}
    ${table(key,rows,[
      ["Programa",a=>a.name,a=>named(a.name,a.command),"col-wrap"],
      ["Origen",a=>a.source,a=>named(translate(a.source),translate(a.scope)),"col-nowrap"],
      ["Impacto",a=>["Low","Medium","High"].indexOf(a.impact),a=>impactBadge(a.impact),"col-nowrap"],
      ["Estado",a=>a.enabled,a=>a.source.endsWith("\\RunOnce")?badge("Una vez","warn"):badge(a.enabled?"Activa":"Inactiva",a.enabled?"":"muted"),"col-nowrap"],
      ["Acciones",null,a=>`<div class="actions">${a.can_toggle?button(a.enabled?"Desactivar":"Activar",()=>update(a,false),"small",{icon:a.requires_admin?"shield":"",title:a.requires_admin?"Requiere autorización de administrador":""}):""}${button("Eliminar",()=>update(a,true),"small danger")}</div>`,"col-actions"],
    ],[0,1])}`,badge(`${data.startup.length} entradas`));
}
function updates(){
  const r=data.updates; if(!r)return "";
  const key="updates",set=data.updateIds,rows=r.apps.filter(a=>matches(key,a.name,a.id));
  const refresh=async()=>{data.updates=await api("updater/scan");set.clear();};
  async function upgrade(ids){
    if(!await dialog("Actualizar aplicaciones",`<p>WinGet instalará las versiones disponibles de estos paquetes.</p>${list(ids)}`,"Actualizar"))return;
    await work("updater","Instalando las actualizaciones seleccionadas…",async()=>{
      const result=await api("updater/upgrade",{ids});const failed=result.filter(a=>!a.success);
      remember("updater",`Paquetes actualizados: ${result.length-failed.length} de ${result.length}.${failed.length?" "+failed.map(a=>`${a.id}: ${a.message}`).join(" · "):""}`);
      await refresh();data.apps=null;
    });
  }
  return panel("Paquetes disponibles",`<div class="toolbar">${search(key,"Buscar paquete")}${button("Volver a buscar",()=>work("updater","Consultando WinGet…",refresh),"",{icon:"update"})}${button("Abrir Windows Update",()=>work("updater","Abriendo Windows Update…",async()=>{await api("updater/windows-settings",{});}),"")}</div>
  ${r.note?report(escapeHtml(r.note),true):""}
  ${!r.apps.length?empty(r.note||!r.winget_available?"La consulta no produjo una lista de actualizaciones.":"WinGet no encontró actualizaciones pendientes."):`
  <div class="selection"><label class="choice">${checkbox("Marcar visibles",!!rows.length&&rows.every(a=>set.has(a.id)),v=>{rows.forEach(a=>toggle(set,a.id,v));redraw();})}Marcar visibles</label>
  <div class="actions">${button(`Actualizar selección (${set.size})`,()=>upgrade([...set]),"primary",{disabled:!set.size})}${button("Actualizar todas",()=>upgrade(r.apps.map(a=>a.id)))}</div></div>
  ${table(key,rows,[
    ["Elegir",null,a=>checkbox(a.name,set.has(a.id),v=>{toggle(set,a.id,v);redraw();}),"col-check"],
    ["Aplicación",a=>a.name,a=>named(a.name,a.id),"col-wrap"],
    ["Instalada",a=>a.current_version,null,"col-nowrap col-num"],
    ["Disponible",a=>a.available_version,a=>badge(a.available_version),"col-nowrap col-num"],
    ["Acciones",null,a=>`<div class="actions">${button("Actualizar",()=>upgrade([a.id]),"small")}${button("Ignorar",()=>work("updater","Guardando la preferencia…",async()=>{
      await api("updater/ignore",{id:a.id});await refresh();await prefs();remember("updater",`Actualización ignorada: ${a.name}. Puedes recuperarla en Ajustes.`);
    }),"small")}</div>`,"col-actions"],
  ],[1,1])}`}`,badge(`${r.apps.length} paquetes`));
}
function uninstaller(){
  if(!data.apps)return "";
  const key="apps",f=filter(key),rows=data.apps.filter(a=>matches(key,a.name,a.publisher,a.id)&&(f.group==="all"||f.group==="large"&&a.estimated_bytes>=100*1024*1024||f.group==="silent"&&a.quiet_uninstall_string));
  async function uninstall(a,silent){
    if(!await dialog(silent?"Desinstalación silenciosa":"Abrir desinstalador",`<p>${silent?"Se iniciará la desinstalación silenciosa de":"Windows abrirá el desinstalador de"} <strong>${escapeHtml(a.name)}</strong>.${silent?" Puede ejecutarse sin más confirmaciones.":""}</p>`,silent?"Desinstalar":"Abrir desinstalador",true))return;
    await work("uninstaller","Abriendo el desinstalador…",async()=>{const result=await api("uninstaller/uninstall",{id:a.id,silent});invalidateCaches("apps","startup","perf","updates");remember("uninstaller",result.message);});
  }
  return panel("Programas instalados",`<div class="toolbar">${search(key,"Buscar programa o editor")}${refreshPage("apps","uninstaller/list")}</div>
  ${chips(key,[["all","Todos"],["large","Desde 100 MiB"],["silent","Con modo silencioso"]])}
  ${table(key,rows,[
    ["Programa",a=>a.name,a=>named(a.name,a.publisher),"col-wrap"],
    ["Versión",a=>a.version||"—",null,"col-nowrap col-num"],
    ["Tamaño",a=>a.estimated_bytes,a=>a.estimated_bytes?bytes(a.estimated_bytes):"—","col-nowrap col-num"],
    ["Instalación",a=>a.install_date||"—",null,"col-nowrap col-num"],
    ["Opciones",null,a=>`<div class="actions">${a.install_location?button("Carpeta",async()=>{if(data.leftoverPending)return;data.leftoverPending=true;try{const folders=await api("uninstaller/leftovers",{install_location:a.install_location});await dialog(a.name,folders.length?list(folders):"<p>La carpeta de instalación registrada no está disponible.</p>",null,false,{icon:"folder",eyebrow:"Ubicación instalada"});}finally{data.leftoverPending=false;}},"small"):""}${a.quiet_uninstall_string?button("Silenciosa",()=>uninstall(a,true),"small"):""}${button("Desinstalar",()=>uninstall(a,false),"small danger")}</div>`,"col-actions"],
  ],[2,-1])}`,badge(`${data.apps.length} programas`));
}
async function scanDisk(duplicates,previousRoot) {
  const root=(previousRoot||data.path).trim(),min=Number(data.minMb);
  if(!root)return notice("Indica la ruta de una carpeta o unidad.",true);
  if(duplicates && (!data.minMb.trim()||!Number.isFinite(min)||min<0||min>1000000))return notice("El tamaño mínimo debe estar entre 0 y 1.000.000 MiB.",true);
  await work("disk",duplicates?"Comparando archivos para encontrar copias idénticas…":"Midiendo archivos y carpetas…",async()=>{
    data.disk=data.duplicates=null;data.diskIds.clear();data.dupLimit=25;
    if(duplicates)data.duplicates=await api("disk/duplicates",{root,min_size_bytes:Math.round(min*1024*1024),ignore_hidden:true});
    else data.disk=await api("disk/analyze",{root});
  });
}
async function recycle(){
  const paths=[...data.diskIds],duplicates=data.duplicates;
  if(!paths.length)return;
  if(duplicates?.groups.some(g=>g.files.every(p=>data.diskIds.has(p))))return notice("Conserva al menos una copia en cada grupo.",true);
  if(!await dialog("Mover a la papelera",`<p>Se moverán ${paths.length} archivos a la papelera de Windows. Ocuparán espacio hasta que la vacíes.</p>${list(paths)}`,"Mover a la papelera",true))return;
  await work("disk","Moviendo los archivos seleccionados…",async()=>{
    const rep=await api("disk/delete-files",{paths,use_recycle_bin:true});
    remember("disk",`Enviados a la papelera: ${rep.deleted_count} (${bytes(rep.bytes_recycled)}). Sin mover: ${rep.failed_count}.`);
    data.diskIds.clear();data.disk=data.duplicates=null;invalidateCaches("deepReport","health","cleanAnalysis");data.drives=await api("disk/drives");
  });
}
function disk(){
  if(!data.drives)return "";
  const driveCards=data.drives.map(d=>{
    const usedRatio = d.total_bytes ? d.used_bytes / d.total_bytes : 0;
    return `<button type="button" class="drive" data-action="${bind(()=>{data.path=d.mount_point;redraw();})}">
    <strong>${icon("disk")}${escapeHtml(d.mount_point)} <small>${escapeHtml(d.file_system)}</small></strong><progress${progressClass(usedRatio)} aria-label="Espacio utilizado" value="${Number(d.used_bytes)}" max="${Number(d.total_bytes)||1}"></progress>
    <small>${bytes(d.available_bytes)} libres de ${bytes(d.total_bytes)}</small></button>`;
  }).join("");
  return `<div class="drives">${driveCards}</div>${panel("Analizar una ubicación",`<div class="fields"><label class="field grow"><span>Carpeta o unidad</span><input id="dk-path" value="${escapeHtml(data.path)}" placeholder="C:\\Carpeta" data-input="${bind(e=>data.path=e.value)}"></label>
  <label class="field"><span>Mínimo para duplicados (MiB)</span><input id="dk-minmb" type="number" min="0" max="1000000" step="any" value="${escapeHtml(data.minMb)}" data-input="${bind(e=>data.minMb=e.value)}"></label></div>
  <div class="buttons section-gap">${button("Analizar espacio",()=>scanDisk(false),"primary",{id:"dk-analyze",icon:"disk"})}${button("Buscar duplicados",()=>scanDisk(true),"",{id:"dk-dups",icon:"search"})}</div>`)}
  ${data.disk?diskReport(data.disk):data.duplicates?dupReport(data.duplicates):""}`;
}
function diskReport(r){
  const key="files",f=filter(key),set=data.diskIds;
  const files=r.largest_files.filter(x=>matches(key,x.path,x.name)&&(f.group==="all"||f.group===x.category));
  const shownSet=new Set(files.map(x=>x.path));
  const hiddenSel=[...set].filter(p=>!shownSet.has(p)).length;
  return panel(`Contenido de ${r.root}`,`<div class="meta">${number.format(r.total_files)} archivos · ${bytes(r.total_bytes)} · ${number.format(r.elapsed_ms/1000)} s</div>
    ${table("categories",r.categories,[["Tipo",x=>translate(x.category),null,"col-wrap"],["Archivos",x=>x.file_count,x=>number.format(x.file_count),"col-nowrap col-num"],["Tamaño",x=>x.total_bytes,x=>bytes(x.total_bytes),"col-nowrap col-num"]],[2,-1],"La ubicación no contiene archivos accesibles.")}
    ${r.top_folders?.length?`<details class="group"><summary>Carpetas con mayor tamaño</summary>${table("folders",r.top_folders,[["Carpeta",x=>x.path,null,"col-wrap"],["Archivos",x=>x.file_count,x=>number.format(x.file_count),"col-nowrap col-num"],["Tamaño",x=>x.total_bytes,x=>bytes(x.total_bytes),"col-nowrap col-num"]],[2,-1])}</details>`:""}`)
    +panel("Archivos más grandes",`<div class="toolbar">${search(key,"Buscar en los archivos del análisis")}${button(`Mover a la papelera (${set.size})`,recycle,"danger",{disabled:!set.size})}${hiddenSel?`<span class="meta">(+${hiddenSel} ocultos por el filtro)</span>`:""}</div>
    ${chips(key,[["all","Todos"],...r.categories.map(c=>[c.category,translate(c.category)])])}
    ${table(key,files,[["Elegir",null,x=>checkbox(x.path,set.has(x.path),v=>{toggle(set,x.path,v);redraw();}),"col-check"],["Archivo",x=>x.name,x=>named(x.name,x.path),"col-wrap"],["Tipo",x=>translate(x.category),x=>badge(translate(x.category),"muted"),"col-nowrap"],["Tamaño",x=>x.size,x=>bytes(x.size),"col-nowrap col-num"]],[3,-1])}`);
}
function dupReport(r){
  const key="duplicates",f=filter(key),set=data.diskIds;
  const order=f.group==="size"?"size":f.group==="copies"?"copies":"wasted_bytes";
  const filtered=r.groups.filter(g=>matches(key,...g.files)).sort((a,b)=> order==="copies"?b.files.length-a.files.length:b[order]-a[order]);
  const shown=filtered.slice(0,data.dupLimit||25);
  return panel(`Duplicados en ${r.root}`,`<p class="meta">${number.format(r.groups.length)} grupos · ${number.format(r.total_duplicate_files)} copias adicionales · ${bytes(r.total_wasted_bytes)} en copias</p>
  <div class="toolbar section-gap">${search(key,"Buscar por ruta")}${button("Marcar copias visibles",()=>{for(const g of shown){set.delete(g.files[0]);for(const p of g.files.slice(1))set.add(p);}redraw();},"small")}${button("Quitar selección",()=>{set.clear();redraw();},"small")}</div>
  ${chips(key,[["all","Más espacio duplicado"],["size","Mayor tamaño"],["copies","Más copias"]])}
  ${button(`Mover a la papelera (${set.size})`,recycle,"danger",{disabled:!set.size})}
  ${shown.map(g=>{const selected=g.files.filter(p=>set.has(p)).length;return `<div class="group"><div class="group-title">${number.format(g.files.length)} copias idénticas · ${bytes(g.size)} por archivo</div>${g.files.map(path=>`<div class="rule-row"><label class="choice">${checkbox(path,set.has(path),v=>{toggle(set,path,v);redraw();},!set.has(path)&&selected>=g.files.length-1)}${escapeHtml(path)}</label></div>`).join("")}</div>`;}).join("")||empty("No se encontraron copias para este filtro.")}
  ${filtered.length>shown.length?button(`Mostrar más grupos (${shown.length} de ${filtered.length})`,()=>{data.dupLimit=shown.length+25;redraw();},"small"):""}`);
}
async function scanRegistry(){await work("registry","Comprobando referencias del registro…",async()=>{data.issues=await api("registry/scan");data.regIds.clear();});}
function registry(){
  const rows=data.issues, key="reg",set=data.regIds,f=filter(key);
  if(!rows)return panel("Comprobar referencias",`<p class="muted">Comprueba qué entradas apuntan a archivos o carpetas que Windows ya no encuentra.</p><div class="buttons section-gap">${button("Analizar registro",scanRegistry,"primary",{id:"reg-scan",icon:"scan"})}</div>`);
  const categories=[...new Set(rows.map(r=>r.category))],visible=rows.filter(r=>(f.group==="all"||f.group===r.category)&&matches(key,r.category,r.key_path,r.value_name,r.reason));
  const visibleSet=new Set(visible.map(r=>r.id));
  const hiddenSel=[...set].filter(id=>!visibleSet.has(id)).length;
  const fix=async()=>{
    const selected=rows.filter(r=>set.has(r.id));
    if(!await dialog("Respaldar y reparar",`<p>MyCleaner guardará un respaldo .reg antes de eliminar las ${selected.length} referencias seleccionadas.</p>${list(selected.map(r=>`${r.hive}\\${r.key_path}${r.value_name?" → "+r.value_name:""}`))}`,"Respaldar y reparar",true))return;
    await work("registry","Respaldando y reparando las referencias…",async()=>{
      const result=await api("registry/fix",{issue_ids:selected.map(r=>r.id)});
      remember("registry",`Reparadas: ${result.fixed_count}. Sin reparar: ${result.failed_count}.${result.backup_path?" Respaldo: "+result.backup_path:""}`);
      data.issues=await api("registry/scan"); data.health=null;set.clear();
    });
  };
  return panel("Referencias encontradas",`<div class="toolbar">${search(key,"Buscar clave, valor o motivo")}${button("Volver a analizar",scanRegistry,"",{id:"reg-scan",icon:"update"})}</div>
  ${chips(key,[["all","Todas"],...categories.map(c=>[c,translate(c)])])}
  ${rows.length?`<div class="selection"><label class="choice">${checkbox("Marcar visibles",!!visible.length&&visible.every(r=>set.has(r.id)),v=>{visible.forEach(r=>toggle(set,r.id,v));redraw();})}Marcar visibles${hiddenSel?` <span class="meta">(+${hiddenSel} ocultas por el filtro)</span>`:""}</label>${button(`Respaldar y reparar (${set.size})`,fix,"danger",{disabled:!set.size})}</div>`:""}
  ${table(key,visible,[
    ["Elegir",null,r=>checkbox(r.key_path,set.has(r.id),v=>{toggle(set,r.id,v);redraw();}),"col-check"],
    ["Categoría",r=>translate(r.category),r=>badge(translate(r.category),"muted"),"col-nowrap"],
    ["Clave y valor",r=>r.key_path,r=>named(`${r.hive}\\${r.key_path}`,r.value_name),"col-wrap"],
    ["Motivo",r=>r.reason,null,"col-wrap"],
  ],[1,1],rows.length?"Sin coincidencias.":"No se encontraron referencias rotas en las ubicaciones revisadas.")}`,badge(`${rows.length} referencias`));
}
const scheduleForm={name:"",frequency:"WEEKLY",day:"MON",time:"19:00",clean_mode:"health-check"};
const frequencies=[["DAILY","Todos los días"],["WEEKLY","Cada semana"],["BIWEEKLY","Cada dos semanas"],["ONSTART","Al arrancar Windows"],["ONLOGON","Al iniciar sesión"]];
const weekdays=[["MON","Lunes"],["TUE","Martes"],["WED","Miércoles"],["THU","Jueves"],["FRI","Viernes"],["SAT","Sábado"],["SUN","Domingo"]];
function options(values,selected){return values.map(([value,label])=>`<option value="${escapeHtml(value)}" ${value===selected?"selected":""}>${escapeHtml(label)}</option>`).join("");}
function settings(){
  const st=data.prefs,tasks=data.schedules,form=scheduleForm;
  if(!st)return "";
  const select=(label,key,values,refresh=false)=>`<label class="field"><span>${label}</span><select data-change="${bind(e=>{form[key]=e.value;if(refresh)redraw();})}">${options(values,form[key])}</select></label>`;
  const create=async()=>{
    const payload={...form,name:form.name.trim()};
    if(!payload.name)return notice("Escribe un nombre para la tarea.",true);
    if(["DAILY","WEEKLY","BIWEEKLY"].includes(form.frequency)&&!form.time)return notice("Indica la hora de ejecución.",true);
    const when=new Map(frequencies).get(payload.frequency);
    const details=[when,["WEEKLY","BIWEEKLY"].includes(payload.frequency)?new Map(weekdays).get(payload.day):"",["DAILY","WEEKLY","BIWEEKLY"].includes(payload.frequency)?payload.time:""].filter(Boolean).join(" · ");
    if(!await dialog("Programar limpieza automática",`<p><strong>${escapeHtml(payload.name)}</strong></p><p>${escapeHtml(details)}. La tarea eliminará archivos usando las reglas predeterminadas y tus exclusiones, sin solicitar confirmación en cada ejecución.</p>`,"Programar limpieza"))return;
    await work("settings","Registrando la tarea en Windows…",async()=>{const result=await api("schedules/create",payload);form.name="";remember("settings",`Tarea creada: ${result.name}.`);data.schedules=await api("schedules/list");});
  };
  const remove=async name=>{
    if(!await dialog("Eliminar tarea",`<p>Se quitará <strong>${escapeHtml(name)}</strong> del programador de Windows.</p>`,"Eliminar tarea",true))return;
    await work("settings","Eliminando la tarea…",async()=>{await api("schedules/delete",{name});data.schedules=await api("schedules/list");remember("settings","Tarea eliminada.");});
  };
  const history=st.stats.history||[], exclusions=data.exclusionDraft??(st.exclusions||[]).join("\n"), workspaces=data.workspaceDraft??(st.workspace_roots||[]).join("\n");
  const upd=data.appUpdate, currentVer=data.system?.version||"—", autoUpd=st.auto_check_updates!==false;
  const updateBadge = upd?.update_available
    ? badge(`Nueva v${upd.latest_version}`)
    : badge(`v${currentVer}`, "muted");
  const updateBody = `
    <div class="update-box">
      <div class="status-line">
        <span>Versión instalada</span>
        <strong>v${escapeHtml(currentVer)}</strong>
      </div>
      <div class="status-line">
        <span>Estado en GitHub Releases</span>
        <strong>${escapeHtml(upd ? upd.message : "Pulsa «Buscar actualización» para comprobar en GitHub.")}</strong>
      </div>
      ${upd?.sha256 ? `<div class="status-line"><span>Verificación SHA-256</span><code class="mono-sm">${escapeHtml(upd.sha256.slice(0, 16))}…</code></div>` : ""}
      <label class="toggle-row">
        <input type="checkbox" ${autoUpd ? "checked" : ""} ${data.autoUpdatePending ? "disabled" : ""} data-change="${bind(async el => {
          if (data.autoUpdatePending) return;
          data.autoUpdatePending = true;
          el.disabled = true;
          try {
            await api("settings/auto-update", { enabled: el.checked });
            await prefs();
            notice(el.checked ? "Comprobación automática de actualizaciones activada." : "Comprobación automática desactivada.");
          } finally {
            data.autoUpdatePending = false;
            redraw();
          }
        })}">
        <span>Comprobar nuevas versiones de MyCleaner en GitHub al abrir la aplicación</span>
      </label>
      <div class="buttons section-gap">
        ${button(data.checkingAppUpdate ? "Comprobando…" : "Buscar actualización", () => { void checkAppUpdate(false); }, upd?.update_available ? "" : "primary", { icon: "update", disabled: data.checkingAppUpdate || data.installingAppUpdate })}
        ${upd?.update_available && upd.can_install_in_app ? button(data.installingAppUpdate ? "Descargando y verificando…" : `Descargar e instalar v${upd.latest_version}`, () => { void installAppUpdate(); }, "primary", { icon: "shield", disabled: data.installingAppUpdate }) : ""}
        ${button("Ver versiones en GitHub", () => { void openAppReleasePage(upd?.release_url); }, "")}
      </div>
    </div>`;
  const scheduleBody=`<div class="fields"><label class="field grow"><span>Nombre de la tarea</span><input type="text" id="sch-name" placeholder="Limpieza semanal" value="${escapeHtml(form.name)}" data-input="${bind(e=>form.name=e.value)}"></label>
    ${select("Frecuencia","frequency",frequencies,true)}${["WEEKLY","BIWEEKLY"].includes(form.frequency)?select("Día","day",weekdays):""}
    ${["DAILY","WEEKLY","BIWEEKLY"].includes(form.frequency)?`<label class="field"><span>Hora local</span><input type="time" value="${escapeHtml(form.time)}" data-input="${bind(e=>form.time=e.value)}"></label>`:""}
    ${select("Modo de limpieza","clean_mode",[["health-check","General"],["custom-clean","Personalizada (reglas predeterminadas)"]])}
    ${button("Crear tarea",create,"primary")}</div>
    <div class="section-gap">${tasks?table("schedules",tasks,[
      ["Tarea",t=>t.name,null,"col-wrap"],
      ["Frecuencia",t=>t.schedule_type||"—",null,"col-nowrap"],
      ["Próxima ejecución",t=>t.next_run||"—",null,"col-nowrap"],
      ["Estado",t=>t.status||"—",t=>badge(t.status||"—",t.status&&/ready|listo/i.test(t.status)?"":"muted"),"col-nowrap"],
      ["Acción",null,t=>`<div class="actions">${button("Eliminar",()=>remove(t.name),"small danger")}</div>`,"col-actions"],
    ],[0,1],"Todavía no hay tareas de MyCleaner."):empty("La lista de tareas no está disponible.")}</div>`;
  return panel("Actualizaciones de MyCleaner", updateBody, updateBadge)+
    panel("Limpieza programada",scheduleBody)+
    `<div class="two-cols">${panel("Exclusiones de limpieza",`<label class="field"><span>Rutas o patrones, uno por línea</span><textarea id="set-excl" rows="4" placeholder="C:\\Carpeta\\Importante" data-input="${bind(e=>data.exclusionDraft=e.value)}">${escapeHtml(exclusions)}</textarea></label><div class="buttons section-gap">${button("Guardar exclusiones",()=>work("settings","Guardando exclusiones…",async()=>{
      await api("settings/exclusions",{exclusions:exclusionsFromDraft()});data.health=null;data.cleanAnalysis=null;data.deepReport=null;await prefs();data.exclusionDraft=undefined;remember("settings","Exclusiones guardadas.");
    }),"primary")}</div>`)}
    ${panel("Carpetas de desarrollo (opcional)",`<label class="field"><span>Rutas para buscar artefactos regenerables (target/, __pycache__, cachés web), una por línea</span><textarea id="set-ws" rows="4" placeholder="C:\\Dev" data-input="${bind(e=>data.workspaceDraft=e.value)}">${escapeHtml(workspaces)}</textarea></label><div class="buttons section-gap">${button("Guardar carpetas",()=>work("settings","Guardando carpetas…",async()=>{
      await api("settings/workspaces",{workspace_roots:workspacesFromDraft()});data.deepReport=null;await prefs();data.workspaceDraft=undefined;remember("settings","Carpetas de desarrollo guardadas.");
    }),"primary")}</div>`)}</div>
    ${panel("Actualizaciones ignoradas (WinGet)",st.ignored_updates?.length?st.ignored_updates.map(id=>`<div class="status-line"><span class="break">${escapeHtml(id)}</span>${button("Incluir de nuevo",()=>work("settings","Actualizando preferencias…",async()=>{await api("updater/unignore",{id});data.updates=null;data.updateIds.clear();await prefs();remember("settings","El paquete volverá a aparecer en la búsqueda de actualizaciones.");}),"small")}</div>`).join(""):empty("Todas las actualizaciones detectadas pueden aparecer en la lista."))}
    ${panel("Historial de limpieza",`${historySparkline(history,{detailed:true,maxPoints:16})}${table("history",history,[
      ["Fecha",h=>h.timestamp,h=>escapeHtml(formatterDate(h.timestamp)),"col-nowrap"],
      ["Modo",h=>translate(h.mode),h=>badge(translate(h.mode),"muted"),"col-nowrap"],
      ["Espacio liberado",h=>h.bytes_freed,h=>bytes(h.bytes_freed),"col-nowrap col-num"],
      ["Archivos",h=>h.files_deleted,h=>number.format(h.files_deleted),"col-nowrap col-num"],
      ["Duración",h=>h.duration_ms,h=>`${number.format(h.duration_ms/1000)} s`,"col-nowrap col-num"],
    ],[0,-1],"Las próximas limpiezas aparecerán aquí.")}`,badge(`${bytes(st.stats.total_bytes_freed)} liberados`))}`;
}
function exclusionsFromDraft(){return (data.exclusionDraft??(data.prefs?.exclusions||[]).join("\n")).split(/\r?\n/);}
function workspacesFromDraft(){return (data.workspaceDraft??(data.prefs?.workspace_roots||[]).join("\n")).split(/\r?\n/);}
const views={"health-check":overview,"deep-clean":deepCleanView,"custom-clean":cleanView,performance,startup,updater:updates,uninstaller,disk,registry,settings};

function loadingView(label) {
  return `<div class="panel loading-card" role="status" aria-live="polite">
    <div class="loading"><span aria-hidden="true" class="spinner"></span><span>${escapeHtml(label)}</span></div>
    <div class="skel-rows" aria-hidden="true">
      <div class="skel-bar w85"></div>
      <div class="skel-bar w65"></div>
      <div class="skel-bar w45"></div>
    </div>
  </div>`;
}

function redraw(){
  const root=$("view-container"),page=data.page,previous=document.activeElement;
  const focus=root.contains(previous)?{id:previous.id,label:previous.getAttribute("aria-label"),start:previous.selectionStart,end:previous.selectionEnd}:null;
  handlers=[];
  const busy=data.busy[page],err=data.errors[page];
  const retry=page==="health-check"?scanHealth:page==="registry"?scanRegistry:()=>loadPage(page);
  const error=err?`<div class="notice warn" role="alert"><div class="notice-content"><strong>No se completó la operación.</strong> ${escapeHtml(err)} ${button("Volver a la vista",()=>{delete data.errors[page];redraw();void retry();},"small")}</div></div>`:"";
  const result=data.results[page]?report(escapeHtml(data.results[page]),false,()=>{delete data.results[page];redraw();}):"";
  const animate = lastRenderedPage !== page;
  lastRenderedPage = page;
  root.innerHTML=`<div class="view${animate ? " entering" : ""}">${busy?loadingView(busy):`${error}${result}${views[page]()}`}</div>`;
  if(focus&&!busy){
    const next=focus.id?$(focus.id):focus.label?root.querySelector(`[aria-label="${CSS.escape(focus.label)}"]`):null;
    if(next&&next!==document.activeElement){next.focus({preventScroll:true});if(focus.start!==null&&focus.start!==undefined&&typeof next.setSelectionRange==="function")next.setSelectionRange(focus.start,focus.end);}
  }
}

function buildCommands() {
  const isDark = document.documentElement.dataset.theme === "dark";
  const isCompact = $("app-shell").classList.contains("compact");
  const viewSearch = document.querySelector('#view-container input[type="search"]');
  const pageKeywords = {
    "health-check": "resumen inicio salud sistema analisis general estado equipo",
    "deep-clean": "limpieza profunda deep clean caches temporales compilaciones target build disco",
    "custom-clean": "limpieza personalizada reglas navegadores chrome edge firefox cache",
    performance: "rendimiento memoria ram cpu procesos pausar dormir",
    startup: "inicio windows arranque autostart programas sesion",
    updater: "actualizaciones winget paquetes programas update upgrade",
    uninstaller: "desinstalacion desinstalar programas aplicaciones apps",
    disk: "almacenamiento disco carpetas archivos grandes duplicados copias",
    registry: "registro windows claves referencias reparar respaldo reg",
    settings: "ajustes historial configuracion tareas programadas exclusiones sparkline",
  };

  const quick = [
    {
      id: "act-deep-scan",
      group: "Acciones rápidas",
      title: "Lanzar escaneo profundo",
      subtitle: "Analiza cachés del sistema, desarrollo, compilaciones y versiones antiguas",
      icon: "deep",
      meta: "Escaneo",
      keywords: "escanear analizar limpieza profunda deep clean caches",
      run: () => { navigate("deep-clean"); void runDeepScan(); },
    },
    {
      id: "act-health-scan",
      group: "Acciones rápidas",
      title: "Analizar equipo (Resumen)",
      subtitle: "Revisa archivos temporales, inicio automático y registro",
      icon: "scan",
      meta: "Análisis",
      keywords: "analizar resumen health check salud equipo",
      run: () => { navigate("health-check"); void scanHealth(); },
    },
    {
      id: "act-registry-scan",
      group: "Acciones rápidas",
      title: "Analizar registro de Windows",
      subtitle: "Comprueba referencias rotas antes de respaldar y reparar",
      icon: "registry",
      meta: "Registro",
      keywords: "escanear registro claves referencias",
      run: () => { navigate("registry"); void scanRegistry(); },
    },
    {
      id: "act-refresh-sys",
      group: "Acciones rápidas",
      title: "Actualizar estado del equipo",
      subtitle: "Consulta nuevamente el uso de memoria RAM y telemetría local",
      icon: "refresh",
      meta: "Equipo",
      keywords: "refrescar ram memoria sistema telemetria",
      run: () => { void refreshSystemInfo(false).then(ok => { if (ok) notice("Estado del equipo actualizado."); }); },
    },
    {
      id: "act-check-app-update",
      group: "Acciones rápidas",
      title: "Buscar actualización de MyCleaner",
      subtitle: "Comprueba en GitHub Releases si existe una versión más reciente",
      icon: "update",
      meta: "GitHub",
      keywords: "actualizar version github release update mycleaner",
      run: () => { navigate("settings"); void checkAppUpdate(false); },
    },
  ];

  if (viewSearch) {
    quick.unshift({
      id: "act-focus-search",
      group: "Acciones rápidas",
      title: `Filtrar en ${pages[data.page][0]}`,
      subtitle: "Enfoca el cuadro de búsqueda de la vista actual",
      icon: "search",
      meta: "Vista actual",
      keywords: "buscar filtrar vista actual tabla",
      run: () => {
        const input = document.querySelector('#view-container input[type="search"]');
        if (input) { input.focus(); input.select(); }
      },
    });
  }

  const navItems = Object.entries(pages).map(([id, [title, section, sym, subtitle]]) => ({
    id: `nav-${id}`,
    group: "Secciones",
    title,
    subtitle,
    icon: sym,
    meta: id === data.page ? "Actual" : section,
    keywords: `${title} ${section} ${subtitle} ${pageKeywords[id] || ""}`,
    run: () => navigate(id),
  }));

  const uiItems = [
    {
      id: "ui-theme",
      group: "Apariencia e interfaz",
      title: isDark ? "Cambiar a modo claro" : "Cambiar a modo oscuro",
      subtitle: "Alterna entre el lienzo crema claro y el modo oscuro editorial",
      icon: isDark ? "sun" : "moon",
      meta: "Tema",
      keywords: "tema theme modo oscuro claro dark light apariencia",
      run: () => { void toggleTheme(); },
    },
    {
      id: "ui-sidebar",
      group: "Apariencia e interfaz",
      title: isCompact ? "Expandir menú lateral" : "Contraer menú lateral",
      subtitle: "Muestra u oculta las etiquetas de navegación en la barra lateral",
      icon: isCompact ? "expand" : "collapse",
      meta: "Interfaz",
      keywords: "sidebar menu barra lateral compactar expandir colapsar",
      run: () => toggleSidebarCompact(),
    },
  ];

  return [...quick, ...navItems, ...uiItems];
}

function renderCommandPalette() {
  const listEl = $("cmd-list");
  if (!listEl) return;
  const q = normalizeSearch(cmdState.query).trim();
  const tokens = q ? q.split(/\s+/).filter(Boolean) : [];
  const all = buildCommands();
  const filtered = tokens.length
    ? all.filter(item => {
        const hay = normalizeSearch(`${item.title} ${item.subtitle} ${item.group} ${item.meta} ${item.keywords}`);
        return tokens.every(t => hay.includes(t));
      })
    : all;

  cmdState.items = filtered;
  if (cmdState.index >= filtered.length) cmdState.index = 0;
  if (cmdState.index < 0) cmdState.index = Math.max(0, filtered.length - 1);

  if (!filtered.length) {
    listEl.innerHTML = `<div class="cmd-empty">No hay comandos que coincidan con «${escapeHtml(cmdState.query)}».</div>`;
    $("cmd-input")?.removeAttribute("aria-activedescendant");
    return;
  }

  let lastGroup = "";
  const html = filtered.map((item, idx) => {
    const groupHeader = item.group !== lastGroup
      ? `<div class="cmd-group">${escapeHtml(item.group)}</div>`
      : "";
    lastGroup = item.group;
    return `${groupHeader}<button type="button" class="cmd-item" role="option" id="cmd-opt-${idx}" data-cmd-idx="${idx}" aria-selected="${idx === cmdState.index}">
      <span class="cmd-item-icon">${icon(item.icon)}</span>
      <span class="cmd-item-text"><strong>${escapeHtml(item.title)}</strong><small>${escapeHtml(item.subtitle)}</small></span>
      <span class="cmd-item-meta">${escapeHtml(item.meta)}</span>
    </button>`;
  }).join("");

  listEl.innerHTML = html;
  syncCommandSelection(false);
}

function syncCommandSelection(scroll = true) {
  const listEl = $("cmd-list");
  if (!listEl) return;
  const buttons = listEl.querySelectorAll(".cmd-item");
  let activeId = "";
  buttons.forEach((btn, idx) => {
    const active = idx === cmdState.index;
    btn.setAttribute("aria-selected", String(active));
    if (active) {
      activeId = btn.id;
      if (scroll) btn.scrollIntoView({ block: "nearest" });
    }
  });
  const input = $("cmd-input");
  if (input) {
    if (activeId) input.setAttribute("aria-activedescendant", activeId);
    else input.removeAttribute("aria-activedescendant");
  }
}

function openCommandPalette() {
  const dlg = $("cmd-palette");
  if (!dlg || dlg.open || $("dialog").open) return;
  data.profileOpen = false;
  renderDevice();
  cmdState.query = "";
  cmdState.index = 0;
  const input = $("cmd-input");
  input.value = "";
  renderCommandPalette();
  dlg.showModal();
  input.focus();
}

function closeCommandPalette() {
  const dlg = $("cmd-palette");
  if (dlg && dlg.open) dlg.close();
}

function executeCommandAt(idx) {
  const item = cmdState.items[idx];
  if (!item) return;
  closeCommandPalette();
  item.run();
}

function setupEvents(){
  const root=$("view-container");
  for(const [event,attr] of [["click","action"],["change","change"],["input","input"]]){
    root.addEventListener(event,e=>{
      const item=e.target.closest(`[data-${attr}]`);if(!item||!root.contains(item))return;
      const fn=handlers[Number(item.dataset[attr])];
      if(fn) Promise.resolve().then(()=>fn(item)).catch(error=>notice(error.message,true));
    });
  }
  root.addEventListener("toggle",e=>{if(e.target.matches("details[data-cat]")&&root.contains(e.target))toggle(data.closedGroups,e.target.dataset.cat,!e.target.open);},true);

  // Interactive hover/focus readout for editorial history sparkline
  const activateSparkHit = hit => {
    const block = hit.closest(".spark-block");
    if (!block) return;
    const readout = block.querySelector("[data-spark-readout]");
    if (readout) readout.textContent = hit.dataset.sparkLabel || readout.dataset.default || "";
    block.querySelectorAll(".spark-dot.active").forEach(d => d.classList.remove("active"));
    const dot = block.querySelector(`[data-spark-dot="${hit.dataset.sparkIdx}"]`);
    if (dot) dot.classList.add("active");
  };
  const resetSparkBlock = block => {
    if (!block) return;
    const readout = block.querySelector("[data-spark-readout]");
    if (readout) readout.textContent = readout.dataset.default || "";
    block.querySelectorAll(".spark-dot.active").forEach(d => d.classList.remove("active"));
  };
  root.addEventListener("mouseover", e => {
    const hit = e.target.closest(".spark-hit");
    if (hit) activateSparkHit(hit);
  });
  root.addEventListener("mouseout", e => {
    const hit = e.target.closest(".spark-hit");
    if (hit && !hit.contains(e.relatedTarget)) resetSparkBlock(hit.closest(".spark-block"));
  });
  root.addEventListener("focusin", e => {
    const hit = e.target.closest(".spark-hit");
    if (hit) activateSparkHit(hit);
  });
  root.addEventListener("focusout", e => {
    const hit = e.target.closest(".spark-hit");
    if (hit) resetSparkBlock(hit.closest(".spark-block"));
  });

  $("navigation").addEventListener("click",e=>{const btn=e.target.closest("[data-view]");if(btn&&btn.dataset.view!==data.page)navigate(btn.dataset.view);});
  $("sidebar-collapse").addEventListener("click",toggleSidebarCompact);
  $("theme-toggle").addEventListener("click",()=>{void toggleTheme();});

  // Frameless native window controls & drag regions
  $("win-min")?.addEventListener("click", () => { try { window.ipc?.postMessage?.("window:minimize"); } catch {} });
  $("win-max")?.addEventListener("click", () => { try { window.ipc?.postMessage?.("window:toggle-maximize"); } catch {} });
  $("win-close")?.addEventListener("click", () => { try { window.ipc?.postMessage?.("window:close"); } catch {} });
  document.addEventListener("mousedown", e => {
    if (e.button !== 0 || !hasNativeChrome()) return;
    const region = e.target.closest("[data-drag-region]");
    if (!region) return;
    if (e.target.closest("button, a, input, select, textarea, [data-no-drag]")) return;
    e.preventDefault();
    try {
      window.ipc.postMessage(e.detail === 2 ? "window:toggle-maximize" : "window:drag");
    } catch {}
  });

  // Editorial dialog close button & backdrop dismiss
  $("dialog-x")?.addEventListener("click", () => { const dlg = $("dialog"); if (dlg?.open) dlg.close("cancel"); });
  $("dialog")?.addEventListener("click", e => { const dlg = $("dialog"); if (e.target === dlg && dlg.open) dlg.close("cancel"); });

  // App update pill in titlebar
  $("app-update-pill")?.addEventListener("click", () => { navigate("settings"); });

  // Command Palette trigger & dialog interactions
  $("cmd-trigger")?.addEventListener("click", openCommandPalette);
  const cmdDlg = $("cmd-palette");
  const cmdInput = $("cmd-input");
  const cmdList = $("cmd-list");
  cmdInput?.addEventListener("input", () => {
    cmdState.query = cmdInput.value;
    cmdState.index = 0;
    renderCommandPalette();
  });
  cmdInput?.addEventListener("keydown", e => {
    const len = cmdState.items.length;
    if (e.key === "ArrowDown" || (e.ctrlKey && e.key.toLowerCase() === "n")) {
      e.preventDefault();
      if (len) { cmdState.index = (cmdState.index + 1) % len; syncCommandSelection(true); }
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.key.toLowerCase() === "p")) {
      e.preventDefault();
      if (len) { cmdState.index = (cmdState.index - 1 + len) % len; syncCommandSelection(true); }
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (len) executeCommandAt(cmdState.index);
    }
  });
  cmdList?.addEventListener("click", e => {
    const btn = e.target.closest("[data-cmd-idx]");
    if (btn) executeCommandAt(Number(btn.dataset.cmdIdx));
  });
  cmdList?.addEventListener("mousemove", e => {
    const btn = e.target.closest("[data-cmd-idx]");
    if (!btn) return;
    const idx = Number(btn.dataset.cmdIdx);
    if (idx !== cmdState.index) {
      cmdState.index = idx;
      syncCommandSelection(false);
    }
  });
  cmdDlg?.addEventListener("click", e => {
    if (e.target === cmdDlg) closeCommandPalette();
  });

  // Dynamic left profile interactions
  $("sys-mini").addEventListener("click", () => {
    data.profileOpen = !data.profileOpen;
    renderDevice();
    if (data.profileOpen) void refreshSystemInfo(true);
  });
  $("profile-popover").addEventListener("click", e => {
    const act = e.target.closest("[data-pop]")?.dataset.pop;
    if (!act) return;
    if (act === "refresh") void refreshSystemInfo(false);
    else if (act === "overview") navigate("health-check");
    else if (act === "settings") navigate("settings");
  });
  document.addEventListener("click", e => {
    if (data.profileOpen && !$("profile-wrap").contains(e.target)) {
      data.profileOpen = false;
      renderDevice();
    }
  });
  document.addEventListener("keydown", e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if ($("cmd-palette")?.open) closeCommandPalette();
      else openCommandPalette();
    } else if (e.key === "Escape" && data.profileOpen) {
      data.profileOpen = false;
      renderDevice();
      $("sys-mini").focus();
    } else if (e.key === "Escape" && data.confirmMode && !$("dialog")?.open && !$("cmd-palette")?.open) {
      data.confirmMode = null;
      redraw();
    }
  });
}

function formatTodayEs(date) {
  const raw = date.toLocaleDateString(userLocale, {weekday:"long", day:"numeric", month:"long"});
  return raw ? raw.charAt(0).toUpperCase() + raw.slice(1) : "";
}

async function initialize(){
  if (!hasNativeChrome()) {
    document.documentElement.classList.add("no-native-chrome");
  } else {
    try { window.ipc.postMessage("window:sync"); } catch {}
  }
  try {
    if (localStorage.getItem("mycleaner.sidebarCompact") === "1") {
      $("app-shell").classList.add("compact");
    }
  } catch {}
  renderNav();setupEvents();setTheme("light");renderDevice();
  const date=new Date();
  $("today").dateTime=date.toLocaleDateString("sv-SE");
  $("today").textContent=formatTodayEs(date);
  navigate("deep-clean",false);
  const outcomes=await Promise.allSettled([api("system-info").then(s=>{data.system=s;renderDevice();}),prefs()]);
  if(outcomes.some(x=>x.status==="rejected"))notice("No se pudo consultar toda la información del equipo.",true);
  redraw();

  if (data.prefs?.auto_check_updates !== false) {
    setTimeout(() => { void checkAppUpdate(true); }, 1500);
  }

  // Gentle background telemetry refresh for the dynamic profile widget
  sysPollTimer = setInterval(() => {
    if (document.visibilityState === "visible" && !Object.keys(data.busy).length) {
      void refreshSystemInfo(true);
    }
  }, 20000);
}
initialize().catch(e=>notice(e.message,true));
