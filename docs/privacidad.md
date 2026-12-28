# Qué se sabe de ti al usar Burbuja

*In English at the end.*

Quién puede ver tu dirección IP y qué abre el Escudo está en el [README](../README.md#es-para-gente-de-confianza). Lo demás es esto.

No hay cuentas ni estadísticas. Lo único nuestro en internet, aparte de la página, es un servicio que reparte pases temporales para el faro de Cloudflare.
Burbuja se los pide solo cuando dos computadoras no logran ir directo, y nunca con la conexión en Oculta: el servicio ve la IP de quien pide, como cualquier
página, y no la guarda. Mientras se usa, ese faro ve la IP de quienes están en la burbuja con la conexión en Rápida. Cloudflare guarda además cuánto se usó
desde cada casa, para que ninguna se acabe lo de todos: lo apunta con una huella que cambia cada día y no lleva la IP. Para que te encuentren por tu número,
un directorio público guarda tu llave y el faro que usas, la computadora de internet que presenta a las de ustedes; nunca tu nombre ni tu IP. Con los faros
públicos eso da una idea de tu región. Con un [faro propio](puente-propio.md), su nombre queda a la vista de quien tenga tu número, y si está en tu casa, ese
nombre lleva a tu IP. Como cualquier servicio de internet, el faro y el directorio ven la IP desde la que te conectas, también con la conexión en Oculta.

Tu nombre y tu avatar los recibe quien agregas, quien está contigo en una burbuja y quien te busque con tu número o con un enlace tuyo. Esa persona
también puede saber si tienes Burbuja abierta sin que a ti te aparezca nada; tu IP, no. Van escritos además en los enlaces que mandas, para que la página
salude: el navegador no se los manda a la página, aunque el servicio por el que mandas el enlace lo ve completo. Si pones una foto tuya, esa solo la ven tus amigos y quienes están contigo
en una burbuja.

A quienes están contigo en una burbuja les llega también la dirección que tu PC usa dentro de tu casa (192.168…) y en otras redes privadas, como
Radmin VPN: hay juegos que la mandan ellos solos en lugar de la de la burbuja, y así te encuentran igual. Con la de tu casa nadie llega a ti desde fuera.
Nunca se cuenta la pública, y por eso pasa también con la conexión en Oculta.

Mientras estás en una burbuja, Burbuja le pide sola un puerto a tu módem, si él lo permite, para que el camino sea directo. Con la conexión en Oculta no lo
pide.

Una vez al día, Burbuja le pregunta a GitHub si hay una versión nueva. GitHub ve tu IP, como cuando abres su página; no se manda nada más. Se apaga en
«Tú». La versión nueva se baja, también de GitHub, solo si tocas «Actualizar».

## In English

Who can see your IP address and what the Shield opens is in the [README](../README.en.md#its-for-people-you-trust). The rest is here.

There are no accounts and no analytics. The only thing of ours on the internet, besides the website, is a service that hands out temporary passes for
Cloudflare's lighthouse. Burbuja asks for one only when two computers can't connect directly, and never on Hidden: the service sees the IP of whoever asks, like any web page, and
doesn't keep it. While it's in use, that lighthouse sees the IP of whoever is in the bubble on Fast. Cloudflare also keeps how much each home used, so that no
single one uses up everyone's share: it's filed under a fingerprint that changes every day and doesn't contain the IP. So that friends can find you by your number, a
public directory keeps your key and the lighthouse you use, the computer on the internet that introduces yours; never your name or your IP. With the public
lighthouses that hints at your region. With [your own lighthouse](puente-propio.md) (in Spanish), its name is visible to anyone who has your number, and if it runs
at your home, that name leads to your IP. Like any internet service, the lighthouse and the directory see the IP you connect from, even with your connection on Hidden.

Your name and avatar go to people you add, people in a bubble with you, and anyone who reaches you with your number or one of your links. That person can
also tell whether you have Burbuja open without anything showing on your screen; they don't get your IP. Both are also written in the links you send, so the page
can say hello: the browser doesn't send them to the site, though the service you send the link through sees all of it. If you use a photo of your own, only friends and people in a bubble with you see it.

People in a bubble with you also get the address your PC uses inside your home (192.168…) and on other private networks, such as Radmin VPN: some games send that
one by themselves instead of the bubble's, and this way your friends still reach you. Nobody can reach you from outside with your home one. Your public address is never shared this way,
so it happens with your connection on Hidden too.

While you're in a bubble, Burbuja asks your router for a port by itself, if the router allows it, so the path can be direct. With your connection on Hidden it doesn't ask.

Once a day, Burbuja asks GitHub if there is a new version. GitHub sees your IP, as it does when you open its site; nothing else is sent. You can turn it off
in "You". The new version is downloaded, also from GitHub, only if you choose "Update".
