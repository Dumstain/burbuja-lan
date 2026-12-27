"""El jardín de pilares: columnas cuadradas de granito y arenisca que salen de un mar claro, cada una a su altura, cubiertas de musgo; un ginkgo
dorado doblado por el viento y un arroyo que baja en escalones. Amanecer. Diseño propio: materia de jardín de verdad con el corte a escuadra.

    python cielos_nuestros.py jardin --salida CARPETA          primero el cielo
    blender -b --factory-startup -P jardin.py -- --salida CARPETA [--gris] [--ancho 1200 --muestras 200] [--recorte x0 x1 y0 y1]
Un pilar mide 1 de lado. El jardín está girado para que se vea una esquina: el lado derecho al sol, el izquierdo en sombra fresca."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from foto import *
from estudio import Matrix, imagen, petalo

LEJOS = 26.
f = Foto('jardin', lente=53., alto=4.05, aire=Aire("#e6e2c6", 2600.), fuerza=.95, exposicion=1.05)
AZAR = np.random.default_rng(8)
GIRO = math.radians(38); I = np.array([math.cos(GIRO), math.sin(GIRO), 0]); J = np.array([-math.sin(GIRO), math.cos(GIRO), 0])

# altura de cada pilar; el renglón de arriba es el de adelante. 0 = agua. La columna 2 es el arroyo
ALTO = np.array([[0, 1, 1, 1, 0, 0, 0, 0],
                 [1, 1, 2, 2, 2, 1, 1, 0],
                 [1, 2, 2, 3, 1, 2, 1, 1],
                 [1, 3, 4, 4, 3, 2, 1, 0],
                 [2, 3, 4, 5, 4, 3, 2, 1],
                 [4, 4, 5, 5, 6, 4, 2, 1],
                 [3, 5, 5, 6, 6, 4, 3, 0],
                 [0, 3, 4, 5, 5, 3, 0, 0]])
ARROYO, ARBOL = 2, (4, 5)
CORRE = np.where(ALTO > 0, np.random.default_rng(3).uniform(-.42, .30, ALTO.shape), 0.); CORRE[:, ARROYO] = 0      # ninguno acaba a la misma altura que otro


def pintada(nombre, puntos, caras, material, en_, tinte):
    """Malla con un color por punto."""
    o = malla(nombre, puntos, caras, None, material, en_); c = np.ones((len(puntos), 4), np.float32); c[:, :3] = tinte
    o.data.attributes.new('tinte', 'FLOAT_COLOR', 'POINT').data.foreach_set('color', c.ravel()); return o


def en(i, j, z): return I * (i - 3.5) + J * (j - 3.5) + [0, LEJOS, z]
def dentro(i, j): return 0 <= i < 8 and 0 <= j < 8
def alto(i, j): return ALTO[j, i] if dentro(i, j) else 0
def corre(i, j): return CORRE[j, i] if dentro(i, j) else 0.


# ---------- el cubo ----------
def caja(n=26):
    """Rejilla en las seis caras de un cubo de lado 1, con las orillas soldadas."""
    P, C = [], []
    for k in range(3):
        for s in (-1, 1):
            p, c, _ = rejilla(lambda u, v: np.stack([u, v, 0 * u + s], -1), n, n, (-1, 1), (-1, 1)); p = np.roll(p, k + 1, axis=1); C.append((c if s > 0 else c[:, ::-1]) + n * n * len(P)); P.append(p)
    P = np.concatenate(P); C = np.concatenate(C); _, uno, a = np.unique(np.round(P * 4096).astype(int), axis=0, return_index=True, return_inverse=True)
    return P[uno] / 2, a.ravel()[C]


def cubo(nombre, k, material):
    """Un bloque labrado hace siglos: orillas gastadas, grietas y caras que ya no son planas."""
    P, C = caja(); s = 7.3 * k + 50; r = .07
    q = np.clip(P, -.5 + r, .5 - r); N = P - q; N = N / (np.linalg.norm(N, axis=1, keepdims=True) + 1e-9); x, y, z = P.T
    f = lambda a, o, t: ruido(x * a + s, y * a + t, z * a, octavas=o, semilla=k + t)
    g = celdas(x * 2.1 + s + .3 * z, z * 2.6 + y * 2.1, semilla=k + 3); h = .03 * f(2., 3, 1) + .022 * f(9., 4, 2) - .055 * np.exp(-((g[1] - g[0]) / .07)**2) + .05 * (g[2] - .5)
    arista = np.sort(np.abs(P), axis=1)[:, 1]; h = h - (.05 + .05 * f(4., 2, 9)) * suave(.36, .5, arista)
    return malla(nombre, (q + N * r + N * h[:, None]) * .985, C, None, material, 'modelos')


def suelo(clase):
    """Arenisca en capas o granito con liquen. Musgo donde mira arriba, donde escurre y en manchas; oscura y mojada junto al agua."""
    m = M(clase); o = m('TexCoord').outputs['Object']; az = m('ObjectInfo').outputs['Random']; G = m('NewGeometry').outputs; W = G['Position']; z = m('SeparateXYZ', {0: W}).outputs[2]
    n = lambda a, d=3., v=W: m('TexNoise', {'Vector': v, 'Scale': a, 'Detail': d}).outputs[0]
    mp = lambda v, a, b, c=0., d=1.: m('MapRange', {0: v, 1: a, 2: b, 3: c, 4: d}, interpolation_type='SMOOTHSTEP').outputs[0]
    if clase == 'arenisca':
        veta = m('TexNoise', {'Vector': m('Mapping', {'Vector': W, 'Scale': (.5, .5, 5.)}), 'Scale': 1.5, 'Detail': 4.}).outputs[0]
        c = m.rampa(veta, [(.30, "#957850"), (.45, "#bd9f70"), (.56, "#d6bd8f"), (.70, "#ead9b4")]); c = m.color(mp(n(16., 5.), .35, .65), m.color(1., c, (.55, .52, .5), 'MULTIPLY'), c)
        v = m('TexVoronoi', {'Vector': W, 'Scale': 13.}); k = m('SeparateColor', {0: v.outputs['Color']}).outputs[0]; china = m.op('MULTIPLY', mp(k, .93, .95), mp(v.outputs['Distance'], .42, .34)); c = m.color(china, c, "#8b7350")
        h = m.op('ADD', n(24., 6.), m.op('MULTIPLY', china, .8)); hondo, aspero = .022, .9
    else:
        c = m.rampa(m.op('MULTIPLY_ADD', n(2.2, 5.), .8, m.op('MULTIPLY', az, .25)), [(.35, "#5a5d5c"), (.5, "#858680"), (.65, "#a9a497"), (.8, "#c0b9a8")]); g = m('TexVoronoi', {'Vector': W, 'Scale': 60.}).outputs['Color']
        c = m.color(.35, c, m.color(1., c, m.color(.7, (1., 1., 1.), g), 'MULTIPLY')); c = m.color(m.op('MULTIPLY', mp(n(5., 6.), .60, .66), .8), c, "#c7b45a"); h = n(18., 7.); hondo, aspero = .03, .85
    arriba = m('SeparateXYZ', {0: G['Normal']}).outputs[2]; oz = m('SeparateXYZ', {0: o}).outputs[2]
    # el musgo se junta arriba y cuelga por unas partes sí y otras no; en algunos cubos cubre casi todo
    q = m.op('ADD', m.op('MULTIPLY', arriba, .55), m.op('MULTIPLY_ADD', m.op('SUBTRACT', n(1.3, 4.), .5), 3.0, m.op('MULTIPLY', oz, .75))); q = m.op('ADD', q, m.op('MULTIPLY', m.op('SUBTRACT', n(9., 4.), .5), .7)); musgo = mp(q, .10, .32)
    verde = m.rampa(n(6., 5.), [(.30, "#2f4a14"), (.48, "#56781f"), (.60, "#7f9c2c"), (.75, "#a9b84a")]); c = m.color(musgo, c, m.color(mp(n(60., 3.), .35, .65), m.color(1., verde, (.5, .55, .45), 'MULTIPLY'), verde))
    moja = mp(m.op('MULTIPLY_ADD', n(3.), -.35, z), .10, -.06); c = m.color(moja, c, m.color(1., c, (.45, .47, .42), 'MULTIPLY')); hundido = mp(z, -.05, -.5)
    c = m.color(m.op('MULTIPLY', hundido, .6), c, "#7f8f5a"); c = m.color(hundido, c, m.color(1., c, causticas_(m, W), 'MULTIPLY'))
    b = m.relieve(m.op('ADD', h, m.op('MULTIPLY', m.op('MULTIPLY', n(70., 3.), musgo), 1.4)), hondo)
    return m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': m.op('SUBTRACT', aspero, m.op('MULTIPLY', moja, .6)), 'Normal': b, 'Sheen Weight': m.op('MULTIPLY', musgo, .35), 'Sheen Tint': "#c8d870"}))


def causticas_(m, W):
    """La red de luz que hace el agua sobre el fondo."""
    u = m('VectorMath', {0: W, 1: m('VectorMath', {0: m('TexNoise', {'Vector': W, 'Scale': 1.1, 'Detail': 2.}).outputs['Color'], 1: (.7, .7, .7)}, operation='MULTIPLY')}, operation='ADD')
    d = m('TexVoronoi', {'Vector': u, 'Scale': 1.5}, feature='SMOOTH_F1').outputs[0]; k = m.op('POWER', m.op('MULTIPLY', d, 1.35), 3.2); return m.color(k, (.85, .9, .9), (3.4, 3.2, 2.5))


def pilares():
    t, p = suelo('arenisca'), suelo('piedra'); B = {'arenisca': [cubo(f'arenisca{k}', k + 9, t) for k in range(6)], 'piedra': [cubo(f'piedra{k}', k, p) for k in range(6)]}; R = [raices(k) for k in range(5)]
    def uno(i, j, z, clase, tuerce=1.):
        return poner(B[clase][AZAR.integers(6)], en(i, j, z + .5) + AZAR.normal(0, .012, 3) * tuerce, (*(AZAR.normal(0, .012, 2) * tuerce), GIRO + AZAR.integers(4) * math.pi / 2 + AZAR.normal(0, .02) * tuerce))
    for j in range(8):
        for i in range(8):
            a, c = alto(i, j), corre(i, j)
            for z in range(-3, a):
                if z < a - 1 and all(alto(i + p, j + q) + corre(i + p, j + q) >= z + 1.5 + c for p, q in ((-1, 0), (0, -1), (1, 0), (0, 1))): continue
                clase = 'piedra' if z < 0 or i == ARROYO or ruido(i * .55 + 3, j * .55, z * .8, octavas=2, semilla=21) > -.02 + .05 * z else 'arenisca'; uno(i, j, z + c, clase)
                if clase == 'arenisca' and z >= 0:
                    for lado, (p, q) in enumerate(((-1, 0), (0, -1))):       # raíces en las caras que se ven
                        if alto(i + p, j + q) <= z and AZAR.uniform() < .75: poner(R[AZAR.integers(5)], en(i, j, z + 1. + c), (0, 0, GIRO - (math.pi / 2 if lado == 0 else 0)))
    for i, j, z in ((-1.9, 1.2, -1.35), (5.4, -1.7, -1.55), (8.6, 1.3, -.62), (-1, 5, -2), (0, -2, -2.3), (3, -1, -2), (4, -1, -2), (1, -1, -2), (6, -1, -2), (-1, 2, -2), (7, 0, -2), (8, 2, -2)):
        for z in (z, z - 1): uno(i, j, z, 'piedra', 5.)                        # pilares hundidos y bloques sueltos en lo bajo


def raices(k):
    """Raíces que asoman en la cara y cuelgan: nacen arriba, se bifurcan y se adelgazan. La cara está en y = -.5."""
    r = np.random.default_rng(60 + k); V, C, n = [], [], 0
    def una(p, d, largo, g, nivel):
        nonlocal n; Q = [p]; m = 7
        for _ in range(m - 1): d = d + r.normal(0, .42, 2) + [0, -.16]; d /= np.linalg.norm(d); p = p + np.array([d[0], 0, d[1]]) * largo / m; p[1] = -.5 - r.uniform(-.015, .035); Q.append(p.copy())
        v, c, _ = tubo(Q, g * np.linspace(1, .12, m), 7, 26); V.append(v); C.append(c + n); n += len(v)
        if nivel < 2:
            for _ in range(2 if nivel == 0 else 1): una(Q[r.integers(2, m - 1)].copy(), d + r.normal(0, .8, 2), largo * .55, g * .5, nivel + 1)
    for _ in range(r.integers(3, 6)): una(np.array([r.uniform(-.42, .42), -.5, r.uniform(-.12, .0)]), np.array([r.normal(0, .5), -1.]), r.uniform(.5, 1.15), r.uniform(.012, .026), 0)
    m = M('raiz'); g = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 30., 'Detail': 4.}).outputs[0]
    m.salir(m('BsdfPrincipled', {'Base Color': m.rampa(g, [(.3, "#6b4a30"), (.6, "#b08f68")]), 'Roughness': .8, 'Normal': m.relieve(g, .01)})); return malla(f'raiz{k}', np.concatenate(V), np.concatenate(C), None, m, 'modelos')


# ---------- lo que crece ----------
def verde_vivo(nombre, paso=.45, brillo_=.25):
    m = M(nombre); a = m('Attribute', attribute_name='tinte').outputs['Color']; az = m('ObjectInfo').outputs['Random']
    c = m.color(1., a, m.rampa(az, [(0, (.80, .92, .8)), (.5, (1., 1., 1.)), (1, (1.2, 1.08, .8))]), 'MULTIPLY'); return petalo(nombre, c, paso, luz=m.color(1., c, (1.15, 1.25, .75), 'MULTIPLY'), aspero=.42, brillo=brillo_, m=m)


def hojas_de(puntos, direcciones, largo, ancho, cae, colores, r, segmentos=5):
    """Muchas hojas de pasto de una vez: cada una nace en su punto y se dobla por su peso."""
    n = len(puntos); v = np.linspace(0, 1, segmentos)[None, :, None]; D = direcciones / np.linalg.norm(direcciones, axis=1, keepdims=True); L = largo[:, None, None]
    a = r.uniform(0, 2 * np.pi, n); lado = np.stack([np.cos(a), np.sin(a), 0 * a], -1); lado -= D * (lado * D).sum(1, keepdims=True); lado /= np.linalg.norm(lado, axis=1, keepdims=True); f = np.cross(lado, D)
    c = cae[:, None, None]; centro = puntos[:, None] + L * (D[:, None] * v + f[:, None] * c * v**2 * .75 + np.array([0, 0, -1.]) * c * v**2.4 * .55); w = ancho[:, None, None] * np.clip(1 - v, .02, 1)**.6 * (.7 + .3 * np.clip(v * 4, 0, 1))
    V = np.stack([centro - lado[:, None] * w, centro + lado[:, None] * w], 2).reshape(-1, 3); K = colores[:, None, None] * (.45 + .65 * v[..., None]); K = np.broadcast_to(K, (n, segmentos, 2, 3)).reshape(-1, 3)
    b = (np.arange(n)[:, None] * segmentos * 2 + np.arange(segmentos - 1)[None] * 2).ravel(); return V, np.stack([b, b + 1, b + 3, b + 2], 1), K


def alfombra(k, n=5200):
    """Musgo de un cubo: hilos cortos y parados que en las orillas se voltean y cuelgan, por unas partes más que por otras."""
    r = np.random.default_rng(90 + k); p = r.uniform(-.52, .52, (n, 2)); borde = np.abs(p).max(1); bulto = .035 + .045 * ruido(p[:, 0] * 4 + k * 9, p[:, 1] * 4, octavas=3, semilla=4); fuera = suave(.44, .52, borde)
    P = np.column_stack([p, bulto - .03 - fuera * .03]); D = np.column_stack([p * (fuera * 2.6)[:, None], 1 - 1.1 * fuera]) + r.normal(0, .35, (n, 3)); L = r.uniform(.03, .085, n) * (1 + 1.3 * fuera * (1 + ruido(p[:, 0] * 5 + 3 * k, p[:, 1] * 5, octavas=2, semilla=8)))
    t = .5 + .5 * ruido(p[:, 0] * 3 + 5 * k, p[:, 1] * 3, octavas=3, semilla=6) + r.normal(0, .16, n); K = rampa(t, [(.1, "#33501a"), (.45, "#5f8522"), (.75, "#93ad35"), (1, "#c3c65c")]); V, C, K = hojas_de(P, D, L, r.uniform(.0035, .007, n), r.uniform(.1, .6, n) + fuera, K, r, 3)
    return pintada(f'musgo{k}', V, C, VERDE, 'modelos', K)


def mechon(k, n=46):
    r = np.random.default_rng(130 + k); a, q = r.uniform(0, 6.28, n), .13 * np.sqrt(r.uniform(size=n)); P = np.column_stack([q * np.cos(a), q * np.sin(a), 0 * q]); D = np.column_stack([P[:, :2] * 3.2, 1 + 0 * q]) + r.normal(0, .16, (n, 3))
    K = np.array([col(c) for c in ("#5c8f2c", "#86b440", "#4a7a30", "#a8c050", "#c9b765")])[r.choice(5, n, p=[.28, .28, .2, .16, .08])]; V, C, K = hojas_de(P, D, r.uniform(.18, .62, n), r.uniform(.006, .013, n), r.uniform(.2, 1.1, n), K, r, 7); return pintada(f'mechon{k}', V, C, VERDE, 'modelos', K)


def helecho(k):
    """Frondas que salen en corona; cada una con sus pinnas."""
    r = np.random.default_rng(170 + k); B, D, L, W, F, K = [], [], [], [], [], []
    for i in range(9):
        g = i * 2.4 + r.normal(0, .2); d = np.array([math.cos(g), math.sin(g), 0]); lado = np.array([-d[1], d[0], 0]); l = r.uniform(.45, .75)
        for t in np.linspace(.12, 1, 20):
            p = d * l * t * .85 + np.array([0, 0, l * (1.15 * t - .95 * t * t)])
            for s in (-1, 1): B.append(p); D.append(lado * s + d * .45 + r.normal(0, .06, 3)); L.append(.20 * math.sin(math.pi * min(1, t * .9 + .12))**.8 * l * 1.6 + .01); W.append(.016); F.append(.25); K.append(col("#5f9430") * r.uniform(.8, 1.2))
    V, C, K = hojas_de(*[np.array(q) for q in (B, D, L, W, F, K)], r, 4); return pintada(f'helecho{k}', V, C, VERDE, 'modelos', K)


def flor():
    """Florecita blanca de cinco pétalos en su tallo."""
    p, c, uv = rejilla(lambda u, v: np.stack([(.012 + .038 * v) * np.cos(u) * (.78 + .22 * np.abs(np.cos(2.5 * u))), (.012 + .038 * v) * np.sin(u) * (.78 + .22 * np.abs(np.cos(2.5 * u))), .30 + .012 * v], -1), 41, 4, (0, 2 * np.pi), (0, 1))
    t, q, _ = tubo([(0, 0, 0), (.02, 0, .15), (0, 0, .30)], [.005, .004, .004], 6, 8); K = np.concatenate([np.tile(col("#f6f3ea"), (len(p), 1)), np.tile(col("#7fa03a"), (len(t), 1))]); K[:len(p)][uv[:, 1] < .2] = col("#e8b830")
    return pintada('flor', np.concatenate([p, t]), np.concatenate([c, q + len(p)]), VERDE, 'modelos', K)


def jardin():
    A, M, H, F = [alfombra(k) for k in range(4)], [mechon(k) for k in range(7)], [helecho(k) for k in range(3)], flor()
    for j in range(8):
        for i in range(8):
            a = alto(i, j) + corre(i, j)
            if alto(i, j) < 1 or i == ARROYO: continue
            poner(A[AZAR.integers(4)], en(i, j, a - .02), (0, 0, GIRO + AZAR.integers(4) * math.pi / 2)); tronco_ = (i, j) == ARBOL
            for _ in range(AZAR.integers(4, 11)): poner(M[AZAR.integers(7)], en(i + AZAR.uniform(-.44, .44), j + AZAR.uniform(-.44, .44), a - .01), (0, 0, AZAR.uniform(0, 6.3)), AZAR.uniform(.45, 1.05))
            if AZAR.uniform() < .30 and not tronco_: poner(H[AZAR.integers(3)], en(i + AZAR.uniform(-.3, .3), j + AZAR.uniform(-.3, .3), a), (0, 0, AZAR.uniform(0, 6.3)), AZAR.uniform(.7, 1.15))
            if AZAR.uniform() < .45:
                for _ in range(AZAR.integers(3, 8)): poner(F, en(i + AZAR.normal(0, .2), j + AZAR.normal(0, .2), a), (AZAR.normal(0, .25), AZAR.normal(0, .25), AZAR.uniform(0, 6.3)), AZAR.uniform(.8, 1.3))


# ---------- el ginkgo ----------
COJINES = [tuple(tuple(1.22 * k for k in q) for q in c) for c in [((-1.0, .2, 3.5), (1.25, .95, .55)), ((.5, -.1, 4.3), (1.35, 1.05, .62)), ((1.9, -.5, 3.4), (1.15, .85, .48)), ((-2.35, .6, 2.6), (.95, .75, .40)), ((-.2, .6, 5.15), (.95, .8, .48)), ((3.0, -.2, 2.5), (.75, .6, .34)), ((.6, -1.2, 2.9), (.85, .65, .36)), ((1.5, .9, 4.6), (.8, .7, .4))]]      # centro y radios desde el pie del árbol, en la pantalla: x a la derecha, y al fondo


def ramito(k, n=70):
    """Un puñado de hojas de abanico, cada una con su doblez y su tono: casi todas doradas, algunas todavía verdes."""
    r = np.random.default_rng(210 + k); p = r.normal(0, .15, (n, 3)); d = p * 2.2 + r.normal(0, .5, (n, 3)) + [0, 0, .25]; d /= np.linalg.norm(d, axis=1, keepdims=True); a = r.normal(size=(n, 3)); a -= d * (a * d).sum(1, keepdims=True); a /= np.linalg.norm(a, axis=1, keepdims=True); f_ = np.cross(d, a)
    g = np.linspace(-1.05, 1.05, 11); L = r.uniform(.085, .14, n)[:, None, None]; radio = (.90 + .10 * np.cos(9 * g) - .22 * np.exp(-(g / .13)**2))[None, :, None]
    orilla = p[:, None] + L * radio * (d[:, None] * np.cos(g)[None, :, None] + a[:, None] * np.sin(g)[None, :, None] + f_[:, None] * (.22 * np.cos(3 * g) - .15)[None, :, None]); V = np.concatenate([p[:, None], orilla], 1).reshape(-1, 3)
    t = np.array([col(q) for q in ("#f3d640", "#fbe968", "#e8bd32", "#dcdc5c", "#a9c052")])[r.choice(5, n, p=[.34, .32, .18, .10, .06])] * r.uniform(.8, 1.15, (n, 1)); b = np.arange(n)[:, None] * 12 + np.arange(10)[None]; b = b.ravel(); z = np.repeat(np.arange(n) * 12, 10)
    return pintada(f'ramito{k}', V, np.stack([z, b + 1, b + 2], 1), HOJA, 'modelos', np.repeat(t, 12, 0))


def arbol():
    m = M('corteza'); o = m('TexCoord').outputs['Object']; g = m('TexNoise', {'Vector': m('Mapping', {'Vector': o, 'Scale': (6., 6., 1.1)}), 'Scale': 2.2, 'Detail': 6.}).outputs[0]; c = m.rampa(g, [(.32, "#2e2119"), (.5, "#6b523c"), (.68, "#a48b6d")]); mus = m('MapRange', {0: m('TexNoise', {'Vector': o, 'Scale': 2.4, 'Detail': 5.}).outputs[0], 1: .52, 2: .62}).outputs[0]
    m.salir(m('BsdfPrincipled', {'Base Color': m.color(mus, c, "#5f7d28"), 'Roughness': .9, 'Normal': m.relieve(g, .09)})); b = en(*ARBOL, alto(*ARBOL) + corre(*ARBOL)); T = []
    def rama(P, R, lados=18, k=46):
        v, q, uv = tubo(b + np.asarray(P, float), R, lados, k); a = 2 * np.pi * uv[:, 1]; ej = np.repeat(v.reshape(k, -1, 3).mean(1), lados + 1, 0)
        T.append((ej + (v - ej) * (1 + .16 * np.sin(4 * a + 5 * uv[:, 0]) * (1 - .5 * uv[:, 0]) + .10 * ruido(v[:, 0] * 5, v[:, 1] * 5, v[:, 2] * 2, octavas=3, semilla=2))[:, None], q))
    rama([(0, 0, -.25), (-.05, 0, .2), (-.42, .05, 1.), (-.25, .1, 1.9), (.30, .05, 2.8), (.42, 0, 3.7), (.0, .5, 5.0)], [.52, .36, .27, .23, .19, .13, .04])
    for (x, y, z), (rx, _, rz) in COJINES:
        h = np.clip(z - 1.9, .75, 2.7); s = np.interp(h, [.2, 1., 1.9, 2.8, 3.7], [-.05, -.42, -.25, .30, .42]); rama([(s, .05, h), (s + (x - s) * .35, y * .3, h + (z - h) * .25), (s + (x - s) * .75, y * .8, h + (z - h) * .78 - rz * .3), (x + .2 * rx * np.sign(x), y, z - .05)], [.13, .10, .065, .02], 11, 26)
    for k in np.linspace(0, 6.28, 8)[:-1]: d = np.array([math.cos(k), math.sin(k), 0]); rama([d * .1 + [0, 0, .34], d * .36 + [0, 0, .08], d * .75 + [0, 0, -.05]], [.14, .09, .02], 9, 14)
    malla('tronco', *juntar(T), None, m); S = [ramito(k) for k in range(6)]; r = np.random.default_rng(5)
    for c_, e in COJINES:                                       # nubes de hoja: tupidas arriba, planas abajo
        n = int(230 * e[0] * e[1]); d = r.normal(size=(n, 3)); d /= np.linalg.norm(d, axis=1, keepdims=True); d[:, 2] = np.where(d[:, 2] < 0, d[:, 2] * .35, d[:, 2]); d = d * r.uniform(.55, 1.05, (n, 1)) * (1 + .22 * ruido(d[:, 0] * 2.4 + c_[0], d[:, 1] * 2.4, d[:, 2] * 2.4, octavas=2, semilla=6))[:, None]
        for q in b + np.array(c_) + d * np.array(e): poner(S[r.integers(6)], q, r.uniform(0, 6.3, 3), r.uniform(.75, 1.25))
    # hojas que ya se soltaron: sobre el musgo y flotando
    H = [ramito(20 + k, 1) for k in range(4)]
    for _ in range(420):
        i, j = r.normal(ARBOL[0] - .4, 2.2), r.normal(ARBOL[1] - 1.2, 2.4); a, c = int(round(i)), int(round(j))
        z = alto(a, c) + corre(a, c) + .07 if alto(a, c) > 0 else .012
        if a != ARROYO: poner(H[r.integers(4)], en(i, j, z), (r.normal(0, .35) + math.pi / 2, r.normal(0, .3), r.uniform(0, 6.3)), 1.05)


# ---------- el agua ----------
def perfil():
    """Por dónde va el arroyo, visto de lado: corre por cada cubo y en la orilla se avienta. [(j, z, cuánta espuma)]"""
    P = []; H = [alto(ARROYO, j) for j in range(8)]
    for j in range(6, -1, -1):
        P += [(j + .5, H[j] + .05, .35), (j, H[j] + .045, .10), (j - .36, H[j] + .04, .18)]; baja = H[j - 1] if j else -.06
        if baja < H[j]: d = H[j] - baja; P += [(j - .54, H[j] - .02, .35)] + [(j - .58 - .16 * t**.5 * min(1, d / 2 + .4), H[j] - .02 - (d - .06) * t, .5 + .4 * t) for t in np.linspace(.18, 1, 4 + 2 * int(d))]
    return np.array(P)


def cascada():
    P = perfil(); s = np.append(0, np.cumsum(np.hypot(*np.diff(P[:, :2], axis=0).T))); n = 460; t = np.linspace(0, s[-1], n); Q = np.stack([np.interp(t, s, P[:, k]) for k in range(3)], 1); k = np.exp(-.5 * (np.arange(-6, 7) / 2.4)**2); k /= k.sum()
    Q[6:-6] = np.stack([np.convolve(Q[:, i], k, 'valid') for i in range(3)], 1); T = np.gradient(Q[:, :2], axis=0); T /= np.linalg.norm(T, axis=1, keepdims=True); N = np.stack([T[:, 1], -T[:, 0]], 1); N *= np.sign(N[:, 1:2] - N[:, 0:1] + 1e-6)
    u = np.linspace(-1, 1, 90); ancho = .40 + .05 * ruido(t * 1.3, octavas=2, semilla=3); X = ancho[:, None] * u[None]; hilo = ruido(X * 19, t[:, None] * .9, octavas=4, semilla=5); h = .045 * hilo - .10 * np.abs(u[None])**4; cae = np.clip(-T[:, 1], 0, 1)[:, None]
    V = I * (ARROYO - 3.5 + X)[..., None] + J * (Q[:, None, :1] + h[..., None] * N[:, None, :1] * (.4 + cae[..., None]) - 3.5) + np.array([0, LEJOS, 0.]) + np.array([0, 0, 1.]) * (Q[:, None, 1:2] + h[..., None] * N[:, None, 1:2]); blanca = np.clip(Q[:, 2:3] + .75 * hilo * (.3 + .7 * cae) + .10 * cae, 0, 1)
    i = np.arange((n - 1) * 90).reshape(n - 1, 90)[:, :-1].ravel(); K = np.repeat(blanca.reshape(-1, 1), 3, 1); m = M('arroyo'); a = m('SeparateColor', {0: m('Attribute', attribute_name='tinte').outputs['Color']}).outputs[0]
    g = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 14., 'Detail': 4.}).outputs[0]; b = m.relieve(g, .02); claro = m.mezcla(m.op('MULTIPLY_ADD', m('Fresnel', {'IOR': 1.33, 'Normal': b}), .9, .08), m('BsdfTransparent', {'Color': "#d8ece4"}), m('BsdfGlossy', {'Roughness': .06, 'Normal': b}))
    espuma = m('AddShader'); m.poner(espuma.inputs[0], m.mezcla(.45, m('BsdfDiffuse', {'Color': "#f4f9f8"}), m('BsdfTranslucent', {'Color': "#f4f9f8"}))); m.poner(espuma.inputs[1], m('Emission', {'Color': "#dfeef2", 'Strength': .10}))
    m.salir(m.mezcla(m('MapRange', {0: m.op('ADD', a, m.op('MULTIPLY', m.op('SUBTRACT', g, .5), .5)), 1: .30, 2: 1.0}, interpolation_type='SMOOTHSTEP').outputs[0], claro, espuma)); pintada('arroyo', V.reshape(-1, 3), np.stack([i, i + 1, i + 91, i + 90], 1), m, 'agua', K)
    # espuma y gotas donde pega cada caída
    f = M('gota'); f.salir(f.mezcla(.5, f('BsdfDiffuse', {'Color': "#f7fbfa"}), f('BsdfTranslucent', {'Color': "#f7fbfa"}))); L = []; r = np.random.default_rng(12)
    for j in range(6, -1, -1):
        d = alto(ARROYO, j) - (alto(ARROYO, j - 1) if j else 0)
        if d <= 0: continue
        z = alto(ARROYO, j) - d; c = int(2600 * (1 + .6 * d)); x = r.normal(0, .24, c); y = r.normal(0, .13, c); v = r.exponential(.09 * (1 + .4 * d), c) * np.exp(-(x / .35)**2)
        for a, b, g in zip(x, y, v): L.append((en(ARROYO + a, j - .74 - abs(b) * 1.3, z + .05 + g), r.uniform(.003, .010) * (1 if g < .12 else .7)))
    e_, c_, _ = rejilla(lambda u, v: np.stack([np.sin(v) * np.cos(u), np.sin(v) * np.sin(u), np.cos(v)], -1), 9, 6, (0, 2 * np.pi), (0, np.pi)); malla('gotas', np.concatenate([p + e_ * g for p, g in L]), np.concatenate([c_[:, ::-1] + len(e_) * i for i in range(len(L))]), None, f, 'agua')


def mar():
    q = en(ARROYO, -1.25, 0); f = lambda s: np.sign(s) * (np.abs(s) * 11 + 3200 * np.abs(s)**9); n = 900
    def forma(u, v):
        x, y = f(u), f(v) + LEJOS - 1; d = np.hypot(x - q[0], y - q[1]); cerca = np.exp(-(np.hypot(x, y - LEJOS) / 16)**2)
        return np.stack([x, y, cerca * (.030 * ruido(x * .8, y * 1.6, octavas=3, semilla=5) + .035 * np.exp(-d / 1.3) * np.sin(d * 9 - 1.2 * ruido(x, y, octavas=2, semilla=4)))], -1)
    m = M('mar'); W = m('NewGeometry').outputs['Position']; r = m('LightPath').outputs; o = lambda a, d: m('TexNoise', {'Vector': m('Mapping', {'Vector': W, 'Scale': (.7, 1.5, 1.)}), 'Scale': a, 'Detail': d}).outputs[0]; b = m.relieve(m.op('ADD', o(1.1, 5.), m.op('MULTIPLY', o(5., 3.), .22)), .13)
    v = m('BsdfPrincipled', {'Base Color': (1, 1, 1), 'Transmission Weight': 1., 'Roughness': .015, 'IOR': 1.333, 'Normal': b})
    m.salir(m.mezcla(m.op('MULTIPLY', r['Is Shadow Ray'], .85), v, m('BsdfTransparent')), m('VolumeAbsorption', {'Color': "#3fcfc6", 'Density': .13})); malla('mar', *rejilla(forma, n, n, (-1, 1), (-1, 1)), m, 'agua')
    a = M('arena'); W = a('NewGeometry').outputs['Position']; k = a('TexNoise', {'Vector': W, 'Scale': 1.2, 'Detail': 6.}).outputs[0]; c = a.rampa(k, [(.3, "#d3c49c"), (.7, "#fbf3da")]); lejos_ = a('MapRange', {0: a('VectorMath', {0: W, 1: (0., LEJOS, 0.)}, operation='DISTANCE').outputs['Value'], 1: 7., 2: 19.}).outputs[0]; c = a.color(lejos_, c, "#2fa7a6"); a.salir(a('BsdfPrincipled', {'Base Color': a.color(1., c, causticas_(a, W), 'MULTIPLY'), 'Roughness': 1.}))
    g = lambda u, v: np.stack([f(u), f(v) + LEJOS, -2.2 - .035 * np.clip(np.hypot(f(u), f(v)) - 7, 0, 90) + .25 * ruido(f(u) * .4, f(v) * .4, octavas=3, semilla=9)], -1); malla('arena', *rejilla(g, 220, 220, (-1, 1), (-1, 1)), a, 'agua')


# ---------- la foto ----------
f.sol((80, 19), 8.5, "#ffd9a8", 1.2)
VERDE = verde_vivo('verde'); HOJA = verde_vivo('hoja', .55, .3)
for hacer in (pilares, arbol, cascada, jardin): t = time.time(); hacer(); print(f"  {hacer.__name__}: {time.time() - t:.0f} s", flush=True)
if f.op.gris: malla('mar', *rejilla(lambda u, v: np.stack([u, v, 0 * u], -1), 2, 2, (-900, 900), (-300, 3000)), en='agua')
else: mar()
coleccion('modelos').hide_render = True
f.terminar()
