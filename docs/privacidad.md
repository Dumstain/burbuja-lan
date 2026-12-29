# Qué se sabe de ti al usar Burbuja

*In English at the end.*

Quién puede ver tu dirección IP y qué abre el Escudo está en el [README](../README.md#es-para-gente-de-confianza). Lo demás es esto.

No hay cuentas ni estadísticas. Nuestros en internet, aparte de la página, solo hay un servicio que reparte pases temporales para el faro de Cloudflare y,
cuando está encendido, un faro con su directorio.

**Los pases.** Burbuja los pide solo cuando dos computadoras no logran ir directo, y nunca con la conexión en Oculta: el servicio ve la IP de quien pide, como
cualquier página, y no la guarda. Mientras se usa, el faro de Cloudflare ve la IP de quienes están en la burbuja con la conexión en Rápida. Cloudflare guarda
además cuánto se usó desde cada casa, para que ninguna se acabe lo de todos: lo apunta con una huella que cambia cada día y no lleva la IP.

**El faro y el directorio.** Un faro es una computadora de internet que presenta a las de ustedes y, si no logran ir directo o por ahí llegan antes, lleva lo
que se mandan. Para que te encuentren por tu número, un directorio público guarda tu llave y el faro que usas; nunca tu nombre ni tu IP. Con los faros públicos
eso da una idea de tu región. Los faros públicos y el directorio son de n0, quienes hacen la biblioteca de red de Burbuja. Cuando el nuestro está encendido se
usa a la vez que ellos, para que siga habiendo por dónde encontrarse si uno falla. Como cualquier servicio de internet, un faro y un directorio ven la IP desde
la que te conectas, también con la conexión en Oculta. Un faro ve además con quién te conectas, a qué horas y cuánto mandas; nunca lo que mandas, que va
cifrado. El nuestro no guarda nada de eso: solo la llave y el faro que cada quien anuncia, mientras siga usando Burbuja y una semana más.

Con un [faro propio](puente-propio.md), su nombre queda a la vista de quien tenga tu número, y si está en tu casa, ese nombre lleva a tu IP. El nuestro
entonces no se usa.

Tu nombre y tu avatar los recibe quien agregas, quien está contigo en una burbuja y quien te busque con tu número o con un enlace tuyo. Esa persona
también puede saber si tienes Burbuja abierta sin que a ti te aparezca nada; tu IP, no. Van escritos además en los enlaces que mandas, para que la página
salude: el navegador no se los manda a la página, aunque el servicio por el que mandas el enlace lo ve completo. Si pones una foto tuya, esa solo la ven tus amigos y quienes están contigo
en una burbuja.

A quienes están contigo en una burbuja les llega también la dirección que tu PC usa dentro de tu casa (192.168…) y en otras redes privadas, como
Radmin VPN: hay juegos que la mandan ellos solos en lugar de la de la burbuja, y así te encuentran igual. Con la de tu casa nadie llega a ti desde fuera.
Nunca se cuenta la pública, y por eso pasa también con la conexión en Oculta.

A quien dejas entrar en tu burbuja se le cuenta a cuántas centésimas de segundo te queda cada faro público, también con la conexión en Oculta: si toca ir por
uno, así se escoge el que les queda mejor a los dos. Da una idea de tu región, no tu dirección.

Si quien abrió la burbuja está usando una cápsula que no venía con Burbuja, se entera de si tú ya la tienes: así sabe a quién le falta.

Mientras estás en una burbuja, Burbuja le pide sola un puerto a tu módem, si él lo permite, para que el camino sea directo. Con la conexión en Oculta no lo
pide.

Una vez al día, Burbuja le pregunta a GitHub si hay una versión nueva. GitHub ve tu IP, como cuando abres su página; no se manda nada más. Se apaga en
«Tú». La versión nueva se baja, también de GitHub, solo si tocas «Actualizar».

## In English

Who can see your IP address and what the Shield opens is in the [README](../README.en.md#its-for-people-you-trust). The rest is here.

There are no accounts and no analytics. The only things of ours on the internet, besides the website, are a service that hands out temporary passes for
Cloudflare's lighthouse and, when it's switched on, a lighthouse with its directory.

**The passes.** Burbuja asks for one only when two computers can't connect directly, and never on Hidden: the service sees the IP of whoever asks, like any web
page, and doesn't keep it. While it's in use, Cloudflare's lighthouse sees the IP of whoever is in the bubble on Fast. Cloudflare also keeps how much each home
used, so that no single one uses up everyone's share: it's filed under a fingerprint that changes every day and doesn't contain the IP.

**The lighthouse and the directory.** A lighthouse is a computer on the internet that introduces yours and, if they can't connect directly or it's quicker that
way, carries what they send. So that friends can find you by your number, a public directory keeps your key and the lighthouse you use; never your name or your
IP. With the public lighthouses that hints at your region. The public lighthouses and the directory belong to n0, the makers of Burbuja's networking library.
When ours is switched on it's used alongside theirs, so there's still a way to find each other if one fails. Like any internet service, a lighthouse and a
directory see the IP you connect from, even with your connection on Hidden. A lighthouse also sees who you connect with, when, and how much you send; never what
you send, which is encrypted. Ours keeps none of that: only the key and the lighthouse each person announces, for as long as they keep using Burbuja and one
more week.

With [your own lighthouse](puente-propio.md) (in Spanish), its name is visible to anyone who has your number, and if it runs at your home, that name leads to
your IP. Ours isn't used then.

Your name and avatar go to people you add, people in a bubble with you, and anyone who reaches you with your number or one of your links. That person can
also tell whether you have Burbuja open without anything showing on your screen; they don't get your IP. Both are also written in the links you send, so the page
can say hello: the browser doesn't send them to the site, though the service you send the link through sees all of it. If you use a photo of your own, only friends and people in a bubble with you see it.

People in a bubble with you also get the address your PC uses inside your home (192.168…) and on other private networks, such as Radmin VPN: some games send that
one by themselves instead of the bubble's, and this way your friends still reach you. Nobody can reach you from outside with your home one. Your public address is never shared this way,
so it happens with your connection on Hidden too.

Whoever you let into your bubble is told how many hundredths of a second away from you each public lighthouse is, with your connection on Hidden too: if you have
to go through one, that's how the best one for both of you is picked. It hints at your region, not at your address.

If whoever opened the bubble is using a capsule that didn't come with Burbuja, they get to know whether you already have it: that's how they can tell who is missing it.

While you're in a bubble, Burbuja asks your router for a port by itself, if the router allows it, so the path can be direct. With your connection on Hidden it doesn't ask.

Once a day, Burbuja asks GitHub if there is a new version. GitHub sees your IP, as it does when you open its site; nothing else is sent. You can turn it off
in "You". The new version is downloaded, also from GitHub, only if you choose "Update".
