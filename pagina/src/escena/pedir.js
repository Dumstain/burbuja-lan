// Lo que la escena baja de fuera: las fotos de la gente y las hojas de los peces.

/** Un tropiezo de la red no deja a nadie sin foto: insiste dos veces, a estos milisegundos. */
const ESPERAS = [800, 2400];

/** El archivo, pedido sin prisa: no le quita lugar a nada ni retrasa el final de la carga. Si tampoco llega insistiendo, falla. */
export async function pedir(url) {
  for (let vez = 0; ; vez++) {
    try {
      const r = await fetch(url, { priority: 'low' });
      if (!r.ok) throw new Error(`${url}: ${r.status}`);
      return await r.blob();
    } catch (e) {
      if (vez === ESPERAS.length) throw e;
      await new Promise(ok => setTimeout(ok, ESPERAS[vez]));
    }
  }
}
