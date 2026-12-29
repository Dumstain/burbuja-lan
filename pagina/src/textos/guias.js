// Guías para quien busca cómo jugar en LAN por internet y todavía no conoce Burbuja. Cada una contesta su pregunta desde el primer renglón.
// Los pasos de los juegos son los de sus cápsulas (crates/capsulas/incluidas). Lo que se dice de otros programas sale de sus sitios oficiales, con su fecha.
import release from '../datos/release.json';
import { AVISAR, CODIGO } from '../datos/sitio.js';
import { fechaLarga } from './index.js';

export const PUBLICADAS = '2026-12-27', REVISADAS = '2026-12-28';
const FUENTES = [['Hamachi', 'https://www.vpn.net/'], ['Radmin VPN', 'https://www.radmin-vpn.com/'], ['ZeroTier', 'https://www.zerotier.com/pricing/'], ['Tailscale', 'https://tailscale.com/pricing']]
  .map(([nombre, url]) => `<a href="${url}" rel="nofollow noopener">${nombre}</a>`).join(', ');
const tabla = (cabeza, filas) => `<div class="tabla"><table><thead><tr>${cabeza.map(c => `<th scope="col">${c}</th>`).join('')}</tr></thead><tbody>${filas.map(([a, ...b]) => `<tr><th scope="row">${a}</th>${b.map(c => `<td>${c}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
const MAPAS = [['Dead Center', 'c1m1_hotel'], ['Dark Carnival', 'c2m1_highway'], ['Swamp Fever', 'c3m1_plankcountry'], ['Hard Rain', 'c4m1_milltown_a'], ['The Parish', 'c5m1_waterfront'], ['The Passing', 'c6m1_riverbank'], ['The Sacrifice', 'c7m1_docks'],
  ['No Mercy', 'c8m1_apartment'], ['Crash Course', 'c9m1_alleys'], ['Death Toll', 'c10m1_caves'], ['Dead Air', 'c11m1_greenhouse'], ['Blood Harvest', 'c12m1_hilltop'], ['Cold Stream', 'c13m1_alpinecreek'], ['The Last Stand', 'c14m1_junkyard']]
  .map(([campana, mapa]) => [campana, `<code>map ${mapa}</code>`]);

// `imagen` es la del juego en juegos.json. `nueva`: su receta todavía no se prueba con el juego real, y la guía lo dice.
export const GUIAS = [
  {
    id: 'lan',
    es: {
      ruta: '/jugar-lan-por-internet',
      corto: 'Jugar en LAN por internet',
      titulo: 'Cómo jugar juegos LAN por internet con amigos, gratis',
      descripcion: 'Paso a paso para jugar en LAN con amigos que están en otra casa: qué es una red LAN virtual, qué necesitas y qué hacer si la partida no aparece.',
      h1: 'Cómo jugar juegos LAN por internet con tus amigos',
      entrada: 'Un juego en LAN solo encuentra partidas dentro de una misma red, la de tu casa. Para jugar con alguien que está en otra, hace falta un programa que junte las computadoras en una red LAN virtual. Burbuja LAN hace eso: es gratis, no pide cuentas y no tienes que abrir puertos.',
      cuerpo: `
<h2>Qué necesitas</h2>
<ul>
<li><strong>Un juego con modo LAN.</strong> En su menú dice LAN, red local o conectar por IP. Si solo se juega en los servidores de su compañía, una red virtual no lo cambia.</li>
<li><strong>La misma versión del juego</strong> en todas las computadoras, y los mismos mods si usan.</li>
<li><strong>Windows 10 u 11 de 64 bits, o Linux.</strong> Pueden mezclarse en la misma partida.</li>
</ul>
<h2>Paso a paso</h2>
<ol>
<li><strong>Descarguen Burbuja LAN,</strong> cada quien en su PC.</li>
<li><strong>Abre tu burbuja.</strong> Te pide permiso de administrador para crear la tarjeta de red virtual.</li>
<li><strong>Manda el enlace</strong> por WhatsApp, Discord o donde hablen. Quien lo toca entra a tu burbuja.</li>
<li><strong>Abran el juego.</strong> Elige uno en tu burbuja. Quien toque <strong>Alojar</strong> primero crea la partida en el modo LAN, y a los demás les aparece en la lista, como si estuvieran en la misma casa.</li>
</ol>
<p>Caben hasta 16 personas por burbuja. Al salir, la tarjeta de red se quita sola.</p>
<h2>Si la partida no aparece</h2>
<ul>
<li><strong>Cierra el juego y ábrelo otra vez</strong> con la burbuja ya abierta. Muchos juegos eligen la red al arrancar.</li>
<li><strong>Comparen la versión.</strong> Si no es la misma, la partida no sale en la lista o no deja entrar.</li>
<li><strong>Conéctate por IP</strong> si el juego lo permite. En la burbuja, toca a quien creó la partida y copia «Su dirección aquí».</li>
<li><strong>Apaga otras redes virtuales</strong> para probar. Burbuja funciona con Radmin VPN o Hamachi encendidos, pero así descartas una causa.</li>
</ul>
<h2>¿Va a ir lento?</h2>
<p>Las computadoras se conectan directo entre ellas siempre que se puede, así que el retraso es el que hay entre tu internet y el de tus amigos. Si no se puede ir directo, todo pasa por un faro, una computadora pública de internet que no puede leer lo que mandas, y hay más retraso. Primero busca uno cercano; si solo queda uno lejano, alcanza para juegos ligeros. Toca a esa persona y Burbuja te dice por dónde van.</p>
<h2>¿Es seguro?</h2>
<p>Tus amigos solo alcanzan tu juego y lo que abras estando dentro. Tus carpetas compartidas, tu impresora y el escritorio remoto quedan cerrados. Tu dirección de internet (IP) no es pública: Burbuja no la enseña ni la manda en el enlace. Aun así, es para jugar con gente de confianza, porque quien entra a tu burbuja podría averiguarla. Si no quieres eso, elige la conexión «Oculta, a veces más lenta» antes de entrar.</p>
<h2>Guías por juego</h2>
<ul>
<li><a href="/minecraft-lan">Cómo jugar Minecraft en LAN con amigos</a></li>
<li><a href="/left-4-dead-2-lan">Cómo jugar Left 4 Dead 2 en LAN</a></li>
<li><a href="/warcraft-3-lan">Cómo jugar Warcraft III en LAN</a></li>
<li><a href="/blur-lan">Cómo jugar Blur en LAN</a></li>
</ul>
<p>También tienen modo LAN Terraria, Stardew Valley, Factorio, Garry’s Mod, Counter-Strike: Source y FlatOut 2.</p>`,
    },
    en: {
      ruta: '/en/play-lan-games-online',
      corto: 'Play LAN games online',
      titulo: 'How to play LAN games online with friends, free',
      descripcion: 'Step by step: play LAN games over the internet with friends in another house. What a virtual LAN is, what you need, and what to do if the match doesn’t show up.',
      h1: 'How to play LAN games online with friends',
      entrada: 'A LAN game only finds matches inside the same network, the one in your home. To play with someone in another house, you need a program that joins your computers in a virtual LAN. Burbuja LAN does that: it’s free, it needs no accounts, and you don’t have to forward ports.',
      cuerpo: `
<h2>What you need</h2>
<ul>
<li><strong>A game with a LAN mode.</strong> Its menu says LAN, local network or connect by IP. If a game only runs on its company’s servers, a virtual network won’t change that.</li>
<li><strong>The same version of the game</strong> on every computer, and the same mods if you use any.</li>
<li><strong>64-bit Windows 10 or 11, or Linux.</strong> You can mix them in the same match.</li>
</ul>
<h2>Step by step</h2>
<ol>
<li><strong>Download Burbuja LAN,</strong> each of you on your own PC.</li>
<li><strong>Open your bubble.</strong> It asks for administrator permission to create the virtual network adapter.</li>
<li><strong>Send the link</strong> on WhatsApp, Discord or wherever you talk. Whoever taps it joins your bubble.</li>
<li><strong>Start the game.</strong> Pick one in your bubble. Whoever presses <strong>Host</strong> first creates the match in LAN mode, and it shows up in everyone else’s list, as if you were all in the same house.</li>
</ol>
<p>Up to 16 people fit in a bubble. When you leave, the network adapter goes away by itself.</p>
<h2>If the match doesn’t show up</h2>
<ul>
<li><strong>Close the game and start it again</strong> with the bubble already open. Many games pick their network when they start.</li>
<li><strong>Compare versions.</strong> If they differ, the match won’t show up or won’t let you in.</li>
<li><strong>Connect by IP</strong> if the game allows it. In the bubble, tap whoever created the match and copy “Their address here”.</li>
<li><strong>Turn off other virtual networks</strong> as a test. Burbuja works with Radmin VPN or Hamachi running, but this rules out one cause.</li>
</ul>
<h2>Will it be slow?</h2>
<p>Your computers connect directly to each other whenever they can, so the lag is whatever there is between your internet and your friends’. If a direct path isn’t possible, everything goes through a lighthouse, a public computer on the internet that can’t read what you send, and there is more lag. It tries a nearby one first; if only a far one is left, it’s enough for light games. Tap that person and Burbuja tells you which way you’re going.</p>
<h2>Is it safe?</h2>
<p>Your friends can only reach your game and whatever you open while you’re inside. Your shared folders, your printer and remote desktop stay closed. Your internet address (IP) isn’t public: Burbuja doesn’t show it or put it in the link. Still, it’s meant for people you trust, because whoever joins your bubble could find it out. If you’d rather avoid that, choose the “Hidden, sometimes slower” connection before you join.</p>
<h2>Guides by game</h2>
<ul>
<li><a href="/en/minecraft-lan-over-internet">How to play Minecraft LAN with friends online</a></li>
<li><a href="/en/left-4-dead-2-lan">How to play Left 4 Dead 2 over LAN</a></li>
<li><a href="/en/warcraft-3-lan">How to play Warcraft III over LAN</a></li>
<li><a href="/en/blur-lan-pc">How to play Blur over LAN</a></li>
</ul>
<p>Terraria, Stardew Valley, Factorio, Garry’s Mod, Counter-Strike: Source and FlatOut 2 have a LAN mode too.</p>`,
    },
  },
  {
    id: 'hamachi',
    es: {
      ruta: '/alternativa-a-hamachi',
      corto: 'Alternativa a Hamachi',
      titulo: 'Alternativa gratis a Hamachi y Radmin VPN para jugar LAN',
      descripcion: 'Burbuja LAN, Hamachi, Radmin VPN, ZeroTier y Tailscale comparados para jugar en LAN por internet: cuántos caben gratis, en qué sistemas y cuál te conviene.',
      h1: 'Alternativa gratis a Hamachi para jugar en LAN',
      entrada: 'Hamachi es gratis hasta 5 computadoras por red. Si son más, o si quieren algo hecho para jugar, hay otras opciones. Aquí está la nuestra junto a las demás, y también cuándo te conviene otra.',
      cuerpo: `
<h2>Comparación</h2>
${tabla(['Programa', 'Qué incluye gratis', 'Funciona en'], [
  ['Burbuja LAN', 'Todo, hasta 16 personas por burbuja', 'Windows 10 y 11, Linux'],
  ['Hamachi', 'Hasta 5 computadoras por red', 'Windows, Mac, Linux'],
  ['Radmin VPN', 'Todo, sin límite de jugadores', 'Windows 7 a 11'],
  ['ZeroTier', '10 dispositivos en una red, para uso personal', 'Windows, Mac, Linux, celular'],
  ['Tailscale', 'Hasta 6 usuarios', 'Windows, Mac, Linux, celular'],
])}
<p class="nota">Según los sitios oficiales de ${FUENTES}, revisados el 27 de diciembre de 2026.</p>
<h2>Cuándo te conviene Burbuja</h2>
<ul>
<li>Quieren jugar y nada más: abres una burbuja, mandas un enlace y entran. Nadie crea una cuenta.</li>
<li>Unos usan Windows y otros Linux.</li>
<li>No quieres dejar tu PC abierta a los demás: solo alcanzan tu juego y lo que abras estando dentro.</li>
<li>Prefieres un programa de código abierto: el de Burbuja está <a href="${CODIGO}">en GitHub</a>, con licencia MIT.</li>
</ul>
<h2>Cuándo te conviene otro</h2>
<ul>
<li><strong>Tailscale o ZeroTier</strong> si necesitan Mac o celular, o si quieren conectar equipos todo el tiempo y no solo para jugar.</li>
<li><strong>Radmin VPN</strong> si son más de 16 o si alguien tiene Windows 7 u 8.</li>
<li><strong>Hamachi</strong> si ya lo usan, son 5 o menos y les funciona.</li>
</ul>
<p>Burbuja es un programa joven. Hamachi y Radmin VPN llevan muchos años de uso.</p>
<h2>¿Puedo tener Hamachi o Radmin VPN encendidos a la vez?</h2>
<p>Sí. Con dos redes virtuales encendidas, algunos juegos les dan a tus amigos la dirección equivocada y no conectan. Desde la versión 0.1.1, Burbuja lo corrige sola en los casos que hemos probado. Si un juego sigue sin conectar, apaga la otra red y vuelve a abrirlo.</p>
<h2>Cómo cambiarte</h2>
<ol>
<li>Descarguen Burbuja LAN, cada quien en su PC. No hace falta quitar Hamachi.</li>
<li>Abre tu burbuja y manda el enlace.</li>
<li>Abran el juego y entren a su modo LAN, igual que antes.</li>
</ol>
<p>Si es la primera vez que lo hacen, aquí está la guía completa: <a href="/jugar-lan-por-internet">cómo jugar juegos LAN por internet</a>.</p>`,
    },
    en: {
      ruta: '/en/hamachi-alternative',
      corto: 'Hamachi alternative',
      titulo: 'Free Hamachi and Radmin VPN alternative for LAN gaming',
      descripcion: 'A free, open-source Hamachi alternative for gaming on Windows and Linux, compared with Radmin VPN, ZeroTier and Tailscale: free limits, systems and which to pick.',
      h1: 'A free Hamachi alternative for LAN gaming',
      entrada: 'Hamachi is free for up to 5 computers per network. If there are more of you, or you want something made for playing, there are other options. Here is ours next to the rest, and also when another one suits you better.',
      cuerpo: `
<h2>Side by side</h2>
${tabla(['Program', 'What’s free', 'Works on'], [
  ['Burbuja LAN', 'Everything, up to 16 people per bubble', 'Windows 10 and 11, Linux'],
  ['Hamachi', 'Up to 5 computers per network', 'Windows, Mac, Linux'],
  ['Radmin VPN', 'Everything, no player limit', 'Windows 7 to 11'],
  ['ZeroTier', '10 devices in one network, personal use', 'Windows, Mac, Linux, phones'],
  ['Tailscale', 'Up to 6 users', 'Windows, Mac, Linux, phones'],
])}
<p class="nota">According to the official sites of ${FUENTES}, checked on 27 December 2026.</p>
<h2>When Burbuja suits you</h2>
<ul>
<li>You just want to play: open a bubble, send a link and they’re in. Nobody creates an account.</li>
<li>Some of you use Windows and others Linux. Radmin VPN is Windows only.</li>
<li>You don’t want to leave your PC open to everyone: they can only reach your game and whatever you open while you’re inside.</li>
<li>You prefer open source: Burbuja’s code is <a href="${CODIGO}">on GitHub</a>, under the MIT license.</li>
</ul>
<h2>When another one suits you better</h2>
<ul>
<li><strong>Tailscale or ZeroTier</strong> if you need Mac or phones, or want machines connected all the time and not just for playing.</li>
<li><strong>Radmin VPN</strong> if there are more than 16 of you, or someone is on Windows 7 or 8.</li>
<li><strong>Hamachi</strong> if you already use it, there are 5 of you or fewer, and it works.</li>
</ul>
<p>Burbuja is a young program. Hamachi and Radmin VPN have many years of use behind them.</p>
<h2>Can I keep Hamachi or Radmin VPN running?</h2>
<p>Yes. With two virtual networks running, some games give your friends the wrong address and won’t connect. Since version 0.1.1, Burbuja fixes that by itself in the cases we’ve tested. If a game still won’t connect, turn the other network off and start the game again.</p>
<h2>How to switch</h2>
<ol>
<li>Download Burbuja LAN, each of you on your own PC. There’s no need to remove Hamachi.</li>
<li>Open your bubble and send the link.</li>
<li>Start the game and use its LAN mode, same as before.</li>
</ol>
<p>First time doing this? Here’s the full guide: <a href="/en/play-lan-games-online">how to play LAN games online</a>.</p>`,
    },
  },
  {
    id: 'que-es',
    es: {
      ruta: '/que-es-burbuja-lan',
      corto: 'Qué es Burbuja LAN',
      titulo: 'Qué es Burbuja LAN: programa gratis para jugar en LAN',
      descripcion: 'Programa gratis y de código abierto que junta las PC de tus amigos en una red LAN virtual, en Windows y Linux. Qué hace, qué no hace y cuáles son sus límites.',
      h1: 'Qué es Burbuja LAN',
      entrada: 'Burbuja LAN es un programa gratis y de código abierto para jugar juegos LAN por internet. Junta las computadoras de tus amigos en una red LAN virtual, en Windows y Linux, sin crear cuentas ni abrir puertos en el módem.',
      cuerpo: `
<h2>Datos rápidos</h2>
${tabla(['Dato', 'Burbuja LAN'], [
  ['Precio', 'Gratis, sin versión de paga'],
  ['Licencia', `Código abierto, licencia MIT, <a href="${CODIGO}">en GitHub</a>`],
  ['Sistemas', 'Windows 10 y 11 de 64 bits. Linux x86_64: Ubuntu 22.04, Debian 12, Mint 21 o más nuevos'],
  ['Personas', 'Hasta 16 por burbuja'],
  ['Cuentas', 'Ninguna: cada PC guarda su propia llave'],
  ['Cómo se invita', 'Con un enlace'],
  ['Quién aloja la partida', 'Cualquiera de la burbuja: el primero que toca «Alojar»'],
  ['Conexión', 'Directa entre las PC y cifrada. Si no se logra, pasa por un faro, una computadora pública de internet que no puede leerla, o por la PC de quien abrió la burbuja'],
  ['Idiomas', 'Español e inglés'],
  ['Versión', `${release.version}, del ${fechaLarga(release.fecha, 'es')}`],
])}
<h2>Para qué sirve</h2>
<ul>
<li>Jugar con amigos que están en otra casa un juego que solo tiene LAN, red local o conexión por IP.</li>
<li>Que la partida aparezca sola en la lista del juego, como si todos estuvieran en la misma red.</li>
<li>Ver quién está en línea y qué juega, e invitarlo con un enlace.</li>
</ul>
<h2>Cuándo no es para ti</h2>
<ul>
<li>Si el juego solo funciona en los servidores de su compañía. Burbuja no se salta eso.</li>
<li>Si necesitas Mac o celular, o si son más de 16.</li>
<li>Si buscas una VPN para navegar con otra dirección. Burbuja solo junta computadoras para jugar.</li>
<li>Si vas a jugar con desconocidos. Es para gente de confianza.</li>
</ul>
<h2>¿Es seguro?</h2>
<p>Tus amigos solo alcanzan tus juegos y lo que abras estando dentro. Las carpetas compartidas, el escritorio remoto y las bases de datos quedan cerrados, y cada conexión va cifrada. Tu dirección de internet (IP) no es pública; solo quien entra a tu burbuja podría averiguarla, y la conexión «Oculta, a veces más lenta» lo evita.</p>
<p>El programa no está firmado con un certificado de Windows, así que Windows avisa la primera vez. Cada versión trae su huella SHA-256 para comprobar el archivo.</p>
<h2>¿Con qué juegos se ha probado?</h2>
<p>Ya se jugaron entre dos casas Blur (con Blur Rebuilt), Digimon Rumble Arena 2 (en el emulador Dolphin) y God of War: Ascension (en Ascension-R). También trae los pasos de Minecraft Java, Left 4 Dead 2, Warcraft III clásico y Call of Duty 4, que todavía no se prueban con el juego real. La comunidad puede agregar otros con un archivo pequeño, que se llama cápsula. Quien abrió la burbuja puede compartirla con todos a la vez, y cada quien decide si la instala.</p>
<h2>¿En qué se diferencia de Hamachi o Radmin VPN?</h2>
<p>Hacen algo parecido. Burbuja está hecha para jugar: no pide cuenta, funciona en Windows y Linux, y de fábrica tus amigos solo alcanzan tus juegos y lo que abras estando dentro. Hamachi es gratis hasta 5 computadoras por red, y Radmin VPN es solo para Windows. Aquí está la <a href="/alternativa-a-hamachi">comparación completa</a>.</p>
<h2>¿Quién lo hace?</h2>
<p>Es un proyecto independiente. No tiene relación con las compañías de los juegos. El código, las versiones y los reportes están <a href="${CODIGO}">en GitHub</a>.</p>`,
    },
    en: {
      ruta: '/en/what-is-burbuja-lan',
      corto: 'What is Burbuja LAN',
      titulo: 'What is Burbuja LAN? A free virtual LAN for gaming',
      descripcion: 'Burbuja LAN is a free, open-source app that joins your friends’ PCs in a virtual LAN on Windows and Linux. What it does, what it doesn’t, and its limits.',
      h1: 'What is Burbuja LAN?',
      entrada: 'Burbuja LAN is a free, open-source program for playing LAN games over the internet. It joins your friends’ computers in a virtual LAN, on Windows and Linux, with no accounts and no port forwarding.',
      cuerpo: `
<h2>Quick facts</h2>
${tabla(['Fact', 'Burbuja LAN'], [
  ['Price', 'Free, with no paid version'],
  ['License', `Open source, MIT license, <a href="${CODIGO}">on GitHub</a>`],
  ['Systems', '64-bit Windows 10 and 11. Linux x86_64: Ubuntu 22.04, Debian 12, Mint 21 or newer'],
  ['People', 'Up to 16 per bubble'],
  ['Accounts', 'None: each PC keeps its own key'],
  ['How you invite', 'With a link'],
  ['Who hosts the match', 'Anyone in the bubble: the first person to press “Host”'],
  ['Connection', 'Direct between the PCs and encrypted. If that isn’t possible, it goes through a lighthouse, a public computer on the internet that can’t read it, or through the PC that opened the bubble'],
  ['Languages', 'Spanish and English'],
  ['Version', `${release.version}, ${fechaLarga(release.fecha, 'en')}`],
])}
<h2>What it’s for</h2>
<ul>
<li>Playing a game that only has LAN, local network or connect by IP with friends in another house.</li>
<li>Having the match show up by itself in the game’s list, as if everyone were on the same network.</li>
<li>Seeing who is online and what they’re playing, and inviting them with a link.</li>
</ul>
<h2>When it’s not for you</h2>
<ul>
<li>If the game only runs on its company’s servers. Burbuja doesn’t get around that.</li>
<li>If you need Mac or phones, or there are more than 16 of you.</li>
<li>If you want a VPN to browse with a different address. Burbuja only joins computers for playing.</li>
<li>If you’ll be playing with strangers. It’s meant for people you trust.</li>
</ul>
<h2>Is it safe?</h2>
<p>Your friends can only reach your games and whatever you open while you’re inside. Shared folders, remote desktop and databases stay closed, and every connection is encrypted. Your internet address (IP) isn’t public; only whoever joins your bubble could find it out, and the “Hidden, sometimes slower” connection prevents that.</p>
<p>The program isn’t signed with a Windows certificate, so Windows warns you the first time. Every version comes with its SHA-256 fingerprint so you can check the file.</p>
<h2>Which games has it been tested with?</h2>
<p>Blur (with Blur Rebuilt), Digimon Rumble Arena 2 (in the Dolphin emulator) and God of War: Ascension (in Ascension-R) have already been played between two homes. It also includes the steps for Minecraft Java, Left 4 Dead 2, classic Warcraft III and Call of Duty 4, which haven’t been tried with the real games yet. The community can add others with a small file called a capsule. Whoever opened the bubble can share it with everyone at once, and each person decides whether to install it.</p>
<h2>How is it different from Hamachi or Radmin VPN?</h2>
<p>They do something similar. Burbuja is made for playing: it needs no account, it runs on Windows and Linux, and by default your friends can only reach your games and whatever you open while inside. Hamachi is free for up to 5 computers per network, and Radmin VPN is Windows only. Here’s the <a href="/en/hamachi-alternative">full comparison</a>.</p>
<h2>Who makes it?</h2>
<p>It’s an independent project, with no relation to the companies behind the games. The code, the releases and the issue tracker are <a href="${CODIGO}">on GitHub</a>.</p>`,
    },
  },
  {
    id: 'minecraft', imagen: 'minecraft', nueva: true,
    es: {
      ruta: '/minecraft-lan',
      corto: 'Minecraft en LAN',
      titulo: 'Cómo jugar Minecraft LAN con amigos por internet (Java)',
      descripcion: 'Abre tu mundo de Minecraft Java en LAN y juega con amigos que están en otra casa: sin rentar un servidor, sin Hamachi y sin abrir puertos. Paso a paso.',
      h1: 'Cómo jugar Minecraft en LAN con amigos por internet',
      entrada: '«Abrir en LAN» comparte tu mundo solo con quien está en tu misma red. Con una red LAN virtual, tus amigos entran desde su casa y el mundo les aparece en la lista. Esta guía es para Minecraft: Java Edition.',
      cuerpo: `
<h2>Qué necesitas</h2>
<ul>
<li>Minecraft: Java Edition <strong>en la misma versión</strong>, con los mismos mods y cada quien con su cuenta.</li>
<li>Burbuja LAN en cada PC. Es gratis, para Windows y Linux.</li>
</ul>
<h2>Quien abre el mundo</h2>
<ol>
<li>Abre tu burbuja, elige Minecraft y manda el enlace a tus amigos.</li>
<li>Toca <strong>Alojar</strong> para abrir Minecraft. Entra a tu mundo y pulsa Esc.</li>
<li>Desde la versión 26.3: abre las opciones del mundo (World Options), ve a Multijugador y enciende LAN. En las anteriores: elige <strong>Abrir en LAN</strong> y luego <strong>Iniciar mundo en LAN</strong>.</li>
</ol>
<p>No tiene que ser quien abrió la burbuja: aloja el primero que toca <strong>Alojar</strong>.</p>
<h2>Quienes entran</h2>
<ol>
<li>Toca el enlace para entrar a la burbuja.</li>
<li>En Minecraft, ve a Multijugador y espera unos segundos: el mundo aparece solo al final de la lista.</li>
</ol>
<h2>Si el mundo no aparece</h2>
<ul>
<li>Usa <strong>Conexión directa</strong> con la dirección de quien abrió el mundo, dos puntos y el puerto. La dirección se copia en Burbuja, tocando a esa persona. El puerto le salió en el chat al abrir el mundo; en las versiones nuevas está junto a LAN.</li>
<li>Comparen la versión: tiene que ser exactamente la misma.</li>
<li>Cierra Minecraft y ábrelo otra vez con la burbuja ya abierta.</li>
</ul>
<h2>¿Hace falta un servidor?</h2>
<p>No. El mundo vive en la PC de quien lo abre, y se juega mientras esa persona esté dentro. Si quieren un mundo encendido todo el día, ahí sí conviene un servidor.</p>`,
    },
    en: {
      ruta: '/en/minecraft-lan-over-internet',
      corto: 'Minecraft LAN',
      titulo: 'How to play Minecraft LAN over the internet (Java)',
      descripcion: 'Open your Minecraft Java world to LAN and play with friends in another house: no server to rent, no Hamachi and no port forwarding. Step by step.',
      h1: 'How to play Minecraft LAN with friends over the internet',
      entrada: '“Open to LAN” only shares your world with people on your own network. With a virtual LAN, your friends join from home and the world shows up in their list. This guide is for Minecraft: Java Edition.',
      cuerpo: `
<h2>What you need</h2>
<ul>
<li>Minecraft: Java Edition <strong>in the same version</strong>, with the same mods, and each of you with your own account.</li>
<li>Burbuja LAN on every PC. It’s free, for Windows and Linux.</li>
</ul>
<h2>Whoever opens the world</h2>
<ol>
<li>Open your bubble, choose Minecraft and send the link to your friends.</li>
<li>Press <strong>Host</strong> to start Minecraft. Enter your world and press Esc.</li>
<li>From version 26.3 on: open World Options, go to the Multiplayer section and turn LAN on. In earlier ones: choose <strong>Open to LAN</strong> and then <strong>Start LAN World</strong>.</li>
</ol>
<p>It doesn’t have to be the person who opened the bubble: whoever presses <strong>Host</strong> first hosts the match.</p>
<h2>Whoever joins</h2>
<ol>
<li>Tap the link to join the bubble.</li>
<li>In Minecraft, go to Multiplayer and wait a few seconds: the world shows up by itself at the end of the list.</li>
</ol>
<h2>If the world doesn’t show up</h2>
<ul>
<li>Use <strong>Direct Connection</strong> with the address of whoever opened the world, a colon and the port. You copy the address in Burbuja by tapping that person. The port came up in their chat when they opened the world; in newer versions it’s next to LAN.</li>
<li>Compare versions: they have to be exactly the same.</li>
<li>Close Minecraft and start it again with the bubble already open.</li>
</ul>
<h2>Do we need a server?</h2>
<p>No. The world lives on the PC of whoever opens it, and you can play while that person is in it. If you want a world that stays up all day, a server makes sense.</p>`,
    },
  },
  {
    id: 'left-4-dead-2', imagen: 'left-4-dead-2', nueva: true,
    es: {
      ruta: '/left-4-dead-2-lan',
      corto: 'Left 4 Dead 2 en LAN',
      titulo: 'Cómo jugar Left 4 Dead 2 en LAN con amigos por internet',
      descripcion: 'Comandos para abrir una partida LAN de Left 4 Dead 2 y entrar desde otra casa: sv_lan, map y connect, con el primer mapa de cada campaña.',
      h1: 'Cómo jugar Left 4 Dead 2 en LAN con amigos',
      entrada: 'Sí, Left 4 Dead 2 se puede jugar en LAN, y también con amigos que están en otra casa si juntan sus PC en una red LAN virtual. La partida se abre desde la consola del juego. Aquí están los comandos.',
      cuerpo: `
<h2>Qué necesitas</h2>
<ul>
<li>Left 4 Dead 2 en cada PC, actualizado.</li>
<li>Burbuja LAN en cada PC. Es gratis, para Windows y Linux.</li>
</ul>
<h2>Quien abre la partida</h2>
<ol>
<li>Abre tu burbuja, elige Left 4 Dead 2 y manda el enlace.</li>
<li>Toca <strong>Alojar</strong> para abrir el juego. Ve a Opciones, Teclado/Ratón, y activa la consola. Se abre con la tecla de arriba del tabulador.</li>
<li>Pega esto en la consola y pulsa Enter:<br><code>sv_lan 1; sv_allow_lobby_connect_only 0; map c1m1_hotel</code></li>
</ol>
<p>No tiene que ser quien abrió la burbuja: aloja el primero que toca <strong>Alojar</strong>.</p>
<h2>Quienes entran</h2>
<ol>
<li>Toca el enlace para entrar a la burbuja.</li>
<li>Cuando la partida ya esté abierta, toca <strong>Entrar a la partida de…</strong>, con el nombre de quien la abrió: el juego se abre ya conectado. Si Steam pregunta, dile que sí.</li>
<li>Si no te conecta, activa la consola y escribe <code>connect</code>, la dirección de quien abrió la partida y <code>:27015</code>. La dirección se copia en Burbuja, tocando a esa persona.</li>
</ol>
<h2>El primer mapa de cada campaña</h2>
<p>Cambia el nombre que va después de <code>map</code>. Para jugar Versus, agrégalo al final: <code>map c5m1_waterfront versus</code>.</p>
${tabla(['Campaña', 'Comando'], MAPAS)}
<h2>Si sale «LAN servers are restricted to local clients (class C)»</h2>
<p>El juego rechaza a quien llega con una dirección que no es de red local. Las de una burbuja sí lo son, así que no debería salirte. Si te sale, quien abrió la partida escribe <code>sv_lan 0</code> en la consola y vuelve a cargar el mapa.</p>`,
    },
    en: {
      ruta: '/en/left-4-dead-2-lan',
      corto: 'Left 4 Dead 2 LAN',
      titulo: 'How to play Left 4 Dead 2 LAN with friends online',
      descripcion: 'Console commands to host a Left 4 Dead 2 LAN game and join it from another house: sv_lan, map and connect, with the first map of every campaign.',
      h1: 'How to play Left 4 Dead 2 over LAN with friends',
      entrada: 'Yes, Left 4 Dead 2 can be played over LAN, and also with friends in another house if you join your PCs in a virtual LAN. You open the match from the game’s console. Here are the commands.',
      cuerpo: `
<h2>What you need</h2>
<ul>
<li>Left 4 Dead 2 on every PC, up to date.</li>
<li>Burbuja LAN on every PC. It’s free, for Windows and Linux.</li>
</ul>
<h2>Whoever hosts</h2>
<ol>
<li>Open your bubble, choose Left 4 Dead 2 and send the link.</li>
<li>Press <strong>Host</strong> to start the game. Go to Options, Keyboard/Mouse, and set Allow Developer Console to Enabled. It opens with the key above Tab.</li>
<li>Paste this in the console and press Enter:<br><code>sv_lan 1; sv_allow_lobby_connect_only 0; map c1m1_hotel</code></li>
</ol>
<p>It doesn’t have to be the person who opened the bubble: whoever presses <strong>Host</strong> first hosts the match.</p>
<h2>Whoever joins</h2>
<ol>
<li>Tap the link to join the bubble.</li>
<li>Once the match is open, press the <strong>Join</strong> button with the host’s name on it: the game opens already connected. If Steam asks, say yes.</li>
<li>If it doesn’t connect you, enable the console and type <code>connect</code>, the address of whoever is hosting and <code>:27015</code>. You copy the address in Burbuja by tapping that person.</li>
</ol>
<h2>The first map of every campaign</h2>
<p>Change the name after <code>map</code>. To play Versus, add it at the end: <code>map c5m1_waterfront versus</code>.</p>
${tabla(['Campaign', 'Command'], MAPAS)}
<h2>If you get “LAN servers are restricted to local clients (class C)”</h2>
<p>The game turns away anyone whose address doesn’t belong to a local network. The ones in a bubble do, so you shouldn’t see it. If you do, whoever is hosting types <code>sv_lan 0</code> in the console and loads the map again.</p>`,
    },
  },
  {
    id: 'warcraft-iii', imagen: 'warcraft-iii', nueva: true,
    es: {
      ruta: '/warcraft-3-lan',
      corto: 'Warcraft III en LAN',
      titulo: 'Cómo jugar Warcraft 3 en LAN por internet con amigos',
      descripcion: 'Warcraft III: Reforged ya no tiene LAN, pero la versión clásica 1.29 sí, y viene con tu copia. Cómo instalarla y jugar con amigos que están en otra casa.',
      h1: 'Cómo jugar Warcraft III en LAN por internet',
      entrada: 'Warcraft III: Reforged ya no tiene juego en LAN. La versión clásica 1.29 sí, y viene con tu copia. Con ella y una red LAN virtual puedes jugar con amigos que están en otra casa.',
      cuerpo: `
<h2>Instala la versión clásica</h2>
<p>En Battle.net, en la pantalla de Warcraft III, abre Versión del juego y elige <strong>Warcraft III - Legacy TFT 1.29</strong>. La primera vez hay que descargarla, así que háganlo antes de juntarse. Todos necesitan la misma versión.</p>
<h2>Quien crea la partida</h2>
<ol>
<li>Abre tu burbuja, elige Warcraft III y manda el enlace.</li>
<li>Toca <strong>Alojar</strong> para abrir el juego y entra a la red de área local (en inglés, Local Area Network).</li>
<li>Crea la partida.</li>
</ol>
<p>No tiene que ser quien abrió la burbuja: aloja el primero que toca <strong>Alojar</strong>.</p>
<h2>Quienes entran</h2>
<ol>
<li>Toca el enlace para entrar a la burbuja. Hazlo antes de abrir el juego.</li>
<li>Abre el juego y entra a la red de área local.</li>
<li>Elige la partida en la lista y entra (en inglés, Join Game).</li>
</ol>
<h2>Si la partida no aparece</h2>
<ul>
<li>Cierra Warcraft III y ábrelo otra vez con la burbuja ya abierta.</li>
<li>Revisen que todos estén en la 1.29 y no en Reforged.</li>
</ul>`,
    },
    en: {
      ruta: '/en/warcraft-3-lan',
      corto: 'Warcraft III LAN',
      titulo: 'How to play Warcraft 3 LAN online with friends',
      descripcion: 'Warcraft III: Reforged no longer has LAN, but the classic 1.29 version does, and it comes with your copy. How to install it and play with friends in another house.',
      h1: 'How to play Warcraft III over LAN online',
      entrada: 'Warcraft III: Reforged no longer has LAN play. The classic 1.29 version does, and it comes with your copy. With it and a virtual LAN you can play with friends in another house.',
      cuerpo: `
<h2>Install the classic version</h2>
<p>In Battle.net, on the Warcraft III screen, open Game Version and choose <strong>Warcraft III - Legacy TFT 1.29</strong>. The first time you have to download it, so do it before you get together. Everyone needs the same version.</p>
<h2>Whoever hosts</h2>
<ol>
<li>Open your bubble, choose Warcraft III and send the link.</li>
<li>Press <strong>Host</strong> to start the game and go to Local Area Network.</li>
<li>Press Create Game.</li>
</ol>
<p>It doesn’t have to be the person who opened the bubble: whoever presses <strong>Host</strong> first hosts the match.</p>
<h2>Whoever joins</h2>
<ol>
<li>Tap the link to join the bubble. Do it before starting the game.</li>
<li>Start the game and go to Local Area Network.</li>
<li>Pick the match in the list and press Join Game.</li>
</ol>
<h2>If the match doesn’t show up</h2>
<ul>
<li>Close Warcraft III and start it again with the bubble already open.</li>
<li>Check that everyone is on 1.29 and not on Reforged.</li>
</ul>`,
    },
  },
  {
    id: 'blur', imagen: 'blur',
    es: {
      ruta: '/blur-lan',
      corto: 'Blur en LAN',
      titulo: 'Cómo jugar Blur en LAN por internet en PC',
      descripcion: 'Corre en Blur con amigos que están en otra casa: cómo crear la partida LAN en PC, cómo entrar y qué hacer si sale «Unable to connect to host».',
      h1: 'Cómo jugar Blur en LAN por internet',
      entrada: 'El modo LAN de Blur todavía funciona en PC. Con una red LAN virtual puedes correr con amigos que están en otra casa. Ya se jugó así entre dos casas, con Blur Rebuilt y Burbuja LAN.',
      cuerpo: `
<h2>Qué necesitas</h2>
<ul>
<li>Blur en cada PC, en la misma versión. Si usan Blur Rebuilt, que sea en todas.</li>
<li>Burbuja LAN en cada PC. Es gratis.</li>
</ul>
<h2>Quien crea la partida</h2>
<ol>
<li>Abre tu burbuja, elige Blur y manda el enlace. Hazlo antes de abrir el juego.</li>
<li>Toca <strong>Alojar</strong> para abrir Blur, entra a Multijugador, elige LAN y crea la partida.</li>
</ol>
<p>No tiene que ser quien abrió la burbuja: aloja el primero que toca <strong>Alojar</strong>.</p>
<h2>Quienes entran</h2>
<ol>
<li>Toca el enlace para entrar a la burbuja, también antes de abrir el juego.</li>
<li>Abre Blur, entra a Multijugador, elige LAN y busca la partida.</li>
</ol>
<h2>Si sale «Unable to connect to host»</h2>
<p>Ves la partida, pero al entrar no conecta. Suele pasar cuando quien la creó tiene encendida otra red virtual, como Radmin VPN o Hamachi: Blur elige una red al arrancar y puede dar la dirección equivocada.</p>
<ul>
<li>Usen Burbuja 0.1.1 o más nueva, que corrige esa dirección.</li>
<li>Quien creó la partida cierra Blur y lo abre otra vez con la burbuja ya abierta.</li>
<li>Si sigue igual, apaga la otra red y vuelve a abrir Blur.</li>
</ul>`,
    },
    en: {
      ruta: '/en/blur-lan-pc',
      corto: 'Blur LAN on PC',
      titulo: 'How to play Blur LAN online on PC',
      descripcion: 'Race in Blur with friends in another house: how to create the LAN match on PC, how to join it, and what to do about “Unable to connect to host”.',
      h1: 'How to play Blur over LAN online on PC',
      entrada: 'Blur’s LAN mode still works on PC. With a virtual LAN you can race with friends in another house. It has already been played that way between two homes, with Blur Rebuilt and Burbuja LAN.',
      cuerpo: `
<h2>What you need</h2>
<ul>
<li>Blur on every PC, in the same version. If you use Blur Rebuilt, use it on all of them.</li>
<li>Burbuja LAN on every PC. It’s free.</li>
</ul>
<h2>Whoever hosts</h2>
<ol>
<li>Open your bubble, choose Blur and send the link. Do it before starting the game.</li>
<li>Press <strong>Host</strong> to start Blur, go to Multiplayer, choose LAN and create the match.</li>
</ol>
<p>It doesn’t have to be the person who opened the bubble: whoever presses <strong>Host</strong> first hosts the match.</p>
<h2>Whoever joins</h2>
<ol>
<li>Tap the link to join the bubble, also before starting the game.</li>
<li>Start Blur, go to Multiplayer, choose LAN and look for the match.</li>
</ol>
<h2>If you get “Unable to connect to host”</h2>
<p>You see the match, but joining it fails. It usually happens when whoever created it has another virtual network running, like Radmin VPN or Hamachi: Blur picks a network when it starts and may give out the wrong address.</p>
<ul>
<li>Use Burbuja 0.1.1 or newer, which corrects that address.</li>
<li>Whoever created the match closes Blur and starts it again with the bubble already open.</li>
<li>If nothing changes, turn the other network off and start Blur again.</li>
</ul>`,
    },
  },
];

export const TEXTO_GUIA = {
  es: { descargar: 'Descargar gratis', donde: 'Para Windows y Linux. Versión {version}.', mas: 'Más guías', nueva: `Esta receta es nueva. Si falla con tu grupo, <a href="${AVISAR}">cuéntanos</a>.`, aviso: 'Burbuja LAN no trae juegos: cada quien usa los suyos. Los nombres y las portadas son de sus dueños.', portada: 'Portada de {juego}', camino: 'Dónde estás' },
  en: { descargar: 'Download free', donde: 'For Windows and Linux. Version {version}.', mas: 'More guides', nueva: `This recipe is new. If it fails with your group, <a href="${AVISAR}">tell us</a>.`, aviso: 'Burbuja LAN doesn’t include any games: each of you uses your own. Names and covers belong to their owners.', portada: '{juego} cover', camino: 'Where you are' },
};
