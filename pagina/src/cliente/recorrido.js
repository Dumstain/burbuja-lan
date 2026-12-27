// El recorrido: cuánto se ha bajado decide el momento, y el momento decide todo lo demás. Subir deshace.
import { encenderEscena, mantenerViva } from './viva.js';
import { suena } from './suena.js';

const raiz = document.documentElement;
const recorrido = document.getElementById('recorrido'), cierre = document.getElementById('descargar');
const portada = document.getElementById('portada'), orilla = document.getElementById('pasos'), textoCierre = cierre.querySelector('.cierre-texto');
const lienzo = document.getElementById('escena'), pastilla = document.getElementById('pastilla'), recado = document.getElementById('recado');
const mar = document.getElementById('dentro'), barra = document.querySelector('.barra');

// Con tan poca altura (zoom al 400 %) no hay recorrido: todo se lee seguido, igual que sin JavaScript. El mismo corte está en estilo.css.
const seguida = matchMedia('(max-height: 320px)');

// En altos de ventana desde el principio de la página.
const REVIENTA = .14, PASO_2 = 1.2, PASO_3 = 2.2;

function momentoActual() {
  const alto = innerHeight, bajado = -recorrido.getBoundingClientRect().top / alto;
  // Anochece mientras se está bajo el agua: al salir ya es de noche y todos están adentro.
  if (cierre.getBoundingClientRect().top < alto * 2) return 'cierre';
  if (seguida.matches) return 'portada';
  return bajado < REVIENTA ? 'portada' : bajado < PASO_2 ? 'paso1' : bajado < PASO_3 ? 'paso2' : 'paso3';
}
/** Dónde está quien mira. La barra es de vidrio desde que le pasa la orilla por debajo hasta que se ve la noche completa, y siempre que le pase texto. */
function mirarLugar() {
  const alto = innerHeight, altoBarra = barra.offsetHeight, delMar = mar.getBoundingClientRect().top, deNoche = cierre.getBoundingClientRect().top;
  const aspecto = deNoche < altoBarra / 2 && textoCierre.getBoundingClientRect().top > altoBarra ? 'noche' : orilla.getBoundingClientRect().top < altoBarra ? 'vidrio' : 'cielo';
  if (raiz.dataset.barra !== aspecto) raiz.dataset.barra = aspecto;
  const antes = raiz.dataset.lugar, lugar = deNoche < alto * .5 ? 'noche' : delMar < alto * .5 ? 'mar' : 'cielo';
  if (lugar === antes) return;
  raiz.dataset.lugar = lugar;
  document.dispatchEvent(new Event('lugar'));
  if (antes) suena(lugar === 'mar' ? 'zambullida' : 'superficie');
}
/** La escena se ve antes de que la orilla la tape y desde que asoma la noche. En medio está el agua, que pinta en su propio lienzo. */
const seVeLaEscena = () => orilla.getBoundingClientRect().top > 0 || cierre.getBoundingClientRect().top < innerHeight;
/** El espacio de la ventana que le queda libre a la burbuja en cada momento, en px. */
function marcoDe(momento) {
  const ancho = lienzo.clientWidth, alto = lienzo.clientHeight, ventana = Math.min(recorrido.firstElementChild.clientHeight, innerHeight);
  const tapa = { cierre: textoCierre.offsetHeight, portada: portada.dataset.abajo === undefined ? 0 : portada.offsetHeight }[momento] ?? orilla.offsetHeight;
  return { ancho, alto, arriba: momento === 'cierre' ? 12 : 0, abajo: Math.max(ventana - tapa, alto * .34) };
}

/** El recado sale de mí, se deja leer un momento y vuela en arco hasta quien está afuera. */
function volar({ de, a, dura }) {
  const ANTES = .14, VUELA = .64, PASOS = 10;
  const alza = { x: (de.x + a.x) / 2, y: Math.max(Math.min(de.y, a.y) - innerHeight * .16, barra.offsetHeight + 36) }, cuadros = [
    { offset: 0, transform: `translate(${de.x}px, ${de.y + 40}px) scale(.2)`, opacity: 0, easing: 'cubic-bezier(.2, 1.4, .4, 1)' },
    { offset: ANTES, transform: `translate(${de.x}px, ${de.y}px) scale(1)`, opacity: 1 },
  ];
  for (let i = 0; i <= PASOS; i++) {
    const t = (i / PASOS) ** 1.6, u = 1 - t, en = k => u * u * de[k] + 2 * u * t * alza[k] + t * t * a[k];
    cuadros.push({ offset: VUELA + (1 - VUELA) * i / PASOS, transform: `translate(${en('x')}px, ${en('y')}px) scale(${1 - .82 * t * t})`, opacity: i === PASOS ? 0 : 1 });
  }
  return recado.animate(cuadros, dura);
}

/** La gráfica prepara el vidrio de la barra y el recado la primera vez que los pinta, y eso detiene la página: mejor mientras se lee la portada que a medio camino. */
function calentar() {
  for (const e of [barra, recado]) { e.classList.add('tibia'); setTimeout(() => e.classList.remove('tibia'), 150); }
}

export async function recorrer() {
  let momento, escenario, ver, sitioCapsula, vuelo;

  const acomodar = () => {
    // En vertical, el texto de la portada va en la orilla y no dentro de la burbuja.
    if (matchMedia('(max-aspect-ratio: 17/20)').matches) portada.dataset.abajo = ''; else delete portada.dataset.abajo;
    if (sitioCapsula) {
      const { x, y } = sitioCapsula(marcoDe('paso3'));
      pastilla.style.translate = `${x}px ${y}px`;
    }
    escenario?.ir(momento, marcoDe(momento));
  };
  const revisar = () => {
    // Primero se mide todo y luego se cambia: al revés, el navegador acomoda la página dos veces.
    const nuevo = momentoActual(), seVe = seVeLaEscena();
    mirarLugar();
    ver?.(seVe);
    if (nuevo === momento) return;
    momento = raiz.dataset.momento = nuevo;
    delete raiz.dataset.juntos;
    vuelo?.cancel();
    if (!escenario) return;
    // Si nadie la ve, cambia de golpe y sin ruido.
    const { escena } = escenario, tapada = escena.quieta = !seVe;
    escenario.ir(momento, marcoDe(momento));
    escena.quieta = false;
    if (tapada) escena.pintar();
  };
  let pedido = false;
  addEventListener('scroll', () => {
    if (pedido) return;
    pedido = true;
    requestAnimationFrame(() => { pedido = false; revisar(); });
  }, { passive: true });
  // El texto de la portada también crece, al avisar que el enlace ya se copió.
  const talla = new ResizeObserver(() => { revisar(); acomodar(); }); talla.observe(lienzo); talla.observe(portada);
  // Con el teclado se puede volver a los enlaces de la portada cuando ya se bajó: hay que enseñarlos.
  portada.addEventListener('focusin', () => { if (momento !== 'portada') scrollTo(0, 0); });
  revisar();

  const trae = import('../escena/estados.js');
  const [escena, estados] = await Promise.all([encenderEscena(lienzo, async () => (await trae).pedirGente(momento, marcoDe(momento))), trae]);
  sitioCapsula = estados.sitioCapsula;
  const rendirse = () => { escenario = undefined; raiz.dataset.escena = 'fija'; };
  if (escena) {
    escenario = new estados.Escenario(escena, { alMandar: viaje => { vuelo = volar(viaje); }, alJuntar: () => { raiz.dataset.juntos = ''; } });
    acomodar();
    escena.pintar();
    raiz.dataset.escena = 'viva';
    ver = mantenerViva(escena, { alRendirse: rendirse });
    ver(seVeLaEscena());
  } else { rendirse(); acomodar(); }
  if (momento === 'portada') setTimeout(calentar, 400);
}
