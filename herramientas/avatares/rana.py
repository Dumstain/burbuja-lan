"""Una rana de ojos rojos asomada al borde de una hoja mojada, con la selva oscura detrás. Su forma y su color viven en rana_forma.py."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *
import rana_forma as R

e = Estudio("rana", cielo=("#04140d", "#0a2c18", "#14502a", "#2f7d3c"), suelo="#0d3018", halo="#d8f08a", fuerza_halo=.30, foco=R.de_cabeza(R.OJO + .8 * R.R_OJO * R.MIRA), apertura=.10, campo=2.65, altura=1.3, sol=6.5, relleno=.42, contraluz=6)

# ---------- la rana ----------
p, c = R.solido(R.rana, R.CAJA, .0055 if e.foto else .0085); tinte, dedos, dobla, avance, luz = R.color(p, True)
m = Mat("rana"); g = m('TexCoord').outputs['Object']; dato = lambda n: m('Attribute', attribute_name=n).outputs['Fac']; nube = lambda escala: m('TexNoise', {'Vector': g, 'Scale': escala, 'Detail': 3.}).outputs[0]
grano = m('TexVoronoi', {'Vector': g, 'Scale': 138., 'Randomness': 1.}, feature='SMOOTH_F1').outputs['Distance']; fino = nube(260.); zona = m('MapRange', {0: nube(5.2), 1: .34, 2: .66, 3: .50, 4: 1.50}).outputs[0]     # zonas más lisas y zonas más granuladas
marcado = m.op('MULTIPLY', dato('grano'), zona); bolitas = m.op('ADD', m.op('MULTIPLY', grano, -.0072), m.op('MULTIPLY', fino, .0020))
# en los dedos: arruguitas de lado a lado en cada coyuntura, y una piel casi lisa con sus altibajos
raya = m.op('MULTIPLY', m.op('POWER', m.op('MULTIPLY_ADD', m.op('SINE', m.op('MULTIPLY_ADD', dato('avance'), 150., m.op('MULTIPLY', nube(15.), 17.))), .5, .5), 3.), m.op('MULTIPLY', dato('dobla'), m('MapRange', {0: nube(34.), 1: .40, 2: .62, 3: 0., 4: 1.}).outputs[0]))
dedo = m.op('ADD', m.op('MULTIPLY', raya, -.0030), m.op('MULTIPLY', dato('dedos'), m.op('ADD', m.op('MULTIPLY', nube(30.), .0042), m.op('MULTIPLY', nube(150.), .0011))))
altura = m.op('ADD', m.op('MULTIPLY', bolitas, marcado), dedo); altura_agua = m.op('ADD', m.op('MULTIPLY', bolitas, m.op('MULTIPLY', m.op('MULTIPLY', m.op('MULTIPLY_ADD', marcado, .6, 1.2), m('MapRange', {0: dato('grano'), 1: .14, 2: .32, 3: .15, 4: 1.}).outputs[0]), m.op('SUBTRACT', 1., dato('dedos')))), m.op('MULTIPLY', dedo, 1.1))      # la humedad se nota en los brillos, no en la sombra de cada grano
seco = m('MapRange', {0: nube(13.), 1: .30, 2: .70, 3: .16, 4: .34}).outputs[0]
charquito = m('MapRange', {0: m.op('ADD', m.op('MULTIPLY', nube(118.), .62), m.op('MULTIPLY', nube(31.), .38)), 1: .43, 2: .61, 3: .06, 4: 1.45}).outputs[0]      # el agua no está pareja: el brillo sale en muchos pedacitos
mojado = m.op('MULTIPLY', dato('mojado'), m.op('MAXIMUM', charquito, m.op('MULTIPLY', dato('dedos'), m('MapRange', {0: m.op('ADD', m.op('MULTIPLY', nube(19.), .5), m.op('MULTIPLY', nube(74.), .5)), 1: .43, 2: .57, 3: .08, 4: 1.2}).outputs[0])))
tono = m.color(m.op('MULTIPLY', m.op('MULTIPLY', grano, marcado), .34), m('Attribute', attribute_name='tinte').outputs['Vector'], (.35, .55, .25), 'MULTIPLY'); tono = m.color(m.op('MULTIPLY', raya, .55), tono, (.55, .30, .25), 'MULTIPLY')
m.salir(m('BsdfPrincipled', {'Base Color': tono, 'Roughness': m.op('ADD', seco, .24), 'Specular IOR Level': .16, 'Subsurface Weight': m.op('MULTIPLY_ADD', dato('luz'), .45, m.op('MULTIPLY_ADD', dato('dedos'), .30, .06)),
                             'Subsurface Radius': m.color(dato('dedos'), (.6, .8, .3), (1., .34, .08)), 'Subsurface Scale': .030, 'Coat Weight': mojado, 'Coat Roughness': m.op('MULTIPLY', seco, m.op('MULTIPLY_ADD', dato('dedos'), -.18, .78)), 'Coat IOR': m.op('MULTIPLY_ADD', dato('dedos'), .12, 1.38), 'Coat Normal': m.relieve(m.op('MULTIPLY', altura_agua, m.op('MULTIPLY_ADD', m.op('MAXIMUM', dato('dedos'), m.op('MULTIPLY', dato('lomo'), .45)), -.8, 1.8)), 1., 1.),
                             'Normal': m.relieve(altura, 1., 1.)}))
def anotar(o, **datos):
    for n, v in datos.items(): v = np.asarray(v, np.float32); o.data.attributes.new(n, 'FLOAT' if v.ndim == 1 else 'FLOAT_VECTOR', 'POINT').data.foreach_set('value' if v.ndim == 1 else 'vector', v.ravel())
    return o
piel_ = anotar(malla("rana", p, c, None, m), tinte=tinte, dedos=dedos, dobla=dobla, avance=avance, luz=luz, grano=(1 - dedos) * R.rugosa(p), mojado=R.mojada(p), lomo=suave(.25, .60, R.a_tronco(p)[:, 0]))


TOPE = 112.; U, V = texeles(2048, 1024); a, r = U * 2 * np.pi, V * TOPE; iris = np.clip(R.color_ojo(r * np.cos(a), r * np.sin(a)), 0, 1)
def ojo_rojo(lado):
    """Iris hundido con sus vetas y pupila parada, el filo del párpado, y encima la córnea mojada, que devuelve un claro de cielo entre hojas."""
    s = np.array([1, lado, 1]); mira = R.uno(R.EJES @ ((R.MIRA if lado > 0 else R.MIRA_LEJOS) * s)); arriba = R.EJES[:, 2]; arriba = R.uno(arriba - mira * arriba.dot(mira)); der = np.cross(arriba, mira); centro = R.de_cabeza(R.OJO * s)
    i = imagen(f"iris{lado}", iris)
    def bola(u, v, hundido=.10 if lado > 0 else 0.):                                       # el lejano, sin hundir: la córnea dobla la luz y a la orilla se le ve la pupila
        a, r = u * 2 * np.pi, np.radians(v * TOPE); h = np.cos(r) - hundido * (1 - suave(.35, .72, v)); return np.sin(r)[..., None] * (np.cos(a)[..., None] * der + np.sin(a)[..., None] * arriba) + h[..., None] * mira
    m = Mat(f"iris{lado}"); t = m.foto(i); malla(f"iris{lado}", *rejilla(lambda u, v: centro + .985 * R.R_OJO * bola(u, v), 193, 110), material=m.salir(m('BsdfPrincipled', {'Base Color': t, 'Roughness': .6, 'Specular IOR Level': 0., 'Emission Color': t, 'Emission Strength': .10 if lado > 0 else .45})))
    m = Mat(f"parpado{lado}"); q, k, tono = R.filo_parpado(lado)
    m.salir(m('BsdfPrincipled', {'Base Color': m('Attribute', attribute_name='tinte').outputs['Vector'], 'Roughness': .40, 'Subsurface Weight': .12, 'Subsurface Radius': (.9, .6, .3), 'Subsurface Scale': .02, 'Coat Weight': .35, 'Coat Roughness': .2})); anotar(malla(f"parpado{lado}", q, k, None, m), tinte=tono)
    m = Mat(f"cornea{lado}"); n = m.mezcla(m.op('MULTIPLY', m('Fresnel', {'IOR': 1.376}), .55), m('BsdfTransparent'), m('BsdfGlossy', {'Roughness': .085}))
    i = imagen(f"reflejo{lado}", R.reflejo_ojo(bola(U, V, 0), np.array(e.camara.location) - centro, np.array([0, 0, 1.]))); n = m.suma(n, m('Emission', {'Color': m.foto(i), 'Strength': 1.}))
    q, k, uv = rejilla(lambda u, v: centro + R.R_OJO * bola(u, v, 0), 193, 110); fuera = malla(f"cornea{lado}", q, k[:, ::-1], uv, m.salir(n)); fuera.visible_shadow = False; return fuera


# el reflejo de cada ojo ya va en su córnea: el sol, el contraluz y la ventana no se ven en ellos
ojos = [ojo_rojo(1), ojo_rojo(-1)]; menos = bpy.data.collections.new("menos-ojos"); [menos.objects.link(k) for k in ojos]
for k in menos.collection_objects: k.light_linking.link_state = 'EXCLUDE'
for l in (e.sol, e.contraluz): l.light_linking.receiver_collection = menos
# un destello chico y sin luz mate, desde arriba de la cámara: le saca un punto de brillo a cada grano mojado
chispa = e._sol("chispa-rana", (-.22, -.82, .53), 2.1, "#f6fcff", 2.5); chispa.visible_diffuse = False
# a la piel la ventana la alumbra igual, pero sin dejarle un manchón blanco: el brillo es nada más el del sol, entre los granos
solo = bpy.data.collections.new("solo-rana"); solo.objects.link(piel_); aparte = bpy.data.collections.new("menos-rana"); [aparte.objects.link(k) for k in [piel_] + ojos]
for k in aparte.collection_objects: k.light_linking.link_state = 'EXCLUDE'
chispa.light_linking.receiver_collection = solo; w = bpy.data.objects['ventana']; w.light_linking.receiver_collection = aparte
# el contraluz le da su orilla, pero la parte mate va a poco más de un tercio: entera le deja en el lomo un velo blanquecino, como de aerógrafo
e.contraluz.light_linking.receiver_collection = aparte
for parte, brilla in ((.36, False), (.60, True)): l = e._sol("contraluz-rana", CONTRALUZ, 6 * parte, "#ffe9c4", 9); l.visible_glossy = brilla; l.light_linking.receiver_collection = solo
# y un velo de luz pareja nada más para ella: sin él, la garganta solo recibe el verde que rebota de la hoja
for l in (e.ventana((3.6, -5.2, 5.2), (1.7, 1.5), 170, "#fff8ec"), e.ventana((-2.2, -6.2, -.9), (3.4, 2.4), 22, "#f6e0ff")): l.visible_glossy = False; l.light_linking.receiver_collection = solo


# ---------- la hoja ----------
def hoja(u, v):
    """u a lo ancho, v a lo largo. La misma superficie donde se apoyan los dedos, con sus nervios."""
    a = -1.75 + 3.5 * v; b = (u - .5) * 2 * R.medio_ancho(a)
    x = .94 * a - .34 * (b - .52); y = .34 * a + .94 * (b - .52)
    return x, y, R.alto_hoja(a, b, True), a, b, R.nervios(a, b)


U, V = texeles(2048, 2048); x, y, z, a, b, ner = hoja(U, V); n = ruido(x * 4, y * 4, octavas=4, semilla=2); red = celdas(a * 26, b * 26, semilla=3)
cc = rampa(np.abs(b) + .1 * n, [(0, "#1d8a54"), (.35, "#0b6240"), (.75, "#07503a")]) * (1 + .15 * n)[..., None]
claro = np.maximum(np.exp(-(b / .020)**2), .75 * np.exp(-((1 - ner) * 0 + ner) / .07) * suave(.95, .2, np.abs(U - .5) * 2)); cc = mezclar(cc, "#8fe0a0", .8 * claro)
cc = mezclar(cc, "#3fae72", .25 * (1 - suave(.0, .10, red[1] - red[0]))); cc = mezclar(cc, "#b6e88a", .5 * suave(.982, .996, np.abs(U - .5) * 2))
hoja_ = malla("hoja", *rejilla(lambda u, v: R.acostar(np.stack(hoja(u, v)[:3], -1)), 360, 700), material=petalo("hoja", imagen("hoja", np.clip(cc, 0, 1)), .28, imagen("hoja-luz", np.clip(cc * [1.6, 1.5, .5], 0, 1)),
              imagen("hoja-alto", .0009 * suave(0, .2, red[1] - red[0]) + .001 * n, dato=True), aspero=.6, brillo=.16))

# ---------- selva ----------
r = np.random.default_rng(11)
def fronda(nombre, color, luz):
    def f(u, v):
        w = .42 * np.sin(np.pi * np.clip(v * .95 + .03, 0, 1))**.8; k = (u - .5) * 2
        return np.stack([k * w, -.5 * v**2 + .10 * np.abs(k), v * 2.2 - .5 * v**2], -1)
    return malla(nombre, *rejilla(f, 11, 30), material=petalo(nombre, color, .5, luz, aspero=.7, brillo=0), en='fondo')
for i, (c0, l0) in enumerate((("#0d4a22", "#2f9a2c"), ("#0a3a2a", "#1f7a4a"), ("#1b6a1e", "#7fc832"))):
    repartir(fronda(f"fronda{i}", c0, l0), [(r.uniform(-3, 3), r.uniform(3.2, 7.5), r.uniform(-3.2, .6), r.uniform(0, 6.28), r.uniform(-1.1, 1.1), r.uniform(.7, 1.3)) for _ in range(9)])

sobre_hoja = [(-.17, -.71, .050), (.86, -.70, .066), (.68, -.60, .030), (1.02, -.69, .038), (-.33, -.60, .042), (-.05, -.61, .028), (.10, -.55, .020), (-.57, -1.07, .036), (-.30, -1.05, .020), (.76, -.82, .024), (-.80, -.70, .034)]
rocio = gotas([(*donde(e, [(x0, z0)])[0], t, .90) for x0, z0, t in sobre_hoja])
e.causticas(rocio, [hoja_])
gotas([(*donde(e, [(x0, z0)])[0], t, .60) for x0, z0, t in ((.46, .21, .018), (.55, .27, .012), (.68, .24, .015), (-.30, .42, .011), (.36, .28, .009))], agua("rocio-lomo", sombra=.95))
e.ventana((-3.8, -4.5, 3.8), (2.6, 2.6), 90, "#e6f6ff").visible_glossy = False                # rellena sin dejar otro disco en los ojos
e.luces_de_fondo(16, ("#f6ffb0", "#c8ff9a", "#fff0c0"), fuerza=2., libre=.95, tam=(.008, .07), zona=((-2.8, 2.8), (3.5, 10), (-1.6, 2.8)))
e.terminar()
