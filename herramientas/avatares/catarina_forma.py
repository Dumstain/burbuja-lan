"""La mariquita de siete puntos, pieza por pieza. Solo formas y lugares de cada mancha; catarina.py pone materiales, hoja y luz.

Marco del cuerpo: +x hacia adelante, +y a su izquierda, +z arriba. El ancho del caparazón vale 1 y su orilla queda en z = 0.
Las placas grandes (alas y escudo) son superficies trazadas con curvas; cabeza, patas y vientre, volúmenes que se funden.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *

uno = lambda v: np.asarray(v, float) / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-12)
junto = lambda *k: np.stack(np.broadcast_arrays(*k), -1)


# ---------- volúmenes ----------
def bulto(P, c, r, n=2.):
    """Elipsoide de lados más o menos llenos (n = 2, redondo; más, cuadrado). Distancia aproximada, buena cerca de la orilla."""
    q = np.abs((P - np.asarray(c, float)) / np.asarray(r, float)) + 1e-9; k = (q**n).sum(-1)**(1 / n)
    return (k - 1) * k**(n - 1) / np.sqrt((q**(2 * n - 2) / np.square(r)).sum(-1))


def hueso(P, a, b, r1, r2, panza=0., chato=None):
    """Cápsula de a hasta b que cambia de grueso; panza: cuánto engorda a la mitad; chato: (dirección, factor) para aplanarla."""
    a, b = np.asarray(a, float), np.asarray(b, float); e = b - a; Q = P - a
    h = np.clip(Q @ e / e.dot(e), 0, 1); D = Q - h[..., None] * e
    if chato is not None: u = uno(chato[0]); D = D + ((D @ u) * (chato[1] - 1))[..., None] * u
    return np.linalg.norm(D, axis=-1) - (r1 + (r2 - r1) * h + panza * 4 * h * (1 - h))


def juntar(k, *ds):
    d = ds[0]
    for o in ds[1:]: d = union_suave(d, o, k)
    return d


quitar = lambda a, b, k: -union_suave(-a, b, k)
cortar = lambda a, b, k: -union_suave(-a, -b, k)


def solido(f, caja, paso, B=10):
    """Malla de un volumen. Solo mide cerca de la superficie y luego lleva cada punto a su lugar exacto: el brillo no enseña la cuadrícula."""
    import openvdb
    a = np.asarray(caja[0], float); k = np.ceil((np.asarray(caja[1], float) - a) / paso / B).astype(int) + 1; h = paso * .35
    centro = junto(*np.meshgrid(*[(np.arange(n) * B + (B - 1) / 2) * paso + o for n, o in zip(k, a)], indexing='ij')); lejos = f(centro)
    d = (np.sign(lejos) * 4 * paso).astype(np.float32).repeat(B, 0).repeat(B, 1).repeat(B, 2); celda = junto(*np.meshgrid(*[np.arange(B)] * 3, indexing='ij'))
    for cual in np.array_split(np.argwhere(np.abs(lejos) < 2.4 * B * paso), max(1, len(lejos.ravel()) // 400)):
        if not len(cual): continue
        i = cual[:, None, None, None] * B + celda; d[i[..., 0], i[..., 1], i[..., 2]] = np.clip(f(i * paso + a), -4 * paso, 4 * paso)
    g = openvdb.FloatGrid(4 * paso); g.copyFromArray(d); v, c = g.convertToQuads(0.); v, c = v * paso + a, c.astype(np.int64)
    for _ in range(3):
        G = np.stack([f(v + h * i) - f(v - h * i) for i in np.eye(3)], -1) / (2 * h)
        v = v - np.clip(f(v) / ((G**2).sum(-1) + 1e-9), -paso, paso)[:, None] * G
    x, y, z = v[c[:, 0]], v[c[:, 1]], v[c[:, 2]]
    return v, c[:, ::-1] if (np.cross(x, y) * z).sum() < 0 else c


def marcar(o, valor):
    """Guarda un número por vértice en 'marca' (Cycles se queda con el nombre 'color' para los volúmenes y en una malla lo lee en cero)."""
    o.data.attributes.new('marca', 'FLOAT', 'POINT').data.foreach_set('value', np.asarray(valor, np.float32).ravel()); return o


def orilla(B, fuera, normal, radio, meter, bajar, n=7, m=6):
    """Canto redondo de una placa: dobla en B hacia abajo y sigue por dentro, donde ya no se ve."""
    f = np.linspace(0, np.pi * .95, n)[None, :, None]
    P = B[:, None] + radio * (np.sin(f) * fuera[:, None] + (np.cos(f) - 1) * normal[:, None])
    t = np.linspace(0, 1, m + 1)[None, 1:, None]
    P = np.concatenate([P, P[:, -1:] - fuera[:, None] * meter * t - normal[:, None] * bajar * t**1.5], 1)
    k = P.shape[1]; i = np.arange((len(B) - 1) * k).reshape(-1, k)[:, :-1].ravel()
    return P.reshape(-1, 3), np.stack([i, i + k, i + k + 1, i + 1], 1), k


def cuadros(nu, nv):
    i = np.arange((nu - 1) * nv).reshape(nu - 1, nv)[:, :-1].ravel()
    return np.stack([i, i + nv, i + nv + 1, i + 1], 1)


def borde_irregular(P, tam, cuanto, semilla):
    return cuanto * ruido(*(P[..., i] / tam for i in range(3)), octavas=3, semilla=semilla)


# ---------- alas (élitros) ----------
COLA, HOMBRO = -.655, .448
_dx = lambda x, x0, atras, frente: np.abs(np.where(x < x0, (x0 - x) / atras, (x - x0) / frente))


def ancho(x):
    d = _dx(x, -.05, -.05 - COLA, .74); return .487 * np.clip(1 - d**2.2, 0, 1)**np.where(x < -.05, .56, .5)


def alto(x):
    d = _dx(x, -.045, -.045 - COLA, .635); return .610 * np.clip(1 - d**2.06, 0, 1)**np.where(x < -.045, .57, .5)


def frente(v):
    """Dónde empieza el ala según qué tan de lado (v: 0 la junta, 1 la orilla): el hombro redondo que abraza al escudo y se tiende hacia atrás."""
    alza = np.clip(.42 * np.cos(np.minimum(v / .925, 1) * np.pi / 2) / .27, 0, 1)
    return HOMBRO - .028 * np.exp(-(v / .20)**2) + .026 * suave(.22, .52, v) - .35 * (1 - alza)**3.2


def ala(nu=360, nv=300, semilla=5):
    """Un ala, del frente a la cola (u) y de la junta a la orilla (v). Devuelve P[nu, nv, 3] y sus normales."""
    CORTE = .925
    def cruda(U, V):
        x = COLA + (frente(V) - COLA) * (1 - U)**2; t = np.minimum(V / CORTE, 1) * np.pi / 2 * .985; w, h = ancho(x), alto(x)
        y, z = w * np.sin(t), h * np.cos(t); e = 1e-4
        nx, ny = -(ancho(x + e) - ancho(x - e)) / (2 * e), 1.; l = np.hypot(nx, ny)
        s = np.clip((V - CORTE) / (1 - CORTE), 0, 1)
        f = curva([(COLA, .005), (-.45, .007), (-.1, .010), (.10, .014), (.30, .014), (.45, .010)], x) * s * suave(-.01, .20, frente(np.float64(1.)) - x)
        return junto(x + f * nx / l, y + f / l, z + .20 * f)
    u, v = np.linspace(0, 1, nu), np.linspace(0, 1, nv); m = 26; dv = v[1]
    U, V = np.meshgrid(u, v, indexing='ij'); P = cruda(U, V)
    # la unión del domo con el filo se suaviza a lo largo de v
    k = np.exp(-.5 * (np.arange(-m, m + 1) * dv / .0145)**2); k /= k.sum()
    cola = 2 * P[:, -1:] - P[:, -2:-2 - m:-1]; Q = np.concatenate([P[:, :1].repeat(m, 1), P, cola], 1)
    S = sum(w * Q[:, i:i + nv] for i, w in enumerate(k)); f = suave(.74, .82, V)[..., None]; P = P * (1 - f) + S * f
    N = uno(np.cross(np.gradient(P, axis=1), -np.gradient(P, axis=0))); N[-1] = N[-2]
    N *= np.sign(N[nu // 3, nv // 3, 2])
    x, y, z = np.moveaxis(P, -1, 0)
    # hombro apenas marcado, ondas muy leves, y un cordoncito en la mera orilla
    d = .009 * np.exp(-((x - .315)**2 + (y - .325)**2 + (z - .24)**2) / .055**2)
    d = d + .0035 * ruido(x * 3.1, y * 3.1, z * 3.1, octavas=2, semilla=semilla) * suave(0, .06, V)
    d = d + .0015 * np.exp(-((1 - V) / .009)**2)
    d = d + .0013 * np.exp(-((y - .012) / .007)**2) * suave(.42, .30, x) - .0045 * np.exp(-(y / .0030)**2)      # la junta: una línea fina
    l = np.clip(frente(V) - x, 0, 1); h = suave(.42, .70, V) * (1 - suave(.88, .96, V))                                  # el filo ancho del hombro
    d = d + h * (.0060 * np.exp(-(l / .012)**2) - .0045 * np.exp(-((l - .032) / .018)**2))
    P = P + d[..., None] * N; P[..., 1] += .0006
    return P, N


def malla_ala(lado, material, semilla=5, nu=360, nv=300):
    P, N = ala(nu, nv, semilla); s = np.array([1, lado, 1.]); uv = junto(*np.meshgrid(np.linspace(0, 1, nu), np.linspace(0, 1, nv), indexing='ij')).reshape(-1, 2)
    c = cuadros(nu, nv); c = c[:, ::-1] if lado > 0 else c
    piezas = [malla("ala", P.reshape(-1, 3) * s, c, uv, material)]
    i, k0 = np.arange(nu), int(.922 * nv)                                              # el filo de abajo nace donde termina el hombro
    for a, b, meter in ((np.r_[np.zeros(k0, int), i[2:]], np.r_[np.arange(k0), np.full(nu - 2, nv - 1)], .07), (i[::-1], np.zeros(nu, int), .010)):
        B, n = P[a, b], N[a, b]; T = uno(np.gradient(B, axis=0)); o = np.cross(T, n)
        centro = P[nu // 3, nv // 2]; o *= np.sign(((B - centro) * o).sum(-1).mean())
        q, c, k = orilla(B, o, n, .0030 if meter > .05 else .0012, meter, .02); g = uv.reshape(nu, nv, 2)[a, b]
        piezas.append(malla("ala-canto", q * s, c if lado > 0 else c[:, ::-1], np.repeat(g[:, None], k, 1).reshape(-1, 2), material))
    return piezas


# lugar de cada punto: (x, v, largo, ancho, giro). El de la junta se reparte entre las dos alas.
PUNTOS = ((.310, .080, .075, .067, 22), (.075, .70, .070, .054, 12), (-.165, .295, .092, .074, -14), (-.435, .60, .078, .058, -28))


def puntos_del_ala(P, U, V, semilla):
    """Qué tan negro (0 a 1) y qué tan crema es cada lugar del ala."""
    r = np.random.default_rng(semilla); negro = np.zeros(U.shape); x, y, z = np.moveaxis(P, -1, 0)
    for i, (px, pv, a, b, g) in enumerate(PUNTOS):
        j = (r.normal(0, 1, 5) * [.008, .010, .003, .003, 6]) if i else r.normal(0, 1, 5) * [.004, 0, .002, .002, 2]
        t = pv / .925 * np.pi / 2; c = np.array([px + j[0], ancho(px) * np.sin(t), alto(px) * np.cos(t)])
        e = 1e-3; t1 = uno([e, (ancho(px + e) - ancho(px)) * np.sin(t), (alto(px + e) - alto(px)) * np.cos(t)])
        t2 = np.array([0, ancho(px) * np.cos(t), -alto(px) * np.sin(t)]); t2 = uno(t2 - t1 * t2.dot(t1)); g = math.radians(g + j[4])
        k = ((P - c)**2).sum(-1) < .16**2; S = P[k]
        p, q = (S - c) @ t1, (S - c) @ t2; p, q = p * math.cos(g) - q * math.sin(g), p * math.sin(g) + q * math.cos(g)
        a, b = a + j[2], b + j[3]; d = ((np.abs(p / a)**2.3 + np.abs(q / b)**2.3)**(1 / 2.3) - 1) * min(a, b)
        d = d + borde_irregular(S, .030, .0050, semilla + i) + borde_irregular(S, .008, .0020, semilla + 9 + i)
        negro[k] = np.maximum(negro[k], 1 - suave(-.0022, .0030, d))
    k = x > .27; S = P[k]; X, Y = x[k], y[k]; cuello = np.maximum(Y - .032 - .50 * (.42 - X), .325 - X) + borde_irregular(S, .03, .003, semilla + 31)      # lo une con el triangulito
    negro[k] = np.maximum(negro[k], 1 - suave(-.002, .003, cuello)); crema = np.zeros(U.shape)
    n = borde_irregular(S, .04, .007, semilla + 40) + borde_irregular(S, .008, .0018, semilla + 41); fondo = (frente(V[k]) - X) * (1 + 7 * np.clip(Y - .09, 0, 1))
    crema[k] = suave(.040, .046, Y + n) * (1 - suave(.052, .060, fondo + n)) * (1 - suave(.145, .160, Y + n))
    return negro, crema * (1 - negro)


# ---------- escudo (pronoto) ----------
_media = [(.423, 0), (.427, .095), (.436, .185), (.450, .248), (.473, .2855), (.528, .3015), (.598, .295), (.645, .271), (.676, .237), (.6900, .206), (.6905, .179), (.6850, .146), (.6780, .095), (.674, 0)]
_c = np.array(_media + [(x, -y) for x, y in _media[-2:0:-1]])


def contorno(n=720):
    """Curva cerrada y suave que pasa por los puntos (Catmull-Rom repartida por distancia)."""
    p = np.concatenate([_c[-3:], _c, _c[:4]]); s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1)**.5)]
    a, b = s[3], s[3 + len(_c)]; t = np.linspace(a, b, 4000); d = np.zeros_like(p)
    d[1:-1] = ((p[1:-1] - p[:-2]) / np.diff(s)[:-1, None] * np.diff(s)[1:, None] + (p[2:] - p[1:-1]) / np.diff(s)[1:, None] * np.diff(s)[:-1, None]) / (s[2:] - s[:-2])[:, None]
    i = np.clip(np.searchsorted(s, t, 'right') - 1, 1, len(s) - 3); h = (s[i + 1] - s[i])[:, None]; q = ((t - s[i])[:, None]) / h
    Q = p[i] * (1 + 2 * q) * (1 - q)**2 + d[i] * h * q * (1 - q)**2 + p[i + 1] * q * q * (3 - 2 * q) + d[i + 1] * h * q * q * (q - 1)
    l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(Q, axis=0), axis=1))]; g = np.linspace(0, l[-1], n)
    return np.stack([np.interp(g, l, Q[:, 0]), np.interp(g, l, Q[:, 1])], -1)


def lomo_escudo(x, y):
    """Altura del escudo: sigue la curva del ala y cae hacia la cabeza y hacia los lados."""
    zt = curva([(.40, .412), (.44, .398), (.50, .372), (.57, .328), (.64, .268), (.70, .206), (.74, .160)], x)
    w = curva([(.40, .392), (.46, .384), (.55, .358), (.64, .320), (.70, .252), (.74, .225)], x)
    n = 2.15 + .40 * suave(.50, .69, x)                                                                                    # adelante es más plano arriba y cae de golpe junto a los ojos
    return -.03 + (zt + .03) * np.clip(1 - np.abs(y / w)**n, .02, 1)**(1.05 / n)


CENTRO_ESCUDO = np.array([.552, 0.])


def escudo(na=1000, nr=210):
    B = contorno(na); r = np.linspace(0, 1, nr)**.8; Q = CENTRO_ESCUDO + r[:, None, None] * (B - CENTRO_ESCUDO)
    x, y = Q[..., 0], Q[..., 1]; P = junto(x, y, lomo_escudo(x, y)); e = 1e-4
    N = uno(junto(-(lomo_escudo(x + e, y) - lomo_escudo(x - e, y)) / (2 * e), -(lomo_escudo(x, y + e) - lomo_escudo(x, y - e)) / (2 * e), 1.))
    l = (1 - r)[:, None] * np.linalg.norm(B - CENTRO_ESCUDO, axis=1)
    cordon = .35 + .65 * suave(.445, .52, B[:, 0])
    d = cordon * (.0022 * np.exp(-(l / .0045)**2) - .0010 * np.exp(-((l - .011) / .007)**2))
    d = d + .0030 * ruido(x * 7, y * 7, octavas=2, semilla=12) * suave(0, .05, l)
    for s in (1, -1): d = d - .0050 * np.exp(-(((x - .505) / .030)**2 + ((y - s * .205) / .040)**2))                  # hoyuelo a cada lado
    return P + d[..., None] * N, N, B


def malla_escudo(material):
    P, N, B = escudo(); nr, na = P.shape[:2]; c = cuadros(nr, na)
    a = marcar(malla("escudo", P.reshape(-1, 3), c, None, material), crema_escudo(P))
    b, n = P[-1], N[-1]; T = uno(np.gradient(b, axis=0)); T[0] = T[-1] = uno(b[1] - b[-2]); o = np.cross(T, n); o *= np.sign(((b - P[0, 0]) * o).sum())
    q, c, k = orilla(b, o, n, .0028, .085, .055); return [a, marcar(malla("escudo-canto", q, c[:, ::-1], None, material), crema_escudo(q))]


def crema_escudo(P):
    """Las dos manchas de las esquinas de adelante: casi cuadradas, con un mordisco, y se doblan con la orilla."""
    x, y = P[..., 0], np.abs(P[..., 1]); n = borde_irregular(P, .060, .0125, 61) + borde_irregular(P, .010, .0011, 62)
    c, s = math.cos(math.radians(-24)), math.sin(math.radians(-24)); a, b = x - .664, y - .232
    a, b = a * c - b * s, a * s + b * c
    return 1 - suave(-.0025, .0030, (np.abs(a / .070)**4.4 + np.abs(b / .070)**4.4)**(1 / 4.4) * .070 - .070 + n)


# ---------- cabeza ----------
# marco propio: X hacia la boca, Y a su izquierda, Z hacia afuera de la frente
def giro_cabeza(clava=44, ladea=-7, vira=5):
    g = lambda eje, a: np.array(Matrix.Rotation(math.radians(a), 3, eje))
    return g('Z', vira) @ g('Y', clava) @ g('X', ladea)


H, NUCA = giro_cabeza(), np.array([.646, 0, .142])
de_cabeza = lambda Q: 1.04 * np.asarray(Q, float) @ H.T + NUCA
OJO = dict(c=(.032, .1040, -.008), r=(.0470, .0620, .0620))


def giro_ojo(s): return np.array(Matrix.Rotation(math.radians(24 * s), 3, 'X')) @ np.array(Matrix.Rotation(math.radians(9 * s), 3, 'Z'))


def d_ojo(P, s, mas=0.):
    return bulto((P - np.array(OJO['c']) * [1, s, 1]) @ giro_ojo(s), (0, 0, 0), np.array(OJO['r']) + mas, 2.1)


def craneo(P):
    d = bulto(P, (-.026, 0, -.014), (.104, .1500, .086), 2.35)
    d = juntar(.045, d, bulto(P, (.040, 0, -.018), (.056, .092, .058), 2.6))
    for s in (1, -1): d = juntar(.028, d, bulto(P, (.030, s * .100, -.034), (.046, .044, .042)))                         # mejillas
    for s in (1, -1): d = juntar(.03, d, bulto(P, (-.030, s * .112, -.020), (.055, .046, .055)))                        # sienes: rellenan detrás del ojo
    d = d + .0022 * np.exp(-((P[..., 0] - .060)**2 + (np.abs(P[..., 1]) - .034)**2) / .018**2) * (P[..., 2] > 0)            # dos hundidos muy leves en la frente
    d = cortar(d, P[..., 0] - .0905, .010)
    for s in (1, -1):
        d = quitar(d, d_ojo(P, s, .0006), .0035)
        d = quitar(d, bulto(P, (.0720, s * .0840, .010), (.013, .0140, .022)), .010)                                      # de aquí sale la antena
        d = juntar(.006, d, hueso(P, (.072, s * .104, .000), (.056, s * .130, .018), .0075, .0032))                         # piquito que se mete al ojo
    return d


def crema_cabeza(Q):
    """Manchas junto a cada ojo, piquito y franja del frente. Q en el marco de la cabeza."""
    X, Y, Z = Q[..., 0], np.abs(Q[..., 1]), Q[..., 2]; n = borde_irregular(Q, .024, .0062, 71) + borde_irregular(Q, .008, .0008, 72)
    c, s = math.cos(.45), math.sin(.45); a, b = X - .032, Y - .0605; a, b = a * c - b * s, a * s + b * c
    m = 1 - suave(-.0014, .0018, ((np.abs(a / .0230)**2.6 + np.abs(b / .0200)**2.6)**(1 / 2.6) - 1) * .020 + n)
    p = 1 - suave(-.0014, .0014, np.linalg.norm(junto((X - .067), (Y - .114) * .8, (Z - .008) * .6), axis=-1) - .0125 + n * .5)
    f = suave(.0785, .0805, X + n * .30) * (1 - suave(.066, .069, Y + n * .5)) * (Z > -.045)
    return np.maximum(np.maximum(m * (Z > 0), p), f)


def labio(P):
    d = bulto(P, (.106, 0, -.024), (.033, .0580, .0240), 3.1)
    d = quitar(d, bulto(P, (.152, 0, -.012), (.014, .030, .04)), .014)
    return juntar(.010, d, bulto(P, (.108, .030, -.046), (.026, .024, .014)), bulto(P, (.108, -.030, -.046), (.026, .024, .014)))    # y las mandíbulas detrás


def palpo(s, abre=0.):
    """Cuelga de debajo del labio: tres artejos y una hachita ancha cortada en sesgo."""
    q = np.array([(.070, .050, -.050), (.100, .080, -.066), (.124, .0905, -.078), (.140, .0935, -.090), (.186, .098 + abre, -.122)]) * [1, s, 1]
    e = uno(q[4] - q[3]); lado = uno(np.cross(e, [0, 0, 1])); plano = np.cross(lado, e)
    def f(P):
        d = juntar(.003, hueso(P, q[0], q[1], .0085, .0110, .001), hueso(P, q[1], q[2], .0080, .0105), hueso(P, q[2], q[3], .0075, .0095))
        a, b, c = (P - q[3]) @ e, (P - q[3]) @ lado * s, (P - q[3]) @ plano                                                 # la hachita: panzona, chata y cortada en sesgo
        g = juntar(.012, bulto(junto(a, b, c), (.040, .0035, 0), (.029, .0215, .0125), 2.3), hueso(junto(a, b, c), (0, 0, 0), (.026, 0, 0), .0070, .0120))
        g = cortar(g, .90 * a + .43 * b - .050, .006)
        return juntar(.003, d, g)
    return f, (np.minimum(q.min(0), q.max(0)) - .032, q.max(0) + .032)


def palpito(s): return lambda P: hueso(P, (.100, s * .020, -.056), (.132, s * .028, -.082), .0062, .0040)


ANTENAS = {1: [(.066, .084, .010), (.092, .108, .028), (.130, .148, .040), (.156, .196, .028), (.160, .236, .002)],                # cada una con su postura
           -1: [(.066, -.084, .010), (.082, -.118, .032), (.092, -.170, .052), (.108, -.222, .056), (.130, -.268, .046)]}
# largo y grueso de sus once artejos
ARTEJOS = np.array([(.028, .0100), (.015, .0078), (.021, .0058), (.016, .0056), (.015, .0057), (.014, .0059), (.014, .0064), (.015, .0074), (.017, .0106), (.018, .0132), (.022, .0122)])


def antena(s, lados=20, por=16, delgada=.78):
    """Once artejos ensartados en una curva; cada uno se ensancha hacia la punta. Devuelve vértices, caras y a qué altura va cada uno."""
    guia = np.array(ANTENAS[s]); L = curva(np.column_stack([np.linspace(0, 1, len(guia)), guia]), np.linspace(0, 1, 400)); l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(L, axis=0), axis=1))]
    corte = np.r_[0, np.cumsum(ARTEJOS[:, 0])]; corte = corte / corte[-1] * l[-1]; sitio, radio = [], []
    for i, (_, g) in enumerate(ARTEJOS):
        q = (np.arange(por) + .5) / por; sitio.append(corte[i] + q * (corte[i + 1] - corte[i]))
        cuerpo = (.74 + .30 * q) * (1 - .62 * np.clip((q - .86) / .14, 0, 1)**2.2) * (1 - .45 * np.clip((.10 - q) / .10, 0, 1)**2)
        if i == 10: cuerpo = 1.02 * np.sqrt(np.clip(1 - np.clip((q - .55) / .46, 0, 1)**2.4, 0, 1)) * (.86 + .14 * np.clip(q / .4, 0, 1))
        radio.append(g * cuerpo * delgada)
    sitio, radio = np.concatenate(sitio), np.concatenate(radio); C = np.stack([np.interp(sitio, l, L[:, i]) for i in range(3)], -1); radio[-1] *= .5
    _, N, B = marcos(C); a = np.linspace(0, 2 * np.pi, lados + 1); D = np.cos(a)[None, :, None] * N[:, None] + np.sin(a)[None, :, None] * B[:, None]
    return (C[:, None] + radio[:, None, None] * D), D, np.repeat((sitio / l[-1])[:, None], lados + 1, 1)


# ---------- patas ----------
def pata(cadera, rodilla, tobillo, pie, punta, grueso=1., panza=.010, giro=(0, 0, 1)):
    """Muslo ancho, rodilla marcada, canilla casi recta que engorda hacia abajo con sus dos espolones, pie de tres artejos y dos uñas."""
    c, k, t, p, u = (np.asarray(q, float) for q in (cadera, rodilla, tobillo, pie, punta)); g = grueso
    e = uno(t - k); lado = uno(np.cross(e, uno(k - c))) if np.linalg.norm(np.cross(e, uno(k - c))) > .1 else uno(np.cross(e, giro))
    codo = uno(uno(k - c) - e); medio = (k + t) / 2 + codo * .010; m1 = t + (p - t) * .52; plano = uno(np.cross(np.cross(p - t, giro), p - t))
    f1, f2 = uno(u - p), uno(np.cross(uno(u - p), giro))
    def f(P):
        muslo = hueso(P, c, k - uno(k - c) * .010, .026 * g, .0205 * g, panza * g, chato=(lado, 1.25))
        can = juntar(.012, hueso(P, k + e * .012, medio, .0135 * g, .0190 * g, chato=(lado, 1.12)), hueso(P, medio, t, .0190 * g, .0195 * g, .0022, chato=(lado, 1.12)))
        can = juntar(.006, can, hueso(P, k - uno(k - c) * .004, k + e * .016, .0165 * g, .0120 * g))
        for s in (1, -1): can = juntar(.003, can, hueso(P, t - e * .004 + lado * s * .011, t + e * .024 + lado * s * .014, .0046, .0014))
        d = juntar(.0045, muslo, can)
        uno_ = hueso(P, t + (m1 - t) * .12, m1, .0098 * g, .0148 * g, chato=(plano, 1.2)); dos = 9.
        for s in (1, -1): dos = np.minimum(dos, hueso(P, m1, p + f2 * s * .0095 - f1 * .004, .0090 * g, .0112 * g, chato=(plano, 1.25)))   # el segundo, en dos lóbulos
        largo = hueso(P, p - f1 * .018 + plano * .006, u + plano * .010, .0060 * g, .0088 * g)
        d = juntar(.0025, d, uno_, dos, largo)
        for s in (1, -1):
            a = u + plano * .010 + f2 * s * .004; b = a + f1 * .014 + f2 * s * .011 + plano * .002; z = b + f1 * .009 + f2 * s * .001 - plano * .013
            d = juntar(.002, d, hueso(P, a, b, .0050, .0036), hueso(P, b, z, .0036, .0010))
        return d
    J = np.array([c, k, t, p, u, u + f1 * .03]); return f, (J.min(0) - .05, J.max(0) + .05), dict(k=k, medio=medio, t=t, m1=m1, p=p, u=u, lado=lado, plano=plano)


def poner_patas(suelo):
    """Seis patas a medio paso. suelo(x, y) -> altura de la hoja; cada pie termina donde la toca."""
    toca = lambda x, y, z=0.: np.array([x, y, suelo(x, y) + z])
    #          cadera              rodilla             tobillo (x, y, sobre la hoja)  pie               punta
    lista = [((.560, .120, .010), (.652, .286, .040), (.712, .362, .040), (.760, .404, .012), (.790, .420, .006)),
             ((.560, -.120, .010), (.672, -.282, .042), (.744, -.346, .040), (.792, -.384, .012), (.822, -.398, .006)),
             ((.230, .200, -.055), (.222, .500, -.030), (.172, .600, .036), (.138, .660, .012), (.124, .694, .006)),
             ((.230, -.200, -.055), (.290, -.498, -.030), (.292, -.606, .036), (.286, -.670, .012), (.292, -.704, .006)),
             ((-.080, .220, -.060), (-.150, .488, -.032), (-.236, .586, .036), (-.288, .642, .012), (-.316, .662, .006)),
             ((-.080, -.220, -.060), (-.190, -.492, -.032), (-.290, -.590, .036), (-.342, -.646, .012), (-.370, -.664, .006))]
    return [pata(c, k, toca(*t), toca(*p), toca(*u), 1.10 if i > 1 else 1.04) for i, (c, k, t, p, u) in enumerate(lista)]


# ---------- vientre ----------
def vientre(P):
    d = bulto(P, (-.13, 0, -.030), (.47, .425, .108), 2.3)
    d = juntar(.05, d, bulto(P, (.30, 0, .005), (.24, .33, .135), 2.3), bulto(P, (.565, 0, .080), (.115, .185, .145), 2.2))
    a = np.abs(((P[..., 0] + .62) / .115) % 1 - .5)                                                                         # anillos apenas marcados
    return d + .004 * np.exp(-(a / .10)**2) * (P[..., 0] < .1) * (P[..., 2] < 0)


def triangulito(P):
    """El escudete: tres lados entre el escudo y la junta, apenas levantado."""
    x, y, z = P[..., 0], np.abs(P[..., 1]), P[..., 2]; q = np.clip(x, .30, .44); d = np.maximum(x - .450, (y * .9 - (x - .386) * .58) / 1.07)
    return cortar(d, np.abs(z - alto(q) * np.sqrt(1 - (y / .36)**2) + (x - q)) * .72 - .0036, .004)


# ---------- la hoja donde camina ----------
RUMBO = math.radians(-13)            # hacia dónde apunta la hoja, visto desde el cuerpo
_filo = [(-3.4, .50), (-2.2, .70), (-1.2, .80), (-.3, .82), (.4, .70), (.85, .43), (1.12, .20), (1.28, .07), (1.36, .003)]


def lomo_hoja(s, t):
    """Altura de la hoja a lo largo (s, hacia la punta) y a lo ancho (t): acostada bajo ella, cae en la punta y atrás."""
    z = -.150 - .42 * np.clip(s - .55, 0, None)**2 - .13 * np.clip(-s - .75, 0, None)**1.8
    z = z + .125 * np.abs(t)**1.55 - .020 * np.exp(-(t / .030)**2) + .012 * np.sin(s * 5.1 + t * 2.2) * suave(.25, .8, np.abs(t))
    return z


def en_hoja(x, y): c, s = math.cos(RUMBO), math.sin(RUMBO); return x * c + y * s, -x * s + y * c


def suelo(x, y): return float(lomo_hoja(*en_hoja(np.float64(x), np.float64(y))))


def punto_hoja(u, v):
    """u: 0 a 1 de lado a lado; v: 0 a 1 de la base a la punta."""
    s = -3.4 + 4.76 * v; t = (u - .5) * 2 * curva(_filo, s); c, k = math.cos(RUMBO), math.sin(RUMBO)
    return junto(s * c - t * k, s * k + t * c, lomo_hoja(s, t))


# ---------- todo junto ----------
def armar(m, fino=True):
    """Pone la mariquita en su propio marco. m: materiales por nombre (alas: uno por lado). Devuelve los objetos por parte."""
    paso = 1. if fino else 1.8; sale = {}
    def pon(nombre, f, caja, p, mat, color=None, lleva=np.asarray):
        v, c = solido(f, caja, p * paso); o = malla(nombre, lleva(v), c, None, m.get(mat))
        if color is not None: marcar(o, color(v))
        sale.setdefault(nombre, []).append(o); return o
    for lado, mat in zip((1, -1), m.get('alas', (None, None))): sale.setdefault('ala', []).extend(malla_ala(lado, mat, 5 if lado > 0 else 21))
    sale['escudo'] = malla_escudo(m.get('escudo'))
    pon('triangulito', triangulito, ((.36, -.06, .34), (.47, .06, .46)), .0016, 'negro')
    pon('vientre', vientre, ((-.66, -.48, -.17), (.72, .48, .26)), .009, 'negro')
    pon('cabeza', craneo, ((-.15, -.17, -.13), (.14, .17, .10)), .0019, 'cabeza', crema_cabeza, de_cabeza)
    pon('labio', labio, ((.06, -.08, -.08), (.157, .08, .015)), .0016, 'labio', None, de_cabeza)
    for s in (1, -1):
        f = lambda u, v: junto(np.sin(v) * np.cos(u), np.sin(v) * np.sin(u), np.cos(v)); p, c, _ = rejilla(f, 121, 61, (0, 2 * np.pi), (0, np.pi))
        p = (np.sign(p) * np.abs(p)**(2 / 2.1) * OJO['r']) @ giro_ojo(s).T + np.array(OJO['c']) * [1, s, 1]; sale.setdefault('ojo', []).append(malla('ojo', de_cabeza(p), c[:, ::-1], None, m.get('ojo')))
        f, caja = palpo(s, .010 if s > 0 else -.004); pon('palpo', f, caja, .0014, 'palpo', None, de_cabeza)
        pon('palpito', palpito(s), ((.08, min(s * .010, s * .038), -.092), (.142, max(s * .010, s * .038), -.045)), .0011, 'palpo', None, de_cabeza)
        V, D, h = antena(s); n, k = V.shape[:2]
        sale.setdefault('antena', []).append(marcar(malla('antena', de_cabeza(V.reshape(-1, 3)), cuadros(n, k)[:, ::-1], None, m.get('antena')), h)); sale.setdefault('antena-pelo', []).append((de_cabeza(V.reshape(-1, 3)), D.reshape(-1, 3) @ H.T))
    sale['pata-guia'] = []
    for f, caja, guia in poner_patas(suelo): pon('pata', f, caja, .0024, 'pata'); sale['pata-guia'].append(guia)
    return sale
