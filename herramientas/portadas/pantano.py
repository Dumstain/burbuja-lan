"""El pantano de los cuatro faroles: un camino de tablas que serpentea entre cipreses de agua, con cuatro faroles de aceite colgados de sus postes.
Noche con niebla baja; el agua negra devuelve cada luz. Diseño propio, sin nadie: solo el lugar y quien dejó prendidas las luces.

    python cielos_nuestros.py pantano --salida CARPETA         primero el cielo
    blender -b --factory-startup -P pantano.py -- --salida CARPETA [--gris] [--ancho 1200 --muestras 300]
1 unidad = 1 metro. La niebla de los faroles es de verdad (volumen); la de lejos es el aire de foto.py."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from foto import *

OJO = 1.5
f = Foto('pantano', lente=33., alto=OJO, aire=Aire("#25585a", 46., bruma=(24., 2.2), tinte="#3a7a74"), fuerza=1.3, exposicion=1.28)
AZAR = np.random.default_rng(14)
CAMINO = np.array([(.15, 1.5), (.75, 5.5), (.15, 9.), (-1.75, 12.5), (-.1, 15.8), (1.2, 18.5), (.5, 22.), (-1.4, 27.), (.4, 36.), (.4, 44.)]); PISO = .42
FAROLES = [(5.4, 1), (12.4, -1), (18.6, 1), (26.6, -1)]                          # (a cuántos metros, de qué lado del camino)


def camino(s):
    """Punto del camino a s metros hacia el fondo, y su dirección."""
    y = np.asarray(s, float); x = curva(np.column_stack([CAMINO[:, 1], CAMINO[:, 0]]), y); d = (curva(np.column_stack([CAMINO[:, 1], CAMINO[:, 0]]), y + .05) - x) / .05; n = np.hypot(d, 1); return np.stack([x, y], -1), np.stack([d / n, 1 / n], -1)


def tabla(nombre, largo, ancho, grueso, k, material, n=(40, 7)):
    """Tabla vieja: orillas comidas, puntas disparejas y un poco torcida. Va a lo largo de X."""
    r = np.random.default_rng(k); t = np.linspace(0, 2 * np.pi, 29)
    def g(u, v):
        c, s = np.cos(v), np.sin(v); q = np.sign(c) * np.abs(c)**.28 * ancho / 2, np.sign(s) * np.abs(s)**.28 * grueso / 2; tapa = np.clip((.5 - np.abs(u - .5)) / .012, 0, 1)**.5; x = (u - .5) * (largo + .05 * ruido(q[0] * 14 + k, 3 + 0 * u, octavas=2, semilla=k))
        return np.stack([x, q[0] * tapa * (1 + .07 * ruido(x * 5 + k, c, octavas=3, semilla=k)), q[1] * tapa + .012 * ruido(x * 2.2 + 9 * k, octavas=2, semilla=k) + .004 * ruido(x * 9, q[0] * 60 + k, octavas=2, semilla=k)], -1)
    return malla(nombre, *rejilla(g, n[0], 29, (0, 1), (0, 2 * np.pi)), material, 'modelos')


def madera():
    m = M('madera'); o = m('TexCoord').outputs['Object']; W = m('NewGeometry').outputs['Position']; az = m('ObjectInfo').outputs['Random']; v = m('TexNoise', {'Vector': m('Mapping', {'Vector': o, 'Scale': (1.2, 14., 14.)}), 'Scale': 3., 'Detail': 6., 'W': m.op('MULTIPLY', az, 30.)}, noise_dimensions='4D').outputs[0]
    c = m.rampa(v, [(.30, "#1d1a17"), (.46, "#4c453c"), (.60, "#7a7061"), (.75, "#9a8f7c")]); n = m('TexNoise', {'Vector': W, 'Scale': 2.6, 'Detail': 5.}).outputs[0]; mus = m('MapRange', {0: n, 1: .55, 2: .66}).outputs[0]; c = m.color(m.op('MULTIPLY', mus, .75), c, "#3f5426")
    moja = m('MapRange', {0: m('TexNoise', {'Vector': W, 'Scale': 1.3, 'Detail': 3.}).outputs[0], 1: .42, 2: .58}).outputs[0]; return m.salir(m('BsdfPrincipled', {'Base Color': m.color(m.op('MULTIPLY', moja, .5), c, (.02, .02, .018)), 'Roughness': m.op('SUBTRACT', .72, m.op('MULTIPLY', moja, .46)), 'Normal': m.relieve(v, .012)}))


def corteza():
    m = M('corteza'); o = m('TexCoord').outputs['Object']; v = m('TexNoise', {'Vector': m('Mapping', {'Vector': o, 'Scale': (7., 7., .7)}), 'Scale': 1.6, 'Detail': 7.}).outputs[0]; z = m('SeparateXYZ', {0: m('NewGeometry').outputs['Position']}).outputs[2]; n = m('TexNoise', {'Vector': o, 'Scale': 1.7, 'Detail': 5.}).outputs[0]
    c = m.rampa(v, [(.33, "#1f1b18"), (.5, "#5a5148"), (.68, "#9a8f80")]); c = m.color(m('MapRange', {0: n, 1: .50, 2: .62, 4: .8}).outputs[0], c, "#4a5c34"); moja = m('MapRange', {0: m.op('MULTIPLY_ADD', n, -.5, z), 1: .30, 2: .0}).outputs[0]
    return m.salir(m('BsdfPrincipled', {'Base Color': m.color(m.op('MULTIPLY', moja, .75), c, (.015, .017, .014)), 'Roughness': m.op('SUBTRACT', .9, m.op('MULTIPLY', moja, .6)), 'Normal': m.relieve(v, .10)}))


def cipres(k, alto, radio, material):
    """Ciprés de pantano: el pie se abre en costillas, el tronco sube derecho y las ramas salen casi a nivel."""
    r = np.random.default_rng(300 + k); fase = r.uniform(0, 6.28, 3); lados = r.integers(7, 11); T = []; inclina = r.normal(0, .025, 2)
    def g(u, v):
        z = -.6 + (alto + .6) * v**1.5; pie = np.exp(-np.clip(z, 0, None) / (.9 + radio)); R = radio * (1 - .72 * np.clip(z / alto, 0, 1)) * (1 + 1.1 * pie); cost = (np.abs(np.cos(lados / 2 * u + fase[0] + .5 * np.sin(2 * u + fase[1]) + .10 * z)) - .5) * (.12 + .75 * pie); R = R * (1 + cost + .06 * ruido(np.cos(u) * 2 + k, np.sin(u) * 2, z * .8, octavas=3, semilla=k + 2)); curva_ = .16 * np.sin(z * .35 + fase[2])
        return np.stack([R * np.cos(u) + inclina[0] * z + curva_ * .5, R * np.sin(u) + inclina[1] * z, z], -1)
    T.append(rejilla(g, 97, 120, (0, 2 * np.pi), (0, 1))[:2]); ramas = []
    for i in range(r.integers(18, 26)):
        z = alto * r.uniform(.13, .97); a = r.uniform(0, 6.28); l = r.uniform(1.6, 4.2) * (1.25 - .7 * z / alto) * (radio / .45)**.4; d = np.array([math.cos(a), math.sin(a)]); b = np.array([inclina[0] * z, inclina[1] * z, z]); P = [b]
        for t in (.3, .6, 1.): d = d + r.normal(0, .22, 2); P.append(b + [*(d * l * t), l * (.16 * t - .20 * t * t) + r.normal(0, .06)])
        v, c, _ = tubo(P, (radio * .5 + .1) * np.array([.24, .15, .09, .02]), 8, 24); T.append((v, c)); ramas.append(v.reshape(24, 9, 3).mean(1))
        q = ramas[-1][r.integers(8, 16)]; e = d + r.normal(0, .8, 2); v, c, _ = tubo([q, q + [*(e * l * .2), .05], q + [*(e * l * .42), -.06]], radio * np.array([.09, .06, .01]), 6, 12); T.append((v, c)); ramas.append(v.reshape(12, 7, 3).mean(1))
    o = malla(f'cipres{k}', *juntar(T), None, material, 'modelos'); o['radio'] = radio; return o, ramas


def barba(k, material, n=260):
    """Heno que cuelga: hilos largos, rizados, que se juntan y acaban en puntas."""
    r = np.random.default_rng(500 + k); P, C, q = [], [], 0; m = 9; t = np.linspace(0, 1, m); grupos = r.normal(0, .10, (9, 2)); largos = r.uniform(.45, 1.35, 9)
    g = r.integers(0, 9, n); L = largos[g] * r.uniform(.35, 1.05, n); base = np.column_stack([r.normal(0, .17, n), r.normal(0, .035, n), r.uniform(-.02, .04, n)]); fin = np.column_stack([grupos[g], -L]); w = r.uniform(.0025, .0055, n); f1 = r.uniform(0, 6.28, (n, 2)); a = r.uniform(0, 3.14, n)
    eje = base[:, None] + fin[:, None] * np.stack([t**.6, t**.6, t], -1)[None] + (.022 * np.sin(t[None, :, None] * L[:, None, None] * 16 + f1[:, None]) * t[None, :, None]) @ np.eye(2, 3); s = (np.stack([np.cos(a), np.sin(a), 0 * a], -1) * w[:, None])[:, None] * (1 - .8 * t)[None, :, None]
    V = np.stack([eje - s, eje + s], 2).reshape(-1, 3); i = (np.arange(n)[:, None] * 2 * m + np.arange(m - 1)[None] * 2).ravel(); return malla(f'barba{k}', V, np.stack([i, i + 1, i + 3, i + 2], 1), None, material, 'modelos')


def bosque():
    c = corteza(); h = M('heno'); az = h('ObjectInfo').outputs['Random']; tono = h.rampa(az, [(0, "#6c7a5e"), (.6, "#8b967a"), (1, "#a6a888")]); h.salir(h.mezcla(.45, h('BsdfDiffuse', {'Color': tono}), h('BsdfTranslucent', {'Color': tono})))
    A = [cipres(0, 27., .50, c), cipres(1, 24., .36, c), cipres(2, 30., .58, c), cipres(3, 22., .28, c)]; B = [barba(k, h) for k in range(6)]
    # los de cerca a mano, para que enmarquen; los del fondo al azar, sin taparle el paso al camino
    L = [(-3.1, 7.2, 2, .3, 1.), (3.75, 9.6, 0, 1.9, 1.), (-5.2, 14., 1, 4., 1.05), (2.3, 15.2, 3, .6, 1.), (5.9, 18., 2, 2.2, 1.), (-3.4, 21., 0, 5., 1.), (-7.4, 25., 2, 1., 1.), (.1, 26.5, 1, 3., 1.)]
    while len(L) < 60:
        y = AZAR.uniform(24, 85); x = AZAR.uniform(-.42, .42) * y * 1.1; p, _ = camino(min(y, 44.))
        if abs(x - p[0]) > 1.7 and all(math.hypot(x - q[0], y - q[1]) > 1.8 for q in L): L.append((x, y, AZAR.integers(4), AZAR.uniform(0, 6.3), AZAR.uniform(.8, 1.2)))
    for x, y, k, g, e in L:
        poner(A[k][0], (x, y, 0), (0, 0, g), e); R = Matrix.Rotation(g, 3, 'Z')
        for rama in A[k][1]:
            for _ in range(3 if y < 24 else 2 if y < 45 else 1):
                q = np.array(R @ Vector(rama[AZAR.integers(3, len(rama))])) * e
                if q[2] < 26: poner(B[AZAR.integers(6)], (x + q[0], y + q[1], q[2]), (0, 0, AZAR.uniform(0, 6.3)), np.array([1, 1, AZAR.uniform(.7, 1.7)]) * (1.15 if y < 45 else 1.6))
    # rodillas del ciprés: muñones redondeados que asoman junto a los pies
    def rodilla(u, v): z = v; R = (.13 - .05 * v) * np.sqrt(np.clip(1 - v**5, 0, 1)) * (1 + .16 * np.cos(3 * u + 2 * v) + .10 * np.sin(5 * v + u)) + .12 * np.exp(-v * 5) * (1 - v); return np.stack([R * np.cos(u) + .02 * np.sin(5 * v), R * np.sin(u), z], -1)
    K = malla('rodilla', *rejilla(rodilla, 33, 30, (0, 2 * np.pi), (0, 1)), c, 'modelos')
    for x, y, k, g, e in L[:14]:
        for _ in range(AZAR.integers(4, 9)):
            a, d = AZAR.uniform(0, 6.28), AZAR.uniform(1.0, 2.1); q = (x + d * math.cos(a), y + d * math.sin(a)); p, _ = camino(np.clip(q[1], 1.5, 44.))
            if abs(q[0] - p[0]) > .95: poner(K, (*q, -.12), (AZAR.normal(0, .08), AZAR.normal(0, .08), a), (AZAR.uniform(.6, 1.05),) * 2 + (AZAR.uniform(.28, .62),))


def tablado(m):
    T = [tabla(f'tabla{k}', 1.30, .175, .045, 20 + k, m) for k in range(7)]; viga = tabla('viga', 1.0, .12, .12, 40, m); s = 1.2
    while s < 43:
        p, d = camino(s); g = math.atan2(d[1], d[0]) - math.pi / 2
        if AZAR.uniform() > .035: poner(T[AZAR.integers(7)], (p[0] + AZAR.normal(0, .025), p[1], PISO + AZAR.normal(0, .006)), (AZAR.normal(0, .02), AZAR.normal(0, .012), g + AZAR.normal(0, .025)), (AZAR.uniform(.96, 1.05), 1, 1))
        s += .20
    for s in np.arange(1.2, 43, .95):                          # largueros y pilotes
        p, d = camino(s); q, _ = camino(s + .95); g = math.atan2(q[1] - p[1], q[0] - p[0]); n = np.array([-d[1], d[0]]); c = (p + q) / 2
        for l in (-.48, .48): poner(viga, (*(c + n * l), PISO - .085), (0, 0, g), (1.0, 1, 1))
        if int(round(s / .95)) % 2 == 0:
            for l in (-.56, .56): poner(viga, (*(p + n * l), -.1), (0, math.pi / 2 + AZAR.normal(0, .02), AZAR.uniform(0, 3)), (1.25, 1.05, 1.05))


def farol(lugar, lado, m, fuerza):
    """Farol de aceite: base y tapa de latón viejo, bombilla de vidrio, jaula de alambre y su flama. Cuelga de un gancho en su poste."""
    p, d = camino(lugar); n = np.array([d[1], -d[0]]) * lado; b = np.array([*(p + n * .74), 0]); E = 1.55; punta = b + [*(-n * .36), 2.86]; g = math.atan2(n[1], n[0])
    poste = tabla(f'poste{lugar}', 3.7, .11, .11, int(lugar * 10), m, (60, 7)); poner(poste, b + [0, 0, 1.25], (0, math.pi / 2 + .02 * lado, g)); L = M('laton'); r = L('TexNoise', {'Scale': 22., 'Detail': 4.}).outputs[0]; L.salir(L('BsdfPrincipled', {'Base Color': L.rampa(r, [(.4, "#6b4a24"), (.62, "#2f2a20")]), 'Metallic': .85, 'Roughness': .42}))
    v, c, _ = tubo([b + [*(-n * .02), 2.90], b + [*(-n * .10), 3.05], b + [*(-n * .28), 3.05], punta + [0, 0, .07], punta], [.013] * 5, 9, 40); malla('gancho', v, c, None, L, 'farol'); z0 = punta - [0, 0, .40 * E]; vuelta = lambda perfil: rejilla(lambda u, w: np.stack([np.interp(w, np.linspace(0, 1, len(perfil)), [q[0] for q in perfil]) * np.cos(u), np.interp(w, np.linspace(0, 1, len(perfil)), [q[0] for q in perfil]) * np.sin(u), np.interp(w, np.linspace(0, 1, len(perfil)), [q[1] for q in perfil])], -1) * E + z0, 49, 12 * len(perfil), (0, 2 * np.pi), (0, 1))
    malla('base', *vuelta([(0, 0), (.085, 0), (.092, .012), (.088, .055), (.060, .075), (.045, .085), (.045, .10), (0, .10)]), L, 'farol'); malla('tapa', *vuelta([(.050, .285), (.066, .290), (.060, .315), (.035, .325), (.040, .355), (.018, .375), (0, .378)]), L, 'farol')
    V = M('vidrio'); q = V('LightPath').outputs; V.salir(V.mezcla(V.op('MULTIPLY', V.op('SUBTRACT', 1., q['Is Shadow Ray']), V.op('MULTIPLY', V('Fresnel', {'IOR': 1.45}), .8)), V('BsdfTransparent', {'Color': "#fff2dc"}), V('BsdfGlossy', {'Roughness': .04})), aire=False); malla('bombilla', *vuelta([(.045, .098), (.060, .125), (.072, .165), (.072, .20), (.060, .245), (.050, .288)]), V, 'farol')
    for a in np.arange(4) * math.pi / 2 + .5: u = np.array([math.cos(a), math.sin(a), 0]); v, c, _ = tubo([z0 + E * (u * r_ + [0, 0, h]) for r_, h in ((.088, .03), (.100, .16), (.090, .27), (.058, .31))], [.0045] * 4, 6, 24); malla('alambre', v, c, None, L, 'farol')
    F = M('flama'); F.salir(F('Emission', {'Color': "#ffb04a", 'Strength': 95.}), aire=False); x = esfera('flama', z0 + [0, 0, .165 * E], .032, F, 'farol', 16, (1, 1, 2.3)); x.visible_shadow = False
    l = f.foco(z0 + [0, 0, .17 * E], fuerza, "#ff9a3c", .03); l.data.use_shadow = True; return z0 + [0, 0, .17 * E]


def agua_negra():
    y = lambda v: .6 + 14 * v + 900 * v**6; m = M('agua'); W = m('NewGeometry').outputs['Position']; o = lambda a, d, e: m('TexNoise', {'Vector': m('Mapping', {'Vector': W, 'Scale': e}), 'Scale': a, 'Detail': d}).outputs[0]
    b = m.relieve(m.op('ADD', o(.9, 3., (.8, 1.6, 1.)), m.op('MULTIPLY', o(6., 2., (.7, 1.5, 1.)), .10)), .030); m.salir(m('BsdfPrincipled', {'Base Color': "#04100e", 'Roughness': .025, 'IOR': 1.333, 'Normal': b, 'Specular IOR Level': .5})); malla('agua', *rejilla(lambda u, v: np.stack([(u - .5) * (14 + 1.6 * y(v)), y(v), 0 * u], -1), 60, 160), m, 'agua')
    # lenteja de agua: manchas de hojitas redondas que se juntan donde el agua no corre
    t = np.linspace(0, 2 * np.pi, 9)[:-1]; H = []; n = 26000; x, z = AZAR.uniform(-7, 7, n), 1.2 + 17 * AZAR.uniform(size=n)**1.4; ok = ruido(x * .55, z * .42, octavas=4, semilla=17) + AZAR.normal(0, .09, n) > .10; x, z = x[ok], z[ok]; r = AZAR.uniform(.006, .017, len(x)); P = np.stack([x[:, None] + r[:, None] * np.cos(t), z[:, None] + r[:, None] * np.sin(t), .003 + 0 * x[:, None] + 0 * t], -1).reshape(-1, 3)
    v = M('lenteja'); g = v('TexNoise', {'Vector': v('NewGeometry').outputs['Position'], 'Scale': 40.}).outputs[0]; v.salir(v('BsdfPrincipled', {'Base Color': v.rampa(g, [(.35, "#4d6b22"), (.65, "#93a843")]), 'Roughness': .35})); malla('lenteja', P, np.arange(len(P)).reshape(-1, 8), None, v, 'agua')


def juncos():
    """Matas de junco a los lados, para dar primer plano sin tapar el camino."""
    r = np.random.default_rng(77); J = M('junco'); g = J('ObjectInfo').outputs['Random']; c = J.rampa(g, [(0, "#4d6a2c"), (.6, "#76893d"), (1, "#a59a5c")]); J.salir(J.mezcla(.4, J('BsdfPrincipled', {'Base Color': c, 'Roughness': .4}), J('BsdfTranslucent', {'Color': c}))); S = []
    for k in range(4):
        n = 60; a = r.uniform(0, 6.28, n); q = .16 * np.sqrt(r.uniform(size=n)); base = np.column_stack([q * np.cos(a), q * np.sin(a), 0 * q - .05]); va = np.column_stack([np.cos(a) * r.uniform(.02, .30, n), np.sin(a) * r.uniform(.02, .30, n), np.ones(n)]); S.append(malla(f'junco{k}', *navajas(base, va, r.uniform(.5, 1.25, n), r.uniform(.008, .016, n), np.column_stack([np.cos(a) * .22, np.sin(a) * .22, -.22 * np.ones(n)]), k=7), None, J, 'modelos'))
    for x, y in ((-1.5, 3.9), (-1.95, 4.6), (-1.2, 4.9), (2.15, 5.4), (2.6, 6.1), (-2.5, 9.6), (1.4, 11.5), (2., 12.3), (-3.9, 12.6), (3.6, 13.8), (-2.9, 17.), (4.4, 21.)):
        for _ in range(3): poner(S[r.integers(4)], (x + r.normal(0, .2), y + r.normal(0, .2), 0), (0, 0, r.uniform(0, 6.3)), r.uniform(.6, 1.05))


def niebla(luces):
    """Niebla que se ve donde le pega la luz: delgada arriba, espesa sobre el agua, a jirones."""
    m = M('niebla'); W = m('NewGeometry').outputs['Position']; z = m('SeparateXYZ', {0: W}).outputs[2]; n = m('TexNoise', {'Vector': m('Mapping', {'Vector': W, 'Scale': (.5, .35, 1.3)}), 'Scale': 1., 'Detail': 3.}).outputs[0]
    d = m.op('MULTIPLY', m('MapRange', {0: n, 1: .34, 2: .68, 3: .25, 4: 1.}).outputs[0], m.op('MULTIPLY_ADD', m.op('EXPONENT', m.op('MULTIPLY', z, -.9)), .034, .013)); m.salir(None, m('VolumeScatter', {'Color': "#e9f2ee", 'Density': d, 'Anisotropy': .35}))
    p, c, _ = rejilla(lambda u, v: np.stack([np.sign(u) * 1., v * 0, 0 * u], -1), 2, 2); x0, x1, y0, y1, h = -13., 13., 2.6, 36., 11.
    P = [(x, y, a) for a in (.01, h) for y in (y0, y1) for x in (x0, x1)]; malla('niebla', P, [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)], None, m, 'niebla')


from mathutils import Matrix
MADERA = madera(); tablado(MADERA); luces = [farol(s, l, MADERA, w) for (s, l), w in zip(FAROLES, (80., 170., 210., 300.))]; bosque(); juncos(); agua_negra(); f.sol((-30, 34), .10, "#9fd9d2", 3.)
if f.op.gris: f.sol((-60, 45), 2.5, "#ffffff", 8.)
else: niebla(luces); f.esc.cycles.volume_bounces = 1; f.esc.cycles.max_bounces = 8
coleccion('modelos').hide_render = True
f.terminar()
