import { SITIO } from '../datos/sitio.js';

export const GET = () => new Response(`User-agent: *\nAllow: /\n\nSitemap: ${SITIO}/sitemap.xml\n`, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
