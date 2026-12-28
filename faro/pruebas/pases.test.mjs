// node --test faro/pruebas/pases.test.mjs   · Con un Cloudflare de mentiras: cuánto va gastado y qué contesta el servicio.
import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import { test } from 'node:test';

const siempre = { limit: async () => ({ success: true }) };
const llaves = { LLAVE_ID: 'id', LLAVE: 'secreto', CUENTA: 'cuenta', LECTOR: 'lector', POR_CASA: siempre, ENTRE_TODOS: siempre, GASTO: siempre };
const van = (mes, dia = 0, casas = {}) => {
  const suma = (egressBytes) => (egressBytes ? [{ sum: { egressBytes } }] : []);
  const porCasa = Object.entries(casas).map(([customIdentifier, egressBytes]) => ({ dimensions: { customIdentifier }, sum: { egressBytes } }));
  return { data: { viewer: { accounts: [{ mes: suma(mes), dia: suma(dia), casas: porCasa }] } }, errors: null };
};
const noContesta = { data: null, errors: [{ message: 'no authorizado para 0123456789abcdef0123456789abcdef' }] };
/** Rechaza la pregunta entera si lleva lo de cada casa, como hace GraphQL con lo que no conoce. */
const sinCasas = (mes, dia) => (query) => {
  if (query.includes('casas:')) return noContesta;
  const va = van(mes, dia);
  delete va.data.viewer.accounts[0].casas;
  return va;
};

async function servicio(gasto, cambia = {}) {
  const s = { gasto, visto: [], sigue: [] };
  globalThis.fetch = async (url, o) => {
    s.visto.push({ url: String(url), ...o });
    if (String(url).includes('graphql')) {
      await new Promise((r) => setTimeout(r, 20)); // lo que tarda: mientras, llegan otras
      return Response.json(typeof s.gasto === 'function' ? s.gasto(JSON.parse(o.body).query) : s.gasto);
    }
    return Response.json({ iceServers: [{ urls: ['stun:x'] }, { urls: ['turn:x'], username: 'u', credential: 'c' }] }, { status: 201 });
  };
  // Una copia nueva cada vez: el gasto se recuerda un minuto.
  const { default: copia } = await import(`../src/pases.js?${Math.random()}`);
  s.pide = async ({ metodo = 'POST', ruta = '/pase', ip = '192.0.2.1' } = {}) => {
    const pide = new Request(`https://faro.prueba${ruta}`, { method: metodo, headers: { 'cf-connecting-ip': ip } });
    const r = await copia.fetch(pide, { ...llaves, ...cambia }, { waitUntil: (p) => s.sigue.push(p) });
    return { estado: r.status, texto: (await r.text()).trim() };
  };
  // La completa, con lo de cada casa, siempre es la primera.
  s.preguntas = () => s.visto.filter((v) => v.body.includes('casas:')).length;
  s.pases = () => s.visto.filter((v) => v.url.includes('turn/keys')).map((v) => JSON.parse(v.body));
  return s;
}
/** Un límite como el de Cloudflare: tantas por llave. */
const limite = (tope) => {
  const van = new Map();
  return { limit: async ({ key }) => ({ success: van.set(key, (van.get(key) ?? 0) + 1).get(key) <= tope }) };
};
/** El reloj del servicio se mueve a mano. */
const reloj = (t, ahora = Date.now()) => {
  t.mock.method(Date, 'now', () => ahora);
  return (segundos) => (ahora += segundos * 1000);
};

test('da un pase corto y pregunta el gasto de 31 días, el de hoy y el de cada casa', async () => {
  const { pide, visto } = await servicio(van(5e9, 1e9));
  const { estado, texto } = await pide();
  assert.equal(estado, 200);
  assert.equal(texto, 'turn.cloudflare.com:3478\nu\nc\n1200');
  const fecha = (dias) => new Date(Date.now() - dias * 864e5).toISOString().slice(0, 10);
  const { query } = JSON.parse(visto[0].body);
  assert.ok(query.includes(fecha(30)) && query.includes(fecha(0)));
  assert.match(query, /casas:\w+\(limit:100,orderBy:\[sum_egressBytes_DESC\],[^)]+\)\{dimensions\{customIdentifier\} sum\{egressBytes\}\}/);
  assert.ok(!texto.includes('secreto') && !texto.includes('lector'));
});
test('se cierra al llegar al tope del mes o al del día', async () => {
  assert.equal((await (await servicio(van(799e9, 79e9))).pide()).estado, 200);
  for (const [gasto, dice] of [[van(800e9), 'se acabó por este mes'], [van(80e9, 80e9), 'se acabó por hoy']]) {
    const { pide, pases } = await servicio(gasto);
    assert.deepEqual(await pide(), { estado: 503, texto: dice });
    assert.deepEqual(pases(), [], 'no pidió ningún pase');
  }
});
test('sin saber el gasto no reparte', async () => {
  const sinCuentas = { data: { viewer: { accounts: [] } } };
  for (const [gasto, cambia] of [[noContesta], [sinCuentas], [van(0), { LECTOR: undefined }], [van(0), { CUENTA: '' }]]) {
    const { pide } = await servicio(gasto, cambia);
    const { estado, texto } = await pide();
    assert.equal(estado, 502);
    assert.ok(!texto.includes('0123456789abcdef'));
    assert.match((await pide({ metodo: 'GET', ruta: '/' })).texto, /No se sabe/);
  }
});
test('de las que llegan juntas pregunta una sola, y entre todas las copias nunca más de lo que dé GASTO', async (t) => {
  const pasan = reloj(t);
  const s = await servicio(van(5e9));
  // Recién encendido, con el gasto de hace un minuto y con uno que ya no sirve.
  for (const [i, segundos] of [0, 60, 600].entries()) {
    pasan(segundos);
    const juntas = await Promise.all(Array.from({ length: 30 }, (_, i) => s.pide({ ip: `192.0.2.${i}` })));
    assert.ok(juntas.every((r) => r.estado === 200));
    assert.equal(s.preguntas(), i + 1);
    assert.equal(s.sigue.length, i + 1, 'la pregunta termina aunque le cuelguen a quien la hizo');
  }
  const GASTO = limite(20);
  const copias = [];
  for (let i = 0; i < 25; i++) copias.push(await servicio(van(0), { GASTO }));
  const estados = (await Promise.all(copias.map((c) => c.pide()))).map((r) => r.estado).sort();
  assert.deepEqual(estados, [...Array(20).fill(200), ...Array(5).fill(502)]);
  assert.equal(copias.at(-1).preguntas(), 20, 'la última ve lo que piden todas');
});
test('una falla al preguntar se recuerda un minuto, y mientras sirve el último gasto si es de hace menos de tres', async (t) => {
  const pasan = reloj(t);
  const s = await servicio(noContesta);
  const alos = async (segundos, estado, preguntas) => {
    pasan(segundos);
    assert.deepEqual([(await s.pide()).estado, s.preguntas()], [estado, preguntas]);
  };
  await alos(0, 502, 1);
  s.gasto = van(0);
  await alos(59, 502, 1);
  await alos(1, 200, 2); // desde aquí cuentan los tres minutos
  s.gasto = noContesta;
  await alos(60, 200, 3);
  await alos(59, 200, 3);
  await alos(60, 200, 4);
  await alos(2, 502, 4);
});
test('a la casa que pasa de 8 GB en un día se le niega solo a ella, y a Cloudflare no se le dice quién es', async (t) => {
  const pasan = reloj(t, Date.parse('2026-12-28T12:00:00Z'));
  const huella = (dia, casa) => createHmac('sha256', 'secreto').update(`2026-12-${dia} ${casa}`).digest('hex').slice(0, 32);
  const casas = { [huella(28, '192.0.2.1')]: 9e9, [huella(28, '2001:db8:1')]: 8e9, [huella(28, '192.0.2.2')]: 7.9e9 };
  const s = await servicio(van(30e9, 25e9, casas));
  assert.deepEqual(await s.pide({ ip: '192.0.2.1' }), { estado: 429, texto: 'tu casa ya usó sus 8 GB de hoy' });
  assert.equal((await s.pide({ ip: '2001:db8:1:200::1' })).estado, 429);
  assert.deepEqual(s.pases(), [], 'no pidió ningún pase');
  assert.equal((await s.pide({ ip: '192.0.2.2' })).estado, 200);
  assert.equal((await s.pide({ ip: '192.0.2.3' })).estado, 200);
  pasan(24 * 60 * 60);
  assert.equal((await s.pide({ ip: '192.0.2.1' })).estado, 200, 'mañana empieza de cero');
  const usadas = [huella(28, '192.0.2.2'), huella(28, '192.0.2.3'), huella(29, '192.0.2.1')];
  assert.deepEqual(s.pases(), usadas.map((customIdentifier) => ({ ttl: 1200, customIdentifier })));
});
test('si no se puede saber lo de cada casa, se sigue con los topes del mes y del día, y la portada lo dice', async () => {
  const { pide } = await servicio(sinCasas(5e9, 1e9));
  assert.equal((await pide()).estado, 200);
  const dice = 'Faro de Burbuja LAN\nÚltimos 31 días: 5.0 GB de 800 GB\nHoy: 1.0 GB de 80 GB\nCada casa: no se sabe cuánto lleva';
  assert.equal((await pide({ metodo: 'GET', ruta: '/' })).texto, dice);
  for (const gasto of [sinCasas(800e9), sinCasas(80e9, 80e9)]) assert.equal((await (await servicio(gasto)).pide()).estado, 503);
  const unaSola = await servicio(sinCasas(0), { GASTO: limite(1) });
  assert.equal((await unaSola.pide()).estado, 502, 'volver a preguntar también gasta de GASTO');
});
test('quien pide de más espera, sin quitarles su turno a los demás', async () => {
  const { pide } = await servicio(van(0), { POR_CASA: limite(6), ENTRE_TODOS: limite(60) });
  const de = async (veces, ip) => {
    let pasan = 0;
    for (let i = 0; i < veces; i++) pasan += (await pide({ ip: ip(i) })).estado === 200;
    return pasan;
  };
  assert.equal(await de(200, () => '192.0.2.7'), 6);
  assert.equal(await de(1, () => '192.0.2.8'), 1);
  assert.equal(await de(60, (i) => `2001:db8:1:${(i * 1000).toString(16)}::${i.toString(16)}`), 6, 'una casa con IPv6 es una sola');
  assert.equal(await de(1, () => '2001:db8:1::9'), 0, 'se escriba como se escriba');
  assert.equal(await de(1, () => '2001:db8:2::1'), 1);
});
test('la portada dice cómo va, y mirarla mucho no gasta pases', async () => {
  const { pide } = await servicio(van(5.04e9, 427196), { POR_CASA: limite(6) });
  const portada = { metodo: 'GET', ruta: '/' };
  const dice = 'Faro de Burbuja LAN\nÚltimos 31 días: 5.0 GB de 800 GB\nHoy: 0.4 MB de 80 GB\nCada casa: hasta 8 GB al día';
  assert.equal((await pide(portada)).texto, dice);
  for (let i = 0; i < 9; i++) await pide(portada);
  assert.equal((await pide(portada)).estado, 429);
  assert.equal((await pide()).estado, 200);
});
test('solo se pide con POST y en su ruta', async () => {
  const { pide } = await servicio(van(0));
  assert.equal((await pide({ metodo: 'GET' })).estado, 405);
  assert.equal((await pide({ ruta: '/otra' })).estado, 404);
});
