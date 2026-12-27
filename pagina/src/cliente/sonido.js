// El sonido de la página. Este archivo se pide al tocar «Sonido» por primera vez, y con él los audios: antes, nada.
const ARCHIVOS = Object.fromEntries(Object.entries(import.meta.glob('../sonidos/*.m4a', { eager: true, query: '?url', import: 'default' }))
  .map(([ruta, url]) => [ruta.match(/([^/]+)\.m4a$/)[1], url]));
const AMBIENTES = { cielo: 'ambiente-dia', mar: 'ambiente-hondo', noche: 'ambiente-noche' };
const CRUCE = 1.2;      // de un lugar a otro
const AMBIENTE = 2.5;   // los ambientes vienen muy quedos junto a los toques: 8 dB más
const VUELTA = [.5, 40.5]; // los ambientes traen medio segundo de más en cada orilla, porque AAC la deforma: se repite solo lo de en medio
const PAUSA_MELODIA = 1.6;
const MELODIA = [1, 2, 3, 4, 3, 2];

const raiz = document.documentElement, ctx = new AudioContext();
const general = new GainNode(ctx, { gain: 0 });
general.connect(new DynamicsCompressorNode(ctx, { threshold: -3, knee: 2, ratio: 20, attack: .002, release: .2 })).connect(ctx.destination);

let encendido = false, ambiente, dormir, ultimoToque = -9, toques = 0;

const pedidos = new Map(), listos = new Map();
/** El audio ya leído, o undefined si no existe o no se pudo: entonces calla. */
function traer(nombre) {
  if (!pedidos.has(nombre)) pedidos.set(nombre, (async () => {
    if (!ARCHIVOS[nombre]) return;
    try {
      const audio = await ctx.decodeAudioData(await (await fetch(ARCHIVOS[nombre])).arrayBuffer());
      listos.set(nombre, audio);
      return audio;
    } catch { pedidos.delete(nombre); }
  })());
  return pedidos.get(nombre);
}

function hacia(parametro, valor, segundos) {
  const ahora = ctx.currentTime;
  parametro.cancelScheduledValues(ahora);
  parametro.setValueAtTime(parametro.value, ahora);
  parametro.linearRampToValueAtTime(valor, ahora + segundos);
}

function tocar({ nombre, lado = 0, tono = 1, fuerza = 1 }) {
  if (nombre === 'gota') {
    // Toques seguidos suben y bajan por la escala; después de una pausa, desde el principio.
    toques = ctx.currentTime - ultimoToque < PAUSA_MELODIA ? toques + 1 : 0;
    ultimoToque = ctx.currentTime;
    nombre = `gota-${MELODIA[toques % MELODIA.length]}`;
  }
  const audio = listos.get(nombre);
  // Uno que llega tarde ya no corresponde a lo que se ve.
  if (!audio) return;
  const fuente = new AudioBufferSourceNode(ctx, { buffer: audio, playbackRate: tono });
  fuente.connect(new GainNode(ctx, { gain: fuerza })).connect(new StereoPannerNode(ctx, { pan: lado * .5 })).connect(general);
  fuente.start();
}

/** Un ambiente que no se acaba: da vueltas sobre sí mismo y entra y sale fundido. */
class Ambiente {
  constructor(lugar) {
    this.lugar = lugar;
    this.volumen = new GainNode(ctx, { gain: 0 });
    this.volumen.connect(general);
    traer(AMBIENTES[lugar]).then(audio => {
      if (!audio || this.callado) return;
      const [loopStart, loopEnd] = VUELTA;
      this.fuente = new AudioBufferSourceNode(ctx, { buffer: audio, loop: true, loopStart, loopEnd });
      this.fuente.connect(this.volumen);
      this.fuente.start(0, loopStart);
      hacia(this.volumen.gain, AMBIENTE, CRUCE);
    });
  }
  callar() {
    this.callado = true;
    hacia(this.volumen.gain, 0, CRUCE);
    this.fuente?.stop(ctx.currentTime + CRUCE);
  }
}

function acompañar() {
  const { lugar } = raiz.dataset;
  if (!encendido || ambiente?.lugar === lugar) return;
  ambiente?.callar();
  ambiente = new Ambiente(lugar);
}

/** Suena si está encendido, la pestaña se ve y el video grande está cerrado; si no, baja y suelta la tarjeta de sonido. */
function revisar() {
  const debe = encendido && !document.hidden && !document.querySelector('dialog[open]');
  clearTimeout(dormir);
  hacia(general.gain, debe ? 1 : 0, debe ? .5 : .2);
  if (debe) ctx.resume(); else dormir = setTimeout(() => ctx.suspend(), 300);
}

export async function sonar(si) {
  encendido = si;
  revisar(); acompañar();
  if (!si) return;
  await Promise.all([1, 2, 3, 4].map(n => traer(`gota-${n}`)));
  if (encendido) tocar({ nombre: 'gota' });
  for (const nombre of Object.keys(ARCHIVOS)) if (!nombre.startsWith('ambiente')) traer(nombre);
}

document.addEventListener('suena', ({ detail }) => { if (encendido && ctx.state === 'running') tocar(detail); });
document.addEventListener('lugar', acompañar);
document.addEventListener('visibilitychange', revisar);
document.addEventListener('tapar', revisar);
// Safari puede negarse a sonar hasta el siguiente toque.
addEventListener('pointerup', () => { if (encendido && ctx.state !== 'running') revisar(); });
