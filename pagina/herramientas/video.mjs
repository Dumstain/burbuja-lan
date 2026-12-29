// Deja un video listo para la página: H.264, AV1 e imagen fija, uno por idioma. Uso:
//   node herramientas/video.mjs <casa|casa-telefono|escudo|capsula|trailer> <es|en> <grabación> [segundo de la imagen fija] [audio.wav]
//   node herramientas/video.mjs <casa|casa-telefono|escudo|capsula|trailer> <es|en> provisional      (fabrica una imitación para probar el diseño)
// Los cortos salen mudos; el trailer lleva el audio del .wav, o el de la grabación si no se da.
// La página solo se deja publicar cuando src/datos/videos.json ya no nombra grabaciones provisionales: este guion lo actualiza.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const PAGINA = fileURLToPath(new URL('..', import.meta.url));
const [, , nombre, idioma, pedido, segundo, audio] = process.argv;
// Lo que mide cada uno y en qué segundo empieza su archivo. Los cortos no empiezan en el cero de la grabación, donde acaba el
// fundido, sino un momento después, antes de que algo se mueva. El del Escudo se graba de media vuelta a media vuelta.
const VIDEOS = {
  trailer: { mide: [1920, 1080], gira: 0 },
  casa: { mide: [1770, 1140], gira: 0.3 },
  'casa-telefono': { mide: [1080, 1080], gira: 0.3 },
  escudo: { mide: [1770, 1140], gira: 1.7, nitido: 0.6 },
  capsula: { mide: [1770, 1140], gira: 0.1 },
};
// Lo que dura el fundido del final de cada corto (`bucle`, en crates/app/examples/video/cortos.rs) y lo más que puede pesar un archivo.
const FUNDIDO = 0.5, PESO = 1.47e6;
if (!Object.hasOwn(VIDEOS, nombre ?? '') || !['es', 'en'].includes(idioma) || !pedido) {
  console.error('Uso: node herramientas/video.mjs <casa|casa-telefono|escudo|capsula|trailer> <es|en> <grabación|provisional> [segundo] [audio.wav]');
  process.exit(1);
}
// El bucle vuelve a empezar en un cuadro completo y nítido: si el último llega borroso, toda la imagen se enfoca de golpe al dar la
// vuelta. Por eso lo que va antes de `gira` pasa al final, y los últimos segundos llevan más calidad (`nitido`): desde la mitad del
// fundido, que tapa el cambio, o en el Escudo desde que se cierra la hoja.
const trailer = nombre === 'trailer', HILOS = '6', { mide, gira, nitido = gira + FUNDIDO / 2 } = VIDEOS[nombre];
// Va como filtro: las opciones de salida no alcanzan a marcar las primarias ni la curva.
const BT709 = 'setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv';
// La computadora también la usa una persona. ffmpeg hereda la prioridad.
os.setPriority(os.constants.priority.PRIORITY_BELOW_NORMAL);
const ffmpeg = (...a) => {
  const r = spawnSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', '-filter_threads', HILOS, ...a], { stdio: 'inherit', env: { ...process.env, SVT_LOG: '1' } });
  if (r.status !== 0) process.exit(r.status ?? 1);
};

async function fabricar() {
  const { abrirNavegador, espera, servir, RAIZ } = await import('../../herramientas/navegador.mjs');
  mkdirSync(join(PAGINA, 'provisionales'), { recursive: true });
  const sale = join(PAGINA, 'provisionales', `provisional-${nombre}-${idioma}.mp4`), servidor = await servir(RAIZ), navegador = await abrirNavegador();
  const [ancho, alto, segundos] = trailer ? [1280, 720, 6] : [nombre === 'casa-telefono' ? 760 : 1180, 760, 8];
  try {
    const p = await navegador.pagina(ancho, alto, 1.5);
    await p.ir(`${servidor.url}pagina/herramientas/provisional.html?video=${trailer ? 'casa' : nombre.replace('-telefono', '')}&idioma=${idioma}`);
    for (let i = 0; i < 150 && !(await p.js('window.lista === true')) && !p.errores.length; i++) await espera(100);
    if (p.errores.length) throw new Error(p.errores.join('\n'));
    const tono = trailer ? ['-f', 'lavfi', '-i', 'sine=frequency=330:sample_rate=48000'] : [];
    const suave = trailer ? ['-af', `volume=0.5,afade=t=in:d=0.5,afade=t=out:st=${segundos - 0.5}:d=0.5`, '-c:a', 'aac'] : [];
    const f = spawn('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', '30', '-i', '-', ...tono, '-vf', `scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,${BT709}`, ...suave,
      '-c:v', 'libx264', '-threads', HILOS, '-crf', '14', '-preset', 'fast', '-t', String(segundos), sale], { stdio: ['pipe', 'inherit', 'inherit'] });
    const fin = new Promise(r => f.once('close', r));
    // Si ffmpeg falla se deja de escribir, para que el navegador sí llegue a cerrarse.
    f.stdin.on('error', () => {});
    for (let i = 0; i < segundos * 30 && f.exitCode === null; i++) {
      await p.js('window.cuadro()');
      const { data } = await p.cdp('Page.captureScreenshot', { format: 'jpeg', quality: 94, optimizeForSpeed: true });
      if (!f.stdin.write(Buffer.from(data, 'base64'))) await Promise.race([fin, new Promise(r => f.stdin.once('drain', r))]);
    }
    f.stdin.end();
    if (await fin !== 0) throw new Error('ffmpeg no pudo armar la imitación');
  } finally { await navegador.cerrar(); servidor.cerrar(); }
  return sale;
}

const original = pedido === 'provisional' ? await fabricar() : pedido;
const destino = join(PAGINA, 'public/video', idioma, nombre);
mkdirSync(join(PAGINA, 'public/video', idioma), { recursive: true });
const dura = Number(spawnSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', original], { encoding: 'utf8' }).stdout);
if (!(dura > 0)) { console.error(`No pude leer ${original}`); process.exit(1); }

const encajar = (ancho, alto) => `scale=${ancho}:${alto}:force_original_aspect_ratio=increase:flags=lanczos:out_color_matrix=bt709:out_range=tv,crop=${ancho}:${alto}`;
const cuadros = trailer ? 60 : 30, cuadro = `${encajar(...mide)},fps=${cuadros},format=yuv420p,${BT709}`;
const H264 = ['-c:v', 'libx264', '-threads', HILOS, '-profile:v', 'high', '-level', trailer ? '4.2' : '4.1', '-preset', trailer ? 'slow' : 'veryslow'];
// lp es el «nivel de paralelismo» de SVT-AV1: con 3 no pasa de los seis hilos.
const AV1 = ['-c:v', 'libsvtav1', '-threads', HILOS, '-preset', trailer ? '6' : '4', '-svtav1-params', 'tune=0:lp=3'];

if (trailer) {
  // Tope de bits por segundo para que no pase de sus 20 MB.
  const tope = String(Math.min(12e6, Math.floor(18e6 * 8 / dura - 192e3)));
  const entradas = ['-threads', HILOS, '-i', original, ...(audio ? ['-i', audio] : [])];
  const sonido = (...codec) => ['-map', '0:v:0', '-map', `${audio ? 1 : 0}:a:0`, ...codec, '-ar', '48000', '-t', String(dura)];
  const salida = ['-maxrate', tope, '-bufsize', tope, '-movflags', '+faststart'];
  ffmpeg(...entradas, ...sonido('-c:a', 'aac', '-b:a', '192k'), '-vf', cuadro, ...H264, '-crf', '21', ...salida, `${destino}.mp4`);
  ffmpeg(...entradas, ...sonido('-c:a', 'libopus', '-b:a', '128k'), '-vf', cuadro, ...AV1, '-crf', '34', '-g', '300', ...salida, `${destino}.av1.mp4`);
} else {
  const total = Math.round(dura * cuadros), cola = total - Math.round(nitido * cuadros);
  const girar = `split[a][b];[a]trim=start=${gira},setpts=PTS-STARTPTS[c];[b]trim=end=${gira},setpts=PTS-STARTPTS[d];[c][d]concat,${cuadro}`;
  const aparte = mkdtempSync(join(os.tmpdir(), 'burbuja-video-')), [cuerpo, final, junta] = ['cuerpo.mp4', 'final.mp4', 'junta.txt'].map(n => join(aparte, n));
  const grabar = (filtro, ...a) => ffmpeg('-threads', HILOS, '-i', original, '-an', '-vf', girar + filtro, '-g', String(total), '-maxrate', '6M', '-bufsize', '6M', ...a);
  // La mejor calidad que cabe en su peso.
  const caber = (crf, hacer) => {
    for (let pesa; (pesa = hacer(crf)) > PESO;) crf += Math.max(1, Math.round(6 * Math.log2(pesa / PESO)));
    console.log(`${idioma}/${nombre}: crf ${crf}`);
  };
  try {
    caber(25, crf => {
      grabar('', ...H264, '-crf', String(crf), '-x264-params', `zones=0,0,q=23/${cola},${total - 1},q=23`, '-movflags', '+faststart', `${destino}.mp4`);
      return statSync(`${destino}.mp4`).size;
    });
    // SVT-AV1 no sabe de zonas: la cola se comprime aparte y se pegan.
    grabar(`,trim=start_frame=${cola},setpts=PTS-STARTPTS`, ...AV1, '-crf', '28', final);
    caber(32, crf => {
      grabar(`,trim=end_frame=${cola}`, ...AV1, '-crf', String(crf), cuerpo);
      return statSync(cuerpo).size + statSync(final).size;
    });
    writeFileSync(junta, "file 'cuerpo.mp4'\nfile 'final.mp4'\n");
    ffmpeg('-f', 'concat', '-i', junta, '-c', 'copy', '-movflags', '+faststart', `${destino}.av1.mp4`);
  } finally { rmSync(aparte, { recursive: true, force: true }); }
}
// WebP guarda con la matriz vieja: hay que pasar por RGB o los azules salen corridos.
ffmpeg('-ss', segundo || (trailer ? '3' : '6'), '-i', original, '-vf', `${trailer ? encajar(1280, 720) : encajar(...mide)},format=yuv420p,scale=in_color_matrix=bt709:in_range=tv,format=bgra`, '-frames:v', '1', '-quality', '80', `${destino}.webp`);

const lista = join(PAGINA, 'src/datos/videos.json'), videos = JSON.parse(readFileSync(lista, 'utf8'));
(videos[idioma] ??= {})[nombre] = basename(original).replace(/\.\w+$/, '');
writeFileSync(lista, JSON.stringify(videos, null, 2) + '\n');
for (const s of ['.mp4', '.av1.mp4', '.webp']) console.log(`${idioma}/${nombre}${s}`, (statSync(destino + s).size / 1024).toFixed(0), 'KB');
