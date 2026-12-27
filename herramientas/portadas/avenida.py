"""Una avenida mojada de noche en exposición larga: queda la luz de los coches, no los coches.

    blender -b --factory-startup -P avenida.py -- --ancho 200 --muestras 48 --salida carpeta [--gris]
Cada raya es una lámpara que pasó: faros a la altura de la rodilla, luces de camión más arriba y una direccional que parpadea.
"""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from foto import *

OJO = .85; r = np.random.default_rng(11)
f = Foto('avenida', lente=27, alto=OJO, aire=Aire("#3a2a66", 520., bruma=(170., 5.), tinte="#6a3a80"), fuerza=.55, foco=14., diafragma=1.1, exposicion=1.)
MAGENTA, CIAN, NARANJA = "#ff1f9c", "#12c8ff", "#ff7a14"

EJE = [(-6, -.3), (0, 0), (18, .9), (42, 2.6), (78, -3.), (122, -20.), (170, -24.), (230, 2.), (310, 46.), (420, 80.)]
def eje(y): return curva(EJE, y)
def cuesta(y): return 62 * suave(28, 340, y)
def lado(y): d = (eje(np.asarray(y) + .5) - eje(np.asarray(y) - .5)); q = np.hypot(1, d); return 1 / q, -d / q
def en(l, y, h=0.):
    """El punto a l metros del eje de la avenida (a la derecha, positivo) y h sobre el piso."""
    a, b = lado(y); return np.stack(np.broadcast_arrays(eje(y) + l * a, y + l * b, cuesta(y) + h), -1)
def lejos(n, a=-5., b=400.): return (np.linspace(0, 1, n)**2.1) * (b - a) + a


def piso():
    Y = lejos(260); m = M('asfalto'); p = m('NewGeometry').outputs['Position']; fino = m('TexNoise', {'Vector': p, 'Scale': 90., 'Detail': 3.}).outputs[0]
    charco = m('TexNoise', {'Vector': m('Mapping', {'Vector': p, 'Scale': (1., .45, 1.)}), 'Scale': .55, 'Detail': 4., 'Distortion': .5}).outputs[0]; seco = m('MapRange', {0: charco, 1: .44, 2: .60}).outputs[0]
    onda = m('TexNoise', {'Vector': p, 'Scale': 7., 'Detail': 2.}).outputs[0]; q = m.relieve(fino, .006, m.op('MULTIPLY', seco, .55)); q = m.relieve(onda, .006, .35, q)
    u, v, _ = [m('SeparateXYZ', {0: m('TexCoord').outputs['UV']}).outputs[i] for i in range(3)]                       # raya de carril, gastada
    raya = m.op('MULTIPLY', m.op('LESS_THAN', m.op('ABSOLUTE', m.op('SUBTRACT', m.op('ABSOLUTE', u), 1.75)), .06), m.op('LESS_THAN', m.op('FRACT', m.op('DIVIDE', v, 7.)), .45)); raya = m.op('MULTIPLY', raya, m('MapRange', {0: fino, 1: .35, 2: .6}).outputs[0])
    m.salir(m('BsdfPrincipled', {'Base Color': m.color(raya, m.color(seco, "#07080b", "#1b1c22"), "#a8a8a4"), 'Roughness': m('MapRange', {0: charco, 1: .42, 2: .64, 3: .035, 4: .26}).outputs[0], 'IOR': 1.5, 'Coat Weight': .5, 'Coat Roughness': .06, 'Normal': q}))
    P, C, uv = rejilla(lambda u, v: en(u, np.interp(v, np.linspace(0, 1, 260), Y)), 15, 260, (-6.4, 6.4), (0, 1)); uv[:, 1] = np.interp(uv[:, 1], np.linspace(0, 1, 260), Y); malla('piso', P, C, uv, m)
    b = M('banqueta'); n = b('TexNoise', {'Vector': b('NewGeometry').outputs['Position'], 'Scale': 6., 'Detail': 6.}).outputs[0]; b.salir(b('BsdfPrincipled', {'Base Color': b.color(n, "#22232a", "#43444c"), 'Roughness': b('MapRange', {0: n, 1: .4, 2: .65, 3: .08, 4: .4}).outputs[0], 'Normal': b.relieve(n, .01)}))
    for s in (-1, 1):
        L, H = np.array([6.4, 6.4, 6.55, 14., 60.]), np.array([0, .16, .17, .2, .2]); k = np.arange(5)
        P, C, uv = rejilla(lambda u, v: en(s * np.interp(u, k, L), np.interp(v, np.linspace(0, 1, 260), Y), np.interp(u, k, H)), 5, 260, (0, 4), (0, 1)); malla('banqueta', P, C, uv, b).data.shade_flat()


def luz(nombre, color, fuerza):
    """Lámpara movida: el centro casi blanco y la orilla de su color."""
    m = Mat(nombre); g = m('LayerWeight', {'Blend': .5}).outputs['Facing']; n = m.color(m('MapRange', {0: g, 1: .0, 2: .55, 3: .42, 4: 0.}).outputs[0], color, "#ffffff")
    m.salir(m('Emission', {'Color': n, 'Strength': fuerza})); return m


def raya(l, h, radio, mat, a=-5., b=400., cambia=None, semilla=0, parpadea=0):
    """Lo que dejó una lámpara a l metros del eje y h del piso. cambia: [(y, l), ...] si cambió de carril."""
    n = 420; Y = lejos(n, a, b); L = l + (curva(cambia, Y) if cambia else 0) + .10 * ruido(Y / 23., octavas=2, semilla=semilla); H = h + .022 * ruido(Y / 3.1, octavas=3, semilla=semilla + 50) * np.minimum(1, np.abs(Y) / 5 + .2)
    P = en(L, Y, H); R = radio * (1 + .25 * ruido(Y / 6., semilla=semilla + 9)); k = 8; _, N, B = estudio.marcos(P); t = np.linspace(0, 2 * np.pi, k + 1)
    V = P[:, None] + R[:, None, None] * (np.cos(t)[None, :, None] * N[:, None] + np.sin(t)[None, :, None] * B[:, None]); i = np.arange((n - 1) * (k + 1)).reshape(n - 1, k + 1)[:, :-1]
    if parpadea: i = i[(Y[:-1] / parpadea) % 1 < .5]
    i = i.ravel(); return malla('raya', V.reshape(-1, 3), np.stack([i, i + 1, i + k + 2, i + k + 1], 1), material=mat)


def coche(l, mat, alto_=.68, ancho=1.45, radio=.020, **k):
    s = int(r.integers(1000))
    for q in (-1, 1): raya(l + q * ancho / 2, alto_, radio, mat, semilla=s, **k); raya(l + q * (ancho / 2 - .17), alto_ - .03, radio * .55, mat, semilla=s, **k)


def rayas():
    M1, M2, C1, C2, N1, N2 = [luz(f'luz{i}', c, q) for i, (c, q) in enumerate(((MAGENTA, 9.), (MAGENTA, 4.), (CIAN, 8.), (CIAN, 3.5), (NARANJA, 9.), (NARANJA, 4.5)))]
    coche(-3.7, M1, .72); coche(-3.3, M2, .58, 1.3, .013); coche(-4.4, M2, .86, 1.5, .012, a=3.); coche(-2.2, M1, .62, 1.35, .016, cambia=[(-5, 0), (22, 0), (60, -1.6), (400, -1.6)])
    coche(2.7, C1, .66); coche(3.2, C2, .80, 1.5, .013); coche(2.3, C2, .55, 1.3, .011, a=2.); coche(4.4, N1, .74, 1.45, .018); coche(4.9, N2, .62, 1.3, .012, cambia=[(-5, 0), (15, 0), (50, -2.), (400, -2.)])
    for l, h, m, q in ((-4.9, 3.05, M1, .021), (-2.75, 3.05, M1, .021), (-4.5, 2.86, M2, .012), (-3.1, 2.86, M2, .012), (-4.95, 1.75, M2, .011), (2.2, 2.55, C1, .019), (4.2, 2.55, C1, .019), (2.5, 2.38, C2, .011), (3.9, 2.38, C2, .011), (4.3, 1.55, N2, .012), (5.3, 1.95, N1, .017), (3.6, 1.32, N1, .012)): raya(l, h, q, m, semilla=int(abs(l * 100)))      # camión y autobús
    raya(5.5, .92, .017, N1, semilla=5, parpadea=2.6); raya(-5.35, .95, .015, N1, a=8., semilla=6, parpadea=3.1)


# ---------- lo que hay alrededor: árboles mojados y edificios de vidrio ----------
def arbol(nombre, semilla, H=8.5):
    q = np.random.default_rng(semilla); partes = [tubo([(0, 0, -.1), (.05, .03, 1.6), (.02, .1, 3.3)], [.20, .15, .13], 9, 14)]; B = []; N = []
    for i in range(6):
        a = i * 1.05 + q.uniform(-.3, .3); l = q.uniform(1.9, 2.8); fin = np.array([math.cos(a) * l, math.sin(a) * l, q.uniform(5.2, 7.2)]); med = np.array([math.cos(a) * l * .35, math.sin(a) * l * .35, 4.4]); partes.append(tubo([(.02, .1, 3.1), med, fin], [.10, .065, .015], 7, 16))
        for j in range(9):
            c = med + (fin - med) * q.uniform(.25, 1.15) + q.normal(0, .55, 3) * (1, 1, .7); k = 330; d = q.normal(size=(k, 3)); d /= np.linalg.norm(d, axis=1, keepdims=True); B.append(c + d * q.uniform(.3, .95, k)[:, None] * (1, 1, .75)); N.append(d)
    B, N = np.concatenate(B), np.concatenate(N); va = N * .7 + q.normal(0, .5, B.shape) - (0, 0, .35); va /= np.linalg.norm(va, axis=1, keepdims=True); m = M('hojas'); g = m('NewGeometry').outputs['Random Per Island']
    m.salir(m.mezcla(.35, m('BsdfPrincipled', {'Base Color': m.color(g, "#23401f", "#4d6a2c"), 'Roughness': .22, 'Coat Weight': .6}), m('BsdfTranslucent', {'Color': "#7fa03c"}))); h = guardado(malla(nombre, *navajas(B, va, q.uniform(.15, .27, len(B)), .15, (0, 0, -.25)), material=m))
    t = M('corteza'); n = t('TexNoise', {'Vector': t('TexCoord').outputs['Object'], 'Scale': 7., 'Detail': 6.}).outputs[0]; t.salir(t('BsdfPrincipled', {'Base Color': t.color(n, "#1f1a17", "#5a5046"), 'Roughness': .35, 'Normal': t.relieve(n, .03)})); P, C = juntar(partes); return h, guardado(malla(nombre + '-tronco', P, C, material=t))


def edificio(l, y, ancho, fondo, H, semilla, luces):
    """Torre de vidrio de esquinas redondas; algunos pisos siguen prendidos."""
    a, b = lado(y); giro = math.atan2(b, a); k = 8; q = 3.
    def forma(u, v):
        t = u * 2 * np.pi; c, s = np.cos(t), np.sin(t); g = (np.abs(c)**k + np.abs(s)**k)**(-1 / k); return np.stack([c * g * ancho / 2, s * g * fondo / 2, v * H], -1)
    o = malla('edificio', *rejilla(forma, 73, 2), material=luces); o.location = en(l, y, -2.); o.rotation_euler = (0, 0, giro); return o


def vidrio():
    m = M('vidrio'); p = m('TexCoord').outputs['Object']; x, y, z = [m('SeparateXYZ', {0: p}).outputs[i] for i in range(3)]; g = m('ObjectInfo').outputs['Random']; j = m.op('ADD', x, m.op('MULTIPLY', y, 1.)); piso_ = m.op('FLOOR', m.op('DIVIDE', z, 3.4)); col_ = m.op('FLOOR', m.op('DIVIDE', j, 1.5))
    az = m('TexWhiteNoise', {'Vector': m('CombineXYZ', {0: col_, 1: piso_, 2: m.op('MULTIPLY', g, 91.)})}); por_piso = m('TexWhiteNoise', {'Vector': m('CombineXYZ', {0: piso_, 1: m.op('MULTIPLY', g, 57.), 2: 3.})}).outputs[0]
    marco = m.op('MULTIPLY', m.op('GREATER_THAN', m.op('FRACT', m.op('DIVIDE', z, 3.4)), .42), m.op('GREATER_THAN', m.op('FRACT', m.op('DIVIDE', j, 1.5)), .14)); prende = m.op('MULTIPLY', marco, m.op('GREATER_THAN', m.op('ADD', m.op('MULTIPLY', az.outputs[0], .6), m.op('MULTIPLY', por_piso, .5)), .76))
    c = m.color(m('SeparateXYZ', {0: az.outputs['Color']}).outputs[1], "#ffb469", "#8fd8ff"); s = m('BsdfPrincipled', {'Base Color': m.color(marco, "#15161d", "#0a1424"), 'Roughness': .12, 'IOR': 1.6, 'Emission Color': c, 'Emission Strength': m.op('MULTIPLY', prende, m.op('MULTIPLY_ADD', m.op('POWER', az.outputs[0], 3.), .62, .05))}); return m.salir(s)


def alrededor():
    V = vidrio()
    for k, (l, y, a, b, H) in enumerate(((-25, 48, 17, 20, 30), (-27, 80, 18, 22, 58), (-25, 122, 16, 24, 42), (-30, 170, 20, 24, 74), (-27, 226, 18, 26, 52), (-30, 290, 20, 26, 88), (25, 40, 18, 20, 26), (27, 74, 18, 22, 46), (58, 112, 15, 20, 66), (78, 158, 20, 24, 48), (76, 212, 18, 26, 80), (-142, 520, 34, 30, 96), (-96, 560, 30, 30, 150), (-54, 530, 36, 30, 84), (-10, 560, 32, 30, 128), (34, 540, 36, 30, 100))): edificio(l, y, a, b, H, k, V)
    A = [arbol('hojas1', 3), arbol('hojas2', 8)]
    for s in (-1, 1):
        for i, y in enumerate(np.arange(9.5 if s < 0 else 13., 330, 11.5)):
            if (s < 0 and 44 < y < 128) or (s > 0 and 52 < y < 270): continue                # ahí la avenida da la vuelta: se deja ver
            q = A[(i + (s > 0)) % 2]; e = r.uniform(.85, 1.12); g = r.uniform(0, 6); p = en(s * 8.7, y, .15)
            for o in q: poner(o, tuple(p), (0, 0, g), e)
    for x, y in zip(r.uniform(-90, 30, 70), r.uniform(330, 400, 70)):                        # el parque del cerro, al fondo
        for o in A[int(x) % 2]: poner(o, (x, y, cuesta(y) - 1), (0, 0, x), r.uniform(1., 1.9))
    x, y = r.uniform(-14, 75, 900), r.uniform(128, 262, 900); va = np.abs(x - eje(y)) > 11
    for x, y in zip(x[va][:330], y[va]):                                                      # matorral de la ladera, por dentro de la curva
        for o in A[int(x) % 2]: poner(o, (x, y, cuesta(y) - .9), (0, 0, x), r.uniform(.34, .52))
    for y, k in ((140, MAGENTA), (165, CIAN), (195, MAGENTA), (225, CIAN)): f.foco((eje(y) + 16, y - 6, cuesta(y) + 9), 2600, k, 1.).visible_glossy = False
    pie = M('poste'); pie.salir(pie('BsdfPrincipled', {'Base Color': "#14161c", 'Metallic': .8, 'Roughness': .3})); tubo_ = guardado(malla('poste', *tubo([(0, 0, 0), (0, 0, 6.6), (0, .0, 7.4), (-.9, 0, 7.9), (-2.0, 0, 8.0)], [.07, .055, .05, .045, .04], 9, 40), material=pie)); foquito = luz('farola', "#ffd9a0", 14.); l = guardado(malla('farola', *tubo([(-1.35, 0, 7.90), (-1.4, 0, 7.90), (-2.1, 0, 7.92), (-2.15, 0, 7.92)], [.0, .07, .07, .0], 8, 12), material=foquito))
    for s in (-1, 1):
        for y in np.arange(27. if s > 0 else 38.5, 330, 34.5):
            a, b = lado(y); g = math.atan2(b, a) + (math.pi if s < 0 else 0)
            for o in (tubo_, l): poner(o, tuple(en(s * 7.3, y, .15)), (0, 0, g))
            if y < 150: f.foco(tuple(en(s * 5.4, y, 7.7)), 130, "#ffc98a", .15).visible_glossy = False
    for y in (5, 13, 24, 38, 56, 80, 110, 145):                                         # la luz que las rayas echan a las hojas y a las fachadas
        for l, c in ((-4.6, MAGENTA), (4.4, CIAN)): f.foco(tuple(en(l, y, 1.6)), 170 + 4. * y, c, .5).visible_glossy = False


piso(); rayas(); alrededor(); f.terminar()
