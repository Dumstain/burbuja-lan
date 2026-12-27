"""Pez payaso de verdad (Amphiprion ocellaris): el mismo animal para el avatar y para el nado de la página (arte/peces.py).

Todo está medido en L, lo que va de la punta del hocico a donde nace la cola: x = -s (0 en el hocico, -1 en la cola), z arriba, y de lado.
Los peces no tienen párpados, cejas ni gestos: el ojo es chico y del color de la cara, la boca una raya corta y cerrada.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *
import estudio, hashlib

TAU = 2 * np.pi
FIN = 1.095     # hasta dónde llega la carne, ya dentro de la aleta de la cola
ESCALA = 1.5    # cuánto mide L en la escena
campana = lambda x, a: np.exp(-(x / a)**2)


def cuaderno(nombre, f):
    """Las texturas tardan más que la foto. Con BURBUJA_CUADERNO=carpeta se guardan ahí y solo se vuelven a calcular si cambia este archivo (hasta los ojos);
    «python pez.py» (sin Blender) las adelanta. f() devuelve {nombre: arreglo}."""
    d = os.environ.get('BURBUJA_CUADERNO')
    if not d: return f()
    r = Path(d) / f'{nombre}-{estudio.DETALLE:g}.npz'; clave = hashlib.md5(Path(__file__).read_text('utf8').split('\ndef ojos')[0].encode()).hexdigest()
    if r.exists():
        with np.load(r) as z:
            if str(z['clave']) == clave: return {k: z[k] for k in z.files if k != 'clave'}
    q = {k: np.asarray(v, np.float32) for k, v in f().items()}; r.parent.mkdir(parents=True, exist_ok=True); np.savez(r, clave=clave, **q); return q


# ---------- la forma ----------
# s, lomo, panza, medio grueso. Se interpola en raíz de s: así el hocico sale romo y no en punta.
PERFIL = [(0, 0, 0, 0), (.005, .038, -.037, .026), (.012, .055, -.054, .038), (.023, .072, -.072, .049), (.040, .089, -.093, .060), (.067, .108, -.116, .073), (.093, .125, -.132, .083), (.12, .141, -.148, .091),
          (.15, .160, -.166, .098), (.18, .178, -.180, .104), (.21, .199, -.191, .109), (.25, .224, -.203, .113), (.30, .244, -.213, .116), (.36, .2505, -.219, .117), (.43, .250, -.219, .114), (.50, .244, -.212, .107),
          (.57, .230, -.201, .098), (.64, .211, -.187, .087), (.72, .184, -.166, .073), (.80, .154, -.140, .057), (.87, .128, -.118, .043), (.93, .111, -.106, .029), (.97, .106, -.104, .0165), (1., .104, -.103, .0062), (1.02, .102, -.101, .0034), (1.05, .094, -.094, .0020), (1.08, .064, -.064, .0010), (FIN, 0, 0, 0)]
_P = np.array(PERFIL); _P[:, 0] = np.sqrt(_P[:, 0]); _de = lambda i: lambda s: curva(_P[:, [0, i]], np.sqrt(np.clip(s, 0, FIN)))
lomo, panza, grueso = _de(1), _de(2), _de(3)
OJO, R_OJO, R_GLOBO = np.array([.139, .063]), .031, .042   # el globo es más grande que lo que asoma
BOCA = .046


def cuerpo_liso(u, v):
    """u da la vuelta (0 en el costado izquierdo), v va del hocico a la cola."""
    s = FIN * np.clip(v, 0, 1)**1.7; a, b, w = lomo(s), panza(s), grueso(s); c, z = np.cos(u * TAU), np.sin(u * TAU); h = np.sign(z) * np.abs(z)**.96
    y = w * np.sign(c) * np.abs(c)**.90 * (1 - .10 * np.clip(h, 0, 1)**2)   # el lomo, un poco más angosto que la panza
    sube, baja = suave(.30, .62, s) * suave(.94, .87, s), suave(.66, .75, s) * suave(.93, .86, s); H = np.where(h > 0, sube, baja) * np.abs(h)**5   # la piel sigue un trecho sobre la aleta de arriba y la anal: ahí no hay costura
    return np.stack([-s, y * (1 - .55 * H), (a + b) / 2 + (a - b) / 2 * h + .024 * H * np.sign(h) * np.abs(h)**4], -1)


def costado(s, z):
    """Qué tan lejos del centro está la piel en ese punto del perfil."""
    a, b = lomo(s), panza(s); h = np.clip((2 * z - a - b) / np.maximum(a - b, 1e-3), -1, 1); c = np.sqrt(np.clip(1 - np.abs(h)**(2 / .96), 0, 1))
    return grueso(s) * c**.90 * (1 - .10 * np.clip(h, 0, 1)**2)


boca = lambda s: .0055 - .19 * s   # baja 11 grados hacia atrás
pomulo = lambda z: .150 + .28 * (.02 - z) + 1.5 * (.02 - z)**2
operculo = lambda z: .311 - 1.9 * np.clip(z - .02, 0, 1)**2 - 2.6 * np.clip(.02 - z, 0, 1)**2


def relieve_de_cara(s, z, y):
    """Cuánto sale o se hunde la piel, en L: cuenca del ojo, labios, pliegue de la quijada, narina y borde del opérculo."""
    lado = suave(.0, .03, np.abs(y)); r = np.hypot(s - OJO[0], z - OJO[1])
    d = lado * (.0044 * campana(r, .062) + .0008 * campana(r - .040, .008))   # la cuenca: una loma baja y ancha que se pierde en la cara, y el pliegue que rodea al globo
    p = s - pomulo(z); d = d + lado * suave(.045, .005, z) * suave(-.100, -.060, z) * (.0016 * campana(p + .008, .018) - .0008 * campana(p - .012, .010))   # el hueso de la mejilla baja del ojo hacia atrás
    q = z - boca(s); hay = suave(BOCA + .008, BOCA - .020, s)
    d = d + hay * (.0017 * campana(q - .0075, .0065) + .0009 * campana(q + .0070, .0060) - .0030 * campana(q, .0019))
    d = d - .0022 * campana(np.hypot(s - .070, z - .068), .0026)      # narina
    d = d + .0036 * lado * campana(np.hypot((s - .354) / .024, (z + .057) / .042), 1.)   # la raíz carnosa de la aleta del pecho
    g = s - operculo(z); alto = suave(-.150, -.090, z) * suave(.120, .040, z)
    return d + lado * alto * .0046 * (suave(-.10, -.004, g) * suave(.005, -.001, g) - .45 * campana(g - .006, .004))


def cuerpo(u, v):
    P = cuerpo_liso(u, v); s = -P[..., 0]; N = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0)); k = np.linalg.norm(N, axis=-1, keepdims=True); N = N / np.maximum(k, 1e-12)
    N *= np.sign((N * (P - np.stack([P[..., 0], 0 * s, (lomo(s) + panza(s)) / 2], -1))).sum(-1).mean())
    punta = suave(.05, .015, v)[..., None]; N = N * (1 - punta) + np.array([1., 0, 0]) * punta
    return P + N * relieve_de_cara(s, P[..., 2], P[..., 1])[..., None]


# ---------- la piel ----------
# Orillas de las tres bandas: (z, s) de adelante y de atrás. La primera se cierra en punta bajo la garganta; la segunda tiene el bulto hacia la cabeza.
BANDAS = [([(-.158, .150), (-.133, .173), (-.11, .200), (-.077, .219), (-.047, .226), (0, .221), (.040, .214), (.063, .199), (.083, .176), (.117, .150), (.142, .124), (.20, .070)],
           [(-.158, .160), (-.150, .213), (-.137, .243), (-.083, .270), (-.037, .287), (.003, .296), (.030, .296), (.063, .287), (.080, .273), (.127, .243), (.157, .220), (.178, .187), (.23, .10)]),
          ([(-.24, .560), (-.19, .562), (-.16, .570), (-.13, .561), (-.09, .522), (-.045, .478), (0, .453), (.045, .448), (.090, .466), (.136, .500), (.182, .533), (.223, .566), (.255, .583), (.30, .580), (.36, .560)],
           [(-.24, .690), (-.20, .672), (-.17, .655), (-.077, .660), (-.014, .656), (.090, .662), (.157, .665), (.207, .673), (.236, .694), (.258, .722), (.275, .738), (.36, .76)]),
          ([(-.14, .928), (-.10, .932), (-.058, .937), (0, .939), (.065, .934), (.103, .930), (.14, .926)],
           [(-.20, 1.10), (-.116, 1.016), (-.08, .998), (-.028, .999), (.034, 1.001), (.072, 1.010), (.090, 1.034), (.115, 1.062), (.20, 1.12)])]
HILOS = [(.35, .95), (.80, 1.25), (.75, 1.10)]   # adelante y atrás de cada banda


def franja(s, z, cuales=(0, 1, 2)):
    """Distancia a la banda blanca más cercana (negativa adentro) y cuánto filo negro lleva la orilla que queda cerca."""
    f = np.full(np.shape(s), 9.); hilo = np.zeros(np.shape(s)); q = np.linspace(-.24, .36, 601)
    for i, orillas in enumerate(BANDAS):
        if i not in cuales: continue
        k = []
        for p, signo in zip(orillas, (-1, 1)):
            c = curva(p, np.clip(q, p[0][0], p[-1][0])); g = np.sqrt(1 + np.clip(np.gradient(c, q), -3, 3)**2)
            k.append(signo * (s - np.interp(z, q, c)) / np.interp(z, q, g))
        if i == 0: k = [np.maximum(j, -.158 - z) for j in k]
        d = np.maximum(*k); hilo = np.where(d < f, np.where(k[1] > k[0], HILOS[i][1], HILOS[i][0]), hilo); f = np.minimum(f, d)
    return f, hilo


def nubes(*campos, k=6, **o):
    """El mismo ruido, calculado en una de cada k muestras: para manchas anchas sobra, y tarda la décima parte."""
    c = np.broadcast_arrays(*campos); return estirar(ruido(*[x[::k, ::k] for x in c], **o), c[0].shape) if c[0].ndim == 2 and min(c[0].shape) > 60 * k else ruido(*c, **o)


def estirar(d, forma):
    """Agranda un campo suave a otra medida, en línea recta entre muestras."""
    for eje in (0, 1):
        n, m = d.shape[eje], forma[eje]; x = np.clip((np.arange(m) + .5) * n / m - .5, 0, n - 1); i = np.minimum(np.floor(x).astype(int), n - 2); f = x - i; f = f[:, None] if eje == 0 else f[None]
        d = np.take(d, i, eje) * (1 - f) + np.take(d, i + 1, eje) * f
    return d


def tejas(s, arco, largo=.0130, alto=.0118, semilla=2):
    """Escamas: altura, azar y centro de cada una (en L), para que las orillas de las bandas vayan escama por escama."""
    a, b = s / largo, arco / alto; h = np.zeros(np.shape(a)); tono, cs, ca = h.copy(), h.copy(), h.copy(); libre = np.ones(np.shape(a), bool)
    for k in (2, 1, 0):
        i = np.floor(a) - k; q = a - i; m = .5 * (i % 2); j = b + m; w = j % 1 - .5; f = 1.05 + .75 * np.sqrt(np.clip(1 - (1.9 * w)**2, 0, 1)); aqui = libre & (q < f)
        h = np.where(aqui, .2 + .8 * np.sin(np.pi / 2 * np.clip(q / f * 1.12, 0, 1.75)) - .5 * w**2, h); tono = np.where(aqui, estudio._azar(i, np.floor(j), semilla=semilla), tono)
        cs = np.where(aqui, (i + 1.15) * largo, cs); ca = np.where(aqui, (np.floor(j) + .5 - m) * alto, ca); libre &= ~aqui
    return h, tono, cs, ca


def negro_de(s, z, hilo, semilla=8):
    """Qué tan ancho es ahí el filo negro: un hilo de 0.004 a 0.008 L que en tramos se pierde."""
    return hilo * np.clip(.0056 + .0048 * nubes(z * 16, s * 16, octavas=3, semilla=semilla), .001, .0085) * suave(-.40, .02, nubes(z * 7, s * 7, octavas=2, semilla=semilla + 1))


SOMBRA = [.68, .57, .43]   # a cuánto baja la piel en la panza, y con qué tibieza: el verde baja más que el rojo


def volumen(s, h):
    """Lo que la luz del agua ya no alcanza abajo: casi nada en el pecho, que es redondo, y más hacia atrás, donde el costado es plano."""
    return mezclar([1, 1, 1], SOMBRA, suave(.60, .02, h) * (.35 + .65 * suave(.30, .56, s)))


def naranja(s, z, y=0.):
    a, b = lomo(s), panza(s); h = np.clip((z - b) / np.maximum(a - b, 1e-3), 0, 1.3); n = nubes(s * 9, z * 9, y * 9, octavas=4, semilla=3)
    c = rampa(h + .07 * n, [(0, "#f68734"), (.16, "#f17826"), (.40, "#e66618"), (.66, "#d85610"), (.90, "#c0460a"), (1.1, "#b4420b")])
    c = mezclar(c, "#f07420", .80 * suave(.27, .16, s)); c = mezclar(c, "#f58432", .60 * suave(.02, -.10, z) * suave(.22, .10, s)); c = mezclar(c, "#e05212", .80 * suave(.150, .03, s) * suave(-.035, .03, z)); return c * volumen(s, h) * (1 - .34 * suave(.24, .10, s) * suave(-.01, .08, z))[..., None]   # la nariz, más roja que la mejilla; la frente recibe el sol de lleno: si fuera más clara se quemaría


def pintar(s, z, y, cs, cz):
    cuero = suave(.25, .33, s); f, hilo = franja(s, z); f = f + cuero * .17 * (franja(cs, cz)[0] - f) + .0022 * nubes(z * 24, s * 24, octavas=3, semilla=11, k=3) + (.0004 + .0014 * cuero) * ruido(z * 210, s * 90, octavas=2, semilla=12)   # los dientecitos, solo donde hay escamas
    n = negro_de(s, z, hilo); c = mezclar(naranja(s, z, y), "#9c3a0a", .30 * suave(n + .014, n, f)); c = mezclar(c, "#22130b", .88 * suave(n + .0032, n - .0020, f) * suave(.0004, .0026, n)); a, b = lomo(s), panza(s); h = (z - b) / np.maximum(a - b, 1e-3)
    blanco = rampa(h + .05 * nubes(s * 11, z * 11, octavas=3, semilla=21), [(0, "#b2c5d2"), (.22, "#c0d0db"), (.50, "#d2dde5"), (.80, "#dfe7ed"), (1, "#e1e8ee")])   # baja con el volumen, y azulada: es luz de agua
    return mezclar(c, mezclar(blanco, "#bccbda", .18 * suave(-.2, .6, nubes(s * 30, z * 12, octavas=3, semilla=5))), suave(.0018, -.0022, f)), f


de_cola = lambda v: rampa(v, [(0, "#e4641a"), (.30, "#ec711c"), (.62, "#ee7616"), (1, "#f07c14")])   # de la raíz de una aleta a su orilla


def texturas_cuerpo():
    V, U = texeles(3072, 2048)   # a lo largo del pez va la mayor finura
    P = cuerpo_liso(U, V); s, y, z = -P[..., 0], P[..., 1], P[..., 2]; a, b = lomo(s), panza(s)
    paso = np.diff(P, axis=0, prepend=P[:1]); arco = np.cumsum(np.hypot(paso[..., 1], paso[..., 2]), 0); vuelta = arco[-1:]; arco = np.where(U > .75, arco - vuelta, np.where(U > .25, vuelta / 2 - arco, arco))
    h, tono, cs, ca = tejas(s, arco); cz = z + (ca - arco) * (.15 + .85 * np.sqrt(np.clip(1 - ((2 * z - a - b) / np.maximum(a - b, 1e-3))**2, 0, 1)))
    c, f = pintar(s, z, y, cs, cz); cuero = suave(.225, .30, s + .15 * np.abs(z)); blanco = suave(.003, -.003, f)
    alto = (z - b) / np.maximum(a - b, 1e-3); tercio = suave(.46, .66, alto) * suave(1.02, .90, alto)   # donde el sol resbala sobre la piel mojada
    c = c * (1 + (cuero * (1 - .6 * blanco) * (.7 + .7 * tercio) * (.09 * (h - .6) + .11 * (tono - .5))))[..., None]
    poro = ruido(s * 260, (z + y) * 260, octavas=2, semilla=6); peca = nubes(s * 60, z * 60, y * 60, octavas=3, semilla=16, k=2); c = c * (1 + .045 * poro + (.05 + .07 * (1 - cuero)) * peca)[..., None]
    c = mezclar(c, "#a53d0a", .13 * campana(z - curva([(.29, .108), (.40, .134), (.55, .130), (.70, .098), (.82, .052), (.93, .008)], np.clip(s, .29, .93)), .0034) * suave(.30, .33, s) * suave(.93, .88, s) * (1 - blanco))   # línea lateral
    # la cara: raya de la boca, surco de la quijada, narina y sombra honda del opérculo
    q = z - boca(s); hay = suave(BOCA + .003, BOCA - .012, s); c = mezclar(c, "#f9a862", .34 * hay * campana(q + .0056, .0036)); c = mezclar(c, "#8a340f", .58 * suave(BOCA + .002, BOCA - .026, s) * campana(q, .0018))   # la raya se pierde antes de la comisura
    r = np.hypot(s - OJO[0], z - OJO[1]); c = mezclar(c, "#5a1c08", .7 * campana(np.hypot(s - .070, z - .068), .0020))
    c = mezclar(c, "#a83f0c", .20 * campana(r - .0405, .0055) * (.35 + .65 * suave(-.012, .030, z - OJO[1])))   # la sombra del pliegue que rodea al ojo, más arriba que abajo
    raiz = estirar(a_la_orilla(s[::4, ::4], z[::4, ::4], linea(RAIZ)(np.linspace(0, 1, 9))), s.shape); c = c * (1 - .26 * campana(raiz, .017) * suave(-.012, .010, s - .350 - .10 * np.clip(-.05 - z, 0, .1)) * (1 - .3 * blanco))[..., None]   # sombra de contacto detrás de la aleta del pecho
    for i, (x, w) in enumerate(curva([(0, .176, .034), (.4, .180, .004), (.7, .168, -.022), (1, .146, -.042)], np.linspace(0, 1, 11))): c = mezclar(c, "#ffbe6c", (.10 + .05 * np.sin(i * 4.)) * campana(np.hypot(s - x - .0036 * np.sin(i * 7.), z - w - .0030 * np.cos(i * 5.)), .0020))   # poros sueltos bajo el ojo: apenas, o se leen como costura
    g = s - operculo(z); c = mezclar(c, "#7a2b08", .45 * campana(g - .004, .0045) * suave(-.15, -.11, z) * suave(.115, .08, z))
    base = nubes(z * 60, s * 5, octavas=3, semilla=41, k=3); c = mezclar(c, de_cola((s - .990) / .215), suave(.990, 1.010, s) * (1 - suave(.004, -.002, f)))   # ya sobre la cola, su color; y se deshace entre los radios
    # el agua no moja parejo: manchas alargadas, cortadas escama por escama, y de vez en cuando una que destella
    roto = suave(-.25, .55, nubes(s * 7, z * 26, octavas=3, semilla=51)) * (.35 + .65 * suave(-.4, .5, nubes(s * 34, z * 60, octavas=2, semilla=52, k=3))); chispa = suave(.93, .99, tono) * cuero
    moja = tercio * (.10 + .90 * roto) * (1 - .55 * cuero + .55 * cuero * (.25 + 1.3 * tono * h)) + .30 * chispa * suave(.35, .6, alto)
    return dict(color=np.clip(c, 0, 1), alfa=np.where(s > .97, suave(.0040, .0005, f + .001 * base), 1.), moja=np.clip(moja * (1 - .45 * blanco) * (.45 + .55 * suave(.10, .30, s)), 0, 1), relieve=ESCALA * (cuero * .00046 * h * (1 - .3 * blanco) + .00010 * poro + .00012 * peca * (1 - cuero)))


# ---------- las aletas ----------
# Cada radio de la de arriba: dónde nace (s) y dónde acaba (s, z), Primero las 11 espinas, medio plegadas; luego la parte blanda.
DORSAL = [(.318, .345, .296), (.340, .384, .321), (.363, .420, .334), (.387, .453, .341), (.412, .484, .340), (.437, .514, .333), (.463, .543, .322), (.489, .571, .309), (.515, .599, .295), (.542, .629, .282), (.570, .660, .270),
          (.598, .693, .264), (.625, .727, .269), (.652, .762, .276), (.678, .797, .280), (.703, .831, .280), (.727, .863, .276), (.750, .893, .267), (.772, .918, .254), (.793, .938, .238), (.813, .951, .219), (.832, .958, .198), (.850, .957, .177), (.868, .950, .156), (.888, .940, .137), (.910, .930, .121)]
ANAL = [(.672, -.200), (.705, -.224), (.745, -.240), (.787, -.249), (.828, -.248), (.866, -.238), (.900, -.219), (.926, -.195), (.942, -.168), (.947, -.142), (.942, -.120), (.930, -.106)]
COLA = [(1.052, .128), (1.093, .145), (1.132, .156), (1.166, .151), (1.190, .128), (1.206, .091), (1.215, .046), (1.218, .000), (1.215, -.046), (1.206, -.091), (1.190, -.128), (1.166, -.151), (1.132, -.156), (1.093, -.145), (1.052, -.128)]
RAIZ = [(.343, -.030), (.3445, -.044), (.347, -.058), (.351, -.072), (.357, -.084)]   # la aleta del pecho nace de una base angosta y redonda
PECTORAL = [(.353, .016), (.361, .059), (.389, .093), (.430, .105), (.473, .091), (.512, .059), (.542, .016), (.557, -.034), (.557, -.082), (.542, -.123), (.513, -.149), (.473, -.157), (.432, -.145), (.397, -.120)]
PELVICA = [(.440, -.304), (.470, -.320), (.502, -.322), (.530, -.306), (.548, -.280), (.553, -.251), (.541, -.226), (.515, -.210)]


def linea(puntos):
    p = [(i / (len(puntos) - 1), *q) for i, q in enumerate(puntos)]; return lambda u: curva(p, u)


def a_la_orilla(S, Z, E):
    """Distancia de cada punto a la línea de la orilla (E: n×2)."""
    d = np.full(S.shape, 9.)
    for (x, z), k in zip(E[:-1], np.diff(E, axis=0)):
        t = np.clip(((S - x) * k[0] + (Z - z) * k[1]) / (k @ k + 1e-12), 0, 1); d = np.minimum(d, np.hypot(S - x - t * k[0], Z - z - t * k[1]))
    return d


class Aleta:
    """Lámina sin grueso. raiz(u) y orilla(u) dan (s, z); fuera(u, v), cuánto se separa del centro. n radios, los primeros `espinas` sin ramas.
    deja: cuánta luz la atraviesa; tinte: color hacia el que tira; nace: en qué trecho aparece desde la piel; negro: ancho del filo; tela: cuánto tapa la membrana; carnosa: hasta dónde sube la piel con escamas; pegada: de qué costado (-1 o 1) sale tendida sobre la piel; lados: si el filo da la vuelta por los costados."""

    def __init__(a, nombre, raiz, orilla, n, fuera, espinas=0, comba=0., negro=.020, tela=.90, carnosa=.55, semilla=1, bandas=(), lados=(True, True), recorte=.008, deja=.58, tinte=None, nace=0, pegada=0, mallado=(420, 120)):
        a.nombre, a.raiz, a.orilla, a.n, a.fuera, a.espinas, a.comba, a.semilla, a.lados, a.recorte, a.pegada = nombre, raiz, orilla, n, fuera, espinas, comba, semilla, lados, recorte, pegada
        a.pintura = lambda: cuaderno(nombre, lambda: a._pintar(negro, tela, carnosa, bandas, deja, tinte, nace)); a.mallado = mallado

    def poner(a, gris=False, agua=1.):
        """La lámina en la escena: (objeto, puntos en L). agua: cuánta de la que dejaba pasar deja; contra un fondo muy azul, el naranja a medias se ve rosa."""
        n = a.nombre; m = None
        if not gris:
            q = a.pintura(); f = q['alfa']; q['alfa'] = f + (1 - f) * (1 - agua) * suave(.40, .66, f)
            if agua < 1 and not n.startswith('pectoral'):   # y sin tanta agua que la enfríe, la membrana vuelve a su amarillo
                k = .60 * (1 - agua) * suave(.15, .60, np.linspace(0, 1, len(f)))[:, None]; tono = lambda x: np.stack([x[..., 0], x[..., 1] * (1 + k * (1 - x.min(-1) / np.maximum(x.max(-1), 1e-4))), x[..., 2]], -1); q['color'], q['luz'] = tono(q['color']), tono(q['luz'])
            m = Mat(n); m = petalo(n, imagen(n, q['color']), m.foto(imagen(n + '-paso', q['paso'], dato=True)), imagen(n + '-luz', q['luz']), imagen(n + '-relieve', q['relieve'], dato=True), imagen(n + '-alfa', q['alfa'], dato=True), aspero=.52, brillo=0., m=m); next(k for k in m.a.nodes if k.type == 'BSDF_PRINCIPLED').inputs['Specular IOR Level'].default_value = .06
        P, c, uv = rejilla(a.lamina, *a.mallado); return malla(n, P, c, uv, m), P

    def plano(a, u, v):
        """(s, z) con los radios un poco arqueados y la orilla recortada entre espina y espina."""
        fase = np.abs((u * (a.n - 1)) % 1 - .5) * 2; e = suave(a.espinas - .3, a.espinas - 1.2, u * (a.n - 1)) if a.espinas else 0 * u
        v = v * (1 - suave(.4, 1, v) * (.075 * e * suave(a.espinas - 1, a.espinas - 6, u * (a.n - 1)) * np.cos(np.pi / 2 * fase)**2 + .006 * (1 - e) * (1 - fase))); R, T = a.raiz(u), a.orilla(u); T = T - (T - R) * (a.recorte * (1 - e) / np.linalg.norm(T - R, axis=-1))[..., None]; D = T - R; M = (R + T) / 2 + a.comba * np.stack([-D[..., 1], D[..., 0]], -1); w = v[..., None]
        return R * (1 - w)**2 + 2 * M * w * (1 - w) + T * w * w

    def lamina(a, u, v):
        Q = a.plano(u, v)
        if a.pegada:   # sigue la piel y se separa conforme se aleja de la raíz hacia atrás: así los dos costados del abanico quedan tendidos y no se doblan
            w = np.clip((Q[..., 0] - RAIZ[1][0]) / .195, 0, 1.1); y = a.fuera(u, w); y = y + (a.pegada * (costado(Q[..., 0], Q[..., 1]) + .0055 + .012 * w) - y) * suave(.62, .08, w)
        else: y = a.fuera(u, v)
        return np.stack([-Q[..., 0], y, Q[..., 1]], -1)

    def _pintar(a, negro, tela, carnosa, bandas, deja, tinte, nace):
        U, V = texeles(2048, 768); Q = a.plano(U, V); s, z = Q[..., 0], Q[..., 1]; k = np.linspace(.55, 1, 20)
        E = np.concatenate([*([a.plano(0 * k, k)] if a.lados[0] else []), a.plano(np.linspace(0, 1, a.n * 14), np.ones(a.n * 14)), *([a.plano(0 * k + 1, k[::-1])] if a.lados[1] else [])])
        d = estirar(a_la_orilla(s[::4, ::4], z[::4, ::4], E), s.shape)
        blando = (np.floor(U * (a.n - 1) + .5) >= a.espinas).astype(float); x = U * (a.n - 1) * (1 + blando); p = (x + .5) % 1 - .5; i = np.floor(x + .5)   # en lo blando, el doble de radios y más finos
        a1, a2 = .25 * np.clip((V - .42) / .58, 0, 1) * blando, .11 * np.clip((V - .74) / .26, 0, 1) * blando   # el radio se abre en dos, y cerca de la orilla otra vez en dos
        lejos = np.abs(np.abs(np.abs(p) - a1) - a2); rayo = campana(lejos, np.where(blando > 0, .115 * (1 - .50 * V), .085 * (1 - .6 * V))); azar = estudio._azar(i, 0 * i, semilla=a.semilla)
        n = nubes(U * a.n * .9, V * 4, octavas=4, semilla=a.semilla); fino = ruido(U * a.n * 9, V * 5, octavas=2, semilla=a.semilla + 5)
        c = mezclar(de_cola(V + .10 * n + .07 * (azar - .5)), "#c4500c", .58 * rayo * suave(.05, .30, V)) * (1 + .06 * fino)[..., None]
        c = c * (1 - .06 * suave(.35, .75, V))[..., None]   # sin esto la orilla, a contraluz, se quema y pierde el naranja
        if tinte: c = mezclar(c, tinte, .55 * suave(.12, .5, V) * (1 - .3 * rayo))
        carne = suave(carnosa, carnosa * .25, V + .05 * n); vidrio = suave(.45, .84, V + .03 * n) * (1 - .55 * rayo) * (.12 if nace else .3 if a.n < 9 else 1)   # el tercio de afuera deja ver el agua entre los radios
        c = mezclar(c, "#f06a0c", .45 * vidrio)   # más roja donde se le mezcla el azul del agua: si no, se va a verde
        alfa = np.clip(tela + (1 - tela) * rayo * .8 + .35 * carne + .04 * fino, 0, 1) * (1 - .31 * vidrio)
        if a.nombre == 'cola': carne = carne * .2; c = c * (1 + .05 * suave(.50, .06, V))[..., None]   # la raíz, que casi no deja pasar luz, tan clara como el centro: si no, se ve como una pieza encimada
        else: c = mezclar(c, naranja(s, np.clip(z, panza(s) - .02, lomo(s) + .02)), carne)
        # el filo: café casi negro, del 30 al 100 % de ancho a lo largo de la aleta, que se deshace hacia adentro por los radios, unos más largos que otros
        ancho = negro * (.30 + .70 * suave(-.38, .42, nubes(U * 4.2, 0 * U, octavas=2, semilla=a.semilla + 20))) * (.12 + .88 * suave(.45, .92, V)); largo = negro * (.15 + 1.5 * (1 if a.n > 8 else .25) * estudio._azar(i, 0 * i, semilla=a.semilla + 31)**2) * rayo * ancho / negro
        filo = suave(1.40 * ancho + 1.9 * largo + .0012, .86 * ancho + .6 * largo - .0008, d + .0022 * fino)
        if nace: filo = filo * suave(.02, .16, np.minimum(U, 1 - U))   # hacia los costados del abanico el filo se acaba
        c = mezclar(c, "#150a05", .92 * filo); alfa = np.maximum(alfa, .96 * filo) * (.25 + .75 * np.maximum(suave(.0, .0045, d), .8 * rayo))   # y afuera acaba en sus puntas
        if bandas:
            f, hilo = franja(s, z, bandas); f = f + .003 * nubes(z * 26, s * 26, octavas=3, semilla=11, k=3); m = negro_de(s, z, hilo); c = mezclar(c, "#22130b", .88 * suave(m + .003, m - .002, f) * suave(.0004, .0026, m))
            c = mezclar(c, mezclar("#fafdff", "#ccdae6", .32 * rayo), suave(.002, -.002, f)); alfa = np.maximum(alfa, .97 * suave(m + .004, m, f) * suave(0, .003, d))
        if nace:   # sale de la piel sin costura: ni en la raíz ni por los dos costados del abanico
            lado = np.minimum(U, 1 - U); alfa = alfa * suave(0, nace, V + .04 * n) * (1 - (1 - suave(0, .20, lado)) * suave(1.02, .76, V))
        return dict(color=np.clip(c, 0, 1), alfa=np.clip(alfa, 0, 1), paso=deja * (1 - .9 * np.maximum(carne, .75 * suave(.45, .75, c.min(-1)))), luz=np.clip(c * mezclar([1.10, .74, .30], [1.0, 1.0, 1.0], suave(.3, .7, c.min(-1))), 0, 1), relieve=ESCALA * .00036 * rayo * (.82 + .09 * suave(.3, .6, V) * (1 + np.cos(V * TAU * 46))))


def aletas():
    n = len(DORSAL); r = np.array(DORSAL); t = np.linspace(0, 1, n); base = lambda u: np.interp(u, t, r[:, 0]); ba = lambda u: .662 + .245 * u
    yield Aleta('dorsal', lambda u: np.stack([base(u), lomo(base(u)) - .012], -1), linea(r[:, 1:]), n, lambda u, v: .006 * v**1.5 * np.sin(TAU * 1.7 * u + 1), espinas=11, comba=.05, negro=.0185, tela=.92, carnosa=.62, bandas=(1,), mallado=(900, 110))
    yield Aleta('anal', lambda u: np.stack([ba(u), panza(ba(u)) + .012], -1), linea(ANAL), 14, lambda u, v: .006 * v**1.5 * np.sin(TAU * 1.2 * u), comba=-.05, negro=.0185, bandas=(1,), semilla=3)
    yield Aleta('cola', linea([(.985, .090), (.992, .045), (.995, 0), (.992, -.045), (.985, -.090)]), linea(COLA), 16, lambda u, v: .007 * v**1.5 * np.sin(TAU * 1.5 * u + .6), negro=.0190, carnosa=.50, bandas=(2,), semilla=2, recorte=.002, mallado=(520, 140))
    for l in (-1, 1):   # las pares nacen pegadas a la piel y se abren un poco hacia afuera
        yield Aleta(f'pectoral{l}', linea(RAIZ), linea(PECTORAL), 17, lambda u, v, l=l: l * (.108 + .040 * v + .020 * v * v + .006 * np.sin(TAU * 1.4 * u + 1) * v**1.4),
                    comba=.02, negro=.0165, tela=.94, carnosa=.55, deja=.30, tinte="#ff9420", nace=.30, pegada=l, semilla=4)
        yield Aleta(f'pelvica{l}', linea([(.336, -.206), (.349, -.206), (.362, -.205), (.376, -.204), (.392, -.203)]), linea(PELVICA), 7, lambda u, v, l=l: l * (.024 + .016 * v + .010 * u * v), espinas=1, comba=-.04, negro=.0200, tela=.95, deja=.22, semilla=5, lados=(False, False))


def ojos():
    """Un globo apenas salido: alrededor, el mismo naranja de la cara; luego el anillo oscuro del iris y la pupila negra casi redonda."""
    U, V = texeles(768, 384); a, r = U * TAU, V; fibra = ruido(np.cos(a) * 7, np.sin(a) * 7, r * 2, octavas=3, semilla=5); r = r * R_GLOBO / R_OJO
    px, pz = r * np.cos(a), r * np.sin(a); oval = r * (1 + .045 * np.cos(2 * (a - 2.35)))   # la pupila, apenas inclinada hacia la boca
    c = naranja(OJO[0] - px * R_OJO, OJO[1] + pz * R_OJO) * (1 + .08 * fibra)[..., None]; c = mezclar(c, "#5a260b", .86 * suave(.86, .74, oval))   # el anillo del iris, café naranja muy oscuro: el 18 % del radio
    c = mezclar(c, "#030405", suave(.622, .592, oval)); c = mezclar(c, "#8fb4c6", .30 * campana(np.hypot((px - .12) / .13, (pz - .33) / .058), 1.)); mat = piel('ojo', imagen('ojo', np.clip(c, 0, 1)), humedo=.10, aspero=.42, carne=.1, Specular_IOR_Level=.20, Coat_Roughness=.40)
    for l in (-1, 1):
        s, z = OJO; e = .012; n = np.array([(costado(s + e, z) - costado(s - e, z)) / 2 / e, 1, -(costado(s, z + e) - costado(s, z - e)) / 2 / e]); n = n / np.linalg.norm(n) * [1, l, 1]   # asentado en la piel, mira hacia donde ella mira
        C = np.array([-s, l * float(costado(s, z)), z]) - .0032 * n; x = np.cross([0, 0, 1.], n); x /= np.linalg.norm(x); z = np.cross(n, x)
        f = lambda u, v: C + R_GLOBO * v[..., None] * (np.cos(u * TAU)[..., None] * x + np.sin(u * TAU)[..., None] * z) + .0108 * np.sqrt(np.clip(1 - v**2, 0, 1))[..., None] * n
        P, k, uv = rejilla(f, 97, 48); yield f'ojo{l}', malla(f'ojo{l}', P, k[:, ::-1], uv, mat), P


MOJADO = .75   # cuánta agua lleva encima


class Pez:
    """El animal estirado. partes: {nombre: (objeto, puntos en L)}; posar(f) lleva cada parte a su lugar en la escena."""

    def __init__(p, mallado=(760, 900), gris=False, agua=1.):
        P, c, uv = rejilla(cuerpo, *mallado); m = None
        if not gris:
            q = cuaderno('pez', texturas_cuerpo); m = piel('pez', imagen('pez', q['color']), humedo=0., aspero=.46, carne=.18, hondo=.035, relieve=imagen('pez-relieve', q['relieve'], dato=True), Specular_IOR_Level=.10, Coat_Roughness=.34)
            b = next(n for n in m.a.nodes if n.type == 'BSDF_PRINCIPLED').inputs; m.poner(b['Alpha'], m.foto(imagen('pez-alfa', q['alfa'], dato=True)))
            m.poner(b['Coat Weight'], m.op('MULTIPLY', m.foto(imagen('pez-moja', q['moja'], dato=True)), MOJADO)); m.poner(b['Coat Normal'], m.relieve(m.foto(bpy.data.images['pez-relieve']), 2.2))   # el agua sobre la piel: solo brilla a trechos
        p.partes = {'pez': (malla('pez', P, c, uv[:, ::-1], m), P)}; p.partes.update({a.nombre: a.poner(gris, agua) for a in aletas()})
        for n, o, P in ojos(): p.partes[n] = (o, P)

    def posar(p, mover):
        for n, (o, P) in p.partes.items():
            o.data.vertices.foreach_set('co', np.asarray(mover(n, P), np.float32).ravel()); o.data.update()


def en_escena(P, x=0, y=0, z=0, centro=(-.60, 0, 0)):
    return girar((np.asarray(P, float) - centro) * ESCALA, x=x, y=y, z=z)


# ---------- la columna ----------
class Columna:
    """La columna como una cadena que no se estira: medio recorrido hacia cada lado a cada altura, en L, y una onda que viaja a la cola."""

    def __init__(c, recorrido=((0, .020), (.22, .012), (.5, .030), (.8, .052), (1., .072), (1.21, .100), (1.4, .126)), largo_onda=1.45, pivote=.35, cabeceo=None, desfase=0., rezago=(.25, .45)):
        """largo_onda: uno, o cómo cambia de la cabeza a la cola. cabeceo: (cuánto, hasta dónde): la cabeza no ondula, se va un poco al lado contrario de la punta de la cola. rezago: cuánto tarda la aleta de la cola, y cuánto su orilla."""
        c.s = np.linspace(-.12, 1.42, 1200); c.d = c.s[1] - c.s[0]; c.i = np.searchsorted(c.s, pivote); c.cabeceo, c.desfase, c.rezago = cabeceo, desfase, rezago
        c.fi = TAU / largo_onda * c.s if np.isscalar(largo_onda) else np.cumsum(TAU / curva(largo_onda, c.s)) * c.d   # cuánto se rezaga la onda en cada altura
        c.A = np.maximum(curva([(-.12, 0. if cabeceo else .030), *recorrido], c.s), 0)

    def _onda(c, fase):
        fase = fase + c.desfase; y = c.A * np.cos(fase - c.fi)
        if c.cabeceo:
            y = y - c.cabeceo[0] * np.maximum(1 - c.s / c.cabeceo[1], 0) * np.cos(fase - np.interp(1.21, c.s, c.fi)); n = 60; k = np.hanning(n + 1); k /= k.sum()
            y = np.convolve(np.pad(y, n // 2, mode='reflect', reflect_type='odd'), k, 'valid')
        return y, np.arcsin(np.clip(np.gradient(y, c.d), -.95, .95))

    def en(c, fase):
        """La función que lleva puntos del pez estirado a su lugar en este momento del nado."""
        y, a = c._onda(fase); x = np.cumsum(np.cos(a)) * c.d; x = c.s[c.i] + x - x[c.i]
        def mover(P):
            P = np.asarray(P, float); t = lambda v: np.interp(-P[..., 0], c.s, v); g = t(a)
            return np.stack([-t(x) + P[..., 1] * np.sin(g), t(y) + P[..., 1] * np.cos(g), P[..., 2]], -1)
        return mover

    def giro(c, fase, s): return np.interp(s, c.s, np.degrees(c._onda(fase)[1]))


def coletazo():
    """El nado de la página: la onda empieza detrás de la cabeza y crece hasta la cola. En el cuadro 2 y en el 10 de 16, la punta pasa por el centro y el cuerpo va derecho."""
    return Columna(((0, 0.), (.18, .004), (.34, .017), (.5, .036), (.8, .068), (1., .090), (1.21, .121), (1.4, .150)),
                   ((0, 1.), (.6, 1.), (1., 2.4), (1.4, 3.)), cabeceo=(.015, .30), desfase=DESFASE, rezago=(.32, .60))


DESFASE = 1.81   # para que la punta cruce por el centro en esos cuadros


def bisagra(P, punto, eje, grados):
    """Gira puntos alrededor de una recta; grados puede ser uno por punto."""
    k = np.asarray(eje, float); k = k / np.linalg.norm(k); g = np.broadcast_to(np.radians(grados), P.shape[:-1])[..., None]; v = P - punto
    return punto + v * np.cos(g) + np.cross(k, v) * np.sin(g) + k * (v @ k)[..., None] * (1 - np.cos(g))


def nado(fase, c):
    """Lleva cada parte del pez estirado a su lugar en ese momento del coletazo. Todo da una vuelta entera con la fase: los cuadros empalman."""
    ahora, tarde, mas_tarde = c.en(fase), c.en(fase - c.rezago[0]), c.en(fase - c.rezago[1])

    def mover(n, P):
        s, z = -P[..., 0], P[..., 2]; l = -1 if n.endswith('-1') else 1; Q = P
        if n == 'pez':      # el opérculo respira apenas
            g = s - operculo(z); aire = suave(-.13, -.01, g) * suave(.004, -.002, g) * suave(-.15, -.08, z) * suave(.115, .06, z) * suave(.02, .06, np.abs(P[..., 1]))
            Q = P + np.stack([0 * s, np.sign(P[..., 1]) * aire * .0035 * np.sin(fase + 2.), 0 * s], -1)
        elif n == 'cola':   # blanda: va atrás del cuerpo, y su orilla más atrás todavía
            h = suave(1.0, 1.10, s)[:, None]; k = suave(1.08, 1.22, s)[:, None]; return ahora(P) * (1 - h) + (tarde(P) * (1 - k) + mas_tarde(P) * k) * h
        elif n in ('dorsal', 'anal'):   # la parte blanda tiembla y se rezaga
            h = np.clip((z - lomo(s)) / .10, 0, 1) if n == 'dorsal' else np.clip((panza(s) - z) / .10, 0, 1); b = h * suave(.55, .75, s); R = ahora(P); R = R + (tarde(P) - R) * b[:, None]
            R[:, 1] += .006 * b * np.sin(2 * fase - 17 * s) + .0025 * h * np.sin(fase - 9 * s); return R
        elif n.startswith('pectoral'):   # casi pegada al cuerpo; un empujón suave por ciclo, una y luego la otra
            raiz = np.array([-.348, l * .110, -.058]); lejos = np.clip(np.linalg.norm(P - raiz, axis=1) / .20, 0, 1.1); f = fase + (0 if l < 0 else np.pi) - .9 * lejos; abre = (.5 + .5 * np.cos(f))**1.6
            Q = P.copy(); eje = raiz[2] - .12 * (s - .348); Q[:, 2] = eje + (z - eje) * (1 - .20 * (1 - abre) * lejos); Q = bisagra(Q, raiz, (.10, 0, 1), -l * (-1 + 17 * abre) * suave(0, .30, lejos)); Q = bisagra(Q, raiz, (1, 0, 0), l * 5 * np.sin(f) * suave(0, .5, lejos)); Q[:, 1] = l * np.maximum(l * Q[:, 1], costado(-Q[:, 0], Q[:, 2]) + .0045)   # nunca se hunde en la piel
        elif n.startswith('pelvica'):
            h = np.clip((panza(s) + .01 - z) / .10, 0, 1.1); Q = P + np.stack([-.012 * h * (1 + np.sin(fase + .4 * l)), .010 * h * np.sin(fase - 1.2 + .3 * l), .006 * h * np.sin(fase + .4 * l)], -1)
        return ahora(Q)
    return mover


def mar(e, luz=1.35, pozo="#8a979c", costado="#b4c6cd", claro="#dcedf4", arriba="#f2fcff", brilla=False):
    """Cambia la luz del estudio por la del mar: claridad ancha de arriba, sombra fría abajo y ningún punto de brillo (la piel mojada, bajo el agua, casi no los tiene)."""
    for o in [o for o in bpy.data.objects if o.name.startswith('ventana')]: bpy.data.objects.remove(o)
    w = Mat('', e.esc.world); z = w('SeparateXYZ', {0: w('TexCoord').outputs['Generated']}).outputs[2]
    c = w.rampa(w.op('MULTIPLY_ADD', z, .5, .5), [(0, pozo), (.38, pozo), (.56, costado), (.74, claro), (.90, arriba), (1, arriba)], suave=True)
    e.fondo_del_mundo = w('Background', {'Color': c, 'Strength': luz}); w.poner(w('OutputWorld').inputs[0], e.fondo_del_mundo)
    e.sol.data.color, e.contraluz.data.color = col("#f2fcff"), col("#fff6e6"); e.sol.visible_glossy = brilla; e.contraluz.visible_glossy = False


def luz_de_las_pares(e):
    """Las aletas del pecho y del vientre reciben su propio sol, sin la sombra recta del cuerpo: en el agua la luz llega de todos lados, y esa sombra las hacía ver como papel doblado. A las de abajo les toca menos."""
    tapan = bpy.data.collections.new('tapan')
    for x in coleccion('luz').objects: tapan.objects.link(x)
    luces = {'pectoral': 1., 'pelvica': .30}
    for nombre in ('', *luces):
        o = e.sol
        if nombre: o = e.sol.copy(); o.data = e.sol.data.copy(); o.data.energy *= luces[nombre]; e.esc.collection.objects.link(o); o.light_linking.blocker_collection = tapan
        c = bpy.data.collections.new('alumbra'); o.light_linking.receiver_collection = c
        for x in [x for x in e.esc.objects if x.type == 'MESH']:
            if x.name.startswith(nombre) if nombre else not x.name.startswith(tuple(luces)): c.objects.link(x)


# ---------- el avatar ----------
def anemona():
    """Una sola anémona, detrás y abajo, muy desenfocada: todos los tentáculos con los mismos colores (la punta lila) y mecidos hacia el mismo lado por la corriente."""
    r = np.random.default_rng(4); ms = []
    for i, k in enumerate((.94, .97, 1., 1.03, 1.06)):
        m = Mat(f"anemona{i}"); h = m('SeparateXYZ', {0: m('TexCoord').outputs['UV']}).outputs[0]
        tono = lambda f: m.rampa(h, [(u, np.clip(col(x) * k * f, 0, 1)) for u, x in ((0, "#2e6f78"), (.50, "#6fb3a0"), (.80, "#6fb3a0"), (.95, "#c3a6e0"), (1, "#c3a6e0"))])   # el lila entra poco a poco
        ms.append(petalo("", tono(1.), .72, luz=tono(1.35), aspero=.65, brillo=0., m=m))   # la luz de arriba le atraviesa la punta
    for _ in range(130):
        y = r.uniform(7., 13.); e = (9 + y) / 12.5; x = r.uniform(-2.5, 2.5); largo, gordo, va = e * (r.uniform(.70, 1.35) + .30 * abs(x)), e * r.uniform(.080, .112), np.tan(np.radians(r.uniform(10, 20))); onda = r.uniform(-.05, .05) * e
        h = np.linspace(0, 1, 60); g = gordo * (1.05 - .15 * h + .20 * suave(.80, .95, h)) * np.sqrt(np.clip(1 - np.clip((h - .93) / .07, 0, 1)**2, 0, 1))
        P = np.stack([e * x - largo * va * h**1.4 + onda * np.sin(TAU * .8 * h), y - .1 * h, -2.2 * e + largo * h], -1); malla("anemona", *tubo(P, g, 20, 60), material=ms[r.integers(5)], en='fondo')


def avatar():
    estudio.SOL = np.array([.38, -.50, .78]) / np.linalg.norm([.38, -.50, .78])
    e = Estudio("pez", cielo=("#07316f", "#0a5cae", "#1b8fd6", "#8fe2f5"), suelo="#1c5f8c", halo="#f2ffe6", apertura=.20, sol=6.4, contraluz=4.2); mar(e, luz=1.3, brilla=True)
    pose = lambda P: en_escena(P, x=-3, y=-6, z=-33, centro=(-.555, 0, -.01)) * 1.27; f = nado(2.5, Columna()); Pez(agua=.35).posar(lambda n, P: pose(f(n, P)))
    ojo = pose(f('ojo-1', np.array([[-OJO[0], -float(costado(*OJO)), OJO[1]]])))[0]; e.camara.data.dof.focus_distance = float(ojo[1] - e.camara.location.y) + .10   # nítido en el ojo
    def ondas(x, y):   # la red de luz que hace la superficie del mar
        a, b, _ = celdas(x * 1.7 + .4 * ruido(x * 1.5, y * 1.5, semilla=3), y * 1.7 + .4 * ruido(x * 1.5, y * 1.5, semilla=8), semilla=5); return np.clip(.30 + .95 * np.exp(-(b - a) / .16), 0, 1)
    anemona(); burbujas([((.98, -.6, .74), .050), ((.84, -.2, .95), .028), ((1.10, .2, .48), .022)]); e.tamiz(ondas, nitidez=1.6); luz_de_las_pares(e)
    e.luces_de_fondo(11, ("#eaffff", "#fff4cf"), fuerza=1.8, zona=((-2.6, 2.6), (3, 10), (.4, 2.6)), libre=1.0, tam=(.008, .06)); e.terminar()


if __name__ == '__main__' and bpy: avatar()
elif __name__ == '__main__':   # adelanta las texturas: python pez.py [detalle, 1 o .5] [cuáles]
    estudio.DETALLE = float(sys.argv[1]) if len(sys.argv) > 1 else 1.
    for n, f in [('pez', lambda: cuaderno('pez', texturas_cuerpo)), *((a.nombre, a.pintura) for a in aletas())]:
        if n in sys.argv[2:] or len(sys.argv) < 3: f()
