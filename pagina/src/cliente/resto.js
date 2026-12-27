// «Lo demás lo hace Burbuja»: cada trámite espera en una burbuja empañada; al bajar, revienta y queda lo que el programa hace en su lugar.
import { suena, ladoDe } from './suena.js';

const LINEA = 64;       // % del alto de la ventana: ahí revienta
const ENTRE = 350;      // ms entre una y otra
const PACIENCIA = 1200; // ms a la vista sin llegar a la línea: revienta de todos modos, para que nadie se quede esperando el texto
const HINCHA = 160;     // ms; lo mismo que en estilo.css

export function cuidarResto() {
  const lista = document.querySelector('.resto ol');
  if (matchMedia('(prefers-reduced-motion: reduce), (forced-colors: active), (max-height: 320px)').matches) return;

  const formadas = new Set();
  let turno = 0;
  const formar = li => {
    if (formadas.has(li)) return;
    formadas.add(li);
    const ya = performance.now();
    setTimeout(reventar, Math.max(0, turno - ya), li);
    turno = Math.max(turno, ya) + ENTRE;
  };
  const enLinea = new IntersectionObserver(v => { for (const p of v) if (p.isIntersecting) { enLinea.unobserve(p.target); formar(p.target.closest('li')); } }, { rootMargin: `0% 0% -${100 - LINEA}%`, threshold: .5 });
  const aLaVista = new IntersectionObserver(v => { for (const p of v) if (p.isIntersecting) { aLaVista.unobserve(p.target); setTimeout(formar, PACIENCIA, p.target.closest('li')); } }, { threshold: .5 });

  for (const li of lista.children) {
    // Lo que ya se está viendo, o quedó más arriba, se queda en su final.
    if (li.getBoundingClientRect().top < innerHeight) continue;
    const vaho = document.createElement('span');
    vaho.className = 'vaho'; vaho.ariaHidden = 'true'; vaho.textContent = li.querySelector('s').textContent;
    vaho.addEventListener('click', () => reventar(li));
    li.querySelector('.objeto').append(vaho);
    li.classList.add('espera');
    enLinea.observe(vaho); aLaVista.observe(vaho);
  }
}

function reventar(li) {
  if (!li.classList.contains('espera')) return;
  // Primero se ve el texto; lo demás es adorno.
  li.classList.remove('espera');
  const vaho = li.querySelector('.vaho');
  setTimeout(() => {
    // Se mide hasta ahora: mientras se hinchaba, la página siguió bajando.
    const { left, top, width, height } = vaho.getBoundingClientRect(), r = vaho.offsetWidth / 2, x = left + width / 2, y = top + height / 2;
    vaho.remove();
    if (y < -r || y > innerHeight + r) return;
    suena('reventar', ladoDe(x), { tono: 1.12, fuerza: .7 });
    document.dispatchEvent(new CustomEvent('gotas', { detail: { x, y, r } }));
  }, HINCHA);
}
