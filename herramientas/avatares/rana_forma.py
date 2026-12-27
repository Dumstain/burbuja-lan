"""La rana de ojos rojos (Agalychnis callidryas), volumen por volumen. Solo formas y el color de cada lugar; rana.py pone materiales, gotas, fondo y luz.

El ancho de la cabeza, de comisura a comisura, vale 1 (es la A de las medidas) y también 1 en la escena.
Marco de la cabeza: X hacia el hocico, Y a la izquierda de la rana, Z hacia arriba; la raya de la boca queda en Z = 0.
Marco del cuerpo: s hacia atrás a lo largo de la espalda, que da vuelta; l a la izquierda de la rana; z la altura de la escena.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from concurrent.futures import ThreadPoolExecutor
from estudio import *

uno = lambda v: np.asarray(v, float) / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-12)
junto = lambda *k: np.stack(np.broadcast_arrays(*k), -1)
v3 = lambda *k: np.array(k, float)
rad = math.radians


# ---------- volúmenes ----------
def bulto(P, c, r, n=2.):
    """Elipsoide de lados más o menos llenos (n = 2, redondo; más, cuadrado). Distancia aproximada, buena cerca de la orilla."""
    r = np.asarray(r, float); q = np.abs((P - np.asarray(c, float)) / r) + 1e-9; k = (q**n).sum(-1)**(1 / n)
    return (k - 1) * k**(n - 1) / np.sqrt((q**(2 * n - 2) / np.square(r)).sum(-1))


def hueso(P, a, b, r1, r2, panza=0., donde=1.):
    """Cápsula de a hasta b que cambia de grueso; panza: cuánto engorda en medio (donde < 1: más cerca de a)."""
    a, b = np.asarray(a, float), np.asarray(b, float); e = b - a; Q = P - a
    h = np.clip(Q @ e / e.dot(e), 0, 1); D = Q - h[..., None] * e
    return np.linalg.norm(D, axis=-1) - (r1 + (r2 - r1) * h + panza * 4 * h**donde * (1 - h**donde))


def juntar(k, *ds):
    d = ds[0]
    for o in ds[1:]: d = union_suave(d, o, k)
    return d


quitar = lambda a, b, k: -union_suave(-a, b, k)
cortar = lambda a, b, k: -union_suave(-a, -b, k)


# ---------- la hoja donde se apoya ----------
def piso(x, y):
    """Altura de la hoja en su propio marco: baja hacia la cámara y tiene su canal en medio."""
    a = (x * .94 + y * .34); b = (y * .94 - x * .34) + .52                             # a lo largo y a lo ancho de la hoja
    return -.47 + .22 * (y + .55) - .10 * a**2 - .22 * np.clip(-y - .75, 0, 9)**2 + .055 * suave(0, .16, np.abs(b)) - .30 * np.clip(np.abs(b) - .35, 0, 9)**2


def acostar(P): return girar(np.asarray(P, float) - [0, -.3, 0], z=-13, y=-3) * 1.12 + [0, -.25, .05]


def medio_ancho(a): return .74 * np.sin(np.pi * np.clip((a + 1.75) / 3.5 * .94 + .03, 0, 1))**.7


def nervios(a, b): return np.abs(((a * 5.2 - np.abs(b) * 2.6) % 1) - .5) * 2


def alto_hoja(a, b, nervada=False):
    """Altura de la hoja con su orilla ondulada: la misma que se ve en la foto. nervada: con los nervios, que a un dedo no se le notan."""
    k = b / medio_ancho(a); o = np.abs(k); o = np.where(o > 1.25, 1.25, o)
    z = piso(.94 * a - .34 * (b - .52), .34 * a + .94 * (b - .52)) + .018 * np.sin(a * 6 + 1.5 + 1.5 * np.copysign(o, k)) * o
    return z + .018 * (np.sqrt(nervios(a, b) + .02) - .7) * suave(.02, .16, np.abs(b)) * suave(1, .72, o) - .02 * np.exp(-(b / .028)**2) if nervada else z


def en_hoja(a, b, alza=0.):
    """Punto de la escena a lo largo (a) y a lo ancho (b: -1 la orilla de enfrente, 1 la de atrás) de la hoja, levantado sobre ella."""
    def f(a, b): return acostar(junto(.94 * a - .34 * (b - .52), .34 * a + .94 * (b - .52), alto_hoja(a, b)))
    B = b * medio_ancho(a); h = 1e-3; P = f(a, B); N = uno(np.cross(f(a + h, B) - f(a - h, B), f(a, B + h) - f(a, B - h)))
    return P + N * alza


FILO, VUELTA = .007, .036                                                              # medio grueso con el que un dedo le da la vuelta a la orilla, y a qué altura se mide su largo


def estiron(a, b, v):
    """Cuánto más largo es el camino sobre la hoja que visto desde arriba, en dirección v."""
    v = uno(v) * .05; return math.hypot(.1, float(alto_hoja(a + v[0], b + v[1]) - alto_hoja(a - v[0], b - v[1]))) / .1 * 1.12


def pegado(P, a1, ks=1.24):
    """La escena vista desde la hoja: u a lo largo (0 en a1), s hacia afuera de la orilla de enfrente, h la altura sobre ella.
    Al pasar la orilla la medida se dobla con ella y sigue por debajo: lo que se dibuja derecho aquí, allá queda abrazado al filo. ks: su estirón."""
    Q = (np.asarray(P, float) - _pie) @ _tumbada / 1.12 + [0, -.3, 0]; x, y, z = Q[..., 0], Q[..., 1], Q[..., 2]; e = 2e-3
    a, b = .94 * x + .34 * y, .94 * y - .34 * x + .52; A, B = a, b
    for _ in range(4):                                                                     # el punto de la hoja más cercano
        f = alto_hoja(A, B); fa, fb = (alto_hoja(A + e, B) - f) / e, (alto_hoja(A, B + e) - f) / e; t = np.clip(z - f, -.25, .25); A, B = A + .8 * (a + t * fa - A), B + .8 * (b + t * fb - B)
    f = alto_hoja(A, B) + .003; h = (z - f) * np.sqrt(1 + fa**2 + fb**2) * 1.12; w1 = (medio_ancho(A + e) - medio_ancho(A - e)) / (2 * e)
    s = (-medio_ancho(A) - B) / np.sqrt(1 + w1**2) * ks
    m = float(medio_ancho(a1 + e) - medio_ancho(a1 - e)) / (2 * e); u = ((A - a1) - m * (B + medio_ancho(a1))) / math.sqrt(1 + m * m) * 1.12
    k = h + FILO; fuera = s > 0; return junto(u, np.where(fuera, VUELTA * np.arctan2(s, k), s), np.where(fuera, np.hypot(s, k) - FILO, h))


def por_debajo(U):
    """El mismo punto, medido por la cara de abajo de la hoja."""
    u, s, h = np.moveaxis(U, -1, 0); d = s <= 0; return junto(u, np.where(d, VUELTA * np.pi - s, s), np.where(d, -h - 2 * FILO, h))


_pie = acostar(v3(0, -.3, 0)); _tumbada = (acostar(np.eye(3) + [0, -.3, 0]) - _pie).T / 1.12


# ---------- cabeza ----------
GIRO, BAJO, LADEO, MIRADA = 32, 3.4, 1.5, 8.2                                           # como la ve la cámara: vuelta hacia la izquierda, un poco desde abajo del plano de la boca
CABEZA = v3(-.09, -.62, .15)


def base(giro, bajo, ladeo):
    """Ejes de la cabeza (hacia el hocico, izquierda, arriba) como columnas. MIRADA: grados que la cámara apunta hacia abajo."""
    g, b, r, m = map(rad, (giro, bajo, ladeo, MIRADA)); E = np.eye(3); X, Y, Z = E
    der = Y * math.cos(g) - X * math.sin(g); lejos = -(X * math.cos(g) + Y * math.sin(g)); alto = Z * math.cos(b) - lejos * math.sin(b); lejos = lejos * math.cos(b) + Z * math.sin(b)
    der, alto = der * math.cos(r) - alto * math.sin(r), der * math.sin(r) + alto * math.cos(r)
    return np.outer((1, 0, 0), der) + np.outer((0, math.sin(m), math.cos(m)), alto) + np.outer((0, math.cos(m), -math.sin(m)), lejos)


EJES = base(GIRO, BAJO, LADEO)
a_cabeza = lambda P: (P - CABEZA) @ EJES
de_cabeza = lambda Q: np.asarray(Q, float) @ EJES.T + CABEZA

LARGO = .890
OJO, R_OJO = v3(.420, .478, .262), .172
PARPADO = uno(v3(math.cos(rad(60)), math.sin(rad(60)), .10))                              # hacia dónde abre el párpado
MIRA = uno(v3(math.cos(rad(58)), math.sin(rad(58)), .13))                                 # hacia dónde queda la pupila del ojo cercano
MIRA_LEJOS = uno(v3(math.cos(rad(28)), math.sin(rad(28)), .13))                           # y la del lejano, que solo asoma una rebanada
NARIZ = v3(.785, .122, .182)
TIMPANO = v3(.085, .50, .140)
PLIEGUE = np.array([(.24, .325), (.12, .300), (.00, .262), (-.075, .180), (-.105, .070), (-.10, -.05)])
TECHO = [(-.9, .34), (-.5, .365), (-.2, .375), (.1, .378), (.35, .368), (.5, .347), (.65, .318), (.76, .285), (.84, .235), (.90, .185), (.95, .14)]
FONDO = [(-.9, -.20), (-.5, -.20), (-.1, -.165), (.2, -.140), (.45, -.122), (.65, -.108), (.80, -.082), (.88, -.050), (.96, -.02)]


def contorno(X, Y):
    """Distancia al contorno de la cabeza vista desde arriba: hocico ancho y romo, y hacia atrás se angosta apenas."""
    n = 2.5; x = np.clip(X, 0, None) / LARGO; w = .500 - .075 * suave(-.02, -.55, X); y = np.abs(Y) / w + 1e-9; k = (x**n + y**n)**(1 / n) + 1e-9
    g = np.sqrt((x**(n - 1) / LARGO)**2 + (y**(n - 1) / w)**2) / k**(n - 1); return (k - 1) / (g + 1e-6)


def raya(X):
    """Altura de la raya de la boca: recta, y cae un poco al llegar a la comisura."""
    return -.034 * suave(.28, -.02, X)


def craneo(Q):
    X, Y, Z = Q[..., 0], Q[..., 1], Q[..., 2]; y = np.abs(Y); m = junto(X, y, Z); e = contorno(X, Y); q = Z - raya(X)
    arriba = np.clip(q, 0, 1); abajo = np.clip(-q, 0, 1)
    lado = e + .27 * arriba + .65 * arriba**2 + .014 * suave(0, .012, abajo) * suave(-.12, .03, X) + .55 * abajo + 1.9 * abajo**2
    lado = lado / (1.22 - .12 * suave(-.03, .03, q))
    techo = (Z - np.interp(X, *np.transpose(TECHO)) + .10 * Y**2) * .97; fondo = (np.interp(X, *np.transpose(FONDO)) - Z + .45 * Y**2) * .93
    d = cortar(cortar(lado, techo, .085), fondo, .075)                                     # la quijada es corta y termina en un doblez
    d = juntar(.060, d, bulto(junto(X, Y, Z - .34 * np.clip(X, -.3, .6)), (.02, 0, -.150), (.50, .335, .145), 2.2))       # y la garganta, más angosta, se va hacia atrás
    d = juntar(.09, d, bulto(m, (.02, .33, .12), (.30, .150, .160)))                        # el músculo de atrás del ojo
    d = juntar(.10, d, hueso(m, (.40, .37, .275), (.725, .135, .180), .130, .064), hueso(m, (.45, 0, .22), (.74, 0, .175), .11, .085))      # el canto que baja del ojo a la nariz
    copa = cortar(np.linalg.norm(m - OJO, axis=-1) - (R_OJO + .015), (m - OJO) @ PARPADO + .003, .012)
    d = juntar(.13, d, copa)
    return d


for _ in range(30): NARIZ = NARIZ - craneo(NARIZ[None])[0] * uno(v3(.8, .5, .15))          # justo en la superficie


def boca(Q):
    """Cuánta boca hay (1 en el labio, 0 fuera) y qué tan arriba de su raya."""
    X, Y, Z = Q[..., 0], np.abs(Q[..., 1]), Q[..., 2]; return suave(-.045, .02, X) * suave(-.10, -.03, contorno(X, Y)), Z - raya(X)


def cabeza(P):
    Q = a_cabeza(P); X, Y, Z = Q[..., 0], np.abs(Q[..., 1]), Q[..., 2]; m = junto(X, Y, Z); d = craneo(Q)
    p = np.linalg.norm((m - NARIZ) * [1, 1, 1.1], axis=-1); d = d - .021 * np.exp(-(p / .042)**2) + .032 * np.exp(-(p / .0130)**2)       # cada nariz, un hoyito sobre su bulto
    k, q = boca(Q); d = d + k * (.012 * np.exp(-(q / .0055)**2) - .007 * np.exp(-((q - .016) / .013)**2) - .008 * np.exp(-((q + .020) / .014)**2))
    o = m - OJO; h = o @ PARPADO; d = quitar(d, cortar(np.linalg.norm(o - h[..., None] * PARPADO, axis=-1) - (R_OJO + .0065), .001 - h - .35 * np.clip(-h, 0, 1), .010), .014)       # la piel llega al párpado y ahí se corta
    d = quitar(d, np.linalg.norm(o, axis=-1) - (R_OJO + .0015), .003)                 # el hueco del ojo; su filo va aparte, en filo_parpado
    # tímpano: un disco apenas hundido con su filo, y el pliegue que le pasa por arriba y baja al brazo
    t = np.hypot(X - TIMPANO[0], (Z - TIMPANO[2]) * 1.05); d = d + ((Y > .2) & (np.abs(X) < .5)) * (.0028 * suave(.074, .050, t) - .0018 * np.exp(-((t - .070) / .012)**2))
    p = np.stack([X, Z], -1); g = 9.                                                       # el pliegue que nace atrás del ojo, rodea el tímpano y baja al brazo
    for a, b in zip(PLIEGUE[:-1], PLIEGUE[1:]): h = np.clip(((p - a) @ (b - a)) / (b - a).dot(b - a), 0, 1); g = np.minimum(g, np.linalg.norm(p - a - h[..., None] * (b - a), axis=-1))
    w = ruido(X * 13, Z * 13, octavas=3, semilla=23); fuerza = np.clip(.8 + 1.1 * ruido(X * 6 + 3, Z * 6, octavas=2, semilla=24), .25, 1.3)      # de grueso disparejo, y a ratos se pierde
    return d + (Y > .2) * suave(R_OJO + .02, R_OJO + .11, np.linalg.norm(m - OJO, axis=-1)) * fuerza * (-.0108 * np.exp(-(g / (.026 * (1 + .45 * w)))**2) + .0092 * np.exp(-((g - .042 - .008 * w) / .0120)**2) * suave(.35, .22, Z))


# ---------- tronco ----------
GIRO_0, GIRO_1, TRONCO = 62, 30, 1.55
_g0, _k = rad(GIRO_0), rad(GIRO_1 - GIRO_0) / TRONCO
CUELLO = de_cabeza((.03, 0, 0)) * [1, 1, 0]
CENTRO = CUELLO[:2] + np.array([math.cos(_g0), -math.sin(_g0)]) / _k
#          s, arriba, abajo, medio ancho
LOMO = [(-.30, .420, .06, .28), (0, .490, -.04, .355), (.25, .465, -.13, .345), (.50, .425, -.17, .320), (.80, .365, -.18, .320), (1.10, .280, -.16, .290), (1.35, .170, -.14, .220), (1.55, .05, -.11, .12), (1.62, -.03, -.08, .05)]


def a_tronco(P):
    """(s, l, z): la espalda da vuelta como un arco; aquí queda derecha."""
    r = P[..., :2] - CENTRO; n = np.linalg.norm(r, axis=-1); psi = np.arctan2(-r[..., 1], r[..., 0]); return junto((psi - _g0) / _k, n + 1 / _k, P[..., 2])


def de_tronco(s, l, z):
    psi = _g0 + _k * np.asarray(s, float); n = np.asarray(l, float) - 1 / _k; return junto(CENTRO[0] + n * np.cos(psi), CENTRO[1] - n * np.sin(psi), z)


_lomo = np.column_stack([np.linspace(-.3, 1.62, 200), curva(LOMO, np.linspace(-.3, 1.62, 200))])


def medidas(s): return [np.interp(s, _lomo[:, 0], _lomo[:, i]) for i in (1, 2, 3)]


def tronco(P):
    s, l, z = np.moveaxis(a_tronco(P), -1, 0); a, b, w = medidas(s); c = b + (a - b) * .52; h = np.where(z > c, a - c, c - b); n = 2.25
    y, u = np.abs(l) / w + 1e-9, np.abs(z - c) / h + 1e-9; k = (y**n + u**n)**(1 / n); g = np.sqrt((y**(n - 1) / w)**2 + (u**(n - 1) / h)**2) / k**(n - 1)
    d = np.minimum((k - 1) / g, .5) * .93; return np.maximum(d, np.maximum(-.3 - s, s - 1.60))


# ---------- brazos y piernas ----------
class Dedo:
    """Un dedo tendido sobre la hoja: nudillo, dos coyunturas y una ventosa ovalada y chata. nace: (a, b, alza) en la hoja; llega: (a, s),
    con s la distancia a la orilla (negativa, antes de ella; positiva, ya doblado). arco: cuánto se levanta en medio; lado: cuánto se desvía."""
    COYUNTURAS = (.0, .42, .74)

    def __init__(q, nace, llega, r, disco, arco=.012, lado=0., orilla=True):
        q.a1, q.r, q.dobla = llega[0], r, llega[1] > .05; q.disco = disco * (.78 if q.dobla else 1); q.ks = estiron(q.a1, -medio_ancho(q.a1) - min(llega[1], -.06) / 1.2, v3(0, 1)); q.raiz = en_hoja(*nace); p0 = pegado(q.raiz, q.a1, q.ks); p1 = v3(0, llega[1], q.disco * .16)
        d = uno((p1 - p0) * [1, 1, 0]); c = v3(-d[1], d[0], 0); T = np.array(q.COYUNTURAS + (.90, 1.)); H = [p0[2], r * .88 + arco, r * .74 + arco * .15, r * .52, p1[2]]
        K = np.array([p0 * [1, 1, 0] + (p1 - p0) * [1, 1, 0] * t + c * lado * math.sin(math.pi * t)**1.5 + v3(0, 0, h) for t, h in zip(T, H)])
        q.t = np.linspace(0, 1, 17); q.L = curva(np.column_stack([T, K]), q.t); q.e = uno((q.L[-1] - q.L[-3]) * [1, 1, 0]); q.b = v3(-q.e[1], q.e[0], 0)
        # delgado entre coyuntura y coyuntura, y otra vez antes de la ventosa
        q.g = r * np.interp(q.t, [0, .10, .22, .34, .42, .50, .60, .68, .74, .80, .90, 1], [1.04, .97, .84, .88, .96, .87, .775, .80, .87, .76, .64, .44])
        if q.dobla: q.g = r * np.interp(q.t, [0, .10, .22, .34, .42, .52, .66, .80, 1], [1.04, .97, .84, .88, .96, .84, .80, .74, .55])                    # la segunda coyuntura queda en el filo
        q.punta = q.en(p1); q.caja = np.array([q.en(k) for k in q.L] + [q.en(p1 + (q.e * x + q.b * y) * disco) for x in (-1.1, 1.1) for y in (-1.1, 1.1)]); q.lim = (q.caja.min(0) - .10, q.caja.max(0) + .10)

    def en(q, k):
        """De vuelta a la escena, el punto (u, s, h)."""
        if k[1] <= 0:
            w0, e, a = medio_ancho(q.a1), 2e-3, q.a1; m = float(medio_ancho(a + e) - medio_ancho(a - e)) / (2 * e)
            for _ in range(12): n = math.hypot(1, float(medio_ancho(a + e) - medio_ancho(a - e)) / (2 * e)); b = -medio_ancho(a) - k[1] * n / q.ks; a = .5 * a + .5 * (q.a1 + k[0] * math.hypot(1, m) / 1.12 + m * (b + w0))
            return en_hoja(a, b / medio_ancho(a), k[2])
        g = k[1] / VUELTA; o = en_hoja(q.a1, -1.); N = uno(en_hoja(q.a1, -1., .1) - o); T = uno(en_hoja(q.a1 + .01, -1.) - en_hoja(q.a1 - .01, -1.)); F = np.cross(N, T); F = F * np.sign(F @ (o - en_hoja(q.a1, -.95)))
        x, y = ((FILO + k[2]) * math.sin(g), (FILO + k[2]) * math.cos(g) - FILO) if g < math.pi else (-(k[1] - math.pi * VUELTA), -k[2] - 2 * FILO)
        return o + T * k[0] + F * x + N * y

    def lugar(q, P):
        """Por dónde del dedo va cada punto: avance de 0 a 1, y en la ventosa su lugar a lo largo y a lo ancho en radios."""
        def en_cara(U):
            d = np.full(U.shape[:-1], 9.); t = d * 0
            for i, e in enumerate(np.diff(q.L, axis=0)): h = np.clip((U - q.L[i]) @ e / e.dot(e), 0, 1); k = np.linalg.norm(U - q.L[i] - h[..., None] * e, axis=-1); m = k < d; d = np.where(m, k, d); t = np.where(m, q.t[i] + h * (q.t[1] - q.t[0]), t)
            v = U - q.L[-1]; return np.stack([t, v @ q.e / q.disco, v @ q.b / q.disco, d])
        U = pegado(P, q.a1, q.ks); s = en_cara(U)
        if q.dobla: o = en_cara(por_debajo(U)); s = np.where(o[3] < s[3], o, s)
        return s

    def __call__(q, P):
        U = pegado(P, q.a1, q.ks); d = q.medir(U); return np.minimum(d, q.medir(por_debajo(U), -.2)) if q.dobla else d

    def medir(q, U, hundido=1.4):
        z = U[..., 2]; V = U * [1, 1, 1.16]; L = q.L * [1, 1, 1.16]; d = np.full(z.shape, 9.)       # un poco más ancho que alto
        for i in range(16): d = np.minimum(d, hueso(V, L[i], L[i + 1], q.g[i], q.g[i + 1]))
        v = U - q.L[-1]; x, y = v @ q.e / q.disco, v @ q.b / q.disco; ro = np.hypot(x / 1.10, y / .98)
        if q.dobla: w = bulto(junto(x, y, z / q.disco), (0, 0, .46), (1., 1., .60), 2.) * q.disco                          # de canto: lo más ancho va arriba de la hoja, y la orilla da la vuelta entera
        else: w = bulto(junto(x, y * (1 + .10 * x), z / q.disco), (0, 0, .04), (1.08, .96, .38), 2.3) * q.disco - .0022 * np.exp(-((ro - .84) / .09)**2) * (z > 0) + .0026 * np.exp(-((ro - .62) / .11)**2) * (z > 0) * suave(-.5, .2, x)
        d = juntar(.012, d, w); d = np.maximum(d, -z - hundido * FILO)                           # por abajo, plano: ahí está la hoja
        return d * np.where(U[..., 1] > 0, np.clip((FILO + z) / VUELTA, .35, 1), .93)


class Pata:
    """Una extremidad con sus huesos y dedos ya colocados. raiz(P): distancia al primer hueso, para fundirlo con el tronco; todo(P): a la pata entera."""

    def __init__(s, puntos, radios, panzas, dedos, palma, dorso):
        s.p = [np.asarray(q, float) for q in puntos]; s.r, s.g, s.dedos, s.palma = radios, panzas, dedos, palma; s.dorso = np.asarray(dorso, float)
        t = np.concatenate([np.array(s.p)] + [q.caja for q in s.dedos]); s.caja = (t.min(0) - .16, t.max(0) + .16)
        s.muneca = s.p[-1]; m = np.concatenate([q.caja for q in s.dedos]); s.mano = (np.minimum(m.min(0), s.muneca) - .075, np.maximum(m.max(0), s.muneca) + .075)
        A, B, C = s.p[:3]; s.dentro = uno(uno(A - B) + uno(C - B)); s.largo = uno(uno(C - B) - s.dentro * (uno(C - B) @ s.dentro))       # el lado de adentro del codo

    def pliegues(s, P):
        """Dos arrugas por dentro del codo, y por fuera el hueso, que asoma."""
        q = P - s.p[1]; x, y = q @ s.dentro, q @ s.largo; w = suave(-.01, .05, x) * suave(.22, .15, x); y = y + .006 * np.sin(x * 45)
        return w * (.0095 * np.exp(-((y - .020 - .20 * x) / .0095)**2) + .0075 * np.exp(-((y + .012 + .16 * x) / .0090)**2) - .0035 * np.exp(-((y - .004) / .012)**2)) - .009 * np.exp(-((x + .052)**2 + (y - .008)**2) / .030**2)

    def tramo(s, P, i): return hueso(P, s.p[i], s.p[i + 1], s.r[2 * i], s.r[2 * i + 1], s.g[i], .72 if i else 1.)

    def raiz(s, P): return s.tramo(P, 0)

    def todo(s, P):
        d = s.tramo(P, 0)
        for i in range(1, len(s.p) - 1): d = juntar(.022, d, s.tramo(P, i))
        if len(s.p) == 3: d = d + s.pliegues(P)
        m = np.all((P > s.mano[0]) & (P < s.mano[1]), -1)
        if m.any():
            Q = P[m]; e = np.full(len(Q), 1.)
            for q in s.dedos: e = union_suave(e, solo(Q, q.lim, q), .013)
            for q in s.dedos: e = juntar(.022, e, hueso(Q, s.muneca, q.raiz, s.palma, q.r * 1.10))
            f = np.full(P.shape[:-1], 1.); f[m] = e; d = union_suave(d, f, .035)
        return d


def poner_patas():
    """Las cuatro, ya con sus dedos sobre la hoja."""
    T = de_tronco; sale = {}; r, y = .0350, .0475; dedo = lambda *k, f=1., **o: Dedo(*k, r, y * f, **o)
    # brazo de su izquierda (a la derecha de quien mira): la mano agarra la orilla; un dedo descansa, otro pisa el filo y dos le dan la vuelta
    D = [dedo((-.12, -.68, .055), (-.42, -.150), f=.95, lado=-.012), dedo((-.10, -.78, .054), (-.235, .004), arco=.022, lado=.010), dedo((.02, -.78, .056), (.045, .138), f=1.10, arco=.016, lado=-.008), dedo((.13, -.75, .052), (.265, .130), f=1.06, arco=.014, lado=-.014)]
    sale['brazo'] = Pata([T(.18, .25, -.02), v3(.57, -.70, -.24), en_hoja(.0, -.58, .105)], [.090, .062, .070, .047], [.004, .035], D, .046, uno(v3(.75, -.25, .6)))
    # brazo de su derecha: descansa sobre la hoja, abierto
    D = [dedo((-.60, -.46, .055), (-.42, -.310), f=.95, lado=.010), dedo((-.66, -.50, .055), (-.60, -.150), lado=-.010), dedo((-.71, -.48, .055), (-.80, -.150), f=1.06, lado=.012), dedo((-.74, -.42, .055), (-.98, -.260), lado=.014)]
    sale['otro-brazo'] = Pata([T(.18, -.25, -.02), v3(-.62, -.42, -.30), en_hoja(-.62, -.38, .085)], [.088, .060, .068, .046], [.004, .034], D, .043, uno(v3(-.75, -.25, .6)))
    # pierna de su izquierda: doblada, la rodilla hacia la cámara y el pie sobre la hoja
    D = [dedo((.62, -.04, .055), (.48, -.70), f=.9), dedo((.63, -.10, .055), (.54, -.52), f=.95), dedo((.66, -.12, .055), (.67, -.41)), dedo((.70, -.10, .055), (.80, -.42), f=1.06), dedo((.73, -.05, .055), (.87, -.54))]
    sale['pierna'] = Pata([T(1.30, .12, .02), T(.60, .50, -.07), T(1.24, .38, -.16), en_hoja(.66, .00, .070)], [.150, .085, .086, .058, .054, .046], [.022, .018, .0], D, .040, uno(v3(.6, -.3, .75)))
    D = [dedo((.08, .95, .055), (.20, -1.40), f=.95), dedo((.03, .93, .055), (.07, -1.36)), dedo((-.02, .93, .055), (-.06, -1.36), f=1.06), dedo((-.06, .95, .055), (-.20, -1.42))]
    sale['otra-pierna'] = Pata([T(1.30, -.12, .06), v3(-.12, .40, .00), v3(.25, .90, -.22), en_hoja(.05, 1.0, .070)], [.150, .085, .088, .055, .052, .045], [.018, .016, .0], D, .040, uno(v3(-.6, -.3, .75)))
    return sale


PATAS = poner_patas()
_en = lambda P, caja: np.all((P > caja[0]) & (P < caja[1]), -1)
_t = de_tronco(np.linspace(-.3, 1.6, 40)[:, None], np.array([[-.45, .45]]), 0.).reshape(-1, 3); CAJA_TRONCO = (np.r_[_t[:, :2].min(0), -.55], np.r_[_t[:, :2].max(0), .65])
CAJA_CABEZA = (CABEZA - 1.05, CABEZA + 1.05)


def solo(P, caja, f):
    """Mide f nada más donde puede estar esa parte; lejos vale 1."""
    d = np.full(P.shape[:-1], 1.); m = _en(P, caja)
    if m.any(): d[m] = f(P[m])
    return d


def rana(P):
    d = solo(P, CAJA_TRONCO, tronco)
    for n, q in PATAS.items(): d = union_suave(d, solo(P, q.caja, q.raiz), .08)
    d = union_suave(d, solo(P, CAJA_CABEZA, cabeza), .075)
    for n, q in PATAS.items(): d = union_suave(d, solo(P, q.caja, q.todo), .014)
    return d


CAJA = (v3(-1.35, -1.75, -1.10), v3(1.45, 1.25, .72))


def _repartir(f, P, trozo=60000, hilos=6):
    """f por trozos y en varios hilos: numpy suelta el candado mientras calcula."""
    F = P.reshape(-1, 3); s = np.empty(len(F))
    def va(i): s[i:i + trozo] = f(F[i:i + trozo])
    with ThreadPoolExecutor(hilos) as h: list(h.map(va, range(0, len(F), trozo)))
    return s.reshape(P.shape[:-1])


def solido(f, caja, paso, B=10):
    """Malla de un volumen. Solo mide cerca de la superficie y luego lleva cada punto a su lugar exacto: el brillo no enseña la cuadrícula."""
    a = np.asarray(caja[0], float); k = np.ceil((np.asarray(caja[1], float) - a) / paso / B).astype(int) + 1; h = paso * .35
    centro = junto(*np.meshgrid(*[(np.arange(n) * B + (B - 1) / 2) * paso + o for n, o in zip(k, a)], indexing='ij')); lejos = _repartir(f, centro, 20000)
    d = (np.sign(lejos) * 4 * paso).astype(np.float32).repeat(B, 0).repeat(B, 1).repeat(B, 2); celda = junto(*np.meshgrid(*[np.arange(B)] * 3, indexing='ij'))
    for cual in np.array_split(np.argwhere(np.abs(lejos) < 2.6 * B * paso), 1 + len(lejos.ravel()) // 4000):
        if not len(cual): continue
        i = cual[:, None, None, None] * B + celda; d[i[..., 0], i[..., 1], i[..., 2]] = np.clip(_repartir(f, i * paso + a), -4 * paso, 4 * paso)
    try:
        import openvdb; g = openvdb.FloatGrid(4 * paso); g.copyFromArray(d); v, c = g.convertToQuads(0.); c = c.astype(np.int64)
    except ImportError:                                                                      # fuera de Blender, para verla rápido
        from skimage.measure import marching_cubes; v, c, *_ = marching_cubes(d, 0.); c = c.astype(np.int64)
    v = v * paso + a
    for _ in range(2):
        G = np.stack([_repartir(f, v + h * i) - _repartir(f, v - h * i) for i in np.eye(3)], -1) / (2 * h)
        v = v - np.clip(_repartir(f, v) / ((G**2).sum(-1) + 1e-9), -paso, paso)[:, None] * G
    x, y, z = v[c[:, 0]], v[c[:, 1]], v[c[:, 2]]
    return v, c[:, ::-1] if (np.cross(x, y) * z).sum() < 0 else c


# ---------- color, por lugar del cuerpo ----------
def _verde(P, luz=0., hondo=0.):
    """El verde de la espalda, a parches: donde hondo es 1 (costados, atrás del ojo) baja de luz y pierde hasta 12 % de saturación."""
    n = ruido(*(P[..., i] * 3.2 for i in range(3)), octavas=3, semilla=3); f = ruido(*(P[..., i] * 21 for i in range(3)), octavas=3, semilla=5); m = ruido(*(P[..., i] * 7.5 for i in range(3)), octavas=3, semilla=6)
    c = rampa(.5 + .55 * n + luz, [(0, "#2f8009"), (.5, "#479b0d"), (1, "#65ad15")]) * (1 + .20 * f)[..., None]; h = np.clip(hondo * (1 + .8 * m) + .55 * suave(.05, .45, m), 0, 1)
    gris = (c @ [.2126, .7152, .0722])[..., None]; return (gris + (c - gris) * (.945 - .10 * h[..., None])) * (1 - .24 * h[..., None])


def color_cabeza(P):
    Q = a_cabeza(P); X, Y, Z = Q[..., 0], np.abs(Q[..., 1]), Q[..., 2]; m = junto(X, Y, Z); e = contorno(X, Y); q = Z - raya(X)
    n = ruido(X * 9, Q[..., 1] * 9, Z * 9, octavas=3, semilla=8); g = ruido(X * 40, Q[..., 1] * 40, Z * 40, octavas=2, semilla=9)
    c = _verde(P, .22 * np.exp(-((q - .05) / .05)**2), .9 * np.exp(-((X - .14) / .17)**2 - ((Z - .20) / .16)**2) * (Y > .2) + .5 * np.exp(-((X - .52) / .20)**2 - ((Z - .08) / .06)**2))
    hondo = np.exp(-((X - .50) / .20)**2 - ((Z - .10) / .07)**2) * .55 + .60 * np.exp(-((X - .10) / .16)**2 - ((Z - .16) / .13)**2) * (Y > .25) + .35 * suave(.0, -.4, X); c = mezclar(c, "#257511", np.clip(hondo + .25 * n * hondo, 0, 1) * .8)
    r = np.linalg.norm((m - NARIZ) * [1, 1, 1.1], axis=-1); c = mezclar(c, "#2f8a3a", .50 * np.exp(-(r / .036)**2)); c = mezclar(c, "#14230c", 1 - suave(.009, .018, r))
    t = np.hypot(X - TIMPANO[0], (Z - TIMPANO[2]) * 1.05); c = mezclar(c, "#2f7a14", (Y > .2) * .18 * np.exp(-((t - .071) / .010)**2))
    garganta = rampa(-q + .05 * n, [(.02, "#dfc0cd"), (.10, "#d2b1c0"), (.17, "#bca4b0"), (.30, "#978892")]) * (1 + .10 * g + .05 * n)[..., None]
    abajo = suave(.002, -.006, q + .003 * n) * suave(-.30, -.10, X + .8 * np.clip(-q, 0, 1)); c = mezclar(c, garganta, abajo)
    b, _ = boca(Q); b = suave(.0, .5, b); c = mezclar(c, "#e6cd98", b * (.90 + .25 * n) * suave(-.002, -.010, q) * suave(-.049 - .013 * n, -.030 - .013 * n, q)); c = mezclar(c, "#2c1f0c", b * np.exp(-(q / .0048)**2) * np.clip(.80 + .45 * n, .55, .92))
    c = mezclar(c, "#b8c94a", b * .30 * np.exp(-((q - .012) / .007)**2))
    o = m - OJO; h = o @ PARPADO; d = np.linalg.norm(o, axis=-1); rr = np.linalg.norm(o - h[..., None] * PARPADO, axis=-1)
    alto = (o - h[..., None] * PARPADO)[..., 2] / (rr + 1e-9); filo = np.exp(-(np.hypot(rr - (R_OJO + .006), h - .002) / .0085)**4) * (1 - suave(.0, .8, alto)); return mezclar(c, "#a9b557", .7 * filo)


BARRAS = [(.36, .036, -.10, .20), (.52, .030, -.16, .02), (.66, .040, -.08, .10), (.83, .034, -.20, .0), (.99, .032, -.12, .08), (1.14, .028, -.16, .15), (1.28, .022, -.1, .2)]     # dónde nace, grueso, cuánto se inclina, hasta dónde baja


def color_tronco(P):
    q = a_tronco(P); s, l, z = np.moveaxis(q, -1, 0); a, b, w = medidas(s); v = (z - b) / (a - b); L = np.sign(l) * 3.7
    n = ruido(s * 5 + L, z * 5, octavas=3, semilla=21); f = ruido(s * 26 + L, z * 26, octavas=2, semilla=22)
    orilla = .565 + .10 * n + .025 * f - .10 * suave(.9, 1.4, s); y = orilla - v                           # y: cuánto abajo de lo verde
    azul = rampa(.5 + .8 * n + .2 * f, [(0, "#161b46"), (.5, "#232a5e"), (1, "#31489a")])
    barra = np.zeros(s.shape)
    for i, (s0, g, inclina, hasta) in enumerate(BARRAS):
        c = s0 + inclina * y + .030 * ruido(z * 7 + 9 * i + L, octavas=2, semilla=30 + i); g = g * (1.25 - .9 * np.clip(y / .5, 0, 1)) * (1 + .35 * f)
        barra = np.maximum(barra, (1 - suave(g * .62, g, np.abs(s - c))) * (v > hasta - .05) * suave(hasta - .04, hasta + .03, v))
    barra = np.maximum(barra, 1 - suave(.045 + .035 * n, .065 + .035 * n, y))
    c = mezclar(azul, rampa(y, [(0, "#e8b93c"), (.10, "#e6c75e"), (.45, "#ecdcae")]), barra)
    c = mezclar(c, mezclar("#d9c8bd", "#bdadb0", .5 + .5 * n), suave(.17, .07, v + .05 * n)); return mezclar(c, _verde(P, 0., suave(-.30, -.05, y)) * .84, suave(.012, -.008, y))


def color_pata(P, q, pierna):
    """Verde por fuera, azul violeta por dentro, y de la muñeca a las yemas, anaranjado. Da también cuánto hay de dedo, dónde van sus arrugas y por qué orilla pasa la luz."""
    k = len(q.p) - 1; d = np.stack([q.tramo(P, i) for i in range(k)], -1); cual = d.argmin(-1)
    A, B = np.array(q.p[:-1])[cual], np.array(q.p[1:])[cual]; e = B - A; t = np.clip(((P - A) * e).sum(-1) / (e**2).sum(-1), 0, 1); D = uno(P - A - t[..., None] * e); E = uno(e); fuera = uno(q.dorso - E * (E @ q.dorso)[..., None]); cara = (D * fuera).sum(-1)
    n = ruido(*(P[..., i] * 7 for i in range(3)), octavas=3, semilla=41); f = ruido(*(P[..., i] * 30 for i in range(3)), octavas=2, semilla=42)
    azul = rampa(.5 + .6 * n + .2 * f, [(0, "#232779"), (.5, "#3c46ad"), (1, "#5563cc")])
    if pierna: corte = np.select([cual == 0, cual == 1], [.45, .10], -.1)
    else:  # del codo al hombro lo verde corre por arriba y el azul queda por dentro y por debajo
        lomo = uno(v3(0, .25, 1) - E * (E @ v3(0, .25, 1))[..., None]); cara = np.where(cual == 0, (D * lomo).sum(-1), cara); corte = np.select([cual == 0], [.42 - .50 * suave(.55, 1., t) + .30 * suave(.25, .0, t)], -.15); n = n * np.where(cual == 0, 1.9, 1)
        e = np.exp(-(d - d.min(-1, keepdims=True)) / .016); e = e[..., 0] / e.sum(-1); cara = cara - corte; corte = 0.; cerca_codo = np.exp(-(np.linalg.norm(P - q.p[1], axis=-1) / .11)**2)
        cara = cara + cerca_codo * (.16 * ruido(*(P[..., i] * 17 for i in range(3)), octavas=3, semilla=44) - .30 * (.5 - np.abs(e - .5)) * np.sign(e - .5))       # al llegar al codo el azul se deshace en lo verde
    x = cara + .10 * n + .14 * f + .16 * ruido(*(P[..., i] * 75 for i in range(3)), octavas=2, semilla=45); ancho = .24 if pierna else .34; verde = suave(corte - ancho, corte + ancho, x); c = mezclar(azul, "#377f9c", .40 * np.exp(-((x - corte + .05) / (.7 * ancho))**2)); c = mezclar(c, _verde(P, 0., .35) * (.70 if pierna else .82), verde)
    if not pierna: c = mezclar(c, "#877da6", (cual == 0) * suave(.26, .0, t) * .7)
    if cual.max() == k - 1: c = mezclar(c, "#b9b866", (cual == k - 1) * .4 * np.exp(-((cara - corte - .35) / .10)**2) * suave(.5, .9, t))
    # dedos: rojizos en las coyunturas y en las venitas, amarillos donde la luz atraviesa la orilla de la ventosa
    m = np.full(len(P), 9.); av, lx, ly, afuera, segunda = [np.zeros(len(P)) for _ in range(5)]; lx = lx - 9
    for j, y in enumerate(q.dedos):
        w = _en(P, (y.lim[0] - .08, y.lim[1] + .08))
        if not w.any(): continue
        a, x, z, r = y.lugar(P[w]); k_ = r < m[w]; i = np.flatnonzero(w)[k_]; m[i] = r[k_]; av[i] = a[k_]; lx[i] = x[k_]; ly[i] = z[k_]; afuera[i] = j == len(q.dedos) - 1; segunda[i] = not y.dobla
    ro = np.hypot(lx / 1.08, ly / .96); eje = uno(q.p[-1] - q.p[-2]); pasa = (P - q.muneca) @ eje; cerca = m - np.where(av < .42, .03, .06)
    v = ruido(*(P[..., i] * 46 for i in range(3)), octavas=3, semilla=46); venas = suave(.80, .97, 1 - np.abs(ruido(*(P[..., i] * 17 for i in range(3)), octavas=3, semilla=47)))
    naranja = rampa(.5 + .7 * n + .30 * f + .25 * v, [(0, "#8e2602"), (.5, "#a93a02"), (1, "#b95206")]); dobla = np.exp(-((av + .035 * n - .42) / .060)**2) + segunda * np.exp(-((av + .035 * n - .74) / .050)**2)
    naranja = mezclar(naranja, "#8a1802", np.clip(.34 * dobla * (1 + 1.4 * v + .8 * n) + .30 * suave(.16, .0, av) * suave(-.5, .5, n), 0, .8)); naranja = mezclar(naranja, "#b4520a", .55 * np.clip(np.exp(-((av - .22) / .09)**2) + np.exp(-((av - .60) / .06)**2), 0, 1))
    naranja = mezclar(naranja, "#7a1402", .34 * venas * suave(1.0, .6, ro + (av < .8))); pad = suave(.86, .97, av); luz = pad * suave(.45, 1.05, ro + .12 * v) * np.clip(.62 + .9 * v + .8 * n, .1, 1)
    rosa = suave(.05, .40, ruido(*(P[..., i] * 11 for i in range(3)), octavas=3, semilla=48)) * (1 - pad); naranja = mezclar(naranja, "#b8432c", .42 * rosa); naranja = mezclar(naranja, "#bd6a14", .34 * suave(.08, .42, ruido(*(P[..., i] * 13 for i in range(3)), octavas=3, semilla=49)) * (1 - dobla))
    naranja = mezclar(mezclar(naranja, "#a83c04", .5 * pad), "#c97a16", .74 * luz)
    mano = np.maximum(suave(.0, .06, pasa + .05 * n - .01), suave(.045, .010, cerca)) * suave(.17, .13, m)
    mano = mano * (1 - .62 * afuera * suave(.50, .20, av + .10 * n) * suave(-.03, .02, av) * suave(-.6, .3, cara))                     # el dedo de afuera nace verde pálido
    c = mezclar(c, naranja, mano); c = mezclar(c, "#b9a35c", .28 * 4 * mano * (1 - mano)); return c, mano, mano * dobla, av, mano * luz


def color(P, con_mascaras=False):
    """Color de cada punto de la piel. Donde se juntan dos partes, se mezclan según cuál está más cerca.
    con_mascaras: además, cuánto hay de dedo, cuánto de coyuntura, el avance a lo largo del dedo y por dónde lo atraviesa la luz."""
    P = np.asarray(P, float); d = [np.abs(solo(P, CAJA_CABEZA, lambda p: craneo(a_cabeza(p)))), np.abs(solo(P, CAJA_TRONCO, tronco))] + [np.abs(solo(P, q.caja, q.todo)) for q in PATAS.values()]
    d = np.stack(d); w = np.exp(-(d - d.min(0)) / .010); w /= w.sum(0); c = np.zeros(P.shape); datos = np.zeros((4, len(P)))
    for i, f in enumerate([color_cabeza, color_tronco] + [lambda p, q=q, n=n: color_pata(p, q, 'pierna' in n) for n, q in PATAS.items()]):
        m = w[i] > .004
        if not m.any(): continue
        s = f(P[m])
        if i > 1: datos[:, m] += w[i][m] * np.array(s[1:]); s = s[0]
        c[m] += w[i][m][:, None] * s
    c = np.clip(c, 0, 1); return (c, *datos) if con_mascaras else c


def filo_parpado(lado, n=360, m=20):
    """El borde del párpado: un filo crema dorado de grueso disparejo (de 0.004 a 0.012), que arriba se pierde en lo verde. Puntos, caras y color."""
    s = v3(1, lado, 1); n1 = uno(v3(0, 0, 1) - PARPADO * PARPADO[2]); n2 = np.cross(PARPADO, n1); A, B = np.meshgrid(np.linspace(0, 2 * np.pi, n + 1), np.linspace(0, 2 * np.pi, m + 1), indexing='ij')
    alto = np.cos(A); D = np.cos(A)[..., None] * n1 + np.sin(A)[..., None] * n2; w = ruido(np.cos(A) * 3, np.sin(A) * 3, octavas=4, semilla=60 + lado); w = np.clip(1.5 * w, -.85, 1); g = .0044 * (1 - .62 * suave(.1, .9, alto)) * (1 + .80 * w)
    h = .0032 * w + (.0070 + g * np.sin(B) if lado > 0 else .019 * (1 - .72 * suave(.30, .95, alto)) * (1 + np.sin(B)))                 # el del ojo lejano se ve de canto: se alarga sobre el ojo para que asome
    Q = OJO + D * (np.sqrt(R_OJO**2 - h**2) + .0034 + .0016 * w + g * np.cos(B))[..., None] + PARPADO * h[..., None]; k = m + 1; i = np.arange(n * k).reshape(n, k)[:, :-1].ravel(); c = np.stack([i, i + 1, i + k + 1, i + k], 1)
    P = de_cabeza(Q * s).reshape(-1, 3); t = mezclar(mezclar("#e4cb90", "#c79f55", np.clip(.5 + 1.1 * w, 0, 1)), _verde(P).reshape(Q.shape), np.clip(.92 * suave(.05, .80, alto) + .7 * suave(.05, .7, -w), 0, .95)); t = mezclar(t, "#10173c", suave(.45, .95, -np.cos(B)))
    return P, c if lado > 0 else c[:, ::-1], np.clip(t, 0, 1).reshape(-1, 3)


def color_ojo(x, y):
    """Iris y pupila. x, y: ángulo desde el centro de la mirada, en grados; y hacia arriba."""
    a, r = np.arctan2(y, x), np.hypot(x, y); ca, sa = np.cos(a), np.sin(a); X, Y = np.abs(x) / 13.1 + 1e-6, np.abs(y) / 34.5 + 1e-6
    orilla = .35 * ruido(ca * 4, sa * 4, octavas=2, semilla=17)                                                           # su filo no es de compás
    pup = (X**1.85 + Y**1.95 - 1) / np.hypot(1.85 * X**.85 / 13.1, 1.95 * Y**.95 / 34.5) + orilla                          # una lente parada, angosta, con las dos puntas iguales y redondas
    tuerce = a + .05 * ruido(ca * 3, sa * 3, r * .06, octavas=3, semilla=13); c1, s1 = np.cos(tuerce), np.sin(tuerce)       # las vetas no son rayos de regla: serpentean
    veta = ruido(c1 * 30, s1 * 30, r * .045, octavas=4, semilla=5); gorda = ruido(c1 * 11, s1 * 11, r * .05, octavas=3, semilla=16); ancha = ruido(ca * 4, sa * 4, r * .03, octavas=3, semilla=15); red = 1 - np.abs(ruido(ca * 9 + x * .11, sa * 9 + y * .11, r * .16, octavas=4, semilla=12))
    hay = np.clip(.45 + 1.5 * ruido(ca * 2.6, sa * 2.6, r * .035, octavas=2, semilla=19), .08, 1.35)                        # por trechos se marcan y por trechos se pierden
    c = rampa(r + 9 * ancha + 3 * gorda, [(8, "#ae3a02"), (33, "#a32801"), (48, "#7f1401"), (61, "#4d0802"), (73, "#2a0403"), (85, "#0d0206")])
    c = c * np.clip(1 + (.40 * veta + .24 * gorda) * hay + .22 * ancha, .3, 1.8)[..., None]; c = c * (1 - .26 * suave(.86, .99, red) * suave(2., 14., pup) * suave(64, 40, r) * np.clip(.3 + hay, 0, 1))[..., None]; c = mezclar(c, "#d2620e", .24 * suave(.20, .65, veta) * hay * suave(58, 26, r))
    c = mezclar(c, "#d9862a", .46 * suave(-.10, .35, ruido(ca * 1.7, sa * 1.7, octavas=3, semilla=18)) * np.exp(-((pup - .7) / .50)**2)); c = mezclar(c, "#010103", 1 - suave(-.55, .65, pup)); return mezclar(c, "#070b22", suave(76, 90, r + 5 * gorda))


def reflejo_ojo(n, v, arriba):
    """Lo que la córnea le devuelve a quien mira: n, hacia dónde da cada punto; v, hacia la cámara. Arriba, el cielo que se cuela entre el follaje,
    ancho, tenue y de orillas perdidas; abajo, apenas, el verde de la hoja donde pisa."""
    v = uno(v); arriba = uno(arriba - v * (v @ arriba)); der = np.cross(arriba, v); x, y = n @ der, n @ arriba; r = np.hypot(x, y); g = np.degrees(np.arctan2(y, x)) % 360
    copa = ruido(x * 4, y * 4, octavas=2, semilla=70); s = (g - 124 + 14 * copa) / 25.; k = (r - .575 - .05 * s - .04 * copa) / (.088 * (1 - .25 * np.clip(s, -1, 1)))      # s a lo largo del claro, k a lo ancho
    claro = np.exp(-np.abs(s)**2.6) * np.exp(-np.abs(k)**2.4); hojas = suave(-.55, .42, ruido(x * 8 + 3 * y, y * 7, octavas=2, semilla=73) + .15 * k)
    claro = claro * (.22 + .78 * hojas) + .13 * np.exp(-(s / 1.7)**2) * np.exp(-(k / 2.6)**2)                               # el follaje lo tapa a pedazos, fuera de foco; alrededor queda un velo
    cielo = claro[..., None] * .50 * mezclar("#a9cdea", "#e6f0e2", suave(.45, .8, r)); hoja = (suave(.50, .86, r) * suave(1., .93, r) * np.exp(-((g - 262) / 40)**2) * (1 + .5 * copa))[..., None] * col("#4f9a3c")
    return np.clip(cielo + .060 * hoja, 0, 1) * (n @ v > 0)[..., None]


def en_pata(P):
    """Cuánto es de brazo o de pierna cada punto (1) y cuánto de cabeza o tronco (0)."""
    cuerpo = np.minimum(np.abs(solo(P, CAJA_CABEZA, lambda p: craneo(a_cabeza(p)))), np.abs(solo(P, CAJA_TRONCO, tronco))); return suave(-.02, .04, cuerpo - np.min([np.abs(solo(P, q.caja, q.todo)) for q in PATAS.values()], 0))


def por_dentro(P):
    """Los huesos de arriba de los brazos (del hombro al codo), azules y de piel casi lisa."""
    a = np.min([solo(P, PATAS[k].caja, lambda p, q=PATAS[k]: np.abs(q.tramo(p, 0))) for k in ('brazo', 'otro-brazo')], 0); b = np.min([solo(P, PATAS[k].caja, lambda p, q=PATAS[k]: np.abs(q.tramo(p, 1))) for k in ('brazo', 'otro-brazo')], 0); return suave(.12, .04, a) * suave(-.01, .03, b - a)


def costado(P):
    """La franja azul con barras crema, donde la piel es más fina y lisa que en el lomo."""
    q = a_tronco(P); a, b, _ = medidas(q[..., 0]); return suave(.62, .52, (q[..., 2] - b) / (a - b)) * suave(.1, .3, q[..., 0])


def rugosa(P):
    """Qué tan granulada es la piel. La espalda y los muslos más; hocico, hombros y brazos, cerca de la mitad; el labio casi nada."""
    Q = a_cabeza(P); s = a_tronco(P)[..., 0]; brazo = np.min([solo(P, PATAS[k].caja, lambda p, q=PATAS[k]: np.abs(q.todo(p))) for k in ('brazo', 'otro-brazo')], 0)
    k, q = boca(Q); cara = suave(-.30, -.05, Q[..., 0]); hombro = suave(.55, .30, s) * suave(.36, .22, P[..., 2])
    cuerpo = (.90 - np.maximum(.58 * cara * suave(.05, .40, Q[..., 0]), .48 * hombro) - .30 * suave(.0, -.05, Q[..., 2] - raya(Q[..., 0])) * suave(-.2, 0, Q[..., 0])) * (1 - .75 * k * suave(.052, .036, np.abs(q + .018)))
    cuerpo = cuerpo * (1 - .5 * costado(P)) * (1 - .6 * por_dentro(P)) * (1 - .6 * hombro); return cuerpo + en_pata(P) * (.85 - .45 * suave(.03, .0, brazo) - .33 * por_dentro(P) - cuerpo)                   # las patas llevan su propia medida: lo de la cabeza no les toca


def mojada(P):
    """Cuánto barniz de agua lleva: la cabeza y los antebrazos, bastante; el lomo y los muslos, poco; la garganta, la panza y lo azul, casi nada."""
    Q = a_cabeza(P); q = a_tronco(P); a, b, _ = medidas(q[..., 0]); brazo = np.min([solo(P, PATAS[k].caja, lambda p, q=PATAS[k]: np.abs(q.todo(p))) for k in ('brazo', 'otro-brazo')], 0); cuerpo = (1 - .74 * suave(.12, .50, q[..., 0])) * (.60 - .46 * np.maximum(suave(.01, -.05, Q[..., 2] - raya(Q[..., 0])) * suave(-.3, -.1, Q[..., 0]), suave(.25, .10, (q[..., 2] - b) / (a - b)) * suave(-.1, .1, q[..., 0])))
    cuerpo = cuerpo * (1 - .55 * costado(P)) * (1 - .6 * por_dentro(P)); return cuerpo + en_pata(P) * (.22 + .56 * suave(.03, .0, brazo) - .56 * por_dentro(P) - cuerpo)
