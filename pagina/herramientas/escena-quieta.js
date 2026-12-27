// Un momento del recorrido, quieto, para tomarle foto. Parámetros: estado, arriba, abajo, noche, sin=a,b,c, antes, avanza (s).
import { Escena } from '../src/escena/escena.js';
import { Escenario } from '../src/escena/estados.js';

const q = new URLSearchParams(location.search), lienzo = document.getElementById('lienzo');
const marco = { ancho: innerWidth, alto: innerHeight, arriba: +(q.get('arriba') ?? 0), abajo: +(q.get('abajo') ?? innerHeight) };
const e = window.escena = await Escena.encender(lienzo, { calidad: 0, quieta: true });
const escenario = new Escenario(e);
escenario.ir(q.get('estado'), marco, q.has('noche') ? +q.get('noche') : undefined);
await escenario.retratados;
for (const id of (q.get('sin') ?? '').split(',').filter(Boolean)) { e.burbujas.delete(id); }
e.t = 31; e.salpica.edad = 9;
e.pintar();
window.lista = true;
