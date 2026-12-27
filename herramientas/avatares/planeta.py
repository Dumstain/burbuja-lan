"""Un mundo habitable con anillo, fotografiado desde una nave: mar turquesa, selva, frentes de nubes, la noche a un lado y polvo de hielo.
Las imágenes del suelo y de las nubes miran a la cámara (el centro de la imagen es el centro del disco): el detalle va donde se ve.
Nada brilla por sí mismo, salvo el aire del lado del sol y las ciudades de noche.
«python planeta.py CARPETA prueba|foto» calcula antes el suelo y las nubes y los guarda junto a las pruebas, así Blender solo toma la foto."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from concurrent.futures import ThreadPoolExecutor
from estudio import *

R = .68                                        # radio del mar
A, B = .865, 1.16                              # donde empiezan y acaban los anillos
GIRO = dict(x=21, y=-27, z=0)                  # el mismo para eje, mar y anillos
SEMILLA = 1
M = girar(np.eye(3), **GIRO)                   # filas: los ejes del mundo, vistos por la cámara
EJE = M[2]
ESTRELLA = np.array([-.63, -.67, .43]); ESTRELLA /= np.linalg.norm(ESTRELLA)
RASANTE = 34                                   # altura del sol sobre el anillo, en grados, solo para las dos sombras: más bajo que el que alumbra, para que caigan donde la cámara las ve
_p = ESTRELLA - EJE * ESTRELLA.dot(EJE); LUZ = _p / np.linalg.norm(_p) * math.cos(math.radians(RASANTE)) + EJE * math.sin(math.radians(RASANTE))


def por_partes(f, P, trozo=40000):
    """El ruido en tres dimensiones, por trozos que caben en la memoria rápida y en varios hilos."""
    q = P.reshape(-1, 3)
    with ThreadPoolExecutor(6) as h: s = list(h.map(lambda i: f(q[i:i + trozo]), range(0, len(q), trozo)))
    s = np.concatenate(s); return s.reshape(P.shape[:-1] + s.shape[1:])


def r3(P, k, octavas, semilla, caida=.5):
    """Lo mismo que ruido(), más rápido, en los puntos P; k: cuántas ondas caben en un radio (un número, o uno por eje); caida: cuánto pesa cada octava junto a la anterior."""
    P = (np.asarray(P) * np.asarray(k, float)).astype(np.float32); total, amp, peso = 0, np.float32(1), 0; u = np.uint32
    for o in range(octavas):
        q = P * np.float32(2**o) + np.float32(17.3 * o); i = np.floor(q); f = q - i; i = i.astype(np.int32).astype(u); f = f * f * f * (f * (6 * f - 15) + 10); h0 = u((semilla + o) * 2654435761 % 2**32)
        def nudo(h, e, K):
            h = (h ^ e) * u(K); h ^= h >> u(15); return h
        def fin(h):
            h = h * u(0x2C1B3C6D); h ^= h >> u(12); return h.astype(np.float32)
        def eje_z(h): a = fin(nudo(h, i[:, 2], 0xC2B2AE3D)); return a + (fin(nudo(h, i[:, 2] + u(1), 0xC2B2AE3D)) - a) * f[:, 2]
        def eje_y(h): a = eje_z(nudo(h, i[:, 1], 0x85EBCA77)); return a + (eje_z(nudo(h, i[:, 1] + u(1), 0x85EBCA77)) - a) * f[:, 1]
        a = eje_y(nudo(h0, i[:, 0], 0x9E3779B1)); v = a + (eje_y(nudo(h0, i[:, 0] + u(1), 0x9E3779B1)) - a) * f[:, 0]
        total = total + amp * (v * np.float32(2 / 2**32) - 1); peso += amp; amp = amp * np.float32(caida)
    return total / peso


# ---------- el cielo de atrás
ANCHO = 6.9                                    # lo que mide el fondo, a 11 unidades


def cielo(x, z):
    """Espacio casi negro, con la Vía Láctea en diagonal: luz de estrellas que no se separan y polvo oscuro que la corta."""
    q = x * .60 + z * .80; s = x * .80 - z * .60; d = ruido(s * .45, q * .6, octavas=5, semilla=11); q = q - .15 + .45 * d
    c = mezclar("#04050f", "#0b0c26", .5 + .5 * ruido(x * .3, z * .3, octavas=3, semilla=2))
    ancho = np.exp(-(q / 1.25)**2); nucleo = np.exp(-((q + .1) / .62)**2) * (.65 + .5 * ruido(s * .5, q * .9, octavas=4, semilla=21))
    grumos = 1 + .55 * ruido(s * 1.6, q * 2.2, octavas=6, semilla=33)
    polvo = suave(.02, .42, ruido(s * .8 + .5 * d, q * 2.4, octavas=7, semilla=45) + .30 * np.exp(-((q - .05) / .22)**2)) * np.exp(-(q / .8)**2)
    luz = (.40 * ancho + .75 * np.clip(nucleo, 0, 2)) * grumos * (1 - .80 * polvo)
    return c + np.clip(luz, 0, 2)[..., None] * mezclar("#343058", "#6b5a70", np.clip(nucleo, 0, 1)) * .80


def estrellas(c, x, z):
    """Puntos finos sembrados en la imagen: muchísimos apenas visibles y unos cuantos claros, del azul al naranja."""
    r = np.random.default_rng(19); n, paso = 5200, x[0, 1] - x[0, 0]; p = r.uniform(-ANCHO / 2, ANCHO / 2, (n, 2)); q = p @ [.60, .80]
    p = p[r.uniform(size=n) < .42 + .58 * np.exp(-(q / 1.0)**2)]; n = len(p); f = np.minimum(.030 * r.uniform(size=n)**-.80, .62)
    claras = np.array([[-2.35, 2.05], [-.55, 2.62], [1.95, 2.35], [2.62, .10], [-2.70, -.35], [-1.60, -2.35], [.95, -2.20], [2.30, -1.75]]); p[:8] = claras; f[:8] = [2.6, 1.5, 1.9, 1.2, 1.4, 2.0, 1.3, 2.3]
    tono = rampa(r.uniform(size=n), [(0, "#9dbbff"), (.35, "#dfe8ff"), (.6, "#ffffff"), (.8, "#ffe9c8"), (1, "#ffbf86")]); g = .0052 * (1 + .55 * np.clip(f, 0, 2.6)**.6)
    for k in range(n):
        l = int(np.ceil((10 if k < 8 else 3.2) * g[k] / paso)); i, j = [int(np.floor((v + ANCHO / 2) / paso)) for v in (p[k, 1], p[k, 0])]
        a, b = slice(max(0, i - l), i + l + 1), slice(max(0, j - l), j + l + 1); d = np.hypot(x[a, b] - p[k, 0], z[a, b] - p[k, 1]) / g[k]
        c[a, b] += (f[k] * (np.exp(-d * d) + (.030 * np.exp(-d / 2.4) if k < 8 else 0)))[..., None] * tono[k]
    return c


# ---------- el mundo
def costa(P):
    a = r3(P, 1.1, 2, 40)[:, None]; return r3(P * 1.15 + a * [.5, -.4, .3], 1, 9, SEMILLA) - .12


def visto(x, z):
    """El punto del mundo (de radio 1) que la cámara ve en (x, z)."""
    return np.array([x, -math.sqrt(1 - x * x - z * z), z]) @ M.T


def torcer(P, c, angulo):
    """Gira cada punto alrededor del eje c, cada uno lo suyo."""
    s, k = np.sin(angulo)[:, None], np.cos(angulo)[:, None]; return P * k + np.cross(c, P) * s + c * (P @ c)[:, None] * (1 - k)


HURACAN = (visto(-.27, .31), .30)
BAJAS = ((visto(.42, .10), .50, 2.2), (visto(.02, -.70), .45, 1.5), (visto(.25, .80), .40, 2.0), (visto(-.80, .10), .35, 1.8), (visto(.55, -.55), .40, -2.2))   # centro, tamaño, cuánto enrosca


def nubes(P):
    """Espesor de nube: el viento estira y enrosca el ruido hasta que salen frentes y jirones; encima, un huracán con su ojo."""
    Q = P
    for k in range(3):                                                      # viento sin divergencia: corre a lo largo de las curvas de nivel de un ruido
        e = .02; g = np.stack([r3(Q + e * v, 1.9, 3, 6) - r3(Q - e * v, 1.9, 3, 6) for v in np.eye(3)], -1) / (2 * e)
        Q = Q + .030 * np.cross(Q, g); Q /= np.linalg.norm(Q, axis=1, keepdims=True)
    for c, t, v in BAJAS: Q = torcer(Q, c, v * np.exp(-(np.arccos(np.clip(P @ c, -1, 1)) / t)**2 * 2.2))
    c, t = HURACAN; d = np.arccos(np.clip(P @ c, -1, 1)) / t; cerca = suave(1.9, .8, d); lat = np.abs(P[:, 2])
    H = torcer(P, c, -2.3 * np.log(d + .14)); u = np.cross(c, [0, 0, 1.]); az = np.arctan2(H @ u, H @ np.cross(u, c))
    S = P + .45 * (Q - P); S = S * (1 - cerca)[:, None] + (P + .8 * (H - P)) * cerca[:, None]                      # lo chico se tuerce menos que lo grande: si no, parece mármol
    roto = r3(S, (5, 5, 7), 9, 27, .70); copos = r3(P, 30, 5, 28, .7)
    f = r3(Q, (2.3, 2.3, 3.8), 4, 83) + .30 * r3(P, (1.3, 1.3, 1.7), 2, 91) + .10 * np.exp(-((lat - .62) / .16)**2) - .16 * np.exp(-((lat - .28) / .14)**2) - .10
    brazos = .5 + .5 * np.cos(2 * az + 1.8 * r3(P, 4, 3, 8)); h = .62 * np.exp(-(d / .30)**2) + .46 * brazos**1.5 * suave(.10, .45, d) * suave(2., .6, d) - .15 - .05 * d
    f = f * (1 - cerca) + h * cerca - .08 * np.exp(-((d - 1.8) / .35)**2)
    grueso = np.clip(f - .03 + 1.75 * roto + .30 * copos, 0, 1); velo = np.clip(.9 * f + .9 * r3(S, (3, 3, 10), 8, 57, .6) + .02, 0, 1)      # nube de lluvia y cirro
    ojo = 1 - suave(.085, .040, d * (1 + .8 * roto)); return np.stack([(6.5 * grueso**1.35 + .85 * velo**1.4) * ojo, (.30 * np.clip(grueso, 0, .5) + .08 * copos * suave(0, .15, grueso)) * ojo], -1)


def disco_visto(u, v):
    """Dirección en el mundo de cada punto de la imagen: el centro mira a la cámara y a 105 grados se acaba."""
    a, b = u * 2 - 1, v * 2 - 1; d = np.hypot(a, b) + 1e-9; t = np.minimum(d, 1.35) * math.radians(105); return np.stack([np.sin(t) * a / d, -np.cos(t), np.sin(t) * b / d], -1)


def sombra_del_anillo(D):
    """Cuánto sol le llega a cada punto del mundo después de cruzar el anillo."""
    h = D @ EJE; t = -h / LUZ.dot(EJE); Q = (D + t[..., None] * LUZ) * R; r = np.linalg.norm(Q, axis=-1); return np.where(h < 0, 1 - .74 * franja(r), 1.)


# ---------- el anillo: polvo de hielo. (dónde acaba, cuánto tapa, tono), de adentro hacia afuera
BANDAS = ((.10, .16, "#8f93a3"), (.115, .03, "#8f93a3"), (.27, .50, "#b9ad9c"), (.43, .72, "#e6d8bf"), (.445, .30, "#cfc3b2"), (.625, .84, "#f3e8d2"), (.685, .015, "#808080"), (.80, .66, "#c9c9cc"), (.86, .46, "#a9b2c2"), (.874, .04, "#a9b2c2"), (.955, .56, "#bcc4d0"), (.975, 0., "#bcc4d0"), (1., .22, "#a3adc0"))


def banda(r):
    """Número de banda de cada distancia, y lugar de 0 a 1 en todo el anillo."""
    t = (np.asarray(r) - A) / (B - A); return np.clip(np.searchsorted([b[0] for b in BANDAS], t), 0, len(BANDAS) - 1), t


def franja(r):
    """Cuánto tapa el hielo a cada distancia: bandas de orilla nítida, con surcos finos adentro."""
    i, t = banda(r); q = np.array([b[1] for b in BANDAS])[i]; s = 1 + .30 * ruido(t * 26, octavas=3, semilla=5) + .34 * ruido(t * 120, octavas=2, semilla=15)
    return np.where((t > 0) & (t < 1), np.clip(q * s, 0, .96), 0)


def calcular(lado):
    """El suelo, el mar, las ciudades y las nubes, en imágenes de ese lado."""
    U, V = np.meshgrid(*[(np.arange(lado) + .5) / lado] * 2); D = disco_visto(U, V); P = D @ M.T; c = por_partes(costa, P); suelo = c > 0
    monte = por_partes(lambda q: (1 - np.abs(r3(q, 3.4, 7, 61)))**2, P); monte = np.clip(monte * 1.6 - .75, 0, 1) * suave(.02, .16, c)
    seco, mancha, poro = [por_partes(lambda q: r3(q, *a), P) for a in ((2.3, 5, 52), (9, 6, 53), (34, 4, 54))]; lat = np.abs(P[..., 2])
    seco = suave(.02, .42, seco + .55 * mancha + .30 * np.exp(-((lat - .34) / .13)**2) - .05)
    verde = mezclar(mezclar("#1f5226", "#477c34", np.clip(.5 + 1.2 * mancha + .5 * poro, 0, 1)), "#9c8c57", .72 * seco); verde = mezclar(verde, "#6f5d47", .75 * suave(.35, .75, monte)); verde = mezclar(verde, "#eef3f7", suave(.62, .85, monte + .25 * lat))
    verde = mezclar(verde, "#d8c698", .75 * suave(.0075, .0015, c + .006 * mancha)) * (1 + .30 * poro)[..., None]
    agua_ = rampa(c + .055 * mancha * suave(.01, -.06, c) + .008 * poro, [(-.42, "#074a6c"), (-.24, "#086480"), (-.12, "#0b8496"), (-.045, "#12969d"), (-.012, "#2aa9a4"), (0, "#62bdae")])
    hielo = suave(.925, .965, lat + .06 * mancha + .03 * poro); tono = mezclar(np.where(suelo[..., None], verde, agua_), "#e9f1f6", hielo)

    noche_ = suave(-.02, -.16, D @ ESTRELLA)                                 # aquí ya es de noche: hilos de ciudades junto a la costa
    hilo = por_partes(lambda q: 1 - np.abs(r3(q + .05 * r3(q, 6, 2, 97)[:, None], 11, 3, 90)), P); grano = por_partes(lambda q: r3(q, 130, 2, 95), P); racimo = por_partes(lambda q: r3(q, 4, 2, 96), P)
    ciudad = noche_ * suelo * (1 - hielo) * suave(.075, .006, c) * suave(.0, .3, racimo) * suave(.93, .995, hilo) * suave(.10, .50, grano)
    f = por_partes(nubes, P); firme = suelo | (hielo > .5)
    return dict(mundo=np.clip(tono, 0, 1), mate=np.where(firme, .9, .40), mojado=np.where(firme, .12, .55), alto=np.where(suelo, .010 * monte + .0010 * poro + .0016 * mancha, 0),
                ciudades=ciudad, sombra=sombra_del_anillo(D), nubes=.97 * (1 - np.exp(-f[..., 0])), bulto=f[..., 1])


def guardado(carpeta, foto):
    """Lo ya calculado, junto a las pruebas; se reusa mientras el mundo no cambie."""
    import hashlib
    clave = hashlib.md5(Path(__file__).read_text('utf8').split("def guardado")[0].encode()).hexdigest()[:10]; n = 'foto' if foto else 'prueba'; ruta = Path(carpeta) / 'pruebas' / f'_planeta-{n}-{clave}.npz'
    if not ruta.exists():
        for vieja in ruta.parent.glob(f'_planeta-{n}-*.npz'): vieja.unlink(missing_ok=True)
        ruta.parent.mkdir(parents=True, exist_ok=True); np.savez(ruta, **{k: v.astype(np.float16) for k, v in calcular(2600 if foto else 1100).items()})
    with np.load(ruta) as z: return {k: z[k].astype(np.float32) for k in z.files}


if __name__ == '__main__' and bpy is None:
    t = time.time(); guardado(sys.argv[1], sys.argv[2] == 'foto'); print(f'mundo: {time.time() - t:.1f} s'); sys.exit()

if __name__ == '__main__':
    e = Estudio("planeta", foco=(0, 0, 0), apertura=0, campo=2.70, sol=0, relleno=0, contraluz=0, bruma=.05, telon=lambda x, z: np.zeros(x.shape + (3,)))
    for o in [o for o in bpy.data.objects if o.type == 'LIGHT']: bpy.data.objects.remove(o)
    bpy.data.objects.remove(e.telon); e._sol('estrella', ESTRELLA, 4.4, "#fff6ea", 1.2); e.esc.cycles.use_denoising = not e.foto
    if e.foto and not e.op.muestras: e.esc.cycles.samples = 256                  # un solo sol: casi no hay grano, y sin limpiarlo no se pierden las estrellas
    e.fondo_del_mundo.inputs['Color'].default_value = (.35, .45, 1, 1); e.fondo_del_mundo.inputs['Strength'].default_value = .006

    k = 2600; x, z = np.meshgrid(*[(np.arange(k) + .5) / k * ANCHO - ANCHO / 2] * 2); x2, z2 = x[::4, ::4], z[::4, ::4]
    fondo = np.repeat(np.repeat(cielo(x2, z2), 4, 0), 4, 1)
    for eje in (0, 1): fondo = sum(np.roll(fondo, i, eje) for i in (-2, -1, 0, 1, 2)) / 5
    malla('telon', *rejilla(lambda u, v: np.stack([(u - .5) * ANCHO, 0 * u + 11, (v - .5) * ANCHO], -1), 2, 2), brillo('telon', imagen('telon', estrellas(fondo, x, z))), 'fondo')

    def al_sol(m, a, b):
        """0 en la noche, 1 donde el sol ya pega."""
        d = m('VectorMath', {0: m('NewGeometry').outputs['Normal'], 1: tuple(ESTRELLA)}, operation='DOT_PRODUCT').outputs['Value']; return m('MapRange', {0: d, 1: a, 2: b}, interpolation_type='SMOOTHSTEP').outputs[0]

    # ---- suelo y mar
    G = {k: imagen(k, v, dato=k != 'mundo') for k, v in guardado(e.op.salida, e.foto).items()}; sombra = G['sombra']
    m = Mat("mundo"); s = m('BsdfPrincipled', {'Base Color': m.foto(G['mundo']), 'Roughness': m.foto(G['mate']), 'Specular IOR Level': m.foto(G['mojado']), 'Normal': m.relieve(m.foto(G['alto']), 1.)})
    s = m.mezcla(m.foto(sombra), m('BsdfDiffuse', {'Color': (0, 0, 0)}), s)
    m.salir(m.suma(s, m('Emission', {'Color': "#ffc07a", 'Strength': m.op('MULTIPLY', m.foto(G['ciudades']), 1.5)})))
    n = 700; malla("mundo", *rejilla(lambda u, v: disco_visto(u, v) * R, n, n), material=m)

    # ---- nubes: una capa apenas arriba, que le hace sombra al mar
    m = Mat("nubes")
    t = m.color(al_sol(m, -.02, .20), "#ecd3c4", "#e6eaf0"); s = m('BsdfDiffuse', {'Color': m.color(m.foto(sombra), (0, 0, 0), t), 'Normal': m.relieve(m.op('MULTIPLY', m.foto(G['bulto']), .0036), 1.)})
    m.salir(m.mezcla(m.foto(G['nubes']), m('BsdfTransparent'), s))
    malla("nubes", *rejilla(lambda u, v: disco_visto(u, v) * R * 1.007, n, n), material=m)

    # ---- aire: una línea delgada en la orilla y una bruma azul que se espesa hacia ella; solo donde pega el sol
    TECHO = 1.030; m = Mat("aire"); g = m('NewGeometry'); mu = m('VectorMath', {0: g.outputs['Normal'], 1: g.outputs['Incoming']}, operation='DOT_PRODUCT').outputs['Value']
    b = m.op('MULTIPLY', m.op('SQRT', m.op('SUBTRACT', 1., m.op('MULTIPLY', mu, mu))), TECHO)                                                  # a qué distancia del centro pasa la mirada, en radios
    fuera = m('MapRange', {0: b, 1: 1.002, 2: 1.0005}).outputs[0]
    bruma = m.op('MULTIPLY', m.op('POWER', b, 7.), .40); linea = m.op('EXPONENT', m.op('MULTIPLY', m.op('SUBTRACT', b, 1.), -1 / .0062))
    velo = m('Mix', {0: fuera, 2: m.op('MULTIPLY', linea, .95), 3: bruma}).outputs[0]
    dia = al_sol(m, -.16, .62); frente = m.op('SUBTRACT', 1., g.outputs['Backfacing'])
    m.salir(m.suma(m('BsdfTransparent'), m('Emission', {'Color': m.color(dia, "#3f63d8", "#6fb4ff"), 'Strength': m.op('MULTIPLY', m.op('MULTIPLY', velo, dia), frente)})))
    o = esfera("aire", (0, 0, 0), R * TECHO, m, n=200); o.visible_shadow = o.visible_glossy = o.visible_diffuse = o.visible_transmission = False

    # ---- anillo
    def disco(u, v): r = A + v * (B - A); a = u * 2 * np.pi; return girar(np.stack([r * np.cos(a), r * np.sin(a), 0 * r], -1), **GIRO)
    U, V = np.meshgrid((np.arange(1024) + .5) / 1024, (np.arange(2048) + .5) / 2048); r = A + V * (B - A); q = franja(r); i, t = banda(r)
    tinte = np.array([col(b[2]) for b in BANDAS])[i] * (1 + .16 * ruido(t * 60, octavas=3, semilla=6))[..., None]
    X = disco(U, V); a = X @ LUZ; lejos = np.linalg.norm(X - a[..., None] * LUZ, axis=-1); noche_ = np.where(a < 0, suave(R * 1.012, R * .985, lejos), 0)   # la sombra del mundo sobre el anillo
    m = Mat("polvo"); s = m('Emission', {'Color': m.foto(imagen("polvo", np.clip(tinte * (1 - .985 * noche_)[..., None], 0, 1))), 'Strength': .92})
    m.salir(m.mezcla(m.foto(imagen("polvo-a", q, dato=True)), m('BsdfTransparent'), s))
    o = malla("polvo", *rejilla(disco, 1025, 3), material=m); o.visible_shadow = o.visible_glossy = o.visible_diffuse = False
    e.terminar()
