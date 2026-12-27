// Qué computadora es y cómo mandarle esta página a la PC. Lo usan el inicio y las páginas de enlace.
const agente = navigator.userAgent;
// En un teléfono o una Mac (un iPad dice ser una) no hay nada que bajar ni que abrir: ahí se ofrece mandarse la dirección a la PC.
document.documentElement.dataset.equipo = /Android|iPhone|iPad|Mobile|Macintosh/.test(agente) ? 'telefono' : /Linux|X11/.test(agente) ? 'linux' : 'windows';

export async function copiar(texto) { try { await navigator.clipboard.writeText(texto); return true; } catch { return false; } }

/** El botón dice un momento que ya quedó. */
export function responder(boton) {
  const normal = boton.dataset.normal ??= boton.textContent;
  boton.textContent = boton.dataset.copiado;
  setTimeout(() => { boton.textContent = normal; }, 2000);
}

/**
 * Los botones «Mandármelo a la PC»: abren la hoja de compartir o copian la dirección. Junto a cada uno va el renglón (`role="status"`) que
 * dice cómo quedó. El de la barra no lo tiene: contesta el propio botón y, si no se pudo copiar, se sube a leer el de la portada.
 */
export function cuidarMandar(direccion) {
  for (const boton of document.querySelectorAll('[data-mandar]')) boton.addEventListener('click', async () => {
    const url = direccion(), { titulo: title, texto: text } = boton.dataset;
    if (navigator.share) {
      try { await navigator.share({ title, ...(text && { text }), url }); return; } catch (e) { if (e.name === 'AbortError') return; }
    }
    const listo = await copiar(url), suyo = boton.parentElement.querySelector('[role="status"]'), aviso = suyo ?? document.getElementById('mandado');
    if (listo && !suyo) { responder(boton); return; }
    const { copiado, noCopiado } = aviso.dataset;
    aviso.textContent = listo ? copiado : noCopiado.replace('{direccion}', url);
    if (!suyo) scrollTo(0, 0);
  });
}
