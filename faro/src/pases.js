// Reparte pases temporales para el faro de Cloudflare. La llave vive aquí, en los secretos LLAVE_ID y LLAVE, y nunca sale.
// Cloudflare regala 1000 GB por ciclo de cobro y no se detiene solo: aquí se deja de repartir antes. Un pase ya dado sigue
// gastando hasta que vence; por eso duran poco, y Burbuja los cambia sin soltar la partida.
const DURA = 20 * 60; // segundos que sirve un pase
const TOPE = 800e9; // bytes en 31 días, caiga cuando caiga el corte de la cuenta
const DIA = 80e9; // en un solo día, para que uno malo no se lleve el mes
const CASA = 8e9; // y en un día desde una sola casa, para que nadie se acabe lo de todos
const CADA = 60_000; // cada cuánto se pregunta el gasto, salga bien o mal
const SIRVE = 3 * CADA; // hasta cuándo vale el último que se supo, si no se puede preguntar

let gasto = { visto: 0 };
let toca = 0; // desde cuándo se puede volver a preguntar
let falla = ''; // por qué no se supo la última vez

const di = (estado, texto) =>
  new Response(texto + '\n', { status: estado, headers: { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store' } });
const cabe = async (limite, key) => (await limite.limit({ key })).success;
const fecha = (hace) => new Date(Date.now() - hace * 864e5).toISOString().slice(0, 10);

/** Le pregunta a Cloudflare cuánto ha salido del faro, con los secretos CUENTA y LECTOR (permiso «Account Analytics: Read»). */
async function pregunta(env, visto) {
  if (!env.CUENTA || !env.LECTOR) throw new Error('falta con qué medirlo');
  const consulta = async (partes) => {
    if (!(await cabe(env.GASTO, 'gasto'))) throw new Error('ya se preguntó mucho');
    const query = `{viewer{accounts(filter:{accountTag:"${env.CUENTA.trim()}"}){${partes}}}}`;
    const r = await fetch('https://api.cloudflare.com/client/v4/graphql', {
      method: 'POST',
      headers: { authorization: `Bearer ${env.LECTOR.trim()}`, 'content-type': 'application/json' },
      body: JSON.stringify({ query }),
    });
    const j = r.ok ? await r.json() : null;
    if (!j || j.errors?.length) throw new Error(j?.errors[0].message ?? r.status);
    return j.data.viewer.accounts[0];
  };
  const desde = (dias, cuantas = 'limit:1', por = '') =>
    `callsTurnUsageAdaptiveGroups(${cuantas},filter:{date_geq:"${fecha(dias)}",date_leq:"${fecha(0)}"}){${por}sum{egressBytes}}`;
  const totales = `mes:${desde(30)} dia:${desde(0)}`;
  // De mayor a menor: las casas que se pasan nunca son tantas.
  const porCasa = `casas:${desde(0, 'limit:100,orderBy:[sum_egressBytes_DESC]', 'dimensions{customIdentifier} ')}`;
  // Si lo de cada casa no se puede saber, se sigue con los totales: son los que cuidan el dinero.
  const { mes, dia, casas } = await consulta(`${totales} ${porCasa}`).catch(() => consulta(totales));
  const suma = ([g]) => g?.sum.egressBytes ?? 0;
  const pasadas = casas?.filter((c) => c.sum.egressBytes >= CASA).map((c) => c.dimensions.customIdentifier);
  return { visto, mes: suma(mes), dia: suma(dia), pasadas };
}

/** El último gasto que se supo. Si no hay uno reciente, falla y no se reparte: vale más un faro lejano que una factura. */
async function gastado(env, ctx) {
  const ahora = Date.now();
  let basta = ahora - SIRVE; // de qué hora para acá sirve
  if (ahora >= toca) {
    // De las que llegan juntas pregunta una sola, y termina aunque le cuelguen: lo que averigüe les sirve a todas.
    toca = ahora + CADA;
    basta = ahora;
    falla = '';
    ctx.waitUntil(pregunta(env, ahora).then((g) => (gasto = g), (e) => (falla = e.message)));
  }
  // Cada una espera con su propio reloj, hasta 5 segundos: en Workers no se comparte una promesa entre peticiones.
  for (let i = 0; i < 50 && gasto.visto < basta && !falla; i++) await new Promise((r) => setTimeout(r, 100));
  if (gasto.visto < ahora - SIRVE) throw new Error(`no se sabe el gasto: ${falla || 'tarda mucho'}`);
  return gasto;
}

/** Lo que se lee en la portada, para saber cómo va sin entrar a Cloudflare. */
async function cuanto(env, ctx) {
  const gb = (b) => (b < 1e9 ? `${(b / 1e6).toFixed(1)} MB` : `${(b / 1e9).toFixed(1)} GB`);
  try {
    const { mes, dia, pasadas } = await gastado(env, ctx);
    const cada = pasadas ? `hasta ${CASA / 1e9} GB al día` : 'no se sabe cuánto lleva';
    return `Últimos 31 días: ${gb(mes)} de ${TOPE / 1e9} GB\nHoy: ${gb(dia)} de ${DIA / 1e9} GB\nCada casa: ${cada}`;
  } catch {
    return 'No se sabe cuánto va: no se reparten pases.';
  }
}

/** Una casa, para contarla. En IPv6 cada una tiene millones de direcciones: se cuenta por los primeros 48 bits, lo más que se le da a una. */
function casa(ip) {
  if (!ip.includes(':')) return ip;
  const [a, b] = ip.split('::').map((x) => (x ? x.split(':') : []));
  return [...a, ...(b ? Array(8 - a.length - b.length).fill('0') : []), ...(b ?? [])].slice(0, 3).join(':');
}

/** Con qué nombre apunta Cloudflare lo que una casa gasta hoy. No lleva la IP y mañana es otro: no sirve para seguir a nadie. */
async function huella(llave, quien) {
  const bytes = (s) => new TextEncoder().encode(s);
  const hmac = await crypto.subtle.importKey('raw', bytes(llave.trim()), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const firma = new Uint8Array(await crypto.subtle.sign('HMAC', hmac, bytes(`${fecha(0)} ${quien}`)));
  return [...firma.slice(0, 16)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

export default {
  async fetch(pide, env, ctx) {
    const { pathname } = new URL(pide.url);
    if (pathname !== '/' && pathname !== '/pase') return di(404, 'aquí no hay nada');
    if (pathname === '/pase' && pide.method !== 'POST') return di(405, 'se pide con POST');
    // Primero la casa: lo que una repite no les quita su turno a las demás.
    const quien = casa(pide.headers.get('cf-connecting-ip') ?? '');
    if (!(await cabe(env.POR_CASA, pathname + quien)) || !(await cabe(env.ENTRE_TODOS, pathname))) return di(429, 'espera un minuto');
    if (pathname === '/') return di(200, `Faro de Burbuja LAN\n${await cuanto(env, ctx)}`);
    if (!env.LLAVE_ID || !env.LLAVE) return di(503, 'falta la llave');
    try {
      const { mes, dia, pasadas } = await gastado(env, ctx);
      if (mes >= TOPE || dia >= DIA) return di(503, mes >= TOPE ? 'se acabó por este mes' : 'se acabó por hoy');
      const customIdentifier = await huella(env.LLAVE, quien);
      if (pasadas?.includes(customIdentifier)) return di(429, `tu casa ya usó sus ${CASA / 1e9} GB de hoy`);
      const r = await fetch(`https://rtc.live.cloudflare.com/v1/turn/keys/${env.LLAVE_ID.trim()}/credentials/generate-ice-servers`, {
        method: 'POST',
        headers: { authorization: `Bearer ${env.LLAVE.trim()}`, 'content-type': 'application/json' },
        body: JSON.stringify({ ttl: DURA, customIdentifier }),
      });
      if (!r.ok) return di(502, `sin pases (${r.status})`);
      const pase = (await r.json()).iceServers.find((s) => s.username && s.credential);
      return di(200, ['turn.cloudflare.com:3478', pase.username, pase.credential, DURA].join('\n'));
    } catch (e) {
      return di(502, `sin pases, ${e.message}`.replace(/[0-9a-f]{32}/g, '…').slice(0, 200));
    }
  },
};
