// Abre un Edge sin ventana, lo maneja por su protocolo de depuración y lo cierra siempre.
// Un solo navegador a la vez (candado con caducidad) y con prioridad baja: la computadora también la usa una persona.
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, renameSync, rmSync, writeFileSync, readFileSync, existsSync, statSync, mkdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, extname, normalize, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

const AQUI = dirname(fileURLToPath(import.meta.url));
export const RAIZ = join(AQUI, '..');
const CANDADO = join(tmpdir(), 'burbuja-navegador.lock');
const CADUCA_MS = 180000;
const RUTAS = [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
];

export const espera = ms => new Promise(r => setTimeout(r, ms));

async function tomarTurno() {
  for (;;) {
    try {
      writeFileSync(CANDADO, String(process.pid), { flag: 'wx' });
      return;
    } catch {
      try {
        if (Date.now() - statSync(CANDADO).mtimeMs > CADUCA_MS) rmSync(CANDADO, { force: true });
      } catch { /* otro lo soltó */ }
      await espera(400);
    }
  }
}
const soltarTurno = () => { try { if (readFileSync(CANDADO, 'utf8') === String(process.pid)) rmSync(CANDADO, { force: true }); } catch { /* ya no está */ } };

/** En Windows, el programa que abre al navegador en un escritorio aparte (escritorio.cs), compilado una vez con el compilador que ya trae el sistema.
 *  Si no se puede, el navegador se abre como siempre. */
function escritorio() {
  if (process.platform !== 'win32') return null;
  try {
    const fuente = join(AQUI, 'escritorio.cs'), exe = join(tmpdir(), `burbuja-escritorio-${createHash('sha256').update(readFileSync(fuente)).digest('hex').slice(0, 12)}.exe`);
    if (!existsSync(exe)) {
      const nuevo = exe.replace('.exe', `-${process.pid}.exe`);
      execFileSync(join(process.env.SystemRoot, 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'), ['/nologo', '/optimize', '/target:winexe', `/out:${nuevo}`, fuente], { stdio: 'ignore', windowsHide: true });
      renameSync(nuevo, exe);
    }
    return exe;
  } catch { return null; }
}

const TIPOS = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json', '.ico': 'image/x-icon' };

/** Sirve una carpeta en 127.0.0.1 y devuelve { url, cerrar }. */
export function servir(carpeta) {
  return new Promise(listo => {
    const s = createServer((q, r) => {
      const ruta = normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)).replace(/^([/\\])+/, '');
      const archivo = join(carpeta, ruta || 'index.html');
      if (!archivo.startsWith(normalize(carpeta)) || !existsSync(archivo) || statSync(archivo).isDirectory()) { r.writeHead(404); r.end('no está'); return; }
      r.writeHead(200, { 'content-type': TIPOS[extname(archivo)] || 'application/octet-stream', 'cache-control': 'no-store' });
      r.end(readFileSync(archivo));
    });
    s.listen(0, '127.0.0.1', () => listo({ url: `http://127.0.0.1:${s.address().port}/`, cerrar: () => s.close() }));
  });
}

/** Abre el navegador. Devuelve { pagina(ancho, alto, escala), cerrar }. */
export async function abrirNavegador({ gpu = true } = {}) {
  const exe = RUTAS.find(existsSync);
  if (!exe) throw new Error('No encontré Edge ni Chrome');
  await tomarTurno();
  const perfil = mkdtempSync(join(tmpdir(), 'burbuja-nav-'));
  const args = [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${perfil}`, '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-sync', '--disable-background-networking', '--mute-audio', '--hide-scrollbars',
    '--disable-features=Translate,msEdgeSidebarV2,msSmartScreenProtection', '--force-color-profile=srgb',
    gpu ? '--use-angle=d3d11' : '--use-angle=swiftshader', '--enable-unsafe-swiftshader', 'about:blank',
  ];
  const aparte = escritorio();
  const p = spawn(aparte ?? exe, aparte ? [exe, ...args] : args, { stdio: ['ignore', 'ignore', 'pipe'], windowsHide: true });
  try { os.setPriority(p.pid, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch { /* sin permiso: sigue */ }
  const cerrar = async () => {
    try { p.kill(); } catch { /* ya cerró */ }
    if (p.exitCode === null && p.signalCode === null) await Promise.race([new Promise(r => p.once('exit', r)), espera(3000)]);
    for (let i = 0; i < 10; i++) { try { rmSync(perfil, { recursive: true, force: true }); break; } catch { await espera(300); } }
    soltarTurno();
  };
  try {
    const ws = await new Promise((ok, mal) => {
      let txt = '';
      const fin = setTimeout(() => mal(new Error('El navegador no respondió')), 45000);
      p.stderr.on('data', d => { txt += d; const m = txt.match(/ws:\/\/[^\s]+/); if (m) { clearTimeout(fin); ok(m[0]); } });
      p.once('exit', () => mal(new Error('El navegador se cerró: ' + txt.slice(-400))));
    });
    const cdp = await conectar(ws);
    const despedir = () => Promise.race([cdp.enviar('Browser.close').then(() => new Promise(r => p.once('exit', r))), espera(2000)]).catch(() => { /* ya se fue */ });
    return { cerrar: async () => { if (p.exitCode === null) await despedir(); cdp.cerrar(); await cerrar(); }, pagina: (an, al, esc = 1, extra = {}) => nuevaPagina(cdp, an, al, esc, extra) };
  } catch (e) { await cerrar(); throw e; }
}

function conectar(url) {
  return new Promise((ok, mal) => {
    const ws = new WebSocket(url);
    let id = 0; const pend = new Map(); const oyentes = [];
    ws.onmessage = m => {
      const d = JSON.parse(m.data);
      if (d.id && pend.has(d.id)) { const [a, b] = pend.get(d.id); pend.delete(d.id); d.error ? b(new Error(d.error.message)) : a(d.result); }
      else oyentes.forEach(f => f(d));
    };
    ws.onerror = () => mal(new Error('No se pudo hablar con el navegador'));
    ws.onopen = () => ok({
      enviar: (method, params = {}, sessionId) => new Promise((a, b) => { const n = ++id; pend.set(n, [a, b]); ws.send(JSON.stringify({ id: n, method, params, sessionId })); }),
      al: f => oyentes.push(f), cerrar: () => ws.close(),
    });
  });
}

async function nuevaPagina(cdp, ancho, alto, escala, { oscuro = false, menosMovimiento = false } = {}) {
  const { targetId } = await cdp.enviar('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await cdp.enviar('Target.attachToTarget', { targetId, flatten: true });
  const e = (m, p) => cdp.enviar(m, p, sessionId);
  const errores = [];
  cdp.al(d => {
    if (d.sessionId !== sessionId) return;
    if (d.method === 'Runtime.exceptionThrown') errores.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    if (d.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(d.params.type)) errores.push(d.params.type + ': ' + d.params.args.map(a => a.value ?? a.description).join(' '));
    if (d.method === 'Log.entryAdded' && d.params.entry.level === 'error') errores.push('log: ' + d.params.entry.text + ' ' + (d.params.entry.url || ''));
  });
  await e('Page.enable'); await e('Runtime.enable'); await e('Log.enable');
  await e('Emulation.setDeviceMetricsOverride', { width: ancho, height: alto, deviceScaleFactor: escala, mobile: false });
  await e('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: oscuro ? 'dark' : 'light' }, { name: 'prefers-reduced-motion', value: menosMovimiento ? 'reduce' : 'no-preference' }] });
  const pag = {
    errores,
    ir: async url => { await e('Page.navigate', { url }); for (let i = 0; i < 100; i++) { const r = await e('Runtime.evaluate', { expression: 'document.readyState' }); if (r.result.value === 'complete') return; await espera(50); } },
    js: async (expr) => { const r = await e('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; },
    foto: async (ruta, calidad) => {
      const jpg = /\.jpe?g$/.test(ruta);
      const { data } = await e('Page.captureScreenshot', jpg ? { format: 'jpeg', quality: calidad || 88 } : { format: 'png' });
      mkdirSync(dirname(ruta), { recursive: true }); writeFileSync(ruta, Buffer.from(data, 'base64')); return ruta;
    },
    raton: (tipo, x, y, boton = 'left', n = 1) => e('Input.dispatchMouseEvent', { type: tipo, x, y, button: tipo === 'mouseMoved' ? 'none' : boton, buttons: tipo === 'mouseMoved' ? 0 : 1, clickCount: n }),
    clic: async (x, y) => { await pag.raton('mouseMoved', x, y); await pag.raton('mousePressed', x, y); await pag.raton('mouseReleased', x, y); },
    arrastrar: async (x1, y1, x2, y2, pasos = 24, ms = 16) => {
      await pag.raton('mouseMoved', x1, y1); await pag.raton('mousePressed', x1, y1);
      for (let i = 1; i <= pasos; i++) { await e('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x1 + (x2 - x1) * i / pasos, y: y1 + (y2 - y1) * i / pasos, button: 'left', buttons: 1 }); await espera(ms); }
      await pag.raton('mouseReleased', x2, y2);
    },
    tecla: async (key, code = key, vk = 0) => { for (const type of ['keyDown', 'keyUp']) await e('Input.dispatchKeyEvent', { type, key, code, windowsVirtualKeyCode: vk }); },
    escribir: texto => e('Input.insertText', { text: texto }),
    tamano: (an, al, esc = escala) => e('Emulation.setDeviceMetricsOverride', { width: an, height: al, deviceScaleFactor: esc, mobile: false }),
    cdp: e,
  };
  return pag;
}
