import release from '../datos/release.json';
import { SITIO } from '../datos/sitio.js';
import { GUIAS, REVISADAS } from '../textos/guias.js';
import { TEXTOS } from '../textos/index.js';

// Cada página va con su par en el otro idioma.
const portada = Object.fromEntries(Object.values(TEXTOS).map(t => [t.idioma, t.ruta]));
const paginas = [[release.fecha, portada], ...GUIAS.map(g => [REVISADAS, { es: g.es.ruta, en: g.en.ruta }])];
const url = ruta => new URL(ruta, SITIO).href;
const renglones = ([fecha, rutas]) => {
  const alternas = [...Object.entries(rutas), ['x-default', rutas.es]].map(([idioma, ruta]) => `    <xhtml:link rel="alternate" hreflang="${idioma}" href="${url(ruta)}"/>`).join('\n');
  return Object.values(rutas).map(ruta => `  <url>\n    <loc>${url(ruta)}</loc>\n    <lastmod>${fecha}</lastmod>\n${alternas}\n  </url>`).join('\n');
};

export const GET = () => new Response(`<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${paginas.map(renglones).join('\n')}
</urlset>
`, { headers: { 'Content-Type': 'application/xml; charset=utf-8' } });
