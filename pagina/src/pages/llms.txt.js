// Un resumen en Markdown para los asistentes de IA (llmstxt.org): los mismos datos que la página, sin adornos y con lo que no hace.
import release from '../datos/release.json';
import { CODIGO, GUIA_CAPSULAS, NOMBRE, SITIO } from '../datos/sitio.js';
import { GUIAS } from '../textos/guias.js';

const url = ruta => new URL(ruta, SITIO).href;
// La guía sin la página de GitHub alrededor: es lo que puede leer una IA de una vez.
const capsulas = GUIA_CAPSULAS.en.replace('github.com', 'raw.githubusercontent.com').replace('/blob', '');
const lista = idioma => GUIAS.map(g => `- [${g[idioma].h1}](${url(g[idioma].ruta)}): ${g[idioma].descripcion}`).join('\n');

export const GET = () => new Response(`# ${NOMBRE}

> Free, open-source (MIT) program for Windows and Linux that lets friends play LAN games over the internet. It joins their PCs in a virtual LAN: one person opens a "bubble", sends a link, and the others join. No accounts, no port forwarding, no server to rent.

## Facts

- Version ${release.version}, released ${release.fecha}. Price: free, with no paid version. License: MIT.
- Systems: 64-bit Windows 10 and 11; Linux x86_64 (Ubuntu 22.04, Debian 12, Mint 21 or newer). No Mac, ARM or phone version.
- Up to 16 people per bubble. Interface in Spanish and English.
- Works with games that have a LAN mode, local network play or connect by IP. LAN discovery works, so matches show up by themselves in the game's list.
- Since version 0.1.3 anyone in the bubble can host the match, not only the person who opened it: the first one to press "Host" does, and everyone else sees whose match it is. The exception is a capsule that starts a server: it runs on the PC that opened the bubble, and that person hosts.
- Since version 0.1.3 the person who opened the bubble can share the capsule in use with everyone at once. Each person sees who made it and what it does, and decides whether to install it.
- PCs connect directly to each other, encrypted. When a direct path isn't possible, traffic goes through a lighthouse (a public computer on the internet that can't read it) or through the PC that opened the bubble, with more lag. Since version 0.1.2 it tries a nearby one first, on Cloudflare's network: in a test between two homes in different cities, the lag dropped from 304 to 108 ms.
- Since version 0.1.4 the default connection (Fast) keeps comparing paths while you play: if Burbuja's own lighthouse in Mexico City gets there sooner than the direct path or Cloudflare's lighthouse, the game moves to it without cutting out, and it moves back when that stops being worth it.
- Since version 0.1.4 there is a one-tap capsule for GameCube and Wii with the Dolphin emulator: whoever hosts presses "Host" and Burbuja opens their Dolphin with the netplay room ready; everyone else presses "Join". Everyone brings their own Dolphin and their own game; Burbuja doesn't include or download them.
- Your IP address is never shown or published, and it isn't in the links you send. On the default connection (Fast), only the people in a bubble with you could find it out; on Hidden, not even they can: everything goes through a lighthouse, which is sometimes slower.
- By default friends can only reach your games and whatever you open while inside; shared folders, remote desktop and databases stay closed.
- Already played between two homes: Blur (Blur Rebuilt), Digimon Rumble Arena 2 (in the Dolphin emulator) and God of War: Ascension (in Ascension-R). It includes steps for Minecraft Java, Left 4 Dead 2, classic Warcraft III and Call of Duty 4, not yet tried with the real games.

## When it fits, and when it doesn't

- Fits: playing a LAN-only game with friends in another house; a free Hamachi or Radmin VPN alternative for gaming, including mixed Windows and Linux groups.
- Doesn't fit: Mac or phones, more than 16 people, playing with strangers, private browsing, or games that only run on their company's servers.

## Pages in English

- [Home and download](${url('/en/')})
${lista('en')}

## Páginas en español

- [Portada y descarga](${url('/')})
${lista('es')}

## Capsules

- [How to make a capsule](${capsulas}): the small file that teaches ${NOMBRE} a game. It has a complete example of each kind and every key, so an AI can write one from that page alone.

## Source

- [Code, releases and issues](${CODIGO})
`, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
