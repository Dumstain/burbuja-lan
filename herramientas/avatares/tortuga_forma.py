"""La tortuga verde (Chelonia mydas), pieza por pieza: formas y color de cada punto. tortuga.py pone materiales, agua y luz.
Todo esto es numpy: «python tortuga_forma.py CARPETA prueba|foto» lo calcula sin Blender y lo guarda junto a las pruebas; así Blender solo toma la foto.

Marco del cuerpo: +x hacia la cabeza, +y a su izquierda, +z hacia el lomo. El caparazón mide C = 1.11 de largo y su orilla queda en z = 0.
La concha es una superficie trazada; piel, cuello, cabeza y aletas son volúmenes que se funden y se pintan punto por punto.
Marco de la cabeza: su largo H vale 1, +x al hocico (en x = .5), +z arriba, centro en la mitad del cráneo.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *

uno = lambda v: np.asarray(v, float) / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-12)
junto = lambda *k: np.stack(np.broadcast_arrays(*k), -1)


def por_partes(f, *A, parte=30000, hilos=6):
    """f sobre arreglos largos, a pedazos y en varios hilos. f devuelve un arreglo o varios."""
    from concurrent.futures import ThreadPoolExecutor
    n = len(A[0])
    if n <= parte: return f(*A)
    with ThreadPoolExecutor(hilos) as h: R = list(h.map(lambda i: f(*[a[i:i + parte] for a in A]), range(0, n, parte)))
    return tuple(np.concatenate(k) for k in zip(*R)) if isinstance(R[0], tuple) else np.concatenate(R)


def bulto(P, c, r):
    """Elipsoide. Distancia aproximada, buena cerca de la orilla."""
    q = np.abs((P - np.asarray(c, float)) / np.asarray(r, float)) + 1e-9; k = np.sqrt((q**2).sum(-1)); return (k - 1) * k / np.sqrt((q**2 / np.square(r)).sum(-1))


def solido(f, caja, paso, B=10):
    """Malla de un volumen (f negativa adentro), sin salir de numpy. Mide solo cerca de la superficie, pone un vértice en cada celda
    que la cruza y lo lleva a su lugar exacto: el brillo no enseña la cuadrícula."""
    a = np.asarray(caja[0], float); n = np.ceil((np.asarray(caja[1], float) - a) / paso / B).astype(int) + 1
    centro = junto(*np.meshgrid(*[(np.arange(m) * B + (B - 1) / 2) * paso + o for m, o in zip(n, a)], indexing='ij')); lejos = f(centro.reshape(-1, 3)).reshape(n)
    d = np.sign(lejos).astype(np.float32).repeat(B, 0).repeat(B, 1).repeat(B, 2); celda = junto(*np.meshgrid(*[np.arange(B)] * 3, indexing='ij')).reshape(-1, 3)
    for cual in np.array_split(np.argwhere(np.abs(lejos) < 1.9 * B * paso), max(1, int((np.abs(lejos) < 1.9 * B * paso).sum()) // 400)):
        if len(cual): i = (cual[:, None] * B + celda).reshape(-1, 3); d[i[:, 0], i[:, 1], i[:, 2]] = f(i * paso + a)
    m = d < 0; suma = sum(m[x:m.shape[0] - 1 + x, y:m.shape[1] - 1 + y, z:m.shape[2] - 1 + z].astype(np.uint8) for x in (0, 1) for y in (0, 1) for z in (0, 1))
    viva = (suma > 0) & (suma < 8); num = np.full(viva.shape, -1, np.int32); num[viva] = np.arange(viva.sum()); v = (np.argwhere(viva) + .5) * paso + a; caras = []
    for e in range(3):
        o, u = [k for k in range(3) if k != e]; s = [slice(1, -1)] * 3; s[e] = slice(0, -1); t = list(s); t[e] = slice(1, None)
        x = m[tuple(s)]; q = np.argwhere(x != m[tuple(t)]); q[:, o] += 1; q[:, u] += 1; dentro = m[q[:, 0], q[:, 1], q[:, 2]]; w = []
        for i, j in ((1, 1), (0, 1), (0, 0), (1, 0)): r = q.copy(); r[:, o] -= i; r[:, u] -= j; w.append(num[r[:, 0], r[:, 1], r[:, 2]])
        w = np.stack(w, 1); al = dentro if e != 1 else ~dentro; caras.append(np.where(al[:, None], w, w[:, ::-1]))
    h = paso * .35
    for _ in range(4):
        G = np.stack([f(v + h * i) - f(v - h * i) for i in np.eye(3)], -1) / (2 * h); v = v - np.clip(f(v) / ((G**2).sum(-1) + 1e-9), -paso, paso)[:, None] * G
    return v, np.concatenate(caras)


# ---------- caparazón ----------
ORILLA = [(0, .470, 0), (.08, .463, .120), (.17, .412, .245), (.27, .305, .345), (.38, .150, .418), (.50, -.030, .440), (.62, -.210, .405), (.74, -.372, .318), (.85, -.505, .212), (.94, -.597, .098), (1, -.640, 0)]
ANILLO = [(0, .885), (.15, .845), (.35, .800), (.60, .790), (.82, .825), (1, .880)]                       # dónde empiezan las placas de la orilla
PERFIL = [(0, 1), (.20, .975), (.40, .885), (.58, .735), (.72, .555), (.84, .345), (.93, .165), (1, .045)]
ALTO = .285
COSTURAS = np.array([.232, .030, -.180, -.375]); ZIG = np.array([(.45, .115), (.345, .178), (.232, .112), (.133, .182), (.030, .106), (-.075, .176), (-.180, .094), (-.283, .146), (-.375, .056), (-.52, .150)])
COSTADOS = [((.133, .182), (.120, .285), (.128, .46)), ((-.075, .176), (-.098, .270), (-.112, .46)), ((-.283, .146), (-.318, .230), (-.352, .40))]
MARGINALES = np.array([.035, .125, .215, .300, .385, .470, .555, .640, .722, .802, .880, .955])


def dientes(s):
    """La orilla, placa por placa: crece un poco hacia atrás y se corta en cada junta. De 0 a 1."""
    e = np.r_[0, MARGINALES, 1]; k = np.clip(np.searchsorted(e, s, 'right') - 1, 0, len(e) - 2); u = (s - e[k]) / (e[k + 1] - e[k]); return u**1.3 * suave(1.02, .74, u) * 1.5


_s = np.linspace(0, 1, 721); _o = curva(ORILLA, _s); _a = np.arctan2(_o[:, 1], _o[:, 0])


def polar(x, y):
    """Lugar en la concha: s, la vuelta de la frente a la cola (0 a 1), y v, qué tan cerca de la orilla (0 a 1)."""
    s = np.interp(np.arctan2(np.abs(y), x), _a, _s); r = np.linalg.norm(curva(ORILLA, s), axis=-1); return s, np.hypot(x, y) / r, r


def lomo(x, y, s=None, v=None):
    """Altura del caparazón, sin costuras: un domo bajo, más cargado al frente, con los costados que se abren un poco."""
    if s is None: s, v, _ = polar(x, y)
    z = ALTO * curva(PERFIL, np.clip(v, 0, 1)) * (1 + .10 * suave(-.5, .25, x) - .05)
    z = z + .006 * np.exp(-(y / .055)**2) * suave(.95, .55, v)                                             # la quilla, apenas
    z = z + .0045 * ruido(x * 3.2, y * 3.2, octavas=2, semilla=41) * suave(1, .8, v)
    return z


def _tramo(x, y, a, b):
    (ax, ay), (bx, by) = a, b; ex, ey = bx - ax, by - ay; h = np.clip(((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey), 0, 1); return np.hypot(x - ax - h * ex, y - ay - h * ey)


def placas(x, y):
    """Para cada punto: distancia a la costura más cercana, número de placa, y el punto de donde nacen sus rayos."""
    w1, w2 = ruido(x * 7, y * 7, octavas=3, semilla=51), ruido(x * 7, y * 7, octavas=3, semilla=52); X, Y = x + .0075 * w1, y + .0075 * w2
    s, v, r = polar(X, Y); q = np.abs(Y); m = curva(ANILLO, s); dentro = v < m; lado = np.where(Y > 0, 1, 0)
    d = np.abs(v - m) * r
    zig = np.interp(-X, -ZIG[:, 0], ZIG[:, 1]); centro = q < zig; dz = np.full(x.shape, 9.)
    for a, b in zip(ZIG[:-1], ZIG[1:]): dz = np.minimum(dz, _tramo(X, q, a, b))
    dc = np.full(x.shape, 9.); fila = np.zeros(x.shape, int)
    for k, p in enumerate(COSTADOS):
        for a, b in zip(p[:-1], p[1:]): dc = np.minimum(dc, _tramo(X, q, a, b))
        fila += X < np.interp(q, [c[1] for c in p], [c[0] for c in p])
    dv = np.min(np.abs(X[..., None] - COSTURAS - .010 * np.cos(q[..., None] * 24)), -1); cual = (X[..., None] < COSTURAS + .010 * np.cos(q[..., None] * 24)).sum(-1)
    k = np.searchsorted(MARGINALES, s); L = 1.72                                               # largo de la orilla de un costado
    dm = np.min(np.abs(s[..., None] - MARGINALES), -1) * L
    d = np.where(dentro, np.minimum(d, np.minimum(dz, np.where(centro, dv, dc))), np.minimum(d, dm))
    n = np.where(dentro, np.where(centro, cual, 5 + fila + 4 * lado), 13 + k + 13 * lado * (k > 0))
    # los rayos nacen en la esquina de atrás de cada placa y se abren hacia un solo lado; en las de la orilla, desde atrás y afuera hacia adelante
    vx, vy, va = np.array([.246, .046, -.164, -.358, -.505]), np.array([-.085, .075, -.080, .060, .0]), np.radians([38, -42, 36, -35, 5])
    kx, ky, ka = np.array([.150, -.056, -.262, -.380]), np.array([.196, .190, .160, .125]), np.radians([48, 58, 66, 80]); m = np.where(Y > 0, 1, -1)
    e = np.r_[0, MARGINALES, 1]; sm = e[k + 1] * .88 + e[k] * .12; O = curva(ORILLA, np.clip(sm, 0, 1)); A = curva(ORILLA, np.clip(e[k], 0, 1)) * .93 - O
    ox = np.where(dentro, np.where(centro, vx[cual], kx[fila]), O[..., 0]); oy = np.where(dentro, np.where(centro, vy[cual], ky[fila] * m), O[..., 1] * m)
    an = np.where(dentro, np.where(centro, va[cual], ka[fila] * m), np.arctan2(A[..., 1] * m, A[..., 0])); p, q = X - ox, Y - oy
    return d, n, p, q, (p * np.cos(an) + q * np.sin(an)) / (np.hypot(p, q) + 1e-6), s, v, dentro


LISAS = (1, 7, 12)                                                                                         # placas casi sin rayos


def pintar_concha(x, y):
    """Color y relieve del caparazón. Cuerno mojado: rayos rotos sobre café oscuro, velo de alga, granos y rayitas."""
    d, n, p, q, frente, s, v, dentro = placas(x, y)
    r = np.hypot(p, q); a = np.arctan2(q, p) + .13 * ruido(x * 12, y * 12, octavas=3, semilla=61); t = n * 3.7; ca, sa = np.cos(a), np.sin(a)
    W = ruido(x * 4, y * 4, octavas=3, semilla=62); G = ruido(x * 60, y * 60, octavas=3, semilla=63); F = ruido(x * 190, y * 190, octavas=2, semilla=64)
    # rayos: ruido muy estirado desde la esquina donde nace cada placa; rayitas y manchas cortas y rotas, unas placas más cargadas que otras
    carga = np.modf(np.abs(np.sin(n * 78.233 + 1.7)) * 9631.7)[0]; carga = np.where(np.isin(n, LISAS), -.45, .35 + .55 * carga); cono = suave(.30, .86, frente + .25 * W) * suave(.012, .060, r)
    medio = ruido(ca * 13 + t, sa * 13, r * 9, octavas=3, semilla=66); hilo = ruido(ca * 38 + t, sa * 38, r * 15, octavas=3, semilla=67) * suave(.02, .06, r)
    roto = ruido(ca * 13 + t, sa * 13, r * 40, octavas=3, semilla=68); mancha = ruido(x * 13, y * 13, octavas=4, semilla=65)
    c = mezclar("#29150c", "#3b1f11", suave(-.5, .5, W + .5 * G)); c = mezclar(c, "#1c100a", .60 * suave(.02, .45, -medio - .5 * hilo))
    c = mezclar(c, "#45200f", .75 * suave(-.10, .35, mancha + .35 * hilo + .4 * (carga - .5)))
    f = .42 * medio + .62 * hilo + .70 * roto + .50 * mancha + .34 * (carga - .85) - .30 * (1 - cono) + .02
    c = mezclar(c, "#5d301a", .75 * suave(.04, .24, f)); c = mezclar(c, "#865a33", .85 * suave(.20, .34, f)); c = mezclar(c, "#a78f6c", .85 * suave(.34, .48, f + .25 * hilo))
    c = mezclar(c, "#170c08", .50 * suave(.16, .42, ruido(ca * 24 + t, sa * 24, r * 18, octavas=3, semilla=69) + .3 * G))
    # alga: un velo olivo que cubre la mitad de atrás y la quilla; se come los rayos a manchas
    alga = suave(-.06, .40, .55 * ruido(x * 5.5, y * 5.5, octavas=4, semilla=70) + .26 * G + .14 * F + .62 * suave(.16, -.42, x) + .16 * np.exp(-(y / .14)**2) - .18 * carga - .16)
    c = mezclar(c, mezclar("#372710", "#6d5730", suave(-.4, .5, F + .7 * G)), .74 * alga)
    c = c * (1 + .16 * G + .15 * F)[..., None]
    # granos claros de la vida en el arrecife
    d1, _, k = celdas(x * 38 + .5 * G, y * 38 + .5 * F, semilla=71, desorden=1.); grano = (k > .90) * suave(.15, .05, d1 / (.2 + 9 * (k - .90)) + .12 * F); c = mezclar(c, "#c9b98a", .38 * grano)
    # costuras: finas, apagadas, casi al ras; en algunos tramos casi se pierden
    w = .0010 * (1 + .40 * ruido(x * 16, y * 16, octavas=2, semilla=73)); limpia = suave(-.38, .30, ruido(x * 8, y * 8, octavas=3, semilla=74) - .30 * alga + .06)
    c = mezclar(c, "#2a170c", .40 * suave(.010, .002, d)); c = mezclar(c, mezclar("#7d683f", "#bda983", limpia), (.30 + .62 * limpia) * suave(w + .0008, w - .0004, d))
    orla = suave(.990, .997, v + .003 * W) * suave(.002, .007, np.where(dentro, 9., d)); c = mezclar(c, mezclar(c * 1.5, "#8f6a3c", .45), .75 * orla)            # el filo: del café de cada placa, cortado en cada junta
    h = -.0009 * suave(.0032, .0008, d) + .0010 * suave(0, .05, d) + .0005 * W + .0006 * G + .00025 * F + .0003 * np.sin(d * 2 * np.pi / .011 + 3 * W) * suave(.004, .012, d) * suave(.060, .020, d) + .0005 * grano
    aspero = np.clip(.62 + .14 * alga + .12 * G + .10 * F, .25, .85)
    return np.clip(c, 0, 1), h, aspero


def concha(u, v):
    """Malla del caparazón: u da la vuelta, v del centro a la orilla; el último tramo dobla el canto y se mete por debajo."""
    s = np.abs(((u + .5) % 1) - .5) * 2; o = curva(ORILLA, s); lado = np.where(u % 1 < .5, 1, -1); t = np.minimum(v / .90, 1); k = np.clip((v - .90) / .10, 0, 1)
    pico = 1 + (.017 * suave(.50, .82, s) + .003) * (dientes(s) - .40) * suave(.90, 1, t)
    t = t**.82; x, y = o[..., 0] * t * pico, o[..., 1] * lado * t * pico; z = lomo(x, y, s, t)
    f = np.minimum(k / .4, 1) * np.pi; R = .0030; m = np.clip((k - .4) / .6, 0, 1); e = R * np.sin(f) - .16 * m; n = np.linalg.norm(o, axis=-1)
    return junto(x + e * o[..., 0] / n, y + e * o[..., 1] * lado / n, z - R * (1 - np.cos(f)) + .012 * m)


# ---------- aletas ----------
class Aleta:
    """Ala: a lo largo va p, de ancho q (positivo, el filo de adelante) y de grueso w. Tablas (p, filo, orilla de atrás, altura, medio grueso)."""

    def __init__(s, tabla, lados, giro):
        s.t = np.array(tabla, float); s.lados = lados; s.giro = giro; s.largo = s.t[-1, 0]; s.ini = s.t[0, 0]; s.punta = (s.t[-1, 1] - s.t[-1, 2]) * .62   # la punta acaba redonda
        p = np.linspace(s.ini, s.largo, 400); T = curva(s.t, p); s.p, s.T = p, T

    def lugar(s, P):
        p, q, w = P[..., s.lados[0][0]] * s.lados[0][1], P[..., s.lados[1][0]] * s.lados[1][1], P[..., 2]; pc = np.clip(p, s.ini, s.largo)
        a, b, z, g = [np.interp(pc, s.p, s.T[:, i]) for i in range(4)]; fin = np.sqrt(np.clip(1 - np.clip((pc - s.largo) / s.punta + 1, 0, 1)**2, 0, 1)) + .02
        m, h = (a + b) / 2, np.maximum((a - b) / 2 * fin, .003); return p, q, w - z - s.giro * (q - m), (q - m) / h, h, g * fin + .0015

    def dist(s, P):
        p, q, w, c, h, g = s.lugar(P); g = g * (.78 + .30 * np.clip(c, -1, 1)); e = w / g; k = np.sqrt(c * c + e * e) + 1e-6
        d = (k - 1) * k / np.sqrt((c / h)**2 + (e / g)**2 + 1e-9)
        d = np.where(k < 1, np.maximum(d, -g), d); fuera = np.clip(p - s.largo, 0, None); return np.where(fuera > 0, np.hypot(np.maximum(d, 0), fuera), d) + np.clip(s.ini - p, 0, None)


def _delantera(l, sube):
    z = lambda k: -.045 + k * sube
    return Aleta([(.16, .395, .175, z(0), .050), (.32, .452, .205, z(.03), .043),
                   (.48, .500, .262, z(.13), .032), (.62, .508, .290, z(.28), .024), (.76, .474, .282, z(.48), .019), (.90, .394, .242, z(.70), .0155), (1.0, .306, .186, z(.88), .013), (1.070, .220, .140, z(.98), .011)],
                 ((1, l), (0, 1)), .05 * (1 if sube > 0 else -1))


def _trasera(l):
    return Aleta([(.28, .245, .105, -.050, .040), (.44, .350, .160, -.050, .034), (.58, .452, .245, -.040, .024), (.70, .505, .318, -.028, .017), (.80, .512, .368, -.015, .012),
                   (.878, .486, .404, -.008, .010)], ((0, -1), (1, l)), 0.)


ALETAS = {"delantera1": _delantera(1, .264), "delantera-1": _delantera(-1, -.33), "trasera1": _trasera(1), "trasera-1": _trasera(-1)}


# ---------- cabeza ----------
H = .250; GIRO, ALZA, LADEO = math.radians(-34), math.radians(20), math.radians(-40)
_f = np.array([math.cos(GIRO) * math.cos(ALZA), math.sin(GIRO) * math.cos(ALZA), math.sin(ALZA)]); _l = np.array([-math.sin(GIRO), math.cos(GIRO), 0]); _u = np.cross(_f, _l)
EJES = np.stack([_f, math.cos(LADEO) * _l + math.sin(LADEO) * _u, -math.sin(LADEO) * _l + math.cos(LADEO) * _u]); CRANEO = np.array([.700, -.090, .065])


def a_cabeza(P): return (np.asarray(P, float) - CRANEO) @ EJES.T / H
def de_cabeza(Q): return np.asarray(Q, float) * H @ EJES + CRANEO


# x, techo, piso, medio ancho (en H)
CRANEO_ = np.array([(-.95, .270, -.330, .270), (-.70, .310, -.345, .285), (-.50, .345, -.360, .305), (-.30, .368, -.372, .318), (-.10, .374, -.372, .312),
                     (.06, .362, -.352, .285), (.20, .328, -.324, .240), (.32, .272, -.290, .194), (.41, .205, -.252, .152), (.465, .140, -.222, .116), (.492, .078, -.190, .080), (.503, -.020, -.120, .024)])
_x = np.linspace(-.95, .503, 1200); _c = curva(CRANEO_, _x); _dc = np.gradient(_c, _x, axis=0)
OJO = np.array([.090, .082]); RUEDO = math.radians(-25); LARGO_OJO, ALTO_OJO = .135, .065                         # la abertura baja un poco hacia el hocico
ANILLO_OJO = np.array([.177, .120])                                                                    # medios ejes de todo el párpado, igual de ancho arriba que abajo


MANCHA = [(q, r, *(np.array([a, b]) / math.hypot(a, b))) for q, r, a, b in ((.468, .02, 1, .10), (.32, .150, .28, 1),
                                                                                    (.215, .06, -1, .22), (.18, -.10, -1, -.10), (.30, -.172, .22, -1), (.445, -.11, .8, -.75))]   # lados de la placa oscura del pico


# granitos del párpado (ángulo, qué tan afuera, medio largo, medio alto): desiguales, los grandes juntos hacia el pico
GRANITOS = [(9, .945, .0125, .0110), (21, .925, .0150, .0130), (34, .955, .0125, .0120), (52, .930, .0085, .0080), (63, .965, .0110, .0100), (84, .940, .0070, .0065), (101, .960, .0095, .0085), (111, .930, .0060, .0060), (136, .950, .0090, .0080), (161, .965, .0065, .0060)]


def ojo_en(x, z):
    """Coordenadas de la abertura: a lo largo (hacia el hocico) y a lo alto."""
    dx, dz = x - OJO[0], z - OJO[1]; c, s = math.cos(RUEDO), math.sin(RUEDO); return c * dx + s * dz, -s * dx + c * dz


def almendra(x, z):
    """Distancia a la orilla de los párpados; negativa donde se ve el ojo. Una almendra igual de abierta por arriba que por abajo: no opina."""
    e, f = ojo_en(x, z); a, b = np.abs(e / LARGO_OJO), np.abs(f / ALTO_OJO); k = np.sqrt(b**1.55 + a**2 + 1e-6); g = np.hypot(a / LARGO_OJO, .775 * (b + 1e-3)**.55 / ALTO_OJO) / k
    return np.where(k > 1, (k - 1) / (g + 1e-3), (k - 1) * ALTO_OJO)


def parpado(e, f, s):
    """Dónde hay párpado: un anillo alrededor de todo el ojo."""
    return suave(1.10, .98, np.hypot(e / ANILLO_OJO[0], f / ANILLO_OJO[1]))


def pliegues(e, f, s):
    """Tres arrugas finas que siguen la almendra, cada una más tenue y rota a su manera: 1 en el fondo del pliegue."""
    a = np.arctan2(f / ANILLO_OJO[1], e / ANILLO_OJO[0]); v = s + .0035 * ruido(np.cos(a) * 2.6, np.sin(a) * 2.6, octavas=2, semilla=81); w = 0
    for i, q in enumerate((.0135, .0275, .0415)): w = np.maximum(w, np.exp(-((v - q) / .0045)**2) * suave(-.55, .15, ruido(np.cos(a) * 2.2 + 5 * i, np.sin(a) * 2.2, octavas=2, semilla=86)))
    return w


def linea_boca(x): return -.186 - .20 * (.47 - x) - .10 * np.clip(.47 - x, 0, 1)**2


def cabeza_dist(Q):
    """Cabeza en su marco (H = 1): cráneo por secciones, párpados gruesos y arrugados, pico que tapa a la quijada."""
    x, y, z = np.moveaxis(Q, -1, 0); xc = np.clip(x, _x[0], _x[-1]); T, B, W = [np.interp(xc, _x, _c[:, i]) for i in range(3)]; dT, dB, dW = [np.interp(xc, _x, _dc[:, i]) for i in range(3)]
    m = .02 * suave(.5, 0, xc) + (T + B) / 2 * suave(.30, .50, xc); arriba = z > m; b = np.where(arriba, T - m, m - B) + 1e-3; W = W * (1 - .10 * suave(0, .5, xc) * suave(.02, -.16, z - m)) + 1e-3
    e = 2.2; k = ((np.abs(y) / W)**e + (np.abs(z - m) / b)**e)**(1 / e) + 1e-6; rho = np.hypot(y, z - m) + 1e-9
    s2 = (y / rho)**2; pend = s2 * dW + (1 - s2) * np.where(arriba, dT, -dB); d = rho * (1 - 1 / k) / np.sqrt(1 + pend**2)
    pasa = x - _x[-1]; d = np.where(pasa > 0, np.hypot(np.maximum(d, 0), pasa), d); d = np.where(x < _x[0], np.hypot(np.maximum(d, 0), _x[0] - x), d)
    lado = suave(.05, .12, np.abs(y)); s = almendra(x, z); e, f = ojo_en(x, z)
    d = d - lado * .020 * np.exp(-((x + .10) / .16)**2 - ((z + .14) / .15)**2)                                       # el músculo de la quijada
    d = d + lado * .020 * np.exp(-((x - .27) / .10)**2 - ((z - .03) / .10)**2)                                       # un hundido entre el ojo y la nariz
    cerca = np.exp(-(np.clip(s, 0, 9) / .055)**2)
    d = d - lado * (.022 * np.exp(-(e / .190)**4 - (f / .130)**4) + .007 * cerca * suave(-.006, .014, s))                       # el bulto del ojo y el rodete del párpado, parejos
    k = suave(.002, .008, s) * parpado(e, f, s) * lado; j = k > 0
    if j.any(): d[j] += .0032 * k[j] * pliegues(e[j], f[j], s[j])
    hueco = np.maximum(s * .8, -(d + .085)); d = np.where(np.abs(y) > .05, -union_suave(-d, hueco, .012), d)
    zb = linea_boca(x); dz = z - zb; hay = suave(-.10, -.02, x)
    d = d + hay * (.016 * np.exp(-(dz / .0075)**2) + .016 * suave(.002, -.012, dz) * suave(-.10, -.02, dz))          # el labio de arriba monta sobre el de abajo
    d = d + .012 * np.exp(-((np.abs(y) - .040) / .011)**2 - ((z - .035) / .010)**2) * suave(.42, .46, x)              # narinas
    return d


GLOBO = .141


def ojo_centro(l=-1):
    """Centro del globo del ojo y hacia dónde mira, en el marco de la cabeza."""
    y = np.linspace(.05, .5, 400); Q = junto(np.full(400, OJO[0] + .0), y * l, np.full(400, OJO[1])); xc = OJO[0]
    T, B, W = [np.interp(xc, _x, _c[:, i]) for i in range(3)]; w = W * (1 - ((OJO[1] - .02) / (T - .02))**2.25)**(1 / 2.25)
    n = uno(np.array([.20, l, .16])); return np.array([OJO[0], l * w, OJO[1]]) + n * (-.150 + .006), n


# ---------- piel: cuello, hombros y aletas en un solo volumen ----------
_nuca = de_cabeza([-.42, 0, -.02]); _pn = np.array([[.22, 0, -.045], [.40, 0, -.028], [.50, -.010, -.008], _nuca * [.55, .55, .55] + np.array([.50, -.010, -.008]) * .45, _nuca, de_cabeza([-.05, 0, -.02])])
CUELLO = curva(np.column_stack([np.linspace(0, 1, 6), _pn]), np.linspace(0, 1, 15)); RADIOS = curva([(0, .150), (.25, .128), (.45, .098), (.62, .084), (.80, .080), (1, .070)], np.linspace(0, 1, 15))


def cuello_dist(P):
    """Distancia al cuello y qué tan adelante va (0 en los hombros, 1 en la nuca)."""
    n = len(CUELLO) - 1; K, L = [], []
    for i in range(n):
        a, b = CUELLO[i], CUELLO[i + 1]; e = b - a; Q = P - a; h = np.clip(Q @ e / e.dot(e), 0, 1); D = Q - h[..., None] * e; D[..., 2] *= 1.04
        K.append(np.linalg.norm(D, axis=-1) - (RADIOS[i] + (RADIOS[i + 1] - RADIOS[i]) * h)); L.append((i + h) / n)
    K, L = np.stack(K), np.stack(L); d = K.min(0); w = np.exp(-(K - d) / .006); return d, (w * L).sum(0) / w.sum(0)            # el avance, sin escalones entre tramos


def arrugas_cuello(P, t, w):
    """Pliegues finos a lo ancho del cuello, cruzados por otros más tenues a lo largo: de -1 a 1."""
    a = np.arctan2(P[..., 1] - np.interp(t, np.linspace(0, 1, 15), CUELLO[:, 1]), P[..., 2] - np.interp(t, np.linspace(0, 1, 15), CUELLO[:, 2]))
    g = np.abs(ruido(t * 50 + .8 * w, np.cos(a) * 2.6, np.sin(a) * 2.6, octavas=3, semilla=83)); f = np.abs(ruido(t * 20, np.cos(a) * 13 + w, np.sin(a) * 13, octavas=2, semilla=84))
    return 1.7 * suave(0, .30, g) + .7 * suave(0, .25, f) - 1.5


def bajo_la_concha(P):
    """Lo que la piel no puede pasar: por dentro de la orilla corre debajo del caparazón; al salir sube poco a poco. Positiva donde estorba.
    Devuelve eso y qué tan afuera de la orilla está el punto (negativo adentro)."""
    x, y, z = np.moveaxis(P, -1, 0); s, v, r = polar(x, y); fuera = (v - 1) * r; o = np.clip(fuera, 0, None)
    q = np.abs(y); hueco = .024 - .060 * suave(.16, .24, q); sube = .108 * (1 - .45 * np.exp(-((q - .12) / .055)**2)) * (1 - np.exp(-o / .056))       # bajo el filo queda un hueco angosto; enseguida la piel suelta se abulta. A los hombros no les toca
    techo = lomo(x, y, s, np.minimum(v, 1)) - hueco + sube + .35 * o + 2.5 * np.clip(o - .085, 0, None); return (z - techo) / (1.25 + .9 * suave(0, .02, o)), fuera


def piel_dist(P):
    """Todo lo blando. Distancia en unidades del cuerpo."""
    dc, t = cuello_dist(P); q = np.stack([P[..., 0], np.abs(P[..., 1]), P[..., 2]], -1)
    d = bulto(P, (-.07, 0, -.045), (.50, .355, .120)); d = union_suave(d, bulto(q, (.300, .215, -.045), (.135, .130, .070)), .06); d = union_suave(d, dc, .05)
    for k, a in ALETAS.items():
        j = P[..., a.lados[0][0]] * a.lados[0][1] > a.ini - .04; d[j] = union_suave(d[j], a.dist(P[j]), .035)
    Q = a_cabeza(P); cerca = Q[..., 0] > -1.3; dh = np.full(d.shape, 1.); dh[cerca] = cabeza_dist(Q[cerca]) * H; d = union_suave(d, dh, .022)
    j = d < .10
    if j.any(): d[j] = -union_suave(-d[j], -bajo_la_concha(P[j])[0], .030)                                           # la orilla del caparazón pasa por encima del cuello
    k = suave(.012, -.004, dc) * suave(.18, .34, t) * suave(-.36, -.56, Q[..., 0]) * (np.abs(d) < .02); j = k > 0                 # el cuello se pliega a lo ancho
    if j.any(): x, y, z = np.moveaxis(P[j], -1, 0); d[j] -= k[j] * .0024 * arrugas_cuello(P[j], t[j], ruido(x * 14, y * 14, z * 14, octavas=2, semilla=82))
    return d


# ---------- escamas ----------
ESTIRA = np.array([.70, 1.])                                                                            # las placas de las aletas son más largas que anchas


def mosaico(X, S, peso, grupo, filo):
    """Placas de piel: a qué semilla pertenece cada punto y qué tan lejos queda la orilla de su placa, con las esquinas redondas.
    peso: el tamaño de cada una (radio al cuadrado); grupo: semillas que forman una sola placa larga; filo: qué tan redondas las esquinas."""
    X, S = np.asarray(X, float), np.asarray(S, float); n = len(X); quien = np.zeros(n, int); d = np.zeros(n)
    L = np.linalg.norm(S[:, None] - S[None], axis=-1); L[grupo[:, None] == grupo[None]] = np.inf
    for i in range(0, n, 40000):
        x = X[i:i + 40000]; D = ((x[:, None] - S[None])**2).sum(-1) - peso; k = np.argmin(D, 1); m = D[np.arange(len(x)), k]
        q = (D - m[:, None]) / (2 * L[k]); q = np.where(np.isfinite(L[k]), q, 9.); f = np.broadcast_to(filo, len(S))[k][:, None]
        quien[i:i + 40000] = k; d[i:i + 40000] = -f[:, 0] * np.log(np.exp(-np.minimum(q / f, 60)).sum(-1) + 1e-26)
    return quien, d


def sembrar(aleta, n, tam, semilla, filas):
    """Semillas repartidas en una aleta: dos filas fijas en las orillas y las de en medio, que se acomodan solas. tam(t) es su tamaño."""
    g = np.random.default_rng(semilla); a = aleta; orden = []
    for p, adentro in filas:
        p = p + g.normal(0, .0015, len(p)); F, B = np.interp(p, a.p, a.T[:, 0]), np.interp(p, a.p, a.T[:, 1]); h = F - B
        orden.append(np.stack([p, F - np.minimum(adentro, .22 * h) if adentro > 0 else B + np.minimum(-adentro, .22 * h)], -1))
    fijas = np.concatenate(orden); M = np.stack([g.uniform(a.ini, a.largo, 60000), g.uniform(-.1, .6, 60000)], -1)
    F, B = np.interp(M[:, 0], a.p, a.T[:, 0]), np.interp(M[:, 0], a.p, a.T[:, 1]); M = M[(M[:, 1] < F) & (M[:, 1] > B)]; t = (M[:, 0] - a.ini) / (a.largo - a.ini)
    w = 1 / (tam(t) * (1 + .30 * ruido(M[:, 0] * 7, M[:, 1] * 9, octavas=2, semilla=semilla)))**2; S = M[g.choice(len(M), n, False, w / w.sum())]; M, w = M[:9000], w[:9000]
    for _ in range(14):
        T = np.concatenate([fijas, S]); k = np.argmin((((M[:, None] - T[None]) * ESTIRA)**2).sum(-1), 1) - len(fijas)
        for i in range(n):
            j = k == i
            if j.any(): S[i] = (M[j] * w[j, None]).sum(0) / w[j].sum()
    return np.concatenate([fijas, S + g.normal(0, .0022, S.shape)])


def _semillas_aleta():
    """Por aleta: semillas y a qué placa pertenece cada una. En las dos orillas van placas largas, de tres semillas cada una; en medio, muchas chicas."""
    r = {}
    for k, a in ALETAS.items():
        frontal = k.startswith("del"); (i1, f1, n1, d1), (i2, f2, n2, d2) = ((.33, 1.050, 11, .018), (.35, 1.040, 13, -.016)) if frontal else ((.40, .866, 8, .017), (.42, .866, 9, -.016))
        def pares(i, f, n):                                                                              # placas cada vez más cortas hacia la punta
            q = np.linspace(0, 1, n + 1); q = i + (f - i) * (1.22 * q - .22 * q * q); c, m = (q[1:] + q[:-1]) / 2, (q[1:] - q[:-1]) / 2; return np.stack([c - .60 * m, c, c + .60 * m], -1).ravel()
        filas = [(pares(i1, f1, n1), d1), (pares(i2, f2, n2), d2)]; n = 84 if frontal else 48
        S = sembrar(a, n, lambda t: np.interp(t, [0, .25, .5, .8, 1], [1.05, 1.05, .95, .85, 1.]), (7 if k.endswith("-1") else 9) if frontal else (5 if k.endswith("-1") else 6), filas)
        G = np.arange(len(S)); m = 3 * (n1 + n2); G[:m] = np.arange(m) // 3; r[k] = (S, G)
    return r


def _semillas_cabeza():
    """(x, lugar, grupo, tamaño, hueco): las del techo dan y, las del costado dan z. Se repiten en espejo, con un poco de desorden."""
    techo = [(.37, .058, 1, .0), (.27, .078, 1, .01), (.165, .098, 1, .012), (.045, 0, 2, .004), (-.03, 0, 2, .006), (.005, .160, 3, .006), (-.085, .165, 3, .010), (-.165, 0, 4, .012), (-.245, 0, 4, .010),
             (-.215, .135, 5, .010), (-.315, .115, 5, .008), (-.395, .035, 6, .002), (-.455, .11, 7, .002)]
    costado = [(-.245, .205, 8, .013, .010), (-.385, .215, 9, .009, .012), (-.140, .150, 10, .004, .013), (-.115, .050, 11, .002, .016), (-.060, -.040, 12, .002, .018), (-.225, .020, 13, .008, .013), (-.345, .075, 14, .011, .012),
               (-.470, .085, 15, .003, .014), (-.440, -.060, 16, .009, .013), (-.318, -.052, 17, .000, .018), (.035, -.135, 18, .010, .014), (-.165, -.105, 19, .005, .016), (-.248, -.118, 20, -.002, .020), (-.300, -.180, 21, .006, .017),
               (-.120, -.208, 22, .005, .018), (-.215, -.262, 23, .000, .024), (-.415, -.185, 24, .003, .024), (-.525, .200, 25, .001, .022), (-.540, -.010, 26, .000, .026)]
    clara = [(.18, -.235), (.03, -.275), (-.10, -.310), (-.31, -.290), (-.45, -.300), (.33, -.14), (.30, .03), (.42, -.02)]
    g = np.random.default_rng(23); S, G, W, U, K = [], [], [], [], []
    def sup(x, y=None, z=None):
        T, B, A = [np.interp(x, _x, _c[:, i]) for i in range(3)]; m = .02 * suave(.5, 0, x) + (T + B) / 2 * suave(.30, .50, x)
        if z is None: return [x, y, m + (T - m) * (1 - min(abs(y) / A, 1)**2.2)**(1 / 2.2)]
        b = T - m if z > m else m - B; return [x, A * (1 - min(abs(z - m) / b, 1)**2.2)**(1 / 2.2), z]
    for l in (1, -1):
        for x, y, k, w in techo:
            if y == 0 and l < 0: continue
            q = sup(x + g.normal(0, .007), y=y * l); S.append(q); G.append(k + 50 * (l < 0) * (y > 0)); W.append(w); U.append(.0095); K.append(1)
        for x, z, k, w, u in costado: q = sup(x + g.normal(0, .009), z=z + g.normal(0, .008)); S.append([q[0], q[1] * l, q[2]]); G.append(k + 50 * (l < 0)); W.append(w); U.append(u); K.append(1)
        for i, (x, z) in enumerate(clara): q = sup(x, z=z); S.append([q[0], q[1] * l, q[2]]); G.append(200 + i + 50 * (l < 0)); W.append(.002); U.append(.012); K.append(0)
    return np.array(S), np.array(G), np.array(W), np.array(U), np.array(K)


_SEMILLAS = {}


def sembradas():
    """Las semillas de aletas y cabeza; se calculan una sola vez."""
    if not _SEMILLAS: _SEMILLAS.update(_semillas_aleta(), cabeza=_semillas_cabeza())
    return _SEMILLAS


CREMA, ARENA = "#e9dcae", "#a98f5e"


def pintar_aleta(k, P, G, F):
    """Color, relieve y dónde manda la aleta sobre la piel del hombro."""
    a = ALETAS[k]; p, q, w, c, h, g = a.lugar(P); t = (p - a.ini) / (a.largo - a.ini); S, grupo = sembradas()[k]
    frontal = k.startswith("del"); X = np.stack([p, q], -1) + .0022 * np.stack([ruido(p * 40, q * 40, octavas=2, semilla=91), ruido(p * 40, q * 40, octavas=2, semilla=92)], -1)
    r = np.random.default_rng(len(k) + (1 if k.endswith("-1") else 0)); tono = r.uniform(0, 1, len(S))[grupo]; largas = np.bincount(grupo)[grupo] > 1; quien, d = mosaico(X * ESTIRA, S * ESTIRA, np.where(largas, .00012, r.uniform(-.00012, .00012, len(S))), grupo, np.where(largas, .0018, .0014))
    abajo = suave(.15, -.35, w / g); base = suave(.10, -.05, t + .05 * ruido(p * 12, q * 12, semilla=93)); hueco = .0006 + .0026 * base + .0003 * ruido(p * 22, q * 22, octavas=2, semilla=94)
    placa = suave(hueco - .0008, hueco + .0012, d); oscura = placa * (1 - .75 * base * (tono[quien] > .35)) * (1 - .82 * abajo)
    linea = mezclar(mezclar("#d3c596", "#b09a6e", .5 + .5 * G), ARENA, .75 * base); linea = mezclar(linea, "#efe6c4", abajo)
    v = mezclar(mezclar("#1d151b", "#3a2a30", tono[quien]), "#5a3f35", .45 * suave(.012, .003, d) + .25 * suave(.1, .6, G)) * (1 + .20 * G + .16 * F)[..., None]
    col_ = mezclar(linea * (1 + .10 * F)[..., None], v, oscura)
    filo = suave(.90, .985, c + .02 * G) * suave(.10, .30, t); col_ = mezclar(col_, mezclar("#f0dcae", "#d99a5c", suave(-.2, .5, G)), .85 * filo * (1 - abajo))
    atras = suave(-.93, -.99, c) * suave(.10, .30, t); col_ = mezclar(col_, CREMA, .75 * atras)
    alto = .0014 * placa * (1 - .5 * abajo) + .0004 * G + .0002 * F
    ini = .20 if frontal else .10; return col_, alto, suave(ini - .13, ini + .02, t + .06 * ruido(p * 10, q * 10, octavas=2, semilla=95)) * (np.abs(c) < 1.6) * suave(.06, .03, np.abs(w) - g)


def pintar_cabeza(Q, G, F):
    """Escamas grandes de café casi negro, párpados crema arrugados y el pico claro con su mancha."""
    x, y, z = np.moveaxis(Q, -1, 0); S, grupo, W, U, K = sembradas()["cabeza"]
    X = Q + .009 * np.stack([ruido(x * 9, y * 9, z * 9, octavas=2, semilla=i) for i in (101, 102, 103)], -1); quien, d = mosaico(X, S, W, grupo, .008)
    azar = np.modf(np.abs(np.sin(grupo * 7.13)) * 917.3)[0]; hueco = .74 * U[quien] + .0035 * ruido(x * 7, y * 7, z * 7, octavas=2, semilla=104)
    placa = suave(hueco - .004, hueco + .008, d); osc = placa * K[quien]
    linea = mezclar(mezclar(CREMA, "#cdbd8c", .5 + .5 * G), "#f1ead0", suave(-.10, -.30, z))
    v = mezclar(mezclar("#1d151a", "#382830", azar[quien]), "#5c4032", .50 * suave(.050, .010, d - hueco) + .3 * suave(.1, .7, G))
    c = mezclar(linea, v * (1 + .22 * G + .16 * F)[..., None], osc)
    # pico: cuerno claro, y delante del ojo una placa oscura que baja de la nariz a la orilla del pico
    n = ruido(x * 11, y * 11, z * 11, octavas=3, semilla=105); mx, mz = x + .012 * n, z + .012 * ruido(x * 14, y * 14, z * 14, octavas=2, semilla=106)
    mx, mz = mx + .022 * ruido(z * 8 + 3, x * 5, octavas=2, semilla=108), mz + .020 * ruido(x * 8, z * 5 + 7, octavas=2, semilla=109)
    s = almendra(x, z); m = np.log(sum(np.exp(((mx - px) * nx + (mz - pz) * nz) / .022) for px, pz, nx, nz in MANCHA)) * .022 - .024
    mancha = suave(.004, -.008, m); orla = suave(.030, .018, m) * suave(.0, .008, m)
    pico = suave(.19, .26, x - .25 * (z + .05) + .02 * n) * suave(.135, .105, z - .25 * (.47 - x) + .02 * n)
    cuerno = mezclar(mezclar("#d9c994", "#a08a5e", suave(-.35, .45, n + .5 * G)), "#6b523c", .70 * suave(-.05, .45, ruido(x * 6, y * 16, z * 6, octavas=3, semilla=107) + .5 * suave(.02, .16, z)))
    c = mezclar(c, cuerno, .92 * pico); c = mezclar(c, "#e3d3a2", .85 * orla * (1 - .6 * suave(.0, -.02, s)))
    placa_ = mezclar(mezclar("#1d151a", "#342530", suave(-.4, .6, n)), "#5c4032", .50 * suave(-.045, -.006, m) + .25 * suave(.1, .7, G)) * (1 + .22 * G + .16 * F)[..., None]
    c = mezclar(c, placa_, mancha * suave(.0, .03, np.abs(y)))
    zb = linea_boca(x); dz = z - zb; bajo = suave(.0, -.02, dz) * suave(-.12, .02, x); c = mezclar(c, mezclar("#efe6c8", "#d9c79a", .5 + .8 * n), .85 * bajo)
    c = mezclar(c, "#3a2a20", .90 * suave(-.12, -.03, x) * suave(.011, .003, np.abs(dz)))
    # párpados
    s = almendra(x, z); e, f = ojo_en(x, z); hay = suave(.05, .09, np.abs(y)); lid = hay * parpado(e, f, s + .02 * n); sube = suave(-.06, .10, f)
    cl = mezclar(mezclar("#c0b48a", "#9d9169", sube), "#7d7456", .35 * suave(-.3, .5, n + .6 * G)); cl = mezclar(cl, "#5b4c3a", .55 * pliegues(e, f, s))  # por arriba le pega el sol: va un poco más oscuro, para que no parezca ceja
    cl = mezclar(cl, "#33272a", .85 * suave(.007, .001, s)); c = mezclar(c, cl, .97 * lid)
    for g, m, u, v in GRANITOS:                                                                                # granitos oscuros en la orilla de arriba
        g = math.radians(g); c = mezclar(c, "#2b2026", .88 * hay * suave(1.25, .70, np.hypot((e - m * ANILLO_OJO[0] * math.cos(g)) / u, (f - m * ANILLO_OJO[1] * math.sin(g)) / v) + .22 * n))
    c = mezclar(c, "#120c0c", hay * suave(.004, -.004, s)); nar = np.hypot(np.abs(y) - .040, z - .035); c = mezclar(c, "#1a1110", .9 * suave(.013, .007, nar) * (x > .44))
    ojo_ = hay * suave(.05, .02, s); alto = (.0045 * placa * (1 - pico) * (1 - lid) * (1 - bajo) + .0012 * G + .0006 * F) * (1 - ojo_); return c, alto


def pintar_piel(P, N):
    """Color, relieve (en unidades del cuerpo) y aspereza de cada punto de la piel."""
    P = np.asarray(P, float); x, y, z = np.moveaxis(P, -1, 0)
    G = ruido(x * 75, y * 75, z * 75, octavas=3, semilla=111); F = ruido(x * 230, y * 230, z * 230, octavas=2, semilla=112); W = ruido(x * 9, y * 9, z * 9, octavas=3, semilla=113)
    dc, t = cuello_dist(P); Q = a_cabeza(P)
    # la piel suelta: arena arriba, crema por debajo, con arrugas hundidas más oscuras y pecas
    k = suave(.25, .75, t)[..., None]; arriba = uno(np.array([0, 0, 1.]) * (1 - k) + EJES[2] * k); claro = suave(.05, -.65, (N * arriba).sum(-1) + .35 * W)
    w = ruido(x * 14, y * 14, z * 14, octavas=2, semilla=82); surco = suave(-.1, -1.3, arrugas_cuello(P, t, w))
    c = mezclar(mezclar("#8d7a52", "#b3a070", suave(-.4, .4, G + .5 * W)), "#e9e2c8", claro); c = mezclar(c, "#5b4527", .38 * surco * (1 - .75 * claro)); c = c * (1 + .14 * G + .12 * F)[..., None]
    R = P @ EJES.T; a, b, k = celdas(R[..., 0] * 58 + W, R[..., 2] * 58, semilla=115, desorden=1.); peca = (k > .60) * suave(.30, .16, a / (.3 + .8 * k)) * (1 - claro) * suave(.62, .80, t); c = mezclar(c, "#33251f", .75 * peca); alto = .0004 * G
    o = bajo_la_concha(P)[1]; c = c * (1 - .55 * suave(.021, -.002, o + .003 * W) * suave(.10, .25, x) * suave(.27, .19, np.abs(y)) * suave(-.10, -.05, z))[..., None]                # el hueco debajo del filo casi no ve luz
    for n, a in ALETAS.items():
        p, _, w, k, _, g = a.lugar(P); j = (p > a.ini - .1) & (np.abs(k) < 1.6) & (np.abs(w) - g < .06)
        if j.any(): f, h, m = pintar_aleta(n, P[j], G[j], F[j]); c[j] = mezclar(c[j], f, m); alto[j] = alto[j] * (1 - m) + h * m
    j = (Q[..., 0] > -.75) & (np.hypot(Q[..., 1], Q[..., 2]) < .62)
    if j.any():
        f, h = pintar_cabeza(Q[j], G[j], F[j]); m = suave(-.60, -.50, Q[j][:, 0] + .05 * W[j] - .10 * suave(-.1, -.3, Q[j][:, 2])); c[j] = mezclar(c[j], f, m); alto[j] = alto[j] * (1 - m) + h * H * m
    return np.clip(c, 0, 1), alto, np.clip(.46 + .10 * G + .08 * F, .25, .8)


# ---------- lo ya calculado ----------
def brillito(camara, l=-1):
    """Dónde se ve el reflejo del cielo en el ojo: el punto del globo que asoma entre los párpados, arriba y hacia el hocico, y de dónde le llega la luz.
    camara, en el marco del cuerpo. Devuelve punto y dirección, también en ese marco."""
    o, n = ojo_centro(l); g = np.random.default_rng(3); m = uno(g.normal(size=(6000, 3)) + 2.2 * n); Q = o + GLOBO * 1.02 * m; P = de_cabeza(Q); m = m @ EJES; v = uno(camara - P); de = 2 * (m * v).sum(-1)[:, None] * m - v
    libre = (almendra(Q[:, 0], Q[:, 2]) < -.012) & ((m * v).sum(-1) > .2)
    for D in (v, de):
        for t in np.linspace(.012, .16, 30): libre[libre] = piel_dist(P[libre] + D[libre] * t) > .0005
    e, f = ojo_en(Q[:, 0], Q[:, 2]); k = np.argmin(np.where(libre, np.hypot(e - .012, f - .036), 9.)); print(f"brillito: {libre.sum()} lugares, e={e[k]:.3f} f={f[k]:.3f}"); return P[k], de[k]


def guardado(carpeta, nombre, hacer):
    """Guarda lo que tarda junto a las pruebas y lo reusa mientras esta forma no cambie. ver arriba."""
    import hashlib
    a, b, *_ = Path(__file__).read_text('utf8').split("# ---------- lo ya calculado"); a, concha_ = a.split("# ---------- caparazón"); concha_, piel_ = concha_.split("# ---------- aletas")
    clave = hashlib.md5((a + (concha_ if nombre.startswith('concha') else piel_)).encode()).hexdigest()[:10]; ruta = Path(carpeta) / 'pruebas' / f'_tortuga-{nombre}-{clave}.npz'
    if ruta.exists():
        with np.load(ruta) as z: return [z[k] for k in z.files]
    for vieja in ruta.parent.glob(f'_tortuga-{nombre}-{"?" * 10}.npz'): vieja.unlink(missing_ok=True)
    r = hacer(); ruta.parent.mkdir(parents=True, exist_ok=True); np.savez(ruta, *r); return r


LADO_CONCHA = 1.30


def textura_concha(lado):
    """Color con su aspereza y relieve de la concha vista desde arriba, listos para una imagen cuadrada."""
    U, V = np.meshgrid((np.arange(lado) + .5) / lado, (np.arange(lado) + .5) / lado); U, V = U.ravel(), V.ravel(); x, y = (U - .55) * LADO_CONCHA, (V - .5) * LADO_CONCHA
    j = polar(x, y)[1] < 1.12; c, h = np.zeros((len(x), 4), np.float32), np.zeros(len(x), np.float32); a, b, k = por_partes(pintar_concha, x[j], y[j]); c[j] = np.column_stack([a, k]); h[j] = b
    return c.reshape(lado, lado, 4), h.reshape(lado, lado)


def pieza(nombre, caja, paso, marco, unidad, suyo):
    """Un tramo de la piel, a su propio detalle. Todos salen del mismo volumen, así que se encuentran sin costura; suyo(P) dice qué caras le tocan.
    Devuelve puntos, caras y color con aspereza por punto."""
    t0 = time.time(); dist = lambda P: por_partes(piel_dist, P); v, k = solido(lambda Q: dist(marco(Q)) / unidad, caja, paso)
    P = marco(v); k = k[por_partes(suyo, P[k].mean(1))]; usados, k2 = np.unique(k, return_inverse=True); P = P[usados]; k = k2.reshape(k.shape); s = .0008
    N = uno(np.stack([dist(P + s * i) - dist(P - s * i) for i in np.eye(3)], -1)); c, alto, asp = por_partes(pintar_piel, P, N); print(f"{nombre}: {len(P)} puntos, {time.time() - t0:.1f} s", flush=True)
    return (P + N * alto[:, None]).astype(np.float32), k.astype(np.int32), np.column_stack([c, asp]).astype(np.float32)


def todo(carpeta, foto):
    """Textura de la concha y piezas de la piel: las lee si ya están guardadas; si no, las calcula."""
    f = .7 if foto else 1.; z = '-foto' if foto else ''; sembradas(); igual = lambda P: P; lado = 2048
    resto = lambda P: np.minimum(cuello_dist(P)[0], bulto(P, (-.07, 0, -.045), (.50, .355, .120))); en_cabeza = lambda P: a_cabeza(P)[..., 0]; cajas = {}
    dentro = lambda P, caja: np.all((P > np.asarray(caja[0]) + .01) & (P < np.asarray(caja[1]) - .01), -1)
    for n, a in ALETAS.items():
        p = a.p[:, None] * np.eye(3)[a.lados[0][0]] * a.lados[0][1]; q = np.eye(3)[a.lados[1][0]] * a.lados[1][1]
        B = np.concatenate([p + a.T[:, [i]] * q + (a.T[:, [2]] + s * (a.T[:, [3]] + .02)) * np.array([0, 0, 1.]) for i in (0, 1) for s in (1, -1)]); cajas[n] = (B.min(0) - .03, B.max(0) + .03)
    libre = lambda P: np.all([(a.dist(P) > resto(P) - .012) | ~dentro(P, cajas[n]) for n, a in ALETAS.items()], 0); craneo = ((-.95, -.50, -.60), (.58, .50, .48))      # lo que ninguna aleta cubre
    r = [guardado(carpeta, f'cabeza{z}', lambda: pieza("cabeza", craneo, .0075 * f, de_cabeza, H, lambda P: en_cabeza(P) > -.74)),
         guardado(carpeta, f'cuello{z}', lambda: pieza("cuello", ((.12, -.36, -.22), (.66, .36, .22)), .0034 * f, igual, 1., lambda P: ((en_cabeza(P) < -.70) | ~dentro(a_cabeza(P), craneo)) & (P[:, 0] > .15) & libre(P))),
         guardado(carpeta, f'panza{z}', lambda: pieza("panza", ((-.62, -.44, -.22), (.17, .44, .12)), .0075, igual, 1., lambda P: (P[:, 0] < .16) & libre(P)))]
    for n, a in ALETAS.items(): r.append(guardado(carpeta, n.replace('-', '_') + z, lambda: pieza(n, cajas[n], (.0030 if n.startswith("del") else .0034) * f, igual, 1., lambda P: a.dist(P) < resto(P) + .012)))
    return guardado(carpeta, f'concha{lado}', lambda: textura_concha(lado)), r


if __name__ == '__main__': todo(sys.argv[1], sys.argv[2] == 'foto')
