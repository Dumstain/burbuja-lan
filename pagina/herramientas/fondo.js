// Mesa de pruebas del agua por dentro. Sin parámetros se comporta como en la página. Con `t` queda quieta, para retratar siempre lo mismo:
// ?t=12 (segundos que lleva) &y=900 (px dentro del mar) o &en=caida&d=.5 (una parte y cuánto de ella ya pasó por media ventana) &calidad=0
import { cuidarFondo, medirMar } from '../src/cliente/fondo.js';

const q = new URLSearchParams(location.search), lienzo = document.getElementById('fondo'), mar = lienzo.parentElement;

const { Fondo, SOBRA, PUNTOS_ORILLA } = await import('../src/escena/fondo.js');

if (!q.has('t')) {
  // Igual que en la página, pero deja el motor a la mano para medirlo.
  const encender = Fondo.encender;
  Fondo.encender = async (...a) => (window.fondo = await encender(...a));
  cuidarFondo();
} else {
  const fondo = window.fondo = await Fondo.encender(lienzo, { calidad: +(q.get('calidad') ?? 0), semilla: +(q.get('semilla') ?? 7) });
  Object.assign(lienzo.style, { position: 'absolute', inset: '0 auto auto 0', width: '100%', height: `calc(100lvh + ${SOBRA * 2}px)`, margin: 0 });
  await document.fonts.ready;
  const m = medirMar(mar, PUNTOS_ORILLA), parte = q.has('en') && m.sitio(mar.querySelector('.' + q.get('en')));
  const y = parte ? parte.y + parte.alto * +(q.get('d') ?? .5) - innerHeight / 2 : +(q.get('y') ?? 0);
  /** Avanza `s` segundos con la página en `y`; si venía de otro lado, baja hasta ahí en el camino. */
  window.avanza = (s, hasta = y) => {
    const n = Math.max(1, Math.round(s * 60)), de = fondo.baja;
    for (let i = 1; i <= n; i++) { fondo.desplazar(de + (hasta - de) * Math.min(1, i / Math.min(n, 70))); fondo.paso(1 / 60); }
    scrollTo({ top: mar.offsetTop + hasta, behavior: 'instant' }); fondo.pintar();
  };
  fondo.desplazar(y - innerHeight * (parte ? 1.2 : 0)); fondo.medir(m);
  window.avanza(+q.get('t'));
  window.lista = true;
}
