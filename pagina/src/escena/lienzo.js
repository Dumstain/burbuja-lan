// Lo que comparten la escena y el agua para no detener la página.
const pausa = ms => new Promise(r => setTimeout(r, ms));

/** Compila los programas de uno en uno, con un respiro entre ellos: todos de un jalón detienen la página un cuarto de segundo la primera vez.
 *  Falla si la gráfica se pierde mientras tanto: el lienzo ya no va a pintar y quien lo pidió deja la imagen fija. */
export async function compilar(gl, programas) {
  const paralelo = gl.getExtension('KHR_parallel_shader_compile');
  for (const { p, vs, fs } of programas) {
    const partes = [];
    for (const [tipo, codigo] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const s = gl.createShader(tipo); gl.shaderSource(s, codigo); gl.compileShader(s); gl.attachShader(p, s); partes.push(s);
    }
    gl.linkProgram(p);
    do await pausa(32); while (paralelo && !gl.isContextLost() && !gl.getProgramParameter(p, paralelo.COMPLETION_STATUS_KHR));
    if (gl.isContextLost()) throw new Error('gráfica perdida');
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error([gl.getProgramInfoLog(p), ...partes.map(s => gl.getShaderInfoLog(s))].join('\n'));
  }
}

/** Tamaño del lienzo en px, sin preguntárselo a la página en cada cuadro: leerlo la obliga a acomodarse. Se vuelve a leer cuando algo cambia. */
export function tamano(lienzo) {
  let v = null; const olvida = () => { v = null; };
  new ResizeObserver(olvida).observe(lienzo); addEventListener('resize', olvida);
  return () => v ??= { w: lienzo.clientWidth || 1, h: lienzo.clientHeight || 1 };
}
