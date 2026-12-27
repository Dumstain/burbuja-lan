// Fotos fijas de la escena para juzgar el dibujo. Uso: node herramientas/foto-escena.mjs carpeta [ancho] [alto]
import { abrirNavegador, servir, espera, RAIZ } from './navegador.mjs';
import { join } from 'node:path';
const [,, salida = 'fotos', an = '1180', al = '760', filtro = ''] = process.argv;
const s = await servir(RAIZ), n = await abrirNavegador();
try {
  for (const [nombre, q] of [['casa-dia', 'modo=casa'], ['casa-noche', 'modo=casa&noche=1'], ['sala-dia', 'modo=sala'], ['sala-noche', 'modo=sala&noche=1&golpe=1']]) {
    if (filtro && !nombre.includes(filtro)) continue;
    const p = await n.pagina(+an, +al, 1);
    await p.ir(`${s.url}herramientas/prueba-escena.html?${q}`);
    for (let i = 0; i < 80 && !(await p.js('window.listo===true')) && !p.errores.length; i++) await espera(100);
    await espera(150);
    await p.foto(join(salida, nombre + '.png'));
    const gpu = await p.js(`(()=>{const g=window.e?.gl;const x=g?.getExtension('WEBGL_debug_renderer_info');return x?g.getParameter(x.UNMASKED_RENDERER_WEBGL):'?'})()`);
    console.log(nombre, gpu, p.errores.length ? '\n  ' + p.errores.join('\n  ').slice(0, 1800) : 'sin errores');
  }
} finally { await n.cerrar(); s.cerrar(); }
