import { SITIO } from '../datos/sitio.js';
import { TEXTOS } from '../textos/index.js';

const rutas = Object.values(TEXTOS).map(t => ({ idioma: t.idioma, url: new URL(t.ruta, SITIO).href }));
const alternas = [...rutas, { idioma: 'x-default', url: rutas[0].url }]
  .map(r => `    <xhtml:link rel="alternate" hreflang="${r.idioma}" href="${r.url}"/>`).join('\n');

export const GET = () => new Response(`<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${rutas.map(r => `  <url>\n    <loc>${r.url}</loc>\n${alternas}\n  </url>`).join('\n')}
</urlset>
`, { headers: { 'Content-Type': 'application/xml; charset=utf-8' } });
