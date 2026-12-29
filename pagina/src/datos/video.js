// La dirección de un video lleva la huella de su archivo. Cloudflare y el navegador guardan cada dirección un día: con la misma, uno vuelto a
// grabar tardaría ese día en verse. La función que los sirve no hace caso de lo que va después del «?».
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { publicDir } from 'astro:config/server';

/** `archivo`: `es/capsula.mp4`. Los videos no van en el repositorio: el que no esté sale sin huella. */
export function direccion(archivo) {
  const donde = new URL(`video/${archivo}`, publicDir);
  const huella = existsSync(donde) ? `?v=${createHash('sha256').update(readFileSync(donde)).digest('hex').slice(0, 10)}` : '';
  return `/video/${archivo}${huella}`;
}
