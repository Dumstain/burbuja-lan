// Quien provoca un sonido avisa y ya; si «Sonido» está apagado nadie escucha. `lado` va de -1 (izquierda) a 1 (derecha).
// `tono` (1 es como se grabó, 2 una octava arriba) y `fuerza` (de 0 a 1) son para el mismo sonido en chico.
export const suena = (nombre, lado = 0, { tono = 1, fuerza = 1 } = {}) => document.dispatchEvent(new CustomEvent('suena', { detail: { nombre, lado: Math.min(1, Math.max(-1, lado)), tono, fuerza } }));
export const ladoDe = x => x / innerWidth * 2 - 1;
