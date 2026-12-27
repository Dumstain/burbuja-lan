// Las imágenes de 1200×630 que se ven al mandar un enlace. Parámetros: idioma (es, en) y clase: portada, u (entra a mi burbuja) o a (agrégame).
import { Escena } from '../src/escena/escena.js';
import { TAN } from '../src/escena/escena-luz.js';
import { traerFigura } from '../src/escena/figuras.js';
import { MARCA, APELLIDO } from '../src/datos/sitio.js';
import { TEXTOS } from '../src/textos/index.js';

const q = new URLSearchParams(location.search), clase = q.get('clase'), t = TEXTOS[q.get('idioma')];
Object.assign(document.documentElement, { lang: t.idioma }).dataset.clase = clase;
const h1 = document.querySelector('h1'), lienzo = document.getElementById('lienzo');
const e = await Escena.encender(lienzo, { calidad: 0, quieta: true });

// De px de la tarjeta a los de la escena.
const U = 2 * TAN / 630, x = px => (px - 600) * U, y = px => (315 - px) * U;
const fotos = [], poner = (id, px, py, radio) => { e.poner(id, { x: x(px), y: y(py), radio: radio * U, prof: 8 }); fotos.push(traerFigura(id).then(f => e.foto(id, f))); };
const unir = (...ids) => ids.slice(1).forEach((id, i) => e.hilo(ids[i], id, .8));

const ESCENAS = {
  // La portada de la página: de día, el título adentro de la burbuja y la gente en el arco de arriba.
  portada() {
    h1.innerText = t.portada.titulo.join('\n');
    e.encuadrar({ y: y(320), r: 310 * U, horizonte: y(462), radioAnillo: 430 * U }); e.abrir(); e.puente(1); e.nublar(.5);
    poner('margarita', 420, 196, 60); poner('mariposa', 600, 98, 64); poner('pez', 780, 196, 60);
    unir('margarita', 'mariposa', 'pez');
  },
  // Cinco amigos unidos en una rueda, y el lugar que la cierra está vacío.
  u() {
    const [antes, quien] = t.enlace.u.cartel, lugar = document.createElement('b'), dentro = document.createElement('i'), dicho = document.createElement('span');
    dicho.textContent = antes; dentro.textContent = quien; lugar.append(dentro); h1.append(dicho, ' ', lugar);
    e.encuadrar({ y: y(317), r: 302 * U, horizonte: y(470), radioAnillo: 402 * U }); e.abrir(); e.puente(1); e.nublar(.3); e.hora(1);
    e.poner('vacio', { x: 0, y: y(454), radio: 117 * U, prof: 7 });
    poner('tortuga', 358, 388, 54); poner('rana', 412, 156, 54); poner('margarita', 600, 74, 56); poner('mariposa', 788, 156, 54); poner('pez', 842, 388, 54);
    unir('tortuga', 'rana', 'margarita', 'mariposa', 'pez');
  },
  // De día, dos burbujas que se acercan y se tocan.
  a() {
    h1.textContent = t.enlace.a.cartel;
    e.encuadrar({ y: 9, r: .01, horizonte: y(436), radioAnillo: 520 * U }); e.puente(1);
    poner('margarita', 444, 434, 162); poner('pez', 780, 322, 132);
  },
};
ESCENAS[clase]();
const letrero = document.querySelector('.letrero'), apellido = document.createElement('i');
apellido.textContent = APELLIDO ? ` ${APELLIDO}` : ''; letrero.append(MARCA, apellido);
await Promise.all(fotos);
e.t = 31; e.salpica.edad = 9;
await document.fonts.load('300 80px Commissioner');
e.pintar();
window.lista = true;
