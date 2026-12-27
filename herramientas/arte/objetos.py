"""Los objetos de la página, todos de la misma fábrica: el vidrio, el mar, la burbuja, el brillo largo y las luces son los mismos.
«¿Funciona con tu juego?»: el control encendido (sí), la cápsula con su burbuja de luz (con una cápsula) y el candado con la burbuja apagada (no).
«Lo demás lo hace Burbuja»: la brújula con aguja de hoja (camino), los dos eslabones (enlace), la llave con cabeza de hoja y la puerta entreabierta.

    python herramientas/arte/objetos.py                           los siete, en pagina/src/arte
    python herramientas/arte/objetos.py foto 640 camino llave     solo esos; a los cuatro de 320 les basta una foto de 640 (por omisión, 960)
    python herramientas/arte/objetos.py prueba 384 control        prueba chica en <salida>/pruebas
    python herramientas/arte/objetos.py forma 400 candado         la forma en gris por tres lados, lo de adentro y su silueta a 105 px
    python herramientas/arte/objetos.py lamina hoja.png           los siete en fila sobre el agua clara de la página, a 150 y a 96 px
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from comun import *

LADO, TOPE = 480, 40
AGUA = ("#7fd3ee", "#4fb4dc"); MEDIO = "#67c4e5"
TAU = 2 * np.pi
PARED, HUELGO = .050, .008      # grueso del vidrio, y el aire entre el vidrio y el mar
TIBIO = "#ffe3a2"
ESTUDIO = dict(muestras=(96, 640), cielo=("#4fb4dc", "#7fd3ee"), suelo="#5fb6de", apertura=0, relleno=.62)      # la luz de la serie; el suelo va claro para que el vidrio no refleje negro


# ---------- formas: distancias, negativas adentro. `menos` encoge la pieza parejo: con eso salen la pared y el mar ----------
def resta_suave(a, b, k): return -union_suave(-a, b, k)      # a sin b


def cojin(m, y, fondo, p, escala):
    """Pieza abombada: m va de 0 al centro a 1 en la orilla; fondo, la mitad del grueso."""
    return ((np.abs(m)**p + np.abs(y / fondo)**p)**(1 / p) - 1) * escala


def huso(x, z, a, b, ra, rb):
    """0 en la línea de a hasta b y 1 en la orilla: dos círculos, de radios ra y rb, unidos por rectas que los tocan sin quiebre."""
    dx, dz = b[0] - a[0], b[1] - a[1]; l = math.hypot(dx, dz); px, pz = x - a[0], z - a[1]
    u, v = np.abs(px * dz - pz * dx) / l, (px * dx + pz * dz) / l; q = (ra - rb) / l; c = math.sqrt(1 - q * q); k = v * c - u * q
    d = np.where(k < 0, np.hypot(u, v) - ra, np.where(k > c * l, np.hypot(u, v - l) - rb, u * c + v * q - ra))
    return 1 + d / (ra + (rb - ra) * suave(0, c * l, k))      # el radio cambia sin esquinas: un quiebre aquí parte el brillo


def superficie(nombre, f, caja, paso, material, mover, invertir=False):
    P, C, _ = isosuperficie(f, caja, paso); e = 1e-3
    for _ in range(2):   # cada punto, exacto sobre la forma: el vidrio delata cualquier escalón
        v = f(*P.T); g = np.stack([f(*(P + e * np.eye(3)[i]).T) - f(*(P - e * np.eye(3)[i]).T) for i in range(3)], 1) / (2 * e)
        P = P - np.clip(v / np.maximum((g**2).sum(1), 1e-6), -paso, paso)[:, None] * g
    o = cerrada(nombre, mover(P), C, None, material)
    if invertir: o.data.flip_normals()
    return o


def girado(nombre, perfil, material, mover, n=96, lados=120):
    """Pieza de torno sobre la cara: perfil [(radio, cuánto sale hacia la cámara), ...]."""
    p = np.array(perfil, float); t = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T))]; q = curva(np.column_stack([t, p]), np.linspace(0, t[-1], n)); q[[0, -1], 0] = 0
    i = lambda v: np.round(v * (n - 1)).astype(int)
    return cerrada(nombre, *(lambda P, C, U: (mover(P), C, U))(*rejilla(lambda u, v: np.stack([q[i(v), 0] * np.cos(u * TAU), -q[i(v), 1], q[i(v), 0] * np.sin(u * TAU)], -1), lados + 1, n)), material)


# ---------- materiales: la receta de la cápsula ----------
def tenue(m, cuanto):
    """Cuánto tiñe el agua o el vidrio por dentro: completo en la primera pasada, y un quinto en los rebotes. Si no, lo que da muchas vueltas llega casi negro, y sobre el agua se ve como una mancha café."""
    return m.op('MULTIPLY', cuanto, m('MapRange', {0: m('LightPath').outputs['Ray Depth'], 1: 4., 2: 5., 3: 1., 4: .2}).outputs[0])


def vidrio(orilla=.85, filo=5., dentro=0., abajo=0.):
    """El vidrio de afuera, con la orilla encendida (así se lee sobre el agua clara), y el de adentro. filo: mientras más bajo, más ancha la orilla;
    dentro: cuánto se enciende la orilla de la cara de adentro, donde la luz se queda dando vueltas y saldría negra;
    abajo: cuánto más se enciende la orilla en la mitad de abajo, donde el agua de atrás es más parecida."""
    def cara(nombre, k, p):
        m = agua(nombre, "#8fdcf8", 1.9, indice=1.47, sombra=.95); d = next(n for n in m.a.nodes if n.type == 'VOLUME_ABSORPTION').inputs['Density']; m.poner(d, tenue(m, 1.9))
        if k:
            x = next(n for n in m.a.nodes if n.type == 'OUTPUT_MATERIAL').inputs['Surface']; f = m('LayerWeight', {'Blend': .5}).outputs['Facing']
            m.poner(x, m.suma(x.links[0].from_socket, m('Emission', {'Color': "#e2fbff", 'Strength': m.op('MULTIPLY', m.op('POWER', f, p), k if not abajo else m('MapRange', {0: m('SeparateXYZ', {0: m('NewGeometry').outputs['Position']}).outputs[2], 1: .1, 2: -.35, 3: k, 4: k + abajo}).outputs[0])})))
        return m
    return cara('canto', orilla, filo), cara('vidrio', dentro, 3.)


def desde(m, centro, radio):
    """Distancia al centro de una pieza: 0 en medio, 1 en su orilla."""
    return m.op('DIVIDE', m('VectorMath', {0: m('NewGeometry').outputs['Position'], 1: centro}, operation='DISTANCE').outputs['Value'], radio)


def opalo(centro, radio, brillito):
    """Vidrio lechoso con una luz cálida adentro: casi blanco en medio, y en la orilla deja pasar el mar. brillito: dónde le pega la luz de arriba."""
    # los colores van hondos en la orilla: el revelado aplasta lo muy claro, y con tonos parecidos saldría una pastilla plana
    m = Mat('opalo'); d = desde(m, centro, radio); tono = m.rampa(d, [(0, (1, .99, .85)), (.45, (1, .87, .46)), (.78, (1, .68, .15)), (1, (1, .52, .03))])
    luz = m('Emission', {'Color': tono, 'Strength': m('MapRange', {0: d, 1: 0., 2: 1., 3: 4.2, 4: 1.3}).outputs[0]})
    luz = m.suma(luz, m('Emission', {'Color': (1, 1, 1), 'Strength': m('MapRange', {0: desde(m, brillito, .030), 1: .45, 2: 1., 3: 5., 4: 0.}, interpolation_type='SMOOTHSTEP').outputs[0]}))
    velo = m.mezcla(m('MapRange', {0: d, 1: .75, 2: 1.05, 3: 0., 4: .35}).outputs[0], luz, m('BsdfTransparent'))
    return m.salir(m.mezcla(m.op('MULTIPLY', m('Fresnel', {'IOR': 1.45}), .9), velo, m('BsdfGlossy', {'Roughness': .04})))


def mar(tonos, alto=(-.85, .0), red=.30, celda=7.5, luz=.30, absorbe="#14b4e2", hondo=1.5, guarda="#19c4ee", tinte=None, panza=0.):
    """Agua que guarda luz: sus tonos de abajo arriba, con la red del sol. tinte: de qué color deja pasar lo de atrás, también de abajo arriba.
    panza: cuánto se oscurece donde la superficie mira hacia abajo; eso le da grueso."""
    m = Mat('mar'); v = m('BsdfPrincipled', {'Base Color': (1, 1, 1), 'Transmission Weight': 1., 'Roughness': 0., 'IOR': 1.333}); g = m('NewGeometry').outputs; z = m('SeparateXYZ', {0: g['Position']}).outputs[2]
    x = m.mezcla(m.op('MULTIPLY', m('LightPath').outputs['Is Shadow Ray'], .9), v, m('BsdfTransparent')); fuerza = luz
    if red:
        w = m('TexVoronoi', {'Vector': m('Mapping', {'Vector': m.color(.22, g['Position'], m('TexNoise', {'Vector': g['Position'], 'Scale': 4.}).outputs[1]), 'Scale': (1., .6, 1.7)}), 'Scale': celda}, feature='DISTANCE_TO_EDGE').outputs[0]
        fuerza = m.op('ADD', luz, m.op('MULTIPLY', m('MapRange', {0: w, 1: .16, 2: .0, 3: 0., 4: red}).outputs[0], m('MapRange', {0: z, 1: -.55, 2: -.05}).outputs[0]))
    sube = m('MapRange', {0: z, 1: alto[0], 2: alto[1]}).outputs[0]; tono = m.rampa(sube, tonos)
    if tinte: m.poner(v.inputs['Base Color'], m.rampa(sube, tinte))
    if panza: fuerza = m.op('MULTIPLY', fuerza, m('MapRange', {0: m('SeparateXYZ', {0: g['Normal']}).outputs[2], 1: .15, 2: -.85, 3: 1., 4: 1. - panza}, interpolation_type='SMOOTHSTEP').outputs[0])
    x = m.suma(x, m('Emission', {'Color': tono, 'Strength': m.op('MULTIPLY', m.op('SUBTRACT', 1., g['Backfacing']), fuerza)}))
    return m.salir(x, m.suma(m('VolumeAbsorption', {'Color': absorbe, 'Density': tenue(m, hondo)}), m('Emission', {'Color': guarda, 'Strength': .05})))


def burbuja(c, r, chispa=(1., .72, .30), fuerza=14.):
    """La burbuja que da la respuesta: con su chispa cálida, o vacía. chispa: su color, contando lo que le quita el agua que tenga enfrente."""
    from faro import pompa
    esfera('burbuja', c, r, pompa('burbuja', 1., canto=1.), n=96)
    if chispa is None: esfera('vacio', c, r * .985, vacio(), n=64); return
    m = Mat('chispa'); directa = m.op('LESS_THAN', m('LightPath').outputs['Glossy Depth'], .5)      # se ve una sola vez, no repetida en las paredes
    esfera('chispa', c, .044, m.salir(m.mezcla(directa, m('BsdfTransparent'), m('Emission', {'Color': chispa, 'Strength': fuerza}))), n=32)


def vacio():
    """Aire quieto adentro del mar: más claro que el agua, y más claro abajo, por donde le entra la luz."""
    m = Mat('vacio'); z = m('SeparateXYZ', {0: m('NewGeometry').outputs['Normal']}).outputs[2]; k = m('MapRange', {0: z, 1: -.9, 2: .9, 3: .30, 4: .10}).outputs[0]
    k = m.op('ADD', k, m.op('MULTIPLY', m.op('POWER', m('LayerWeight', {'Blend': .5}).outputs['Facing'], 5.), 2.2))      # la dibuja su aro
    frente = m.op('SUBTRACT', 1., m('NewGeometry').outputs['Backfacing']); return m.salir(m.suma(m('BsdfTransparent'), m('Emission', {'Color': "#9fe2fb", 'Strength': m.op('MULTIPLY', frente, k)})))


def derrama(s, *luces):
    """Lo encendido tiñe el mar de alrededor. luces: (centro, radio, fuerza); se apunta dónde caen en la foto, y acabar() las pone."""
    from bpy_extras.object_utils import world_to_camera_view as cae
    bpy.context.view_layer.update(); r = SALIDA / 'crudo' / f'{s.nombre}-halos.npy'; r.parent.mkdir(parents=True, exist_ok=True)
    np.save(r, [(p[0], 1 - p[1], q, f) for c, q, f in luces for p in [cae(s.esc, s.camara, Vector(c))]])


def burbujitas(lista):
    b = Mat('aire'); q = b('LayerWeight', {'Blend': .5}).outputs['Facing']; b.salir(b.suma(b('BsdfTransparent'), b('Emission', {'Color': "#e6fdff", 'Strength': b.op('ADD', .05, b.op('MULTIPLY', b.op('POWER', q, 3.), .9))})))
    for p, t in lista: esfera('aire', p, t, b, n=24)


def reflejo(f, nu, fuerza, dibujo):
    """Lámina de luz f(u, v) que solo se ve en la primera cara del vidrio: adentro no se repite, y no quedan puntos sueltos."""
    U, V = texeles(256, 64); m = Mat('reflejo'); p = m('LightPath').outputs; primera = m.op('MULTIPLY', m.op('LESS_THAN', p['Transmission Depth'], .5), m.op('LESS_THAN', p['Glossy Depth'], 1.5))
    m.salir(m('Emission', {'Color': m.foto(imagen('reflejo', dibujo(U, V)[..., None] * np.ones(3))), 'Strength': m.op('MULTIPLY', primera, fuerza)}))
    o = malla('reflejo', *rejilla(f, nu, 5), material=m, en='luz')
    for k in ('camera', 'diffuse', 'transmission', 'shadow'): setattr(o, 'visible_' + k, False)


def brillo_curvo(de=176, a=98, abre=.62, ancho=.13, fuerza=20.):
    """El brillo largo de lo que no es recto: un arco de luz que cada pieza refleja como una línea pegada a su contorno, arriba a la izquierda.
    de, a: por dónde va (grados, 90 es arriba); abre: qué tan cerca de la orilla cae (1, en la orilla misma)."""
    def f(u, v):
        g = np.radians(de + (a - de) * u); n = np.clip(abre + (v - .5) * ancho, 0, .98); k = np.sqrt(1 - n * n)      # hacia dónde mira el vidrio ahí
        return 6 * np.stack([2 * k * n * np.cos(g), 1 - 2 * k * k, 2 * k * n * np.sin(g)], -1)
    reflejo(f, 60, fuerza, lambda U, V: suave(0, .35, U) * suave(1, .55, U) * suave(0, .4, V) * suave(1, .6, V))


def trazo(f, nu, fuerza=1.6):
    """Brillo pegado a una curva: f(u, v) es una tira apenas afuera de la pieza, con v de -1 a 1 a lo ancho; se apaga en las puntas y en sus orillas."""
    U, V = texeles(256, 32); m = Mat('trazo'); d = suave(0, .40, U) * suave(1, .60, U) * suave(1, .25, np.abs(2 * V - 1))
    m.salir(m.mezcla(m.foto(imagen('trazo', d[..., None] * np.ones(3), dato=True)), m('BsdfTransparent'), m('Emission', {'Color': "#f4fcff", 'Strength': fuerza})))
    o = malla('trazo', *rejilla(lambda u, v: f(u, 2 * v - 1), nu, 5), material=m)
    for k in ('glossy', 'diffuse', 'shadow'): setattr(o, 'visible_' + k, False)


def montar(s):
    """La cámara de la serie. Las lámparas del estudio se apagan: en el vidrio cada una deja su punto claro, y aquí la luz la ponen el cielo, lo encendido y un brillo largo."""
    s.encuadre(6, 12, (0, 0), 2.62)
    c = s.esc.cycles; c.max_bounces = c.glossy_bounces = c.transmission_bounces = 32      # la luz que da vueltas en la pared cuenta como reflejo: con los cuatro de costumbre se corta y deja rayas negras
    for o in s.esc.objects:
        if o.type == 'LIGHT': o.hide_render = not (getattr(s, 'soleado', False) and o in (s.sol, s.contraluz))


# ---------- la cápsula ----------
def capsula(s):
    L, R, inclina = .66, .560, -33.; eje = girar(np.array([1., 0, 0]), y=inclina); nivel = -.045
    def torno(nombre, radio, material, invertir=False, collar=0.):
        def f(u, v):
            t = v * 2 - 1; q = np.abs(t); recto = .50; ang = np.clip((q - recto) / (1 - recto), 0, 1) * np.pi / 2
            x = np.sign(t) * np.where(q < recto, q / recto * L, L + radio * np.sin(ang)); r = np.where(q < recto, radio, radio * np.cos(ang))
            r = r + collar * (suave(-.10, -.085, x) * suave(.10, .085, x)); return girar(np.stack([x, r * np.cos(u * TAU), r * np.sin(u * TAU)], -1), y=inclina)
        o = cerrada(nombre, *rejilla(f, 200, 420), material)
        if invertir: o.data.flip_normals()
    canto, dentro = vidrio(); torno('fuera', R, canto, collar=.022); torno('dentro', R - PARED, dentro, invertir=True)
    ri = R - PARED - HUELGO
    def lleno(x, y, z):
        q = x * eje[0] + z * eje[2]; t = np.clip(q, -L, L); caps = np.sqrt((x - t * eje[0])**2 + y**2 + (z - t * eje[2])**2) - ri
        ola = nivel + .030 * np.sin(x * 5.2 + 1.2 * y + .5) + .014 * np.sin(x * 11 - 5 * y) + .040 * np.exp(caps / .035)
        a, b = caps, z - ola; k = .03; h = np.clip(.5 + .5 * (a - b) / k, 0, 1); return b * (1 - h) + a * h + k * h * (1 - h)
    P, C, _ = isosuperficie(lleno, ((-1.3, -.6, -1.0), (1.3, .6, .35)), .0095)
    malla('mar', P, C, None, mar([(0, "#0a78b8"), (.45, "#0fa8d2"), (.85, "#2cd8e0"), (1, "#9ffbe8")]))   # turquesa claro bajo la superficie, hondo abajo
    luz = np.array([.40, -.02, .345]); burbuja(luz, .255)
    burbujitas([((-.42, -.10, -.30), .060), ((-.30, .05, -.16), .034), ((-.56, -.12, -.44), .040), ((-.18, -.20, -.33), .026), ((-.66, 0, -.22), .028), ((-.02, -.16, -.17), .022), ((-.74, -.05, -.52), .022)])
    # sus dos brillos: el largo, una tira paralela a la cápsula, y el corto de abajo
    d = np.array([-.54, .13, .83]); lado = np.cross(d, eje)
    reflejo(lambda u, v: d * 5 + (u - .5)[..., None] * 5.6 * eje + (v - .5)[..., None] * lado, 2, 7., lambda U, V: suave(0, .12, U) * suave(1, .75, U) * suave(0, .35, V) * suave(1, .65, V))
    l = np.array([-4.6, -2., 3.6]); x = np.cross([0, 0, 1.], l); x /= np.linalg.norm(x); y = np.cross(l, x) / np.linalg.norm(l)
    reflejo(lambda u, v: l + (u - .5)[..., None] * 1.0 * x + (v - .5)[..., None] * 2.6 * y, 2, 18., lambda U, V: suave(1., .80, np.hypot(2 * U - 1, 2 * V - 1)))
    montar(s); derrama(s, (luz, .135, .42))


# ---------- el control ----------
PALANCAS = ((-.62, .22), (.30, -.12)); CRUZ = (-.30, -.12); BOTONES = (.62, .22); CENTRO = (0., .29)


def control(s):
    mover = lambda P: girar(np.asarray(P, float) + [0, 0, .06], x=-27, y=-10)
    fondo = lambda x, z: .285 + .045 * suave(.45, 1., np.abs(x)) * suave(.3, -.5, z)
    def cuerpo(x, y, z, menos=0.):
        x_ = np.abs(x); t = fondo(x, z) - menos; r = lambda q: q - menos
        a = cojin(huso(x_, z, (0, .165), (.56, .165), r(.515), r(.515)), y, t, 2.5, r(.515)); b = cojin(huso(x_, z, (.62, .165), (.84, -.53), r(.515), r(.30)), y, t, 2.5, r(.40))
        return union_suave(a, b, .16)
    def cara(x, z):
        """Qué tan adelante está la cara en ese punto."""
        lo, hi = -.6, 0.
        for _ in range(40): y = (lo + hi) / 2; lo, hi = (lo, y) if cuerpo(np.array(x), np.array(y), np.array(z)) < 0 else (y, hi)
        return lo
    hoyos = [(x, z, cara(x, z)) for x, z in PALANCAS]; R, hunde = .205, .060; bola = (R * R + hunde * hunde) / (2 * hunde)
    def lleno(x, y, z, menos=0.):
        f = cuerpo(x, y, z, menos)
        for a, b, c in hoyos: f = resta_suave(f, np.sqrt((x - a)**2 + (z - b)**2 + (y - c + bola - hunde)**2) - bola - menos, .05)
        return f
    caja = ((-1.3, -.5, -.95), (1.3, .5, .85)); canto, dentro = vidrio(1., 3.6, .3, .32)
    superficie('fuera', lleno, caja, .0095, canto, mover); superficie('dentro', lambda *p: lleno(*p, PARED), caja, .0095, dentro, mover, invertir=True)
    c = np.array([CENTRO[0], cara(*CENTRO) + .235, CENTRO[1]]); rb = .205
    superficie('mar', lambda *p: lleno(*p, PARED + HUELGO), caja, .0095,
               mar([(0, "#a4f03c"), (.34, "#84e858"), (.62, "#1fd2ac"), (1, "#0a98b4")], alto=(-.70, .46), red=.07, celda=3.8, luz=.62, absorbe="#7ff0d0", hondo=.3, guarda="#8ff0b0",
                   tinte=[(0, "#d4f23c"), (.36, "#a8ec60"), (.66, "#5fe0d0"), (1, "#5cc8dc")], panza=.38), mover)
    burbuja(mover(c), rb, (1., .42, .14), 36.)
    for a, b, y in hoyos:
        d_ = mover([a, y, b]); azul = Mat('azul'); r = desde(azul, d_, .17)      # hundida en medio, para el dedo, con el aro claro
        azul.salir(azul('BsdfPrincipled', {'Base Color': "#0a3684", 'Roughness': .16, 'IOR': 1.47, 'Coat Weight': 1., 'Coat Roughness': .03, 'Emission Color': azul.rampa(r, [(0, "#06266c"), (.50, "#0a3a96"), (.80, "#4c9af4"), (.92, "#2f7ee0"), (1, "#0d459e")]), 'Emission Strength': .46}))
        girado('palanca', [(0, .012), (.04, .016), (.08, .034), (.112, .062), (.136, .074), (.156, .060), (.160, .034), (.135, .006), (.08, -.02), (.07, -.055), (0, -.06)], azul, lambda P: mover(P + [a, y, b]))
    botones = []
    for i in range(4):
        a, b = BOTONES[0] + .148 * math.cos(i * TAU / 4), BOTONES[1] + .148 * math.sin(i * TAU / 4); y = cara(a, b); botones.append(mover([a, y - .04, b]))
        girado('boton', [(0, .066), (.04, .060), (.072, .040), (.088, .008), (.088, -.02), (.05, -.03), (0, -.03)], opalo(mover([a, y - .066, b]), .108, mover([a - .040, y - .045, b + .046])), lambda P: mover(P + [a, y, b]))
    y = cara(*CRUZ); cruz_ = mover([CRUZ[0], y - .04, CRUZ[1]])
    def cruz(x, y, z):
        barra = lambda u, v: np.hypot(np.clip(np.abs(u) - .150, 0, None), np.clip(np.abs(v) - .026, 0, None)) - .045
        d = union_suave(barra(x, z), barra(z, x), .05); return np.sqrt(np.clip(d + .045, 0, None)**2 + (y * 1.35)**2) - .045
    superficie('cruz', cruz, ((-.26, -.1, -.26), (.26, .1, .26)), .006, opalo(cruz_, .225, mover([CRUZ[0] - .022, y - .044, CRUZ[1] + .145])), lambda P: mover(P + [CRUZ[0], y - .008, CRUZ[1]]))
    burbujitas([(mover(p), r) for p, r in [((-.86, -.12, -.42), .044), ((-.76, -.16, -.24), .028), ((.88, -.10, -.36), .036), ((.78, -.14, -.52), .024), ((.02, -.18, -.12), .026), ((-.92, -.10, -.02), .022), ((.95, -.10, -.08), .026)]])
    brillo_curvo(170, 104, .66, .16, 18.); brillo_curvo(-125, -55, .54, .18, 6.)      # el largo, y uno suave en la punta de las empuñaduras
    montar(s); derrama(s, (mover(c), .11, .42), (cruz_, .075, .34), *((b, .046, .34) for b in botones))


# ---------- el candado ----------
def candado(s):
    E = 1.10; mover = lambda P: girar(girar(E * np.asarray(P, float) + [0, 0, -.326], z=18), x=6, y=6)
    A, B, T = .75, .675, .30; pata, grueso, dobla, baja = .348, .122, .76, .42       # arco: dónde caen las patas, su radio, dónde empieza a doblar y hasta dónde entran
    def cuerpo(x, y, z, menos=0.): return cojin((np.abs(x / (A - menos))**3.6 + np.abs(z / (B - menos))**3.6)**(1 / 3.6), y, T - menos, 2.9, B)
    def arco(x, y, z, r, abajo):
        """El aro grueso: media vuelta arriba y dos patas derechas."""
        d = np.where(z > dobla, np.hypot(np.hypot(x, z - dobla) - pata, y), np.sqrt((np.abs(x) - pata)**2 + y**2 + np.clip(abajo - z, 0, None)**2)); return d - r
    caja = ((-.85, -.4, -.8), (.85, .4, .8)); canto, dentro = vidrio(.9, 3., .45)
    superficie('fuera', cuerpo, caja, .0085, canto, mover); superficie('dentro', lambda *p: cuerpo(*p, PARED), caja, .0085, dentro, mover, invertir=True)
    superficie('mar', lambda *p: cuerpo(*p, PARED + HUELGO), caja, .0085,
               mar([(0, "#04163c"), (.5, "#07306a"), (1, "#0b5c9e")], alto=(-1.0, .36), red=0, luz=.55, absorbe="#1a70b0", hondo=1.8, guarda="#0b5c9e",
                   tinte=[(0, "#1f4f8c"), (.5, "#4a8cc8"), (1, "#86c4ee")]), mover)
    # el arco, de vidrio lechoso: en medio deja ver el agua de atrás y en sus orillas es casi blanco
    leche = Mat('leche'); q = leche('LayerWeight', {'Blend': .5}).outputs['Facing']; cero = mover([0, 0, 0])
    z = leche('VectorMath', {0: leche('VectorMath', {0: leche('NewGeometry').outputs['Position'], 1: cero}, operation='SUBTRACT'), 1: (mover([0, 0, 1]) - cero) / E**2}, operation='DOT_PRODUCT').outputs['Value']      # la altura en el candado, sin su inclinación
    tramo = lambda a, b, c, d: leche('MapRange', {0: z, 1: a, 2: b, 3: c, 4: d}).outputs[0]
    hunde = leche.op('ADD', leche.op('MULTIPLY', tramo(.25, .58, 0., .52), tramo(.56, .60, 1., 0.)), tramo(.63, .665, 0., 1.)).outputs[0]
    lleno = leche('BsdfPrincipled', {'Base Color': leche.color(hunde, "#58aee6", "#eafaff"), 'Roughness': .14, 'Emission Color': leche.rampa(q, [(0, "#a8dcf4"), (.40, "#c4eafa"), (.70, "#ffffff"), (1, "#ffffff")]), 'Emission Strength': leche('MapRange', {0: q, 1: .4, 2: .9, 3: .72, 4: 1.1}).outputs[0]})
    leche.salir(leche.mezcla(leche.op('MULTIPLY', hunde, leche('MapRange', {0: q, 1: .25, 2: .75, 3: .50, 4: .97}).outputs[0]), leche('BsdfTransparent'), lleno))      # las patas se pierden en lo hondo
    # va en dos partes: en el grueso del vidrio no hay pata, y la de arriba solo se ve de frente, porque el vidrio la doblaría en otro collar
    superficie('patas', lambda x, y, z: np.maximum(arco(x, y, z, grueso, baja), z - .605), ((-.7, -.3, .2), (.7, .3, .7)), .0075, leche, mover)
    arriba = superficie('arco', lambda x, y, z: np.maximum(arco(x, y, z, grueso, baja), .632 - z), ((-.7, -.3, .5), (.7, .3, 1.36)), .0075, leche, mover); arriba.visible_transmission = arriba.visible_glossy = False
    def orilla(x, y, z):
        """Un anillo por pata, justo donde entra: sigue la curva del cuerpo y sale parejo por todos lados."""
        h = 1e-3; g = np.sqrt(sum((cuerpo(x + h * a, y + h * b, z + h * c) - cuerpo(x - h * a, y - h * b, z - h * c))**2 for a, b, c in np.eye(3))) / (2 * h)
        return np.hypot(arco(x, y, z, grueso, baja) - .004, cuerpo(x, y, z) / np.maximum(g, .3) - .008) - .0125
    ve = girar([0., -math.cos(math.radians(12)), math.sin(math.radians(12))], z=-18)      # hacia dónde queda la cámara, visto desde el candado
    anillo = Mat('anillo'); g = anillo('NewGeometry').outputs['Position']; frente = [anillo('VectorMath', {0: anillo('VectorMath', {0: g, 1: mover([x, 0, .655])}, operation='SUBTRACT'), 1: mover(ve) - mover([0, 0, 0])}, operation='DOT_PRODUCT').outputs['Value'] for x in (-pata, pata)]
    lado = anillo.op('GREATER_THAN', anillo('SeparateXYZ', {0: g}).outputs[0], float(mover([0, 0, .655])[0])); cerca = anillo.op('ADD', anillo.op('MULTIPLY', frente[1], lado), anillo.op('MULTIPLY', frente[0], anillo.op('SUBTRACT', 1., lado)))
    anillo.salir(anillo.mezcla(anillo('MapRange', {0: cerca, 1: -.02, 2: .02}).outputs[0], anillo('BsdfTransparent'), anillo('BsdfPrincipled', {'Base Color': "#eafaff", 'Roughness': .2, 'Emission Color': "#e6f8ff", 'Emission Strength': .75})))      # solo su mitad de enfrente: la de atrás, a través de la pata, se vería como otro aro
    aro = superficie('anillo', orilla, ((-.55, -.2, .5), (.55, .2, .75)), .004, anillo, mover); aro.visible_transmission = aro.visible_glossy = False      # y sin sus copias en el vidrio
    def linea(u, v):      # el brillo del arco: sube por la pata izquierda y recorre la curva por fuera
        t = u * 1.22 - .14; g = np.pi - 2.65 * np.clip(t, 0, None); a = np.radians(42 + 5.5 * v)[..., None]
        eje = np.stack([pata * np.cos(g), 0 * g, dobla + np.where(t < 0, t, pata * np.sin(g))], -1); va = np.stack([np.where(t < 0, 0, np.sin(g)), 0 * g, np.where(t < 0, 1, -np.cos(g))], -1)
        f = ve - (va @ ve)[..., None] * va; f /= np.linalg.norm(f, axis=-1, keepdims=True); return mover(eje + (grueso + .003) * (np.cos(a) * f + np.sin(a) * np.cross(f, va)))
    trazo(linea, 90)
    def largo(u, v):      # el brillo largo de la serie: dobla la esquina de arriba y baja pegado a la pared
        g = np.radians(191 - 63 * u); m = .868 + .027 * v; q = m / (np.abs(np.cos(g))**3.6 + np.abs(np.sin(g))**3.6)**(1 / 3.6)
        return mover(np.stack([A * q * np.cos(g), -T * (1 - m**2.9)**(1 / 2.9) - .003, B * q * np.sin(g)], -1))
    trazo(largo, 60, 1.3)
    ojo, rb = np.array([0, -.04, .08]), .198; burbuja(mover(ojo), rb * E, None)
    def luna(u, v): a = np.radians(162 - 50 * u); r = .80 + .055 * v; return mover(ojo + (rb + .004) * np.stack([r * np.cos(a), -np.sqrt(1 - r * r), r * np.sin(a)], -1))
    trazo(luna, 30, 1.1)
    def ranura(u, v):      # va pegada al mar por fuera: con agua enfrente se aclara, y en chico se pierde. Corrida un poco, para que desde la cámara quede justo bajo la burbuja, que está más al fondo
        a = u * TAU; x, z = -.052 + v * .066 * np.cos(a), -.228 + v * (.066 * np.sin(a) + .085 * np.tanh(30 * np.sin(a))); q = PARED + HUELGO / 2
        m = (np.abs(x / (A - q))**3.6 + np.abs(z / (B - q))**3.6)**(1 / 3.6); return mover(np.stack([x, -(T - q) * (1 - m**2.9)**(1 / 2.9), z], -1))
    malla('ranura', *rejilla(ranura, 241, 12), material=brillo('ranura', "#041a42"))
    burbujitas([(mover(p), r) for p, r in [((-.42, -.17, .20), .038), ((-.52, -.13, .06), .023), ((.47, -.15, .12), .028)]])
    montar(s)


# ---------- «Lo demás lo hace Burbuja»: piezas que comparten la brújula, los eslabones, la llave y la puerta ----------
def vaso(f, caja, mover, agua, pared=PARED, orilla=(1., 3.6, .3, .32), paso=.0095):
    """Una pieza hueca de la serie: vidrio por fuera, vidrio por dentro y agua hasta la pared. f(x, y, z, menos): su distancia."""
    canto, dentro = vidrio(*orilla); superficie('fuera', f, caja, paso, canto, mover)
    superficie('dentro', lambda *p: f(*p, pared), caja, paso, dentro, mover, invertir=True)
    superficie('mar', lambda *p: f(*p, pared + HUELGO), caja, paso, agua, mover)


def placa(d, y, t, r):
    """Le da grueso a un dibujo plano: d, su distancia en la cara; t, la mitad del grueso; r, qué tan redondo el canto."""
    a, b = d + r, np.abs(y) - t + r; return np.hypot(np.clip(a, 0, None), np.clip(b, 0, None)) + np.minimum(np.maximum(a, b), 0) - r


def recuadro(x, z, a, b, r):
    p, q = np.abs(x) - a + r, np.abs(z) - b + r; return np.hypot(np.clip(p, 0, None), np.clip(q, 0, None)) + np.minimum(np.maximum(p, q), 0) - r


def hoja(s, mover, largo, ancho, forma, pares, dientes=0., sube=.62, dobla=.34, gira=0., tonos=("#4fae14", "#7fd21c", "#b4ec38"), luz=(1, 1, 1)):
    """Una hoja de verdad, en el plano de la cara, del pecíolo (z=0) a la punta. forma: (p, q), qué tan pronto se ensancha y se afina.
    Con dientes, cada vena de lado termina en el suyo, que apunta hacia la punta, y entre ellos hay otros más chicos (abedul); sin ellos, la orilla es lisa y ondula (laurel).
    luz: la que la atraviesa, contando lo que le quitan el agua y el vidrio de enfrente."""
    p, q = forma; alto = p / (p + q); paso = largo * .86 / pares
    medio = lambda t: ancho * (np.clip(t, 0, 1) / alto)**p * (np.clip(1 - t, 0, 1) / (1 - alto))**q
    def lugar(t, k): w = medio(t) * np.abs(k); return (t * largo - sube * w - .30 * w * w / ancho) / paso + np.where(k > 0, .28, 0.)
    def orilla(t, k):
        i = lugar(t, np.sign(k)); sierra = (i % 1)**1.4 + .45 * (i * 3 % 1)**1.4
        return medio(t) + suave(.02, .12, t) * suave(1, .90, t) * (dientes * sierra if dientes else .035 * ancho * ruido(t * 7 + np.where(k > 0, 11., 37.), octavas=2, semilla=3))
    def venas(t, k):
        w = medio(t) * np.abs(k); i = lugar(t, k); d = np.abs(i - np.clip(np.round(i), 1, pares)) * paso * .8
        centro = np.exp(-(w / (.024 * largo * (1.12 - t)))**2); lado = np.exp(-(d / (.0115 * largo * (1.2 - .8 * np.abs(k))))**2) * (1 if dientes else 1 - suave(.80, .97, np.abs(k)))
        return w, i, d, centro, lado
    def cara(u, v):
        k, t = 2 * u - 1, v; w, i, d, centro, lado = venas(t, k); x = k * (medio(t) + (orilla(t, k) - medio(t)) * np.abs(k)**3)
        y = dobla * np.abs(x) + .10 * largo * (t - .5)**2 * 4 * .5 - .10 * ancho * (1 - np.exp(-(d / (.05 * largo))**2)) * np.sin(np.pi * np.abs(k))      # doblada por la vena de en medio, y abombada entre vena y vena
        c, n = np.cos(np.radians(gira) * (t - .5)), np.sin(np.radians(gira) * (t - .5)); return mover(np.stack([c * x - n * y, n * x + c * y, t * largo], -1))
    U, V = texeles(1024, 1536); k, t = 2 * U - 1, V; w, i, d, centro, lado = venas(t, k); x, z = k * medio(t) / largo, t; n = ruido(x * 9, z * 9, octavas=3, semilla=2)
    a, b, _ = celdas(i * 3.2 + np.sign(k) * 40, w / largo * 26 + .5 * n, semilla=3); red = np.exp(-((b - a) / .16)**2)      # la red entre vena y vena
    vena = np.clip(centro + .9 * lado + .30 * red, 0, 1); fondo = .45 + .30 * n + .35 * (t - .5) - .22 * np.exp(-(d / (.03 * largo))**2) * (1 - lado)
    color = mezclar(rampa(fondo, [(0, tonos[0]), (.5, tonos[1]), (1, tonos[2])]), "#eaffb0", .85 * vena)
    pasa = mezclar(rampa(fondo + .15 * np.abs(k), [(0, "#3a9c00"), (.5, "#84dc08"), (1, "#ccfa30")]), "#f0ffb0", .75 * vena) * (1 - .38 * suave(.02, -.02, k))[..., None] * np.array(luz)      # un lado mira a la luz y el otro no
    m = petalo('hoja', imagen('hoja', np.clip(color, 0, 1)), .5, luz=imagen('hoja-luz', np.clip(pasa, 0, 1)), aspero=.4, brillo=.25)
    sale = next(q for q in m.a.nodes if q.type == 'OUTPUT_MATERIAL').inputs['Surface']; m.poner(sale, m.suma(sale.links[0].from_socket, m('Emission', {'Color': m.foto(imagen('hoja-brilla', pasa)), 'Strength': 1.})))
    o = malla('hoja', *rejilla(cara, 160, 900), material=m); al_sol(s, o); return cara


def al_sol(s, *cosas):
    """El sol y el contraluz del estudio, solo para lo que va adentro: en el vidrio dejarían su punto claro."""
    for l in (s.sol, s.contraluz): grupo(l, lambda o: o in cosas); s.soleado = True


def domo(lugar, r, mover, hondo=1.):
    """Botón de vidrio lechoso encendido, como los del control. lugar: su centro en la cara de la pieza."""
    a, y, b = lugar; k = r / .088
    o = girado('boton', [(q * k, h * k) for q, h in ((0, .066), (.04, .060), (.072, .040), (.088, .008), (.088, -.02), (.05, -.03), (0, -.03))],
           opalo(mover([a, y - .066 * k, b]), .108 * k, mover([a - .040 * k, y - .045 * k, b + .046 * k])), lambda P: mover(P + [a, y, b])); o.visible_transmission = o.visible_glossy = False      # sin su copia en el canto del vidrio


# ---------- la brújula: encuentra el camino ----------
def camino(s):
    mover = lambda P: girar(np.asarray(P, float) + [0, 0, .02], x=-14, z=16, y=-8) * 1.07; R, T = .98, .30
    def caja_(x, y, z, menos=0.): return cojin(np.hypot(x, z) / (R - menos), y, T - menos, 3.4, R - menos)
    vaso(caja_, ((-1.05, -.4, -1.05), (1.05, .4, 1.05)), mover, mar([(0, "#083f8c"), (.5, "#0b74bc"), (1, "#26b8dc")], alto=(-.9, .8), red=.10, celda=3.6, luz=.5, absorbe="#3fb4e8", hondo=.5, guarda="#2aa8e0",
         tinte=[(0, "#3f8cd0"), (.5, "#5cbce4"), (1, "#8fe4f4")], panza=.3))
    rosa = Mat('rosa'); lado = rosa('SeparateXYZ', {0: rosa('UVMap')}).outputs[0]; medio = rosa.op('GREATER_THAN', rosa.op('FRACT', rosa.op('MULTIPLY', lado, 4.)), .5)      # cuatro picos, con una cara al sol y otra en sombra
    rosa.salir(rosa.mezcla(rosa.op('ADD', .30, rosa.op('MULTIPLY', medio, .35)), rosa('BsdfTransparent'), rosa('Emission', {'Color': "#d8f6ff", 'Strength': 1.5})))
    def picos(u, v): g = u * TAU; q = .70 * v / (np.abs(np.cos(g))**.46 + np.abs(np.sin(g))**.46)**(1 / .46); return mover(np.stack([q * np.cos(g), 0 * g - .04, q * np.sin(g)], -1))
    malla('rosa', *rejilla(picos, 721, 6), material=rosa)
    marca = Mat('marca'); marca.salir(marca.mezcla(.72, marca('BsdfTransparent'), marca('Emission', {'Color': "#d8f6ff", 'Strength': 1.8})))
    for i in range(24):      # la carátula: una rayita cada quince grados, y más larga en los cuatro rumbos; donde está la luz, ninguna
        if i != 3: malla('marca', *rejilla(lambda u, v: mover(girar(np.stack([(u - .5) * (.026 if i % 6 else .044), 0 * u - .10, .84 - v * (.075 if i % 6 else .12)], -1), y=15 * i)), 2, 2), material=marca)
    L, giro = 1.40, 45      # la aguja: una hoja de laurel, afilada por las dos puntas, que apunta a la luz
    eje = lambda P: mover(girar(np.asarray(P, float), y=giro))
    hoja(s, lambda P: eje(np.asarray(P) + [0, -.13, -L / 2 - .02]), L, .205, (.95, 1.05), 9, sube=1.0, dobla=.30, luz=(2.4, 1.35, .15))
    c = np.array([0, -.08, .80]); burbuja(eje(c), .095, (1., .60, .22), 30.)
    brillo_en(caja_, mover, lambda u: np.stack([.905 * np.cos(np.radians(198 - 78 * u)), .905 * np.sin(np.radians(198 - 78 * u))], -1), .026)
    burbujitas([(mover(p), r) for p, r in [((-.50, -.10, .28), .040), ((-.38, -.14, .44), .024), ((.52, -.10, -.22), .034), ((.40, -.14, -.40), .022), ((-.62, -.05, -.18), .022)]])
    brillo_curvo(172, 100, .66, .15, 18.); brillo_curvo(-118, -62, .56, .16, 5.); montar(s); derrama(s, (eje(c), .10, .36))


def brillo_en(f, mover, linea, ancho, fuerza=1.3):
    """El brillo largo de la serie, pegado a la cara de una pieza f(x, y, z). linea(u): por dónde va, en (x, z)."""
    def tira(u, v):
        p, e = linea(u), 1e-3; d = linea(u + e) - linea(u - e); d /= np.linalg.norm(d, axis=-1, keepdims=True); x, z = p[..., 0] - v * ancho * d[..., 1], p[..., 1] + v * ancho * d[..., 0]
        lo, hi = np.full(x.shape, -.6), 0. * x
        for _ in range(40): y = (lo + hi) / 2; dentro = f(x, y, z) < 0; lo, hi = np.where(dentro, lo, y), np.where(dentro, y, hi)
        return mover(np.stack([x, lo - .003, z], -1))
    trazo(tira, 70, fuerza)


# ---------- los eslabones: basta un enlace ----------
def enlace(s):
    h, w, r, junta, abre = .25, .385, .145, .60, 27; corre = h + w - junta / 2      # medio tramo recto, radio de la vuelta, grueso, cuánto se meten uno en otro y cuánto gira cada uno
    burbuja((0, 0, 0), .105, (1., .72, .30), 22.)
    for lado, tonos, tinte in ((-1, [(0, "#0a63b4"), (.5, "#0f9ed6"), (1, "#3fdcea")], [(0, "#4a9ce0"), (1, "#86e4f4")]), (1, [(0, "#0fb89c"), (.5, "#5cdc5c"), (1, "#b4f03c")], [(0, "#4fd8b0"), (1, "#d0f460")])):
        mover = lambda P: girar(girar(np.asarray(P, float), x=lado * abre) + [lado * corre, 0, 0], y=-40, x=-6) * 1.06
        def f(x, y, z, menos=0.): q = np.clip(np.abs(x) - h, 0, None); return np.hypot(np.hypot(q**3 / (q * q + .008), z) - w, y) - r + menos      # la recta y la vuelta se juntan sin quiebre
        vaso(f, ((-.85, -.2, -.6), (.85, .2, .6)), mover, mar(tonos, alto=(-.8, .3) if lado < 0 else (-.3, .8), red=.06, celda=4., luz=.6, absorbe="#9fe8f0", hondo=.3, guarda="#5cd0e8", tinte=tinte, panza=.38), pared=.040, paso=.008)
        def linea(u):      # por el lado de arriba a la izquierda
            g = np.radians(190 - 100 * np.clip(u * 1.8, None, 1)) if lado < 0 else np.radians(90 - 70 * np.clip(u * 1.8 - .8, 0, None)); x = .55 * h * np.clip(u * 1.8 - 1, 0, None) if lado < 0 else -1.6 * h * np.clip(.8 - u * 1.8, 0, None)
            return np.stack([lado * h + x + (w + .055) * np.cos(g), (w + .055) * np.sin(g)], -1)
        brillo_en(f, mover, linea, .020)
    brillo_curvo(172, 100, .62, .18, 18.); montar(s); derrama(s, ((0, 0, 0), .10, .36))


# ---------- la llave: tu PC es tu cuenta ----------
def llave(s):
    mover = lambda P: girar(np.asarray(P, float) + [0, 0, .02], y=42, x=-8) * 1.08
    def f(x, y, z, menos=0.):
        cabeza = placa(np.minimum((huso(x, z, (0, .50), (0, 1.07), .54 - menos, .19 - menos) - 1) * .4, 9), y, .235 - menos, .20)
        tallo = np.hypot(np.hypot(x, y), np.clip(np.abs(z + .56) - .52, 0, None)) - .135 + menos
        diente = lambda a, l: np.hypot(np.hypot(np.clip(np.abs(x - l / 2) - l / 2, 0, None), np.clip(np.abs(z - a) - .035, 0, None)), y) - .100 + menos
        return union_suave(union_suave(cabeza, tallo, .10), np.minimum(diente(-.98, .34), diente(-.64, .24)), .05)
    vaso(f, ((-.66, -.3, -1.3), (.66, .3, 1.34)), mover, mar([(0, "#0a63b4"), (.5, "#12a6d8"), (1, "#5ce4ee")], alto=(-.9, .8), red=.06, celda=4., luz=.55, absorbe="#7fd8f0", hondo=.35, guarda="#5cd0e8", tinte=[(0, "#4a9ce0"), (.5, "#a4ecf6"), (1, "#c8f6fa")], panza=.3), pared=.040, paso=.0085)
    hoja(s, lambda P: mover(np.asarray(P) + [0, -.05, .05]), 1.00, .335, (.62, 1.25), 7, dientes=.050, luz=(1.75, 1.10, .3))
    brillo_en(f, mover, lambda u: np.array([0, .50]) + .455 * np.stack([np.cos(np.radians(222 - 80 * u)), np.sin(np.radians(222 - 80 * u))], -1), .030, 1.7)
    burbujitas([(mover(p), r) for p, r in [((0, -.02, -.52), .034), ((.02, -.03, -.80), .026), ((-.02, -.02, -.32), .022)]])
    c = np.array([0, -.12, -.02]); burbuja(mover(c), .10, (1., .60, .22), 26.)
    brillo_curvo(172, 100, .66, .16, 18.); montar(s); derrama(s, (mover(c), .08, .36))


# ---------- la puerta: abre lo justo ----------
def puerta(s):
    A, B, r, abre = .66, .96, .115, 50      # medio ancho, medio alto, grueso del marco y cuánto está abierta
    def mover(P):      # vista de más cerca que las demás: sin eso no se nota que está abierta
        P = girar(girar(P, z=-10), x=-10); return P * (5 / (5 + P[..., 1:2])) + [.02, 0, .12]
    vaso(lambda x, y, z, menos=0.: np.hypot(recuadro(x, z, A, B, .26), y) - r + menos, ((-.8, -.15, -1.1), (.8, .15, 1.1)), mover, mar([(0, "#083f8c"), (.5, "#0b74c0"), (1, "#22b4dc")], alto=(-1.0, 1.0), red=0, luz=.6, absorbe="#5cc0ec", hondo=.4, guarda="#2aa8e0",
         tinte=[(0, "#3f8cd0"), (1, "#86dcf4")], panza=.3), pared=.034, paso=.0085)
    a, b = A - r - .015, B - r - .015; gira = lambda P: mover(girar(np.asarray(P, float) + [a, .09, 0], z=-abre) + [-a, -.16, 0])
    hoja_ = lambda x, y, z, menos=0.: placa(recuadro(x, z, a, b, .16) + menos, y, .095 - menos, .085 - menos)
    vaso(hoja_, ((-.65, -.15, -1.0), (.65, .15, 1.0)), gira, mar([(0, "#5cd84c"), (.42, "#1fd2ac"), (1, "#12a0d0")], alto=(-.85, .75), red=.07, celda=3.8, luz=.6, absorbe="#8fe8e0", hondo=.3, guarda="#5cd8d0",
         tinte=[(0, "#b4f060"), (.45, "#5fe0d0"), (1, "#6cd0ec")], panza=.3), pared=.034, paso=.0085)
    domo((a - .17, -.093, -.02), .080, gira)
    esquina = lambda g: np.stack([-a + .19 + .07 * np.cos(g), b - .15 + .07 * np.sin(g)], -1)
    brillo_en(hoja_, gira, lambda u: np.where((u < .7)[..., None], np.stack([0 * u - a + .12, b - .15 - 1.1 * (.7 - u)], -1), esquina(np.pi - np.pi / 2 * (np.clip(u, .7, None) - .7) / .3)), .034, 2.2)
    luz = Mat('luz'); d = desde(luz, mover([.16, .1, -.05]), 1.05)      # del otro lado hay luz: casi blanca en medio y dorada en la orilla
    luz.salir(luz('Emission', {'Color': luz.rampa(d, [(0, (1, .99, .85)), (.40, (1, .90, .55)), (.75, (1, .74, .22)), (1, (1, .60, .08))]), 'Strength': luz('MapRange', {0: d, 1: 0., 2: 1., 3: 4., 4: 1.7}).outputs[0]}))
    o = malla('luz', *rejilla(lambda u, v: mover(np.stack([(2 * u - 1) * A, 0 * u + .06, (2 * v - 1) * B], -1)), 2, 2), material=luz); o.visible_transmission = o.visible_glossy = False
    piso = Mat('piso'); U, V = texeles(256, 256); cae = suave(1, .0, V) * suave(1, .2, np.abs(2 * U - 1)) * .75      # y sale al piso, en abanico
    piso.salir(piso.mezcla(piso.foto(imagen('piso', cae[..., None] * np.ones(3), dato=True)), piso('BsdfTransparent'), piso('Emission', {'Color': (1, .72, .24), 'Strength': 1.6})))
    malla('piso', *rejilla(lambda u, v: mover(np.stack([-.22 + .95 * u + v * (.40 * u - .15), .05 - .74 * v, 0 * u - B - r + .01], -1)), 9, 9), material=piso)
    brillo_curvo(172, 100, .66, .15, 18.); montar(s); derrama(s, (mover([.32, 0, -.1]), .20, .42))


FOTOS = {'control': control, 'capsula': capsula, 'candado': candado, 'camino': camino, 'enlace': enlace, 'llave': llave, 'puerta': puerta}
CHICOS = ('camino', 'enlace', 'llave', 'puerta')      # en la página se ven a 150 o menos: van de 320
def acabar(cual):
    c, k = crudo(cual), crudo(cual + '-cubre')[..., 3]; h, w = c.shape[:2]; fondo = np.broadcast_to(np.array([int(MEDIO[i:i + 2], 16) for i in (1, 3, 5)]) / 255, (h, w, 3))
    luz = antes_de_revelar(MEDIO); y, x = np.mgrid[0:h, 0:w] / w; f = c[..., :3] + (1 - c[..., 3:]) * luz + resplandor(c[..., :3], .10)
    halos = SALIDA / 'crudo' / f'{cual}-halos.npy'; fuera = 0 if cual in CHICOS else .4; recibe = (fuera + (1 - fuera) * c[..., 3]) * (.25 + .75 * suave(.03, .30, f.max(-1)))      # lo oscuro casi no se tiñe, y afuera del vidrio, poco; sobre el agua más clara, donde van los chicos, nada: ahí se vería su orilla
    for px, py, r, q in (np.load(halos) if halos.exists() else ()): f = f + (q * recibe * np.exp(-((x - px)**2 + (y - py)**2) / r**2))[..., None] * col(TIBIO)
    foto = a_srgb(revelar(f))
    # el vidrio deja ver hasta un quinto del agua de atrás, y cambia sin escalones: si no, sobre blanco saldrían contornos de mapa
    rgb, a = despegar(foto, fondo, k); dentro = suave(.80, .97, vecinos(c[..., 3], 2, np.minimum)); a = np.maximum(a, dentro * np.clip(desenfocar(vecinos(a, 8, np.maximum), 8.), .8, 1))
    return np.clip((foto - fondo * (1 - a[..., None])) / np.maximum(a, 1e-4)[..., None], 0, 1), a


def a_medida(rgb, a, lado):
    p = np.clip(reducir(np.concatenate([rgb * a[..., None], a[..., None]], -1), lado, lado), 0, 1); b = p[..., 3]; return np.clip(p[..., :3] / np.maximum(b, 1e-4)[..., None], 0, 1), b


def lamina(ruta, piezas, tamanos=(150, 96), fondo="#c9f1fb"):
    """piezas: [(color, transparencia), ...] en fila sobre el agua clara de la página, a los tamaños en que se ven."""
    m = 24; f = degradado(fondo, fondo, sum(tamanos) + m * (len(tamanos) + 1), len(piezas) * (max(tamanos) + m) + m).copy(); y = m
    for t in tamanos:
        for i, q in enumerate(piezas): x = m + i * (max(tamanos) + m) + (max(tamanos) - t) // 2; r, b = a_medida(*q, t); f[y:y + t, x:x + t] = sobre(r, b, f[y:y + t, x:x + t])
        y += t + m
    escribir(ruta, f)


if __name__ == '__main__':
    que, lado, resto = ordenes()
    if bpy:
        for cual in resto:
            s = Suelto(cual, LADO, LADO, MEDIO, **ESTUDIO)
            FOTOS[cual](s)
            if que == 'forma':
                s.barro(cual, ((0, 6), (90, 0), (0, 80)))
                for o in s.esc.objects: o.hide_render |= o.name.split('.')[0] in ('fuera', 'dentro', 'mar')
                s.barro(cual + '-adentro', ((0, 6),))      # lo que se ve a través del vidrio
            else: s.disparar(cual); s.cubierta(cual)
    elif que == 'lamina':
        from PIL import Image
        q = [np.asarray(Image.open(PAGINA / f'{c}.webp').convert('RGBA')) / 255 for c in FOTOS]; lamina(resto[0], [(p[..., :3], p[..., 3]) for p in q])
    else:
        if que != 'entrega': fotografiar_con(__file__, que, lado or (384 if que != 'foto' else 2 * LADO), *(resto or FOTOS))
        for c in resto or FOTOS:
            if que == 'forma':
                tira(f'{c}-forma', [f'{c}-forma{i}' for i in range(3)], MEDIO); a = a_medida(np.zeros((*crudo(f'{c}-forma0').shape[:2], 3)), crudo(f'{c}-forma0')[..., 3], 105)[1]
                escribir(SALIDA / 'pruebas' / f'{c}-silueta.png', sobre(np.broadcast_to(np.array([.04, .2, .35]), (105, 105, 3)), a, degradado(*AGUA, 105, 105))); continue
            rgb, a = acabar(c)
            if que == 'prueba': escribir(SALIDA / 'pruebas' / f'{c}.png', sobre(rgb, a, degradado(*AGUA, *a.shape))); np.save(SALIDA / 'pruebas' / f'{c}.npy', np.concatenate([rgb, a[..., None]], -1).astype(np.float16)); continue
            rgb, b = a_medida(rgb, a, 320 if c in CHICOS else LADO)
            escribir(SALIDA / 'maestros' / f'{c}.png', np.concatenate([sangrar(rgb, b), b[..., None]], -1)); guardar(PAGINA / f'{c}.webp', rgb, b, TOPE, 94)
