// Tres escenas cortas que imitan la aplicación. Cada cuadro se pide por su número, así el video sale parejo.
import { Escena } from '../src/escena/escena.js';
import { traerFigura } from '../src/escena/figuras.js';

const pide = new URLSearchParams(location.search), nombre = pide.get('video'), encima = document.getElementById('encima');
const d = (es, en) => pide.get('idioma') === 'en' ? en : es;
const e = await Escena.encender(document.getElementById('lienzo'), { calidad: 0 });
const costa = (izq, gel, der) => `<div class="costa"><svg class="loma" viewBox="0 0 1200 60" preserveAspectRatio="none"><path class="cuerpo" d="M0 44C190 50 300 54 420 32C500 17 550 10 600 10C650 10 700 17 780 32C900 54 1010 50 1200 44V160H0Z"/><path class="filo" d="M0 44C190 50 300 54 420 32C500 17 550 10 600 10C650 10 700 17 780 32C900 54 1010 50 1200 44"/></svg><span>${izq}</span><a class="gel">${gel}</a><span>${der}</span></div>`;
const nombres = { yo: 'tortuga', a: 'margarita', b: 'pez', c: 'mariposa', d: 'rana' }, gente = {};
for (const [id, n] of Object.entries(nombres)) gente[id] = await traerFigura(n);
const pon = (id, x, y, radio, prof = 8, mas = {}) => e.poner(id, { x, y, radio, prof, ...mas });
const nacer = (id, ...d) => { pon(id, ...d); e.foto(id, gente[id]); };
const suave = (t, de, a) => { t = Math.min(1, Math.max(0, (t - de) / (a - de))); return t * t * (3 - 2 * t); };
const sala = () => { nacer('yo', 0, -.025, .078, 7.6); nacer('a', -.150, .075, .056); nacer('b', .155, .06, .056); nacer('c', .01, .18, .05); for (const k of 'abc') e.hilo('yo', k, .8); };
const cuadro = { y: .02, r: .292, horizonte: -.118, radioAnillo: .4 };

const VIDEOS = {
  casa: {
    nace() { e.encuadrar(cuadro); nacer('yo', 0, .03, .12); nacer('a', -.235, .085, .062, 10); nacer('b', .24, .055, .062, 10); nacer('c', .195, -.124, .03, 14, { alfa: .55 }); nacer('d', -.3, -.135, .028, 15, { alfa: .55 }); encima.innerHTML = costa(d('Tú', 'You'), d('Abrir mi burbuja', 'Open my bubble'), d('Juegos', 'Games')); },
    hechos: [
      [1.2, () => pon('c', .1, .235, .05, 11)],
      [3, () => { e.abrir(); e.puente(1); pon('yo', 0, -.025, .078, 7.6); pon('a', -.42, .1, .056, 10); pon('b', .42, .06, .056, 10); pon('c', .4, .23, .046, 11); encima.innerHTML = costa(d('Salir', 'Leave'), d('Elegir juego', 'Choose a game'), d('Escudo', 'Shield')); }],
      [5, () => pon('a', -.31, .085, .062, 8, { aro: 1 })], [5.8, () => pon('a', -.15, .075, .056)], [6.3, () => e.hilo('yo', 'a', .7)],
    ],
  },
  escudo: {
    nace() { e.encuadrar(cuadro); e.empezar(cuadro, { abierta: 1, niebla: 0, anillo: 1, noche: 0 }); sala(); encima.innerHTML = `<div class="papel"><h2>${d('Escudo', 'Shield')}</h2><p>${d('Desde esta burbuja solo se puede llegar a:', 'From this bubble, only this can be reached:')}</p><ul><li><i></i>${d('El juego', 'The game')}<b>${d('Abierto', 'Open')}</b></li>${[d('Archivos compartidos', 'Shared files'), d('Escritorio remoto', 'Remote desktop'), d('Servicios del sistema', 'System services')].map(n => `<li class="no"><i></i>${n}<b>${d('Cerrado', 'Closed')}</b></li>`).join('')}</ul></div>`; },
    hechos: [],
    cada(t) {
      const papel = encima.firstElementChild, s = suave(t, .5, 1.1); papel.style.opacity = s; papel.style.transform = `translate(-50%, calc(-50% + ${(1 - s) * 60}px)) scale(${.9 + s * .1})`;
      papel.querySelectorAll('li').forEach((l, i) => { l.style.opacity = suave(t, 1.2 + i * .5, 1.6 + i * .5); });
    },
  },
  capsula: {
    nace() { e.empezar(cuadro, { abierta: 1, niebla: 0, anillo: 1, noche: 0 }); sala(); encima.innerHTML = costa(d('Salir', 'Leave'), d('Elegir juego', 'Choose a game'), d('Escudo', 'Shield')) + '<div class="archivo"></div><div class="pastilla" style="opacity:0"><span></span>Cometa</div>'; },
    hechos: [[2.7, () => { e.golpear(.9, -.2); e.golpear(-.4, -.8); }]],
    cada(t) {
      const [, archivo, capsula] = encima.children, s = suave(t, .6, 2.6), fin = suave(t, 2.6, 3), p = e.aPantalla(0, -.155);
      archivo.style.transform = `translate(${1040 - s * (1086 - p.x)}px, ${470 - Math.sin(s * 3.14) * 160 + s * (p.y - 526)}px) scale(${1 - fin * .7}) rotate(${(1 - s) * 8}deg)`; archivo.style.opacity = suave(t, .1, .5) * (1 - fin);
      capsula.style.translate = `calc(${p.x}px - 50%) ${p.y}px`; capsula.style.opacity = fin; capsula.style.scale = .6 + .4 * suave(t, 2.6, 3.2);
    },
  },
};
const v = VIDEOS[nombre], pendientes = [...v.hechos];
v.nace();
for (let i = 0; i < 60; i++) e.paso(1 / 30);
let t = 0;
window.cuadro = () => {
  while (pendientes[0]?.[0] <= t) pendientes.shift()[1]();
  v.cada?.(t); e.paso(1 / 30); e.pintar(); t += 1 / 30;
  return new Promise(r => requestAnimationFrame(() => r(true)));
};
await document.fonts.load('400 20px Commissioner');
await window.cuadro();
window.lista = true;
