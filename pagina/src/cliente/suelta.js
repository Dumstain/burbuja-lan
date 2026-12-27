// /a, /u y la página que no existe: elige idioma, lee el fragmento sin confiar en él y enciende una burbuja sola.
import { encenderEscena, mantenerViva } from './viva.js';
import { cuidarMandar } from './equipo.js';
import { FOTOS } from '../escena/figuras.js';

const raiz = document.documentElement, suelta = document.getElementById('suelta'), lienzo = document.getElementById('escena');
const clase = suelta.dataset.clase;

const idioma = navigator.languages.map(l => l.slice(0, 2)).find(l => l === 'es' || l === 'en') ?? 'en';
let hoja;
for (const h of suelta.querySelectorAll('.hoja-idioma')) { h.hidden = h.lang !== idioma; if (!h.hidden) hoja = h; }
raiz.lang = idioma;
document.title = hoja.dataset.pestana;

// Día o noche según el reloj de quien mira.
const hora = new Date().getHours(), noche = clase !== 'perdida' && (hora < 7 || hora >= 19) ? 1 : 0;
raiz.dataset.hora = noche ? 'noche' : 'dia';

const LLAVE = '[a-z2-7]{52}', PASE = '[a-z2-7]{26}', NOMBRE = "((?:[A-Za-z0-9_!~*'()-]|%[0-9A-Fa-f]{2}){1,600})";
// Después del nombre puede venir la figura de quien invita, y lo que una versión más nueva agregue: nada de eso echa a perder el enlace.
const COLA = '(?:\\.([^.]*).*)?';
const FORMAS = { a: new RegExp(`^${LLAVE}\\.${NOMBRE}${COLA}$`), u: new RegExp(`^${LLAVE}\\.${PASE}\\.${NOMBRE}${COLA}$`) };
// Con quien no dice su figura (tiene foto propia) o dice una que no es de las doce, saluda la de siempre.
const DE_SIEMPRE = 'mariposa';
const figuraDe = fragmento => { const suya = FORMAS[clase]?.exec(fragmento)?.[2]; return Object.hasOwn(FOTOS, suya ?? '') ? suya : DE_SIEMPRE; };
let figura = figuraDe(location.hash.slice(1));

/** El nombre que trae el enlace, limpio, o null si al enlace le falta algo. */
function nombreDe(fragmento) {
  const partes = FORMAS[clase].exec(fragmento);
  if (!partes) return null;
  let nombre;
  try { nombre = decodeURIComponent(partes[1]); } catch { return null; }
  // Fuera controles, marcas de dirección e invisibles, menos los que arman emoji compuestos y ligaduras; y pocas marcas por letra.
  nombre = nombre.normalize('NFC').replace(/(?![\u200C\u200D\u{E0020}-\u{E007F}])[\p{C}\p{Zl}\p{Zp}\u115F\u1160\u3164\uFFA0]/gu, '')
    .replace(/(\p{M}{3})\p{M}+/gu, '$1').replace(/\s+/g, ' ').trim();
  if (!/[^\p{M}\p{Z}\p{Default_Ignorable_Code_Point}\u2800]/u.test(nombre)) return null;
  // 24 caracteres de los que se ven.
  const letras = Intl.Segmenter ? [...new Intl.Segmenter(idioma, { granularity: 'grapheme' }).segment(nombre)].map(s => [...s.segment].slice(0, 16).join('')) : [...nombre];
  return letras.slice(0, 24).join('').trim();
}

function saludar() {
  const fragmento = location.hash.slice(1), nombre = nombreDe(fragmento), sano = hoja.querySelector('.sano'), titulo = sano.querySelector('h1');
  sano.hidden = !nombre; hoja.querySelector('.roto').hidden = !!nombre;
  if (!nombre) return;
  const [antes, despues] = titulo.dataset.frase.split('{nombre}'), quien = document.createElement('bdi');
  quien.textContent = nombre;
  titulo.replaceChildren(antes, quien, despues);
  sano.querySelector('[data-abrir]').href = `burbuja://${clase}/${fragmento}`;
}
// A la PC se manda el enlace entero: lo que va después del «#» es la invitación.
if (clase !== 'perdida') { saludar(); addEventListener('hashchange', () => { figura = figuraDe(location.hash.slice(1)); saludar(); }); cuidarMandar(() => location.href); }

// La imagen fija trae la burbuja sin nadie: quien invita va encima, y su foto se pide solo entonces.
const sitio = document.querySelector('.quien');
function fijar() {
  raiz.dataset.escena = 'fija';
  const foto = new Image(320, 320);
  // Si no llega, se vuelve a pedir cada 5 s mientras siga puesta.
  foto.onerror = () => setTimeout(() => { if (foto.isConnected) foto.src = foto.src; }, 5000);
  Object.assign(foto, { alt: '', src: FOTOS[figura].href });
  sitio.replaceChildren(foto);
}

const portada = hoja.querySelector('.portada');
const marco = () => {
  const ancho = lienzo.clientWidth, alto = lienzo.clientHeight, abajo = matchMedia('(max-aspect-ratio: 17/20)').matches;
  return { ancho, alto, abajo: suelta.clientHeight - (abajo ? portada.offsetHeight : 0) };
};
const trae = import('../escena/estados.js');
const [escena, { Escenario }] = await Promise.all([encenderEscena(lienzo, async () => (await trae).pedirGente('sola', marco(), { c: figura })), trae]);
if (escena) {
  const escenario = new Escenario(escena, { figuras: { c: figura } }), acomodar = () => escenario.ir('sola', marco(), noche);
  acomodar();
  escena.pintar();
  // También cuando crece el texto, como al avisar que el enlace ya se copió: si no, la ola tapa la base de la burbuja.
  const talla = new ResizeObserver(acomodar); talla.observe(lienzo); talla.observe(portada);
  raiz.dataset.escena = 'viva';
  mantenerViva(escena, { alRendirse: fijar });
  addEventListener('hashchange', () => escenario.cambiarFigura('c', figura));
} else fijar();
// Otro enlace en la misma pestaña: quizá lo manda otra persona.
addEventListener('hashchange', () => { if (raiz.dataset.escena === 'fija') fijar(); });
