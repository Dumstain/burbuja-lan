"""Mariquita de siete puntos caminando por una hoja con rocío, como en una foto de cerca. La forma vive en catarina_forma.py."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from catarina_forma import *

# ---------- desde dónde se la mira ----------
# de lado (0 = de frente, + = se le ve el costado izquierdo), desde arriba, ladeo del cuadro y tamaño
AZ, EL, LADEO, TAM, *CENTRO = [float(k) for k in os.environ.get('CATARINA_ANGULO', '37,25,-9,1.62,.18,.02,.02').split(',')]


def mirador(az, el, ladeo):
    """Giro que pone al cuerpo de modo que la cámara del estudio, que mira desde -Y, lo vea desde ahí."""
    a, h, l = (math.radians(k) for k in (az, el, ladeo))
    d = np.array([math.cos(a) * math.cos(h), math.sin(a) * math.cos(h), math.sin(h)]); x = uno(np.cross([0, 0, 1.], d)); z = np.cross(d, x)
    return np.stack([x * math.cos(l) + z * math.sin(l), -d, z * math.cos(l) - x * math.sin(l)])


R = mirador(AZ, EL, LADEO)
posar = lambda P: ((np.asarray(P, float) - CENTRO) @ R.T) * TAM
cara = posar(de_cabeza((.06, .03, .05)))
e = Estudio("catarina", cielo=("#b4e07e", "#d3f0a4", "#ecfad2", "#f7fff0"), suelo="#7fae4a", halo="#fffbe0", fuerza_halo=.25,
            foco=(0, cara[1] + .16, 0), apertura=.16, sol=3.2, relleno=.55, distancia=5.5)
M = Matrix([[*(R[i] * TAM), -(R @ CENTRO)[i] * TAM] for i in range(3)] + [[0, 0, 0, 1]])



# ---------- lo que se refleja en ella ----------
def cielo_reflejado():
    """Solo para los reflejos: nubes suaves, azul claro y una línea de árboles despareja, como en un jardín. La luz sigue siendo la del estudio."""
    U, V = texeles(1536, 768); f, t = np.pi * (1 - 2 * U), np.pi * (1 - V); x, y, z = np.sin(t) * np.cos(f), np.sin(t) * np.sin(f), np.cos(t)
    n = ruido(x * 1.9 + 3, y * 1.9, z * 2.6, octavas=5, semilla=14); c = rampa(z, [(0, "#c4dcee"), (.35, "#7fb0de"), (1, "#3f7fc4")]) * .55
    c = mezclar(c, (1.9, 1.86, 1.78), suave(.08, .30, n)); copa = .26 + .30 * ruido(x * 2.2, y * 2.2, octavas=3, semilla=31) + .07 * ruido(x * 17, y * 17, z * 17, octavas=3, semilla=32)
    c = mezclar(c, mezclar("#16260d", "#4f7a26", .5 + .5 * ruido(x * 9, y * 9, z * 9, octavas=3, semilla=33)), suave(.035, -.035, z - copa))
    return mezclar(c, "#6d9a35", suave(.02, -.12, z))


m = Mat.__new__(Mat); m.mat, m.a = e.esc.world, e.esc.world.node_tree; jardin = m('TexEnvironment'); jardin.image = imagen("jardin", cielo_reflejado())
m.poner(next(n for n in m.a.nodes if n.type == 'OUTPUT_WORLD').inputs[0], m.mezcla(m('LightPath').outputs['Is Glossy Ray'], e.fondo_del_mundo, m('Background', {'Color': jardin, 'Strength': .72})))
for o in e.esc.collection.objects:
    if o.name.startswith('ventana'): o.visible_glossy = False
e.sol.data.angle = math.radians(2.4); e.contraluz.visible_glossy = False
e.ventana((-3.4, -4.2, 1.0), (3.0, 2.6), 75, "#e6f2ff", a=cara, nombre='relleno')          # la cara queda a la sombra del escudo: cielo suave por la izquierda


# ---------- materiales ----------
def poros(m, cada, hondo, ancho=.30, base=None):
    """Puntitos hundidos de la cutícula, repartidos al azar, medidos en el marco del cuerpo."""
    v = m('TexVoronoi', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 1 / cada, 'Randomness': .85}).outputs['Distance']
    return m.relieve(m('MapRange', {0: v, 1: 0., 2: ancho, 3: 0., 4: 1.}, interpolation_type='SMOOTHSTEP').outputs[0], hondo * TAM, 1., base)


def ondas(m, cada, alto, base=None):
    return m.relieve(m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 1 / cada, 'Detail': 2.}).outputs[0], alto * TAM, 1., base)


def quitina(nombre, base="#09090c", crema="#ebe4d2", aspero=.30, capa=.55, cada=.0135, hondo=.0009, grano=.0004):
    """Negro satinado con poros; donde el atributo 'marca' vale 1 es crema."""
    m = Mat(nombre); a = m('Attribute', attribute_name='marca').outputs['Fac']
    n = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 26., 'Detail': 4.}).outputs[0]
    claro = m.color(m('MapRange', {0: n, 1: .35, 2: .72}).outputs[0], crema, col(crema) * [.90, .86, .74])
    return m.salir(m('BsdfPrincipled', {'Base Color': m.color(a, base, claro), 'Roughness': m('MapRange', {0: n, 1: .3, 2: .7, 3: aspero * .85, 4: aspero * 1.2}).outputs[0],
                                        'Coat Weight': capa, 'Coat Roughness': .16, 'Coat IOR': 1.5, 'Subsurface Weight': m.op('MULTIPLY', a, .12), 'Subsurface Scale': .02,
                                        'Subsurface Radius': (1, .8, .5), 'Normal': ondas(m, .0042, grano, poros(m, cada, hondo))}))


def laca(semilla):
    """Rojo del ala con sus puntos, sus triangulitos crema y una variación leve; la imagen va por (v, u)."""
    nu, nv = 420, 340; P, _ = ala(nu, nv, semilla); V, U = texeles(1792, 2048); x, y, z = np.moveaxis(P, -1, 0)
    n1, n2 = ruido(x * 3, y * 3, z * 3, octavas=3, semilla=semilla + 2), ruido(x * 38, y * 38, z * 38, octavas=2, semilla=semilla + 3)
    c = mezclar("#930501", "#bd1803", np.clip(.45 + .55 * n1 + .35 * suave(.2, .55, z), 0, 1)) * (1 + .10 * n2)[..., None]
    a, b = U * (nu - 1), V * (nv - 1); i, j = np.clip(a.astype(int), 0, nu - 2), np.clip(b.astype(int), 0, nv - 2); a, b = (a - i)[..., None], (b - j)[..., None]
    Q = np.concatenate([P, c], -1); Q = (Q[i, j] * (1 - b) + Q[i, j + 1] * b) * (1 - a) + (Q[i + 1, j] * (1 - b) + Q[i + 1, j + 1] * b) * a
    negro, crema = puntos_del_ala(Q[..., :3], U, V, semilla); c = mezclar(Q[..., 3:], "#7d0503", .55 * suave(.965, 1., V)); halo = np.clip(1 - np.abs(crema - .5) * 2, 0, 1)
    c = mezclar(mezclar(mezclar(c, "#f3dfb4", crema), "#e0701e", .45 * halo), "#0b0809", negro)
    m = Mat("laca"); uv = m('SeparateXYZ', {0: m('TexCoord').outputs['UV']}); w = m('CombineXYZ', {0: uv.outputs[1], 1: uv.outputs[0]})
    r = ondas(m, .0046, .00024, poros(m, .0135, .00050, .30, ondas(m, .085, .0009)))
    return m.salir(m('BsdfPrincipled', {'Base Color': m.foto(imagen("laca", np.clip(c, 0, 1)), Vector=w), 'Roughness': .40, 'Specular IOR Level': .16,
                                        'Coat Weight': 1., 'Coat Roughness': .050, 'Coat IOR': 1.45, 'Normal': r}))


def de_ojo():
    """Negro hondo hecho de facetas finísimas: rompen el sol en chispas y dejan un brillo ancho del cielo."""
    m = Mat("ojo"); v = m('TexVoronoi', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 1 / .0052, 'Randomness': .25}).outputs['Distance']
    return m.salir(m('BsdfPrincipled', {'Base Color': "#050406", 'Roughness': .20, 'IOR': 1.5, 'Coat Weight': .5, 'Coat Roughness': .10, 'Normal': m.relieve(v, -.0016 * TAM, 1.)}))


def ambar():
    m = Mat("antena"); h = m('Attribute', attribute_name='marca').outputs['Fac']
    c = m.rampa(h, [(0, "#3a2212"), (.12, "#7a4e2a"), (.60, "#6a401f"), (.80, "#2a160d"), (1, "#170c08")])
    return m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .36, 'Subsurface Weight': .3, 'Subsurface Scale': .015, 'Subsurface Radius': (1, .5, .2), 'Normal': ondas(m, .004, .0005)}))


mats = dict(alas=(laca(5), laca(21)), escudo=quitina("escudo"), cabeza=quitina("cabeza", cada=.0110, hondo=.0009), ojo=de_ojo(), antena=ambar(),
            negro=quitina("negro", "#0a0808", aspero=.42, capa=.2), labio=quitina("labio", "#140d0a", aspero=.36, capa=.3, cada=.0075, hondo=.0016),
            palpo=quitina("palpo", "#0c0908", aspero=.28, capa=.4, cada=.007, hondo=.0008), pata=quitina("pata", "#120c09", aspero=.36, capa=.35, cada=.0080, hondo=.0010))

# ---------- ella ----------
partes = armar(mats, fino=e.foto)
azar = np.random.default_rng(4); ORO = col("#e0b870")


def pelos(nombre, raices, rumbos, largo, grueso, color=ORO, **k):
    partes.setdefault('pelo', []).append(pelusa(nombre, raices, rumbos, largo, grueso, color, caida=(0, 0, 0), **k))


for g in partes['pata-guia']:                                                          # canilla y pie: cortos, dorados, inclinados hacia la punta
    for a, b, r, n, l in ((g['medio'] * .7 + g['k'] * .3, g['t'], .0195, 110, .016), (g['t'], g['m1'], .0135, 40, .012), (g['m1'], g['p'], .0150, 60, .010)):
        q = azar.uniform(0, 1, n)[:, None]; e1 = uno(b - a); f = azar.uniform(0, 2 * np.pi, n)[:, None]; D = np.cos(f) * g['lado'] + np.sin(f) * uno(np.cross(e1, g['lado']))
        pelos('pelo-pata', a + (b - a) * q + D * r * .95, uno(D * .55 + e1), l, .00055, ORO * azar.uniform(.6, 1.1, (n, 1)), desorden=.18)
for V, D in partes['antena-pelo']:
    i = azar.choice(np.arange(len(V) // 3, len(V)), 150, False); pelos('pelo-antena', V[i], D[i], .0065, .0004, desorden=.35)
n = 60; Y = azar.uniform(-.052, .052, n); X = .137 - 1.6 * Y**2 + azar.normal(0, .003, n)                                  # el fleco dorado del labio
pelos('fleco', de_cabeza(junto(X, Y, -.026 + azar.normal(0, .006, n))), np.tile(H @ [.9, 0, -.55], (n, 1)), .018, .0007, desorden=.22)
n = 90; X, Y = azar.uniform(.090, .132, n), azar.uniform(-.055, .055, n); pelos('pelo-labio', de_cabeza(junto(X, Y, -.0005)), np.tile(H @ [.6, 0, .6], (n, 1)), .009, .0005, desorden=.4)
for k in partes:
    if k not in ('pata-guia', 'antena-pelo'):
        for o in partes[k]: o.matrix_world = M


# ---------- la hoja ----------
def verdes():
    """Nervadura al centro, venas paralelas de distinto grueso, manchitas y un canto más claro."""
    U, V = texeles(2048, 4096); k = (U - .5) * 2; a = np.abs(k); q = k + .018 * ruido(k * 6, 0 * k, octavas=2, semilla=7) + .004 * ruido(V * 9, U * 3, octavas=2, semilla=3)
    gruesas = np.exp(-(((q * 9.5 + .5) % 1 - .5) / .075)**2); finas = np.exp(-(((q * 47.5) % 1 - .5) / .20)**2); centro = np.exp(-(k / .022)**2)
    cruza = np.exp(-(((V * 210 + 6 * ruido(np.floor(q * 47.5) * 1.7, V * 2, octavas=1, semilla=8)) % 1 - .5) / .06)**2) * (ruido(q * 47.5, V * 60, octavas=1, semilla=6) > .15)
    n = ruido(U * 9, V * 14, octavas=4, semilla=2); fino = ruido(U * 420, V * 700, octavas=2, semilla=4); vena = np.clip(.42 * gruesas + .14 * finas + .16 * cruza, 0, 1)
    c = rampa(.5 + .55 * n, [(0, "#3f8f12"), (.5, "#5fae1c"), (1, "#86c832")]) * (1 + .10 * fino)[..., None]
    c = mezclar(mezclar(mezclar(c, "#b9e070", vena), "#d6f0a0", .9 * centro), "#cfe88c", .7 * suave(.975, 1, a))
    c = mezclar(c, "#93a83a", .35 * suave(.42, .60, ruido(U * 26, V * 60, octavas=3, semilla=11)))
    luz = mezclar(rampa(.5 + .5 * n, [(0, "#66bd00"), (1, "#b4f02a")]), "#e2ffa0", np.clip(.7 * centro + .5 * vena, 0, 1))
    alto = .0042 * gruesas + .0014 * finas + .0009 * cruza - .004 * centro + .0009 * fino + .003 * n
    return petalo("hoja", imagen("hoja", np.clip(c, 0, 1)), .38, luz=imagen("hoja-luz", np.clip(luz, 0, 1)), relieve=imagen("hoja-alto", alto, dato=True), aspero=.42, brillo=.30)


brizna = malla("hoja", *rejilla(punto_hoja, 121, 700), material=verdes()); brizna.matrix_world = M
if e.op.que != 'forma':
    n = 900; v = azar.uniform(.35, 1, n); u = azar.integers(0, 2, n) * 1.; Q = punto_hoja(u, v)                          # vello en el filo
    pelusa('vello', Q, uno(Q - punto_hoja(np.abs(u - .02), v) + [0, 0, .012]), .022, .0007, "#e8f6c8", caida=(0, 0, .01)).matrix_world = M

    # ---------- rocío y polvo ----------
    lista = []
    for u, v, t, h in ((.71, .893, .078, .80), (.80, .860, .034, .74), (.885, .745, .058, .78)):
        a, b, d = (posar(punto_hoja(np.array(q[0]), np.array(q[1]))) for q in ((u, v), (u + .01, v), (u, v + .002)))
        w = uno(np.cross(b - a, d - a)); lista.append((a, w * np.sign(w @ R[:, 2]), t * TAM, h))
    e.causticas(gotas(lista, agua("rocio", sombra=.95), n=64), [brizna])
    A, N = ala(120, 100, 5); mota = piel("polvo", "#f0dcae", humedo=0, aspero=.8, carne=0)
    for i, j, t in ((30, 62, .0042), (52, 40, .0030), (41, 78, .0026), (74, 55, .0034), (22, 45, .0024)):
        esfera("polvo", posar(A[i, j] + N[i, j] * t * .4), t * TAM, mota, n=8, escala=(1, .8, .7))

# ---------- la vida de los ojos ----------
for s, o in zip((1, -1), partes['ojo']):                                               # a cada uno, en el mismo lugar, un cielo suave y un destello chico
    solo = bpy.data.collections.new('ojo'); solo.objects.link(o); w = np.array(OJO['c']) * [1, s, 1]
    for nombre, n, tam, fuerza, color in (('cielo-ojo', (.42, s * .60, .68), 2.2, 130, "#dcecff"), ('sol-ojo', (.30, s * .66, .69), .34, 60, "#fff4e0")):
        n = R @ H @ uno(giro_ojo(s) @ uno(n)); p = posar(de_cabeza(w)); v = uno(np.array(e.camara.location) - p)
        l = e.ventana(p + 5 * uno(2 * n.dot(v) * n - v), (tam, tam), fuerza, color, a=p, nombre=nombre); l.light_linking.receiver_collection = solo

# ---------- fondo ----------
r = np.random.default_rng(6); hojas = [hoja_de_pasto(f"pasto{i}", c, 2.6, .10, .6) for i, c in enumerate(("#8fd050", "#b4e47a", "#c9ee9a"))]
for h in hojas: repartir(h, [(r.uniform(-3, 3), r.uniform(4, 8), -3.0 + r.uniform(0, .6), r.uniform(0, 6.3), r.uniform(-.35, .35), r.uniform(.6, 1.1)) for _ in range(26)])
e.luces_de_fondo(26, ("#ffffff", "#fffbd0", "#f0ffd8"), fuerza=2.6, zona=((-2.8, 2.8), (4, 10), (-2.4, 2.8)), libre=.8)
e.terminar()
