// Lo que no se puede publicar: descargas de ejemplo, huellas mal escritas, videos provisionales o pesados y juegos sin respaldo.
import { readFileSync, statSync } from 'node:fs';

const leer = nombre => JSON.parse(readFileSync(new URL(nombre, import.meta.url), 'utf8'));
const SISTEMAS = ['windows', 'linux-deb', 'linux-tar'], IDIOMAS = ['es', 'en'];
// Cuánto puede pesar cada archivo de cada video.
const TOPES = { casa: 1.5e6, 'casa-telefono': 1.5e6, escudo: 1.5e6, capsula: 1.5e6, trailer: 20e6 };
const pesoDe = video => statSync(new URL(`../../public/video/${video}`, import.meta.url), { throwIfNoEntry: false })?.size ?? 0;

export function problemasParaPublicar(release = leer('release.json'), videos = leer('videos.json'), juegos = leer('juegos.json'), peso = pesoDe) {
  const males = [];
  if (!/^\d+\.\d+\.\d+$/.test(release.version) || release.version === '0.0.0') males.push(`la versión es ${release.version}`);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(release.fecha) || release.fecha === '2000-01-01') males.push(`la fecha es ${release.fecha}`);
  for (const sistema of SISTEMAS) {
    const a = release.archivos.find(x => x.sistema === sistema);
    if (!a) { males.push(`falta el archivo de ${sistema}`); continue; }
    if (!/^[0-9a-f]{64}$/.test(a.sha256) || /^0+$/.test(a.sha256)) males.push(`la huella de ${a.nombre} no es real`);
    if (!a.url.startsWith('https://') || !a.url.includes(release.version)) males.push(`la dirección de ${a.nombre} no apunta a la versión ${release.version}`);
    if (!(a.bytes > 0) || a.bytes === 11111111) males.push(`el tamaño de ${a.nombre} no es real`);
  }
  for (const idioma of IDIOMAS) for (const [nombre, tope] of Object.entries(TOPES)) {
    const origen = videos[idioma]?.[nombre], video = `${idioma}/${nombre}`;
    // Sin tráiler, la portada no ofrece verlo; sin el de las cápsulas, su parte se queda con la placa.
    if (!origen && ['trailer', 'capsula'].includes(nombre)) continue;
    if (!origen) males.push(`falta el video ${video}`);
    else if (origen.startsWith('provisional')) males.push(`el video ${video} es provisional`);
    for (const archivo of [`${video}.mp4`, `${video}.av1.mp4`, `${video}.webp`]) {
      const pesa = peso(archivo);
      if (!pesa) males.push(`falta el archivo ${archivo}`);
      else if (pesa > tope) males.push(`${archivo} pesa más de ${tope / 1e6} MB`);
    }
  }
  // Un juego se nombra si alguien de confianza documenta su modo LAN (la dirección) o si ya se probó con Burbuja ("comprobado AAAA-MM-DD").
  for (const { nombre, respaldo } of Object.values(juegos).flat()) if (!/^(https:\/\/\S+|comprobado \d{4}-\d{2}-\d{2})$/.test(respaldo ?? '')) males.push(`${nombre.es ?? nombre} no tiene respaldo de su modo LAN`);
  return males;
}
