import { pedir } from './pedir.js';

// Los doce avatares de la aplicación: fotos de 320 px, con su propio fondo, que llenan todo el círculo. Se hacen en `herramientas/avatares`.
// Van uno por uno y con `new URL` para que las mesas de `herramientas/` también los encuentren. Cada una se baja solo si alguien la va a ver.
export const FOTOS = {
  tortuga: new URL('../figuras/tortuga.webp', import.meta.url),
  margarita: new URL('../figuras/margarita.webp', import.meta.url),
  pez: new URL('../figuras/pez.webp', import.meta.url),
  mariposa: new URL('../figuras/mariposa.webp', import.meta.url),
  rana: new URL('../figuras/rana.webp', import.meta.url),
  catarina: new URL('../figuras/catarina.webp', import.meta.url),
  gota: new URL('../figuras/gota.webp', import.meta.url),
  hoja: new URL('../figuras/hoja.webp', import.meta.url),
  globo: new URL('../figuras/globo.webp', import.meta.url),
  planeta: new URL('../figuras/planeta.webp', import.meta.url),
  medusa: new URL('../figuras/medusa.webp', import.meta.url),
  nube: new URL('../figuras/nube.webp', import.meta.url),
};
const pedidas = new Map();

/** La foto lista para la gráfica. Se pide una sola vez; si no llegó, la siguiente vez que haga falta se vuelve a pedir. */
export function traerFigura(nombre) {
  if (!pedidas.has(nombre)) {
    const foto = pedir(FOTOS[nombre]).then(createImageBitmap);
    pedidas.set(nombre, foto);
    foto.catch(() => pedidas.delete(nombre));
  }
  return pedidas.get(nombre);
}
