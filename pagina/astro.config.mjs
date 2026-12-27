import { defineConfig, passthroughImageService } from 'astro/config';
import { SITIO } from './src/datos/sitio.js';
import { problemasParaPublicar } from './src/datos/comprobar.js';

if (process.env.PUBLICAR === '1') {
  const males = problemasParaPublicar();
  if (males.length) throw new Error(`Todavía no se puede publicar:\n- ${males.join('\n- ')}`);
}

export default defineConfig({
  site: SITIO,
  i18n: { locales: ['es', 'en'], defaultLocale: 'es', routing: { prefixDefaultLocale: false } },
  image: { service: passthroughImageService() },
  // /a y /u salen como archivo (a.html): así no hay una redirección de por medio.
  build: { format: 'preserve', inlineStylesheets: 'never' },
  // La CSP no admite nada incrustado: todo va en archivos.
  vite: { build: { assetsInlineLimit: 0 } },
  devToolbar: { enabled: false },
});
