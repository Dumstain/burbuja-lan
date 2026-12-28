// Fabrica las imágenes fijas de la escena, las de compartir y los iconos (de la página y de la aplicación). Uso: npm run imagenes [-- fijas|compartir|iconos]; con fijas se puede pedir una sola forma: fijas media
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';
import { abrirNavegador, espera, servir, RAIZ } from '../../herramientas/navegador.mjs';

const PAGINA = fileURLToPath(new URL('..', import.meta.url));
const [, , que, soloForma] = process.argv;

// El espacio libre (px) es el que deja el texto en 2100×900, en 768×1024 y en 390×844, que son los tamaños en que se toman.
const ORILLA = { ancha: 664, media: 786, alta: 606 };
const FIJAS = {
  portada: { q: 'estado=portada&sin=yo,a,b,c', media: 662, alta: 446 },
  gente: { q: 'estado=portada', media: 662, alta: 446 },
  paso1: { q: 'estado=paso1', ...ORILLA },
  paso2: { q: 'estado=paso2', ...ORILLA },
  paso3: { q: 'estado=paso3', ...ORILLA },
  cierre: { q: 'estado=cierre&arriba=12', ancha: 560, media: 660, alta: 291 },
  // Sin nadie: quien invita se pone encima, con su figura (`.quien` en estilo.css).
  'sola-dia': { q: 'estado=sola&noche=0&sin=c', media: 700, alta: 536 },
  'sola-noche': { q: 'estado=sola&noche=1&sin=c', media: 700, alta: 536 },
};
const FORMAS = { ancha: [2100, 900, 1], media: [768, 1024, 1.5], alta: [390, 844, 2] };

async function tomar(navegador, url, [an, al, escala], archivo) {
  const p = await navegador.pagina(an, al, escala);
  await p.ir(url);
  for (let i = 0; i < 150 && !(await p.js('window.lista === true')) && !p.errores.length; i++) await espera(100);
  if (p.errores.length) throw new Error(p.errores.join('\n'));
  await espera(80);
  await p.foto(archivo);
}

if (que !== 'iconos') {
  const taller = mkdtempSync(join(tmpdir(), 'burbuja-fijas-')), servidor = await servir(RAIZ), navegador = await abrirNavegador();
  try {
    if (que !== 'compartir') for (const [nombre, f] of Object.entries(FIJAS)) for (const forma of soloForma ? [soloForma] : Object.keys(FORMAS)) {
      const png = join(taller, 'fija.png'), sale = join(PAGINA, 'src/fijas', `${nombre}-${forma}.avif`);
      await tomar(navegador, `${servidor.url}pagina/herramientas/escena.html?${f.q}${f[forma] ? `&abajo=${f[forma]}` : ''}`, FORMAS[forma], png);
      const { size } = await sharp(readFileSync(png)).avif({ quality: 58, effort: 6 }).toFile(sale);
      console.log(`${nombre}-${forma}.avif`, (size / 1024).toFixed(0), 'KB');
    }
    if (que !== 'fijas') for (const clase of ['portada', 'u', 'a']) for (const idioma of ['es', 'en']) {
      const png = join(taller, 'compartir.png'), nombre = `${clase}-${idioma}.jpg`;
      await tomar(navegador, `${servidor.url}pagina/herramientas/compartir.html?clase=${clase}&idioma=${idioma}`, [1200, 630, 1], png);
      const { size } = await sharp(readFileSync(png)).jpeg({ quality: 90, chromaSubsampling: '4:4:4', mozjpeg: true }).toFile(join(PAGINA, 'src/compartir', nombre));
      // El recado del paso 2 lleva la misma tarjeta, recortada como la recorta el teléfono.
      if (clase === 'u') await sharp(readFileSync(png)).extract({ left: 285, top: 0, width: 630, height: 630 }).resize(116).webp({ quality: 82 }).toFile(join(PAGINA, 'src/figuras', `recado-${idioma}.webp`));
      console.log(nombre, (size / 1024).toFixed(0), 'KB');
    }
  } finally { await navegador.cerrar(); servidor.cerrar(); rmSync(taller, { recursive: true, force: true }); }
}
if (!que || que === 'iconos') {
  const PUBLICO = join(PAGINA, 'public'), RECURSOS = join(RAIZ, 'crates/app/recursos');
  const grande = readFileSync(join(PUBLICO, 'icono.svg')), chico = readFileSync(join(PUBLICO, 'icono-chico.svg'));
  const elChico = lado => sharp(chico, { density: 72 * lado / 32 * 4 }).resize(lado);
  const dibujar = lado => lado < 40 ? elChico(lado) : sharp(grande, { density: 72 * lado / 256 * 4 }).resize(lado);
  for (const lado of [48, 96, 192, 512]) await dibujar(lado).png().toFile(join(PUBLICO, `icono-${lado}.png`));
  await dibujar(256).png().toFile(join(RECURSOS, 'icono.png'));
  // La burbujita del techo mide 20 puntos: aquí va a 100, 125, 150 y 200 %.
  for (const lado of [20, 25, 30, 40]) await elChico(lado).png({ compressionLevel: 9 }).toFile(join(RECURSOS, 'marca', `${lado}.png`));

  // iOS y Android recortan la esquina o el círculo: la burbuja va sobre cielo, dentro de la parte que nunca se corta.
  for (const [nombre, lado, ocupa] of [['icono-180', 180, .84], ['icono-512-lleno', 512, .76]]) {
    const cielo = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${lado}" height="${lado}"><linearGradient id="c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4db4f0"/><stop offset="1" stop-color="#e4f9ff"/></linearGradient><path d="M0 0h${lado}v${lado}H0z" fill="url(#c)"/></svg>`);
    await sharp(cielo).composite([{ input: await dibujar(Math.round(lado * ocupa)).png().toBuffer() }]).removeAlpha().png().toFile(join(PUBLICO, `${nombre}.png`));
  }

  const imagenes = [];
  for (const lado of [16, 20, 24, 32, 40, 48, 64, 128, 256]) imagenes.push({ lado, datos: lado === 256 ? await dibujar(lado).png().toBuffer() : mapaDeBits(lado, await dibujar(lado).ensureAlpha().raw().toBuffer()) });
  writeFileSync(join(RECURSOS, 'icono.ico'), ico(imagenes));
  // Los buscadores también lo piden en /favicon.ico, aunque la página diga otra dirección.
  writeFileSync(join(PUBLICO, 'favicon.ico'), ico(imagenes.filter(({ lado }) => [16, 32, 48].includes(lado))));
  console.log('iconos listos');
}

/** En un .ico, los tamaños chicos van sin comprimir, que es lo que esperan los programas viejos; el de 256, en PNG. */
function mapaDeBits(lado, rgba) {
  const cabeza = Buffer.alloc(40), mascara = Buffer.alloc(Math.ceil(lado / 32) * 4 * lado), pixeles = Buffer.alloc(lado * lado * 4);
  cabeza.writeUInt32LE(40, 0); cabeza.writeInt32LE(lado, 4); cabeza.writeInt32LE(lado * 2, 8); cabeza.writeUInt16LE(1, 12); cabeza.writeUInt16LE(32, 14);
  for (let y = 0; y < lado; y++) for (let x = 0; x < lado; x++) {
    const de = ((lado - 1 - y) * lado + x) * 4, a = (y * lado + x) * 4;
    pixeles.set([rgba[de + 2], rgba[de + 1], rgba[de], rgba[de + 3]], a);
  }
  return Buffer.concat([cabeza, pixeles, mascara]);
}
function ico(imagenes) {
  const cabeza = Buffer.alloc(6 + 16 * imagenes.length);
  cabeza.writeUInt16LE(1, 2); cabeza.writeUInt16LE(imagenes.length, 4);
  let lugar = cabeza.length;
  imagenes.forEach(({ lado, datos }, i) => {
    const en = 6 + 16 * i;
    cabeza.writeUInt8(lado % 256, en); cabeza.writeUInt8(lado % 256, en + 1); // 256 se escribe como 0
    cabeza.writeUInt16LE(1, en + 4); cabeza.writeUInt16LE(32, en + 6); cabeza.writeUInt32LE(datos.length, en + 8); cabeza.writeUInt32LE(lugar, en + 12);
    lugar += datos.length;
  });
  return Buffer.concat([cabeza, ...imagenes.map(i => i.datos)]);
}
