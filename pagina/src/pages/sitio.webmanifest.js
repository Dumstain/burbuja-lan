import { NOMBRE } from '../datos/sitio.js';

const icono = (nombre, lado, mas) => ({ src: `/${nombre}.png`, sizes: `${lado}x${lado}`, type: 'image/png', ...mas });
const manifiesto = {
  name: NOMBRE, short_name: 'Burbuja', start_url: '/', display: 'browser', background_color: '#bfe6f6', theme_color: '#8fd0f2',
  icons: [icono('icono-192', 192), icono('icono-512', 512), icono('icono-512-lleno', 512, { purpose: 'maskable' })],
};

export const GET = () => new Response(JSON.stringify(manifiesto), { headers: { 'Content-Type': 'application/manifest+json' } });
