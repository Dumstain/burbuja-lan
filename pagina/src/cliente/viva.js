// Enciende la escena y la cuida: se detiene si nadie la ve y baja su calidad sola si la computadora no alcanza.
import { suena, ladoDe } from './suena.js';

const CUADROS_META = 50, CUADROS_MINIMO = 20, MUESTRA = 45;

/**
 * Mantiene viva una escena ya encendida. `alRendirse` corre si ni la calidad más baja alcanza o se pierde la gráfica.
 * Devuelve `ver(sí/no)`: dice si la escena está a la vista.
 */
export function mantenerViva(escena, { alRendirse }) {
  let pedido = 0, antes = 0, vista = true, rendida = false, suma = 0, n = -20;
  const cuadro = ahora => {
    pedido = requestAnimationFrame(cuadro);
    const dt = (ahora - antes) / 1000; antes = ahora;
    if (dt > .25 || dt <= 0) { escena.paso(.016); escena.pintar(); return; }
    escena.paso(dt); escena.pintar();
    if (++n > 0) suma += dt;
    if (n < MUESTRA) return;
    const cuadros = n / suma; suma = 0; n = 0;
    if (cuadros >= CUADROS_META) return;
    if (escena.bajarCalidad()) n = -20;
    else if (cuadros < CUADROS_MINIMO) rendirse();
  };
  const revisar = () => {
    const corre = vista && !document.hidden && !rendida && !document.querySelector('dialog[open]');
    if (corre && !pedido) { antes = performance.now(); n = -20; suma = 0; pedido = requestAnimationFrame(cuadro); }
    if (!corre && pedido) { cancelAnimationFrame(pedido); pedido = 0; }
  };
  const rendirse = () => { rendida = true; revisar(); alRendirse(); };

  document.addEventListener('visibilitychange', revisar);
  // Lo avisa quien abre o cierra una ventana que tapa la escena.
  document.addEventListener('tapar', revisar);
  escena.lienzo.addEventListener('webglcontextlost', rendirse);
  addEventListener('pointermove', e => { if (pedido && e.pointerType === 'mouse') escena.mover(e.clientX, e.clientY); }, { passive: true });
  addEventListener('pointerdown', e => {
    const son = pedido && !e.target.closest('a, button, input, label, summary') && escena.tocar(e.clientX, e.clientY);
    if (son) suena(son.nombre, ladoDe(e.clientX), son);
  }, { passive: true });
  revisar();
  // Se pudo perder entre que quedó lista y este momento, cuando nadie la oía.
  if (escena.gl.isContextLost()) rendirse();
  return si => { if (si !== vista) { vista = si; revisar(); } };
}

/**
 * Descarga y enciende la escena cuando la página ya terminó lo suyo. Devuelve null si no se puede o la persona pidió menos movimiento.
 * `mientras` corre a la par, para adelantar lo que la escena va a necesitar.
 */
export async function encenderEscena(lienzo, mientras) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return null;
  if (document.readyState !== 'complete') await new Promise(r => addEventListener('load', r, { once: true }));
  await new Promise(r => (window.requestIdleCallback ?? setTimeout)(r));
  mientras();
  const { Escena } = await import('../escena/escena.js');
  return Escena.encender(lienzo, { calidad: matchMedia('(pointer: coarse)').matches ? 1 : 0 }).catch(() => null);
}
