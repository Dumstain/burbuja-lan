import { cuidarVideos } from './video.js';
import { cuidarCine } from './cine.js';
import { recorrer } from './recorrido.js';
import { cuidarFondo } from './fondo.js';
import { cuidarResto } from './resto.js';
import { suena, ladoDe } from './suena.js';
import { copiar, responder, cuidarMandar } from './equipo.js';

cuidarMandar(() => location.origin + location.pathname);

const avisoHuella = document.getElementById('huella-copiada');
for (const boton of document.querySelectorAll('[data-copiar]')) {
  boton.hidden = !navigator.clipboard;
  boton.addEventListener('click', async () => {
    if (!await copiar(boton.dataset.copiar)) return;
    responder(boton);
    avisoHuella.textContent = boton.dataset.copiado;
    setTimeout(() => { avisoHuella.textContent = ''; }, 2000);
  });
}
// Con el teclado se puede salir de la hoja: se cierra, para que el foco no ande detrás de ella.
const hoja = document.getElementById('huellas');
hoja.addEventListener('toggle', e => { if (e.newState === 'open') suena('hoja'); });
hoja.addEventListener('focusout', e => { if (e.relatedTarget && !hoja.contains(e.relatedTarget)) hoja.hidePopover(); });

// «Sonido»: apagado de fábrica. Hasta el primer toque no se pide ni el código ni un solo audio.
const sonido = document.getElementById('sonido');
sonido.addEventListener('click', async () => {
  const si = sonido.getAttribute('aria-pressed') !== 'true';
  sonido.setAttribute('aria-pressed', si);
  (await import('./sonido.js')).sonar(si);
});
addEventListener('click', e => { if (e.target.closest('a, button:not(#sonido), summary')) suena('gota', e.clientX ? ladoDe(e.clientX) : 0); });
// El faro suena desde donde está: una gota más aguda cuando se enciende y otra más honda cuando baja la luz.
addEventListener('change', e => {
  if (e.target.name !== 'camino') return;
  const { right } = document.querySelector('.maqueta').getBoundingClientRect(), enciende = e.target.value === 'oculto';
  suena('gota', ladoDe(right), { tono: enciende ? 1.19 : .84 });
});

// Un objeto que no llega se quita: su renglón se ve completo sin él. Pudo fallar antes de llegar aquí.
for (const img of document.querySelectorAll('.objeto img, .sirve dt img')) if (img.complete && !img.naturalWidth) img.remove(); else img.addEventListener('error', () => img.remove());

cuidarVideos();
cuidarCine();
cuidarResto();
cuidarFondo();
recorrer();
