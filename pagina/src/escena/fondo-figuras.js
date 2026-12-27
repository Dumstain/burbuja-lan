// Lo que el agua trae de fuera: los íconos de las perlas y las hojas de cuadros de los peces.
import { pedir } from './pedir.js';

// En la cuadrícula de 24 y con el trazo redondo de los íconos de la aplicación (crates/app/src/iconos.rs). El control es el suyo;
// carpeta, monitor, impresora y base de datos no existen allá y siguen la misma regla.
const ICONOS = [
  'M8 6.800H16C19 6.800 20.500 9 21.200 12.800C21.800 16 21 18 19.300 18C17.500 18 16.900 15 15 15H9C7.100 15 6.500 18 4.700 18C3 18 2.200 16 2.800 12.800C3.500 9 5 6.800 8 6.800ZM8.400 9.400V12.400M6.900 10.900H9.900M14.900 9.900h.01M17.100 11.900h.01',
  'M3.400 17V7.200Q3.400 5 5.600 5H9.200L11.400 7.600H18.400Q20.600 7.600 20.600 9.800V17Q20.600 19.200 18.400 19.200H5.600Q3.400 19.200 3.400 17ZM3.400 11.200H20.600',
  'M6 4.400H18Q20.800 4.400 20.800 7.200V12.800Q20.800 15.600 18 15.600H6Q3.200 15.600 3.200 12.800V7.200Q3.200 4.400 6 4.400ZM12 15.600V19.800M8.200 19.800H15.800',
  'M7 8.600V4.200H17V8.600M7 17H5.800Q3.400 17 3.400 14.600V11Q3.400 8.600 5.800 8.600H18.200Q20.600 8.600 20.600 11V14.600Q20.600 17 18.200 17H17M7 13.800H17V20.200H7Z',
  'M4.800 6.400C4.800 2.900 19.200 2.900 19.200 6.400C19.200 9.900 4.800 9.900 4.800 6.400V17.600C4.800 21.100 19.200 21.100 19.200 17.600V6.400M4.800 12C4.800 15.500 19.200 15.500 19.200 12',
];
const LADO = 128;

export function dibujarIconos() {
  const c = Object.assign(document.createElement('canvas'), { width: LADO * ICONOS.length, height: LADO }), x = c.getContext('2d');
  Object.assign(x, { strokeStyle: '#fff', lineWidth: 1.9, lineCap: 'round', lineJoin: 'round' });
  ICONOS.forEach((trazo, i) => { x.setTransform(LADO / 24, 0, 0, LADO / 24, i * LADO, 0); x.stroke(new Path2D(trazo)); });
  return c;
}

// Los peces nadando, vistos de perfil hacia la derecha (`herramientas/arte/peces.py`). Cada hoja se lee de izquierda a derecha y de arriba abajo, y el último cuadro empalma con el primero.
const HOJAS = {
  pez: { url: new URL('../arte/pez-nado.webp', import.meta.url), cuadros: 16, columnas: 4, ancho: 320, alto: 240 },
  pececito: { url: new URL('../arte/pececito-nado.webp', import.meta.url), cuadros: 12, columnas: 4, ancho: 160, alto: 80 },
};

/** Trae una hoja: avisa sus medidas con `abrir` y luego entrega cuadro por cuadro con `poner(imagen, i)`. */
export async function traerHoja(nombre, abrir, poner) {
  const hoja = HOJAS[nombre], entera = await createImageBitmap(await pedir(hoja.url), { premultiplyAlpha: 'premultiply' });
  abrir(hoja);
  for (let i = 0; i < hoja.cuadros; i++) {
    const cuadro = await createImageBitmap(entera, i % hoja.columnas * hoja.ancho, Math.floor(i / hoja.columnas) * hoja.alto, hoja.ancho, hoja.alto, { premultiplyAlpha: 'premultiply' });
    // Uno por cuadro de pantalla, para no detener a quien va bajando.
    await new Promise(requestAnimationFrame);
    poner(cuadro, i); cuadro.close();
  }
  entera.close();
}
