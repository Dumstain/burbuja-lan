"""La maqueta del faro: una rebanada de mar con orilla de vidrio, un islote, el faro y una burbuja de jabón, de noche y en dos luces.

    python herramientas/arte/faro.py                       pagina/src/arte/faro-directo.webp y faro-oculto.webp (1440), y sus copias -720
    python herramientas/arte/faro.py prueba 480 oculto     prueba chica en <salida>/pruebas
    python herramientas/arte/faro.py forma 400             en gris, por varios lados

Todo cae donde el dibujo que reemplaza (720 x 560): burbuja con centro (292, 262) y radio 240, lámpara en (622, 184).
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from comun import *

ANCHO, ALTO = 1440, 1120
BURBUJA, RADIO, LAMPARA = (292, 262), 240, (622, 184)
NOCHE = ("#0d4f7a", "#0a3a5c")          # el agua de la página, arriba y abajo
ALZA = 6.5                              # grados que la cámara mira hacia abajo
MAR = -.86                              # altura del agua: la burbuja está un poco hundida
CENTRO = np.array([.345, 0.]); ORILLA = 1.390
ISLA = np.array([1.375, .03]); ALTO_LAMPARA = ((BURBUJA[1] - LAMPARA[1]) / RADIO - ISLA[1] * math.sin(math.radians(ALZA))) / math.cos(math.radians(ALZA))
TAU = 2 * np.pi


def olas(x, y):
    """Altura del agua: rizos chicos, el menisco que sube por la burbuja y las ondas que salen de ella y del islote."""
    b = np.hypot(x, y); borde = math.sqrt(1 - MAR**2); i = np.hypot(x - ISLA[0], y - ISLA[1])
    h = .011 * ruido(x * 3.2 + .5 * y, y * 5, octavas=2, semilla=3) + .009 * ruido(x * 8, y * 13, octavas=2, semilla=7)
    h = h + .008 * np.cos((b - borde) * 42) * np.exp(-np.clip(b - borde, 0, 9) * 3.2) * (b > borde)
    h = h + .006 * np.cos((i - .33) * 46) * np.exp(-np.abs(i - .33) * 6)
    h = h * (.35 + .65 * suave(.0, .3, np.abs(b - borde) + .1))
    return h + .046 * np.exp(-(np.sqrt((b - borde)**2 + .014**2) - .014) / .036)


def disco(nombre, radio, alto, material, redondo=.05, mete=0., n=(460, 1300)):
    """Una rebanada de mar: arriba las olas, orilla redondeada, costado y panza."""
    nr, na = n; r0 = radio - redondo; q = np.linspace(0, 1, nr)
    a = np.linspace(0, TAU, na); perfil = [(r0 * t**.8, -mete, 1.) for t in q]
    perfil += [(r0 + redondo * math.sin(t), -mete - redondo * (1 - math.cos(t)), 1 - t / (np.pi / 2)) for t in np.linspace(.12, np.pi / 2, 12)]
    perfil += [(radio - .010 * math.sin(np.pi * t), -mete - redondo - (alto - 2 * redondo) * t, 0) for t in np.linspace(.1, .95, 8)]
    perfil += [(r0 + redondo * math.cos(t), -mete - alto + redondo * (1 - math.sin(t)), 0) for t in np.linspace(.0, np.pi / 2, 10)] + [(r0 * t, -mete - alto, 0) for t in (.7, .3, 0)]
    r, z, f = np.array(perfil).T; k = len(r); R, A = np.meshgrid(r, a, indexing='ij'); X, Y = CENTRO[0] + R * np.cos(A), CENTRO[1] + R * np.sin(A)
    Z = MAR + z[:, None] + f[:, None] * olas(X, Y); i = np.arange((k - 1) * na).reshape(k - 1, na)[:, :-1].ravel()
    return cerrada(nombre, np.stack([X, Y, Z], -1).reshape(-1, 3), np.stack([i, i + na, i + na + 1, i + 1], 1), np.stack([X, Y], -1).reshape(-1, 2), material)


def mar(s):
    # el cuerpo de mar: hondo al centro, turquesa cerca del islote y de la orilla, con la red de luz pintada
    U, V = texeles(1400, 1400); x, y = CENTRO[0] + (U - .5) * 3, CENTRO[1] + (V - .5) * 3
    i, r = np.hypot(x - ISLA[0], y - ISLA[1]), np.hypot(x - CENTRO[0], y - CENTRO[1])
    d1, d2, _ = celdas(x * 6 + .5 * ruido(x * 4, y * 4, semilla=3), y * 6 + .5 * ruido(x * 4, y * 4, semilla=8), semilla=5)
    red = np.exp(-(d2 - d1) / .09) * (.5 + .5 * ruido(x * 2, y * 2, octavas=2, semilla=12) + .25)
    c = rampa(np.clip(r / ORILLA + .10 * ruido(x * 2.5, y * 2.5, semilla=2), 0, 1), [(0, "#0b6fa6"), (.6, "#0f86bd"), (.92, "#2bb7da"), (1, "#7be6ee")])
    c = mezclar(c, "#59e0dc", .85 * np.exp(-(i / .42)**4)); c = c + (.17 * np.clip(red, 0, 1))[..., None] * col("#9ff6ff")
    m = Mat('mar'); uv = m('TexCoord').outputs['UV']; p = m('Mapping', {'Vector': uv, 'Location': (.5 - CENTRO[0] / 3, .5, 0), 'Scale': (1 / 3, 1 / 3, 1)})
    t = m.foto(imagen('mar', np.clip(c, 0, 1)), Vector=p)
    alto = m('SeparateXYZ', {0: m('NewGeometry').outputs['Position']}).outputs[2]; hondo = m('MapRange', {0: alto, 1: MAR - .15, 2: MAR - .01}).outputs[0]
    color = m.color(hondo, m.color(.8, t, "#0a4f86", 'MULTIPLY'), t)
    s.agua_propia = m('Emission', {'Color': color, 'Strength': .10})
    # lo que el haz pinta de ámbar: solo se enciende en «oculto»
    e2 = ((x - .03) / .66)**2 + ((y + .05) / .56)**2; d1, d2, _ = celdas(x * 9 + 1.1 * ruido(x * 5, y * 5, semilla=31), y * 9 + 1.1 * ruido(x * 5, y * 5, semilla=38), semilla=15)
    hilos = np.exp(-(d2 - d1) / .16); charco = np.exp(-e2**1.2) * (.80 + .25 * ruido(x * 4, y * 8, octavas=3, semilla=21))
    s.ambar = m('Value'); s.ambar.outputs[0].default_value = 0.; oro = m.foto(imagen('oro', rampa(np.clip(.15 + .85 * hilos * np.exp(-e2 * .5) + .3 * np.exp(-e2 * 3), 0, 1), [(0, "#c77a12"), (.5, "#f8b63a"), (1, "#ffe89c")])), Vector=p)
    f = m.op('MULTIPLY', m.foto(imagen('charco', np.clip(charco, 0, 1), dato=True), Vector=p), s.ambar)
    dorado = m.suma(m('BsdfPrincipled', {'Base Color': oro, 'Roughness': .08, 'Coat Weight': 1., 'Coat Roughness': .02}), m('Emission', {'Color': oro, 'Strength': .42}))
    m.salir(m.mezcla(f, m.suma(m('BsdfPrincipled', {'Base Color': color, 'Roughness': .08, 'IOR': 1.33, 'Coat Weight': 1., 'Coat Roughness': .02, 'Subsurface Weight': .35, 'Subsurface Radius': (.15, .6, .9), 'Subsurface Scale': .08}), s.agua_propia), dorado))
    disco('mar', ORILLA - .040, .112, m, redondo=.05, mete=.0)
    # la orilla: un anillo de vidrio que lo abraza
    pf = []; g = .040
    for t in np.linspace(0, TAU, 40): pf.append((ORILLA - g / 2 + (g / 2) * np.sign(math.cos(t)) * abs(math.cos(t))**.7, -.064 + .082 * np.sign(math.sin(t)) * abs(math.sin(t))**.55))
    r, z = np.array(pf).T; a = np.linspace(0, TAU, 420); R, A = np.meshgrid(r, a, indexing='ij'); k = len(a); i = np.arange((len(r) - 1) * k).reshape(-1, k)[:, :-1].ravel()
    cerrada('orilla', np.stack([CENTRO[0] + R * np.cos(A), R * np.sin(A), MAR + z[:, None] + 0 * R], -1).reshape(-1, 3), np.stack([i, i + k, i + k + 1, i + 1], 1), None, orilla_de_vidrio())


def orilla_de_vidrio():
    m = agua('vidrio', "#c4f3ff", 1.5, indice=1.46, sombra=.95); x = next(n for n in m.a.nodes if n.type == 'OUTPUT_MATERIAL').inputs['Surface']; f = m('LayerWeight', {'Blend': .5}).outputs['Facing']
    m.poner(x, m.suma(x.links[0].from_socket, m('Emission', {'Color': "#6fe0ff", 'Strength': m.op('MULTIPLY_ADD', m.op('POWER', f, 3.), .42, .025)}))); return m


def altura_isla(x, y):
    X, Y = x - ISLA[0], y - ISLA[1]; r = np.hypot(X, Y); a = np.arctan2(Y, X)
    orilla = .258 + .030 * np.sin(2 * a + .6) + .022 * np.sin(3 * a + 2) + .018 * ruido(np.cos(a) * 2.4, np.sin(a) * 2.4, octavas=3, semilla=6)
    d1, d2, q = celdas(X * 11, Y * 11, semilla=9); piedra = .030 * (q - .3) - .018 * np.exp(-(d2 - d1) / .10)
    cumbre = .118 - .30 * r**2 + .016 * ruido(X * 5, Y * 5, octavas=2, semilla=4); borde = suave(orilla, orilla - .105, r)
    alto = cumbre * borde + piedra * suave(orilla + .015, orilla - .05, r) * (1 - .85 * suave(orilla - .06, orilla - .13, r)) - .16 * suave(orilla - .01, orilla + .06, r)
    return MAR + alto + .006 * ruido(X * 30, Y * 30, octavas=2, semilla=8) * suave(orilla - .13, orilla - .06, r), orilla - r


def isla():
    n = 300
    f = lambda u, v: (lambda x, y: np.stack([x, y, altura_isla(x, y)[0]], -1))(ISLA[0] + .315 * v * np.cos(u * TAU), ISLA[1] + .315 * v * np.sin(u * TAU))
    def tinte(x, y):
        z, d = altura_isla(x, y); n_ = ruido(x * 12, y * 12, octavas=4, semilla=5); verde = suave(.085, .135, d + .02 * n_)
        c = rampa(.5 + .6 * n_, [(0, "#5f6e78"), (.5, "#93a0a4"), (1, "#c9ccc2")]); c = mezclar(c, "#3f5a5c", suave(.035, .0, z - MAR))
        c = mezclar(c, "#5d8f45", .8 * suave(.05, .10, d + .03 * n_)); return mezclar(c, "#3f8a35", verde), verde
    U, V = texeles(1024, 512); c, _ = tinte(ISLA[0] + .315 * V * np.cos(U * TAU), ISLA[1] + .315 * V * np.sin(U * TAU))
    malla('isla', *rejilla(f, 420, n), material=piel('isla', imagen('isla', np.clip(c, 0, 1)), humedo=.35, aspero=.55, carne=.0))
    r = np.random.default_rng(5); k = 26000; x, y = ISLA[0] + r.uniform(-.3, .3, k), ISLA[1] + r.uniform(-.3, .3, k); z, d = altura_isla(x, y)
    ok = (d + .02 * ruido(x * 12, y * 12, semilla=5) > .095) & (np.hypot(x - ISLA[0], y - ISLA[1]) > .108); x, y, z, d = x[ok], y[ok], z[ok], d[ok]
    c = rampa(np.clip(.5 + .7 * ruido(x * 9, y * 9, semilla=2) + r.normal(0, .15, len(x)), 0, 1), [(0, "#3fa53a"), (.5, "#7fd04a"), (1, "#c6ee78")])
    pelusa('pasto', np.stack([x, y, z - .003], -1), np.tile([0, -.1, 1.], (len(x), 1)), .030 + .012 * ruido(x * 8, y * 8, semilla=9), .0013, c, caida=(.05, -.15, -.25), desorden=.38, aspero=.4)
    # piedras sueltas al pie, dentro del agua
    bola = lambda sem: (lambda u, v: (lambda D: D * (1 + .22 * ruido(D[..., 0] * 1.6 + sem, D[..., 1] * 1.6, D[..., 2] * 1.6, octavas=3, semilla=sem))[..., None] * [1, .85, .66])(np.stack([np.sin(v) * np.cos(u), np.sin(v) * np.sin(u), np.cos(v)], -1)))
    m = Mat('piedra'); g = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 3., 'Detail': 6.}).outputs[0]
    m.salir(m('BsdfPrincipled', {'Base Color': m.rampa(g, [(.3, "#6d7b83"), (.7, "#c2c6bf")]), 'Roughness': .5, 'Coat Weight': .4, 'Coat Roughness': .12}))
    for j, (a, q, t) in enumerate(((200, .345, .042), (232, .335, .058), (262, .325, .036), (300, .325, .062), (330, .315, .040), (150, .33, .05))):
        p, k_, uv = rejilla(bola(j + 2), 40, 24, (0, TAU), (0, np.pi)); o = malla('piedra', p * t, k_[:, ::-1], uv, m)
        o.location = (ISLA[0] + q * math.cos(math.radians(a)), ISLA[1] + q * .95 * math.sin(math.radians(a)), MAR + t * .18); o.rotation_euler = (0, 0, j * 1.7)
    # florecitas
    r = np.random.default_rng(8); lug = []
    while len(lug) < 26:
        px, py = ISLA[0] + r.uniform(-.24, .24), ISLA[1] + r.uniform(-.26, .1); z, d = altura_isla(np.array(px), np.array(py))
        if d > .10 and np.hypot(px - ISLA[0], py - ISLA[1]) > .125: lug.append((px, py, float(z) + .026))
    for q, c in ((0, "#ffffff"), (1, "#ffe27a"), (2, "#ffc3d8")):
        mt = piel('flor', c, humedo=.2, aspero=.5, carne=.3, hondo=.01)
        for p in lug[q::3]: esfera('flor', p, .0062, mt, n=8, escala=(1, 1, .6))


def vuelta(nombre, perfil, material, n=120, centro=None, lados=96):
    """Cuerpo de torno alrededor del eje del faro: perfil de abajo arriba [(radio, z), ...]."""
    p = np.array(perfil, float); d = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T) + 1e-6)]; q = curva(np.column_stack([d / d[-1], p]), np.linspace(0, 1, n))
    c = ISLA if centro is None else centro
    f = lambda u, v: (lambda w: np.stack([c[0] + w[..., 0] * np.cos(u * TAU), c[1] + w[..., 0] * np.sin(u * TAU), w[..., 1]], -1))(np.stack([np.interp(v, np.linspace(0, 1, n), q[:, i]) for i in (0, 1)], -1))
    return cerrada(nombre, *rejilla(f, lados + 1, n), material=material)


def aro(nombre, radio, z, grueso, material, n=96):
    a = np.linspace(0, TAU, n + 1); b = np.linspace(0, TAU, 13); A, B = np.meshgrid(a, b, indexing='ij'); R = radio + grueso * np.cos(B)
    i = np.arange(n * 13).reshape(n, 13)[:, :-1].ravel()
    return malla(nombre, np.stack([ISLA[0] + R * np.cos(A), ISLA[1] + R * np.sin(A), z + grueso * np.sin(B)], -1).reshape(-1, 3), np.stack([i, i + 13, i + 14, i + 1], 1), material=material)


def faro(s):
    L = ALTO_LAMPARA; pie = MAR + .085; cima = L - .150; r0, r1 = .098, .064
    radio = lambda z: r1 + (r0 - r1) * ((cima - z) / (cima - pie))**1.25
    z = np.linspace(pie, cima, 24); m = Mat('torre'); alto = m('SeparateXYZ', {0: m('NewGeometry').outputs['Position']}).outputs[2]
    h = m('MapRange', {0: alto, 1: pie, 2: cima}).outputs[0]; blanco, azul = "#f4f8fb", "#1579c2"
    paradas = [(0, blanco), (.215, azul), (.405, blanco), (.60, azul), (.79, blanco)]
    n = m('ValToRGB', {'Fac': h}); e = n.color_ramp.elements; n.color_ramp.interpolation = 'CONSTANT'
    while len(e) < len(paradas): e.new(1)
    for x, (p, c) in zip(e, paradas): x.position = p
    for x, (p, c) in zip(e, paradas): x.color = [*col(c), 1]
    esmalte = {'Roughness': .34, 'Coat Weight': 1., 'Coat Roughness': .05, 'Subsurface Weight': .12, 'Subsurface Radius': (1, 1, 1), 'Subsurface Scale': .02}
    m.salir(m('BsdfPrincipled', {'Base Color': n.outputs['Color'], **esmalte}))
    vuelta('torre', [(r0 + .022, pie - .05), (r0 + .020, pie - .008), (r0 + .012, pie + .008)] + [(radio(a), a) for a in z[1:]], m, 200)
    # un filete por cada cambio de franja: juguete bien hecho
    blanca = Mat('blanca'); blanca.salir(blanca('BsdfPrincipled', {'Base Color': "#f6fafc", **esmalte})); azul_ = Mat('azul'); azul_.salir(azul_('BsdfPrincipled', {'Base Color': "#1579c2", **esmalte}))
    for p, _ in paradas[1:]: aro('filete', radio(pie + p * (cima - pie)) + .0005, pie + p * (cima - pie), .0035, blanca)
    # cornisa, balcón y barandal
    vuelta('cornisa', [(r1 - .004, cima - .02), (r1 + .010, cima - .002), (r1 + .034, cima + .016), (r1 + .040, cima + .022), (r1 + .040, cima + .034), (r1 + .034, cima + .039), (.0, cima + .040)], blanca, 90)
    piso = cima + .039; metal = Mat('metal'); metal.salir(metal('BsdfPrincipled', {'Base Color': "#dcecf4", 'Roughness': .25, 'Coat Weight': 1.}))
    for i in range(16):
        a = i / 16 * TAU + .1; x, y = ISLA[0] + (r1 + .034) * math.cos(a), ISLA[1] + (r1 + .034) * math.sin(a)
        malla('poste', *tubo([(x, y, piso - .002), (x, y, piso + .046)], [.0022, .0022], 8, 3), material=metal)
    for q, g in ((.048, .0032), (.026, .0018)): aro('barandal', r1 + .034, piso + q, g, metal)
    # la linterna: zócalo, vidrio, lente de cristal y foco
    rl = .046; bajo, tope = piso + .016, L + .078
    vuelta('zocalo', [(rl + .006, piso - .002), (rl + .006, bajo - .002), (rl + .002, bajo + .002), (0, bajo + .003)], blanca, 50)
    malla('cristal', *rejilla(lambda u, v: np.stack([ISLA[0] + rl * np.cos(u * TAU), ISLA[1] + rl * np.sin(u * TAU), bajo + (tope - bajo) * v], -1), 97, 4), material=pompa('cristal', .7, iris=False))
    for i in range(8):
        a = i / 8 * TAU + .2; x, y = ISLA[0] + rl * math.cos(a), ISLA[1] + rl * math.sin(a); malla('parteluz', *tubo([(x, y, bajo), (x, y, tope)], [.0020, .0020], 8, 3), material=azul_)
    q = np.linspace(-1, 1, 180); dientes = .5 + .5 * np.cos(q * np.pi * 9)
    vuelta('lente', [(.010, L - .056)] + [((.0315 * math.sqrt(1 - (.80 * a)**2)) + .0030 * d, L + a * .050) for a, d in zip(q, dientes)] + [(.010, L + .056)], agua('lente', indice=1.5, sombra=1.), 260, lados=72)
    s.foco = brillo('foco', "#ffc65a", 1.); esfera('foco', (*ISLA, L), .014, s.foco, n=20, escala=(1, 1, 1.5))
    vuelta('cupula', [(rl + .016, tope - .002), (rl + .018, tope + .004), (rl + .012, tope + .010), (rl + .004, tope + .026), (rl * .72, tope + .054), (rl * .34, tope + .072), (.007, tope + .080), (.005, tope + .090), (.0, tope + .092)], azul_, 120)
    esfera('perilla', (*ISLA, tope + .098), .0125, blanca, n=20)
    malla('aguja', *tubo([(*ISLA, tope + .10), (*ISLA, tope + .150)], [.0028, .0008], 8, 4), material=metal)
    # puerta y ventanitas con luz
    calida = brillo('ventanita', "#ffb45a", 1.6); s.ventanitas = calida
    def arco(nombre, zc, w, h_, material, sale, giro):
        """Lámina con techo de medio punto pegada a la torre."""
        def f(u, v):
            x = (u - .5) * 2 * w; t = h_ + np.sqrt(np.clip(w * w - x * x, 0, None)); zz = zc + v * t
            rr = np.interp(zz, z, [radio(k) for k in z]) + sale; g = math.radians(giro) + x / rr
            return np.stack([ISLA[0] + rr * np.sin(g), ISLA[1] - rr * np.cos(g), zz], -1)
        return malla(nombre, *rejilla(f, 40, 24), material=material)
    madera = piel('puerta', "#0d4f86", humedo=1., aspero=.35, carne=0)
    arco('marco', pie + .004, .030, .066, blanca, .0045, -14); arco('puerta', pie + .004, .023, .064, madera, .0065, -14)
    esfera('picaporte', (ISLA[0] + (r0 + .008) * math.sin(math.radians(-6)), ISLA[1] - (r0 + .008) * math.cos(math.radians(-6)), pie + .045), .0036, brillo('laton', "#ffd27a", .9), n=10)
    for k, g in ((.285, 16), (.67, -18)):
        zc = pie + k * (cima - pie); arco('marco', zc - .005, .0175, .026, blanca, .0032, g); arco('ventanita', zc, .0118, .023, calida, .0050, g)


def pompa(nombre, fuerza=1., iris=True, canto=.50):
    """Membrana de jabón: nada al centro, y en la orilla los colores de la película delgada."""
    m = Mat(nombre); f = m('LayerWeight', {'Blend': .5}).outputs['Facing']; g = m('TexCoord').outputs['Object']
    if iris:
        n = m('TexNoise', {'Vector': m('Mapping', {'Vector': g, 'Scale': (1.2, 1.2, 3.)}), 'Scale': 1.1, 'Detail': 3., 'Distortion': 1.4}).outputs[0]
        e = m.op('FRACT', m.op('ADD', m.op('MULTIPLY', m.op('POWER', f, 3.), 1.6), m.op('MULTIPLY', n, 1.3)))
        c = m.rampa(e, [(0, "#8fe4ff"), (.22, "#c3b2ff"), (.42, "#ffb3d6"), (.60, "#ffe9a8"), (.78, "#9df2d6"), (1, "#8fe4ff")])
    else: c = "#ffffff"
    k = m.op('MINIMUM', m.op('ADD', .035, m.op('MULTIPLY', m.op('POWER', f, 3.2), .85)), 1.)
    s = m.mezcla(m.op('MULTIPLY', k, fuerza), m('BsdfTransparent'), m('BsdfGlossy', {'Color': m.color(m.op('MINIMUM', m.op('MULTIPLY', f, 1.6), 1.), "#ffffff", c), 'Roughness': .04}))
    if iris:
        m.canto = m('Emission', {'Color': c, 'Strength': m.op('MULTIPLY', m.op('POWER', f, 7.), canto)}); s = m.suma(s, m.canto)
    return m.salir(s)


def burbuja():
    esfera('burbuja', (0, 0, 0), 1., pompa('burbuja'), n=160)
    # algo de compañía: burbujitas pegadas al agua
    m = pompa('burbujita')
    for a, r, t in ((205, .72, .030), (216, .70, .018), (330, .66, .024), (246, 1.12, .035), (252, 1.05, .020), (296, .93, .026)):
        x, y = r * math.cos(math.radians(a)), r * math.sin(math.radians(a)); esfera('burbujita', (x, y, MAR + float(olas(np.array(x), np.array(y))) + t * .45), t, m, n=24)


def luces(s, oculto):
    """La noche: luna fría arriba a la derecha, contraluz de agua y dos ventanas largas que la burbuja refleja."""
    s.sol.data.color = col("#cfe4ff"); s.sol.data.energy = 2.7; s.sol.visible_glossy = False; s.contraluz.data.color = col("#8fd4ff"); s.contraluz.data.energy = 3.2; grupo(s.contraluz, lambda o: o.name != 'burbuja')
    v = bpy.data.objects['ventana']; v.data.energy = 70; v.data.color = col("#dcefff"); v.visible_glossy = False
    if 'claro' not in bpy.data.objects:
        m = s.mundo; e = s.fondo_del_mundo.inputs['Color']; m.poner(e, m.color(1., e.links[0].from_socket, "#62b4ff", 'MULTIPLY'))   # cielo de noche: sin grises
        for lugar, w, h, q in (((-3.1, 1.3, 3.9), 4.8, 1.7, 8.), ((2.9, 1.2, -1.9), 1.2, 3.2, 1.6), ((2.6, 3.4, 2.7), 2.4, .9, 7.)):   # luz de orilla suave: el reflejo no parece recortado
            U, V = texeles(256, 256); borde = lambda t: suave(0, .30, t) * suave(1, .70, t); c = borde(U) * borde(V) * (.55 + .45 * U)
            o = malla('claro', *rejilla(lambda u, v: np.stack([(u - .5) * w, (v - .5) * h, 0 * u], -1), 2, 2), material=brillo('claro', imagen('claro', c[..., None] * col("#dff4ff")), q), en='luz')
            o.location = lugar; hacia(o, -np.array(lugar))
            for k in ('camera', 'diffuse', 'transmission', 'shadow'): setattr(o, 'visible_' + k, False)
            grupo(o, lambda o: o.name.startswith('burbuja'))
    s.ambar.outputs[0].default_value = .86 if oculto else 0.
    s.fondo_del_mundo.inputs['Strength'].default_value = .20
    L = np.array([*ISLA, ALTO_LAMPARA]); foco = s.foco.a.nodes; e = next(n for n in foco if n.type == 'EMISSION'); e.inputs['Strength'].default_value = 60. if oculto else 5.
    p = bpy.data.lights.new('lampara', 'POINT'); p.energy = 9 if oculto else .5; p.color = col("#ffbe5c"); p.shadow_soft_size = .02
    o = bpy.data.objects.new('lampara', p); s.esc.collection.objects.link(o); o.location = L + [0, 0, 0]
    if oculto:   # el haz: entra en la burbuja y cae en el agua
        meta = np.array([-.15, -.02, MAR]); h = bpy.data.lights.new('haz', 'SPOT'); h.energy = 700; h.color = col("#ffb547"); h.spot_size = math.radians(40); h.spot_blend = .9; h.shadow_soft_size = .03
        q = bpy.data.objects.new('haz', h); s.esc.collection.objects.link(q); d = (meta - L) / np.linalg.norm(meta - L); q.location = L + d * .075; hacia(q, -d)


def armar(que, lado, resto):
    s = Suelto('faro', ANCHO, ALTO, NOCHE[1], muestras=(96, 400), cielo=("#0a3a5c", "#0d4f7a"), suelo="#072a45", apertura=0)
    d = 30.; s.encuadre(ALZA, d, ((BURBUJA[0] - 360) / 720, (280 - BURBUJA[1]) / 720), 720 / RADIO * d / math.sqrt(d * d - 1))
    mar(s); isla(); faro(s); burbuja()
    if que == 'forma': return s.barro('faro', ((0, 8), (35, 25), (-60, 12)))
    for c in resto or ('directo', 'oculto'):
        luces(s, c == 'oculto'); s.disparar(f'faro-{c}')
        if c == (resto or ('directo',))[0]: s.cubierta('faro')
        for o in ('lampara', 'haz'):
            if o in bpy.data.objects: bpy.data.objects.remove(bpy.data.objects[o])


# ---------- revelado ----------
def halo(c, oculto):
    """Luz de la lámpara en el agua (aire de noche): resplandor y haz, que solo suman."""
    h, w = c.shape[:2]; y, x = np.mgrid[0:h, 0:w] / (w / 720.); lx, ly = LAMPARA; dx, dy = x - lx, y - ly; r = np.hypot(dx, dy)
    dentro = suave(0, 60, 720 - x) * suave(0, 40, y)
    if not oculto: return ((.10 * np.exp(-(r / 20)**2) + .045 * np.exp(-r / 26)) * dentro)[..., None] * col("#ffd58a"), 0., 0.
    luz = (.85 * np.exp(-(r / 16)**2) + .30 * np.exp(-r / 24) + .085 * np.exp(-(r / 78)**2)) * dentro
    a = np.degrees(np.arctan2(dy, -dx)) - 13.                                     # el haz baja un poco hacia la izquierda
    ancho = 13.5; q = np.exp(-np.abs(a / ancho)**3.2) * (.60 + .40 * np.exp(-(a / 6)**2)) * suave(8, 26, r)
    lejos = np.exp(-r / 215) * suave(560, 200, r); rayos = 1 + .07 * ruido(a * .10, r * 0, octavas=2, semilla=4)
    haz = .66 * q * lejos * rayos * (dx < 0) * suave(505, 440, y)
    return luz[..., None] * col("#ffcf7a"), haz[..., None], mezclar("#ffc04e", "#ffdf96", suave(40, 300, r))


def acabar(cual, ancho=None):
    """La foto revelada sobre su fondo, a la medida pedida, y luego despegada: cada tamaño lleva su propia transparencia."""
    c, k = crudo(f'faro-{cual}'), crudo('faro-cubre')[..., 3]; h, w = c.shape[:2]
    fondo = degradado(*NOCHE, h, w); luz = antes_lineal(fondo)
    f = c[..., :3] + (1 - c[..., 3:]) * luz ; luz, haz, tono = halo(c, cual == 'oculto')
    f = f * (1 - haz) + haz * tono + resplandor(c[..., :3], .10) + luz   # el haz es niebla dorada: también tapa
    foto = a_srgb(revelar(f))
    if ancho and ancho != w: h = round(ancho * h / w); foto = np.clip(reducir(foto, ancho, h), 0, 1); k = reducir(k[..., None], ancho, h)[..., 0]; fondo = degradado(*NOCHE, h, ancho)
    y, x = np.mgrid[0:h, 0:foto.shape[1]] * (720. / foto.shape[1]); r = np.hypot(x - BURBUJA[0], y - BURBUJA[1])
    return despegar(foto, fondo, k, .56 * suave(RADIO, RADIO - 2.5, r))


def antes_lineal(srgb):
    l = np.where(srgb <= .04045, srgb / 12.92, ((srgb + .055) / 1.055)**2.4); m = l.min(-1, keepdims=True); return l + np.where(m < .04, np.sqrt(m / 6.25), m + .04) - m


def entregar_faro(cual):
    for w, tope, cola in ((720, 60, '-720'), (1440, 160, '')): rgb, a = acabar(cual, w); guardar(PAGINA / f'faro-{cual}{cola}.webp', rgb, a, tope)
    escribir(SALIDA / 'maestros' / f'faro-{cual}.png', np.concatenate([sangrar(rgb, a), a[..., None]], -1))


if __name__ == '__main__':
    que, lado, resto = ordenes()
    if bpy: armar(que, lado, resto)
    elif que == 'forma': fotografiar_con(__file__, que, lado or 400); tira('faro-forma', [f'faro-forma{i}' for i in range(3)], NOCHE[0])
    elif que == 'prueba':
        fotografiar_con(__file__, que, lado or 480, *resto)
        for c in resto or ('directo', 'oculto'): rgb, a = acabar(c); escribir(SALIDA / 'pruebas' / f'faro-{c}.png', sobre(rgb, a, degradado(*NOCHE, *a.shape)))
    else:
        if que != 'entrega': fotografiar_con(__file__, 'foto', lado or ANCHO)
        for c in ('directo', 'oculto'): entregar_faro(c)
