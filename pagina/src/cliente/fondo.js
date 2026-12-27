// Enciende el agua por dentro antes de llegar al mar, le pasa las medidas de la página y la cuida.
// La página pone `<canvas id="fondo">` como hija de `.mar`, que tiene posición relativa; sus partes dejan el contenido por encima del lienzo.
import { mantenerViva } from './viva.js';

const LEIDO = '.parte > .dicho > *, li > .dicho, .parte > h2, .recetas, .manifiesto, .dibujo, .preguntas > div, .conexion-texto';

/** Medidas de `.mar` en px de la página. Usa offset y no rectángulos: las ventanas suben y se inclinan al asomarse. */
export function medirMar(mar, puntos) {
  const sitio = el => {
    let x = 0, y = 0;
    for (let n = el; n && n !== mar; n = n.offsetParent) { x += n.offsetLeft; y += n.offsetTop; }
    return { x, y, ancho: el.offsetWidth, alto: el.offsetHeight };
  };
  // Lo que ocupan las letras, que suele ser menos que su caja; el manifiesto trae más, pero se recorre por dentro.
  const { left, top } = mar.getBoundingClientRect(), tramo = document.createRange();
  const letras = el => { tramo.selectNodeContents(el); const r = tramo.getBoundingClientRect(), caja = el.getBoundingClientRect(); return [r.left - left, r.top - top, r.right - left, Math.min(r.bottom, caja.bottom) - top]; };
  const filo = mar.querySelector('.loma .filo'), altoLoma = filo?.ownerSVGElement.clientHeight ?? 0, largo = filo?.getTotalLength();
  const alturas = new Float32Array(puntos).map((_, i) => (filo ? filo.getPointAtLength(largo * i / (puntos - 1)).y / 60 * altoLoma : 0));
  const aguas = [...mar.children].flatMap(parte => {
    const { y, alto } = sitio(parte), colores = [...getComputedStyle(parte).backgroundImage.matchAll(/rgba?\(([^)]+)\)\s*([\d.]+)?/g)];
    return colores.map(([, c, donde], i) => ({ y: y + alto * (donde ? donde / 100 : i / (colores.length - 1 || 1)), color: c.split(',').slice(0, 3).map(n => n / 255) }));
  });
  return {
    ancho: mar.clientWidth, alto: mar.clientHeight, alturas, aguas, caida: sitio(mar.querySelector('.caida')),
    corriente: [...mar.querySelectorAll('.objeto')].map(el => { const { x, y, ancho, alto } = sitio(el); return { x: x + ancho / 2, y: y + alto / 2 }; }),
    obstaculos: [...mar.querySelectorAll('[data-obstaculo]')].map(el => ({ ...sitio(el), radio: parseFloat(getComputedStyle(el).borderTopLeftRadius) })),
    textos: [...mar.querySelectorAll(LEIDO)].map(letras).filter(t => t[2] > t[0]),
    sitio,
  };
}

export function cuidarFondo() {
  const lienzo = document.getElementById('fondo'), mar = lienzo?.closest('.mar');
  // En contraste alto el mar es el fondo liso de la persona y el lienzo no se ve: no hay nada que encender.
  if (!mar || matchMedia('(prefers-reduced-motion: reduce), (forced-colors: active)').matches) return;
  const ya = () => { cerca.disconnect(); clearTimeout(reloj); encender(lienzo, mar); };
  const cerca = new IntersectionObserver(partes => { if (partes.some(p => p.isIntersecting)) ya(); }, { rootMargin: '100% 0%' });
  // Prepararla detiene la página unos cuadros: mejor mientras se lee la portada que a medio camino.
  const reloj = setTimeout(ya, 4000);
  cerca.observe(mar);
}

async function encender(lienzo, mar) {
  const { Fondo, SOBRA, PUNTOS_ORILLA } = await import('../escena/fondo.js');
  const fondo = await Fondo.encender(lienzo, { calidad: matchMedia('(pointer: coarse)').matches ? 1 : 0 }).catch(() => null);
  if (!fondo) { lienzo.hidden = true; return; }
  Object.assign(lienzo.style, { position: 'absolute', inset: '0 auto auto 0', width: '100%', height: `calc(100lvh + ${SOBRA * 2}px)`, margin: 0 });

  let inicio = 0, sitio;
  const bajar = () => fondo.desplazar(scrollY - inicio);
  const medir = () => { const m = medirMar(mar, PUNTOS_ORILLA); sitio = m.sitio; inicio = mar.getBoundingClientRect().top + scrollY; bajar(); fondo.medir(m); };
  // La primera medida la pide el propio observador, en su cuadro.
  await new Promise(lista => { const talla = new ResizeObserver(() => { medir(); lista(); }); for (const el of [mar, document.body, lienzo]) talla.observe(el); });
  addEventListener('scroll', bajar, { passive: true });

  const ver = mantenerViva(fondo, { alRendirse: () => { lienzo.hidden = true; } });
  new IntersectionObserver(v => ver(v.at(-1).isIntersecting)).observe(mar);
  document.addEventListener('gotas', ({ detail: { x, y, r } }) => { bajar(); fondo.salpicar(x, y, r); });
  const asoma = new IntersectionObserver(v => { for (const p of v) if (p.isIntersecting) fondo.rafaga(sitio(p.target)); }, { threshold: .3 });
  for (const v of mar.querySelectorAll('.marco')) asoma.observe(v);
}
