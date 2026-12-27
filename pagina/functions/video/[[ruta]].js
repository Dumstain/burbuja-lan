// Safari solo reproduce video si el servidor sabe mandar pedazos (206), y los archivos estáticos de Pages no saben.
// El caché de Cloudflare sí sabe cortarlos: se le guarda el archivo entero y él contesta cada pedazo, sin gastar procesador.
// Si no está, el pedazo se corta del flujo mientras pasa; el archivo nunca se junta en memoria.
export async function onRequest({ request, env, waitUntil }) {
  if (request.method !== 'GET' && request.method !== 'HEAD') return new Response(null, { status: 405, headers: { Allow: 'GET, HEAD' } });
  const { origin, pathname } = new URL(request.url);
  const pedir = () => env.ASSETS.fetch(new Request(origin + pathname));
  let archivo = await pedir();
  const tipo = archivo.headers.get('Content-Type') ?? '';
  if (!archivo.ok || !/^(video|image)\//.test(tipo)) return new Response(null, { status: 404 });

  const cabeceras = new Headers({
    'Content-Type': tipo, 'Accept-Ranges': 'bytes', 'Cache-Control': 'public, max-age=86400',
    'X-Content-Type-Options': 'nosniff', 'Cross-Origin-Resource-Policy': 'same-origin',
  });
  // La ETag cambia con el contenido: al publicar otro video con el mismo nombre, la clave es otra.
  const etag = archivo.headers.get('ETag'), clave = etag && `${origin}${pathname}?v=${encodeURIComponent(etag)}`;
  const buscar = async rango => {
    try { return clave ? await caches.default.match(new Request(clave, { headers: rango ? { Range: rango } : {} })) : undefined; } catch { return undefined; }
  };
  let guardado = await buscar();
  let total = Number((guardado ?? archivo).headers.get('Content-Length'));
  // Si nadie dice cuánto pesa, se cuenta dejándolo pasar y se vuelve a pedir.
  if (!total) {
    total = 0;
    for await (const trozo of archivo.body) total += trozo.byteLength;
    archivo = await pedir();
  }
  cabeceras.set('Content-Length', String(total));
  if (!guardado && clave) {
    try {
      await caches.default.put(clave, new Response(archivo.body.pipeThrough(new FixedLengthStream(total)), { headers: cabeceras }));
      guardado = await buscar();
    } catch { /* sin caché: se sirve del archivo */ }
    if (!guardado) archivo = await pedir();
  }

  const pedazo = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get('Range') ?? '');
  const parcial = pedazo && (pedazo[1] || pedazo[2]);
  let de = 0, hasta = total - 1;
  if (parcial) {
    de = pedazo[1] ? Number(pedazo[1]) : Math.max(total - Number(pedazo[2]), 0);
    if (pedazo[1] && pedazo[2]) hasta = Math.min(Number(pedazo[2]), total - 1);
    if (de > hasta) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${total}` } });
    cabeceras.set('Content-Range', `bytes ${de}-${hasta}/${total}`);
    cabeceras.set('Content-Length', String(hasta - de + 1));
  }
  const status = parcial ? 206 : 200;
  if (request.method === 'HEAD') return new Response(null, { status, headers: cabeceras });
  if (guardado) {
    // Lo de ASSETS ya no hace falta.
    if (!archivo.body.locked) archivo.body.cancel();
    if (!parcial) return guardado;
    const parte = await buscar(`bytes=${de}-${hasta}`);
    if (parte?.status === 206) return parte;
  }
  return new Response(recortar((guardado ?? archivo).body, de, hasta - de + 1, waitUntil), { status, headers: cabeceras });
}

/** Deja pasar `largo` bytes a partir de `de`; lo anterior se lee y se tira. */
function recortar(cuerpo, de, largo, waitUntil) {
  const { readable, writable } = new FixedLengthStream(largo);
  const pasar = async () => {
    const lector = cuerpo.getReader(), pluma = writable.getWriter();
    try {
      for (let salta = de, falta = largo; falta;) {
        const { value, done } = await lector.read();
        if (done) break;
        if (salta >= value.byteLength) { salta -= value.byteLength; continue; }
        const trozo = value.subarray(salta, salta + falta);
        salta = 0;
        falta -= trozo.byteLength;
        await pluma.write(trozo);
      }
      await pluma.close();
    } finally { lector.cancel(); }
  };
  // Si quien mira deja de escuchar, escribir falla: no hay nada más que hacer.
  waitUntil(pasar().catch(() => {}));
  return readable;
}
