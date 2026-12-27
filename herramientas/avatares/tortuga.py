"""Una tortuga verde que sube hacia la luz: café cálido contra agua fría. La forma y las escamas viven en tortuga_forma.py."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *
import tortuga_forma as T


def mar(x, z):
    """Agua con sol: los rayos salen de un punto fuera del cuadro, arriba a la derecha."""
    c = rampa(z / 5.4 + .5 + .05 * ruido(x * .4, z * .4, octavas=2, semilla=9), [(0, "#066a74"), (.22, "#159f98"), (.42, "#45cdb8"), (.62, "#78e6cf"), (1, "#b4f7e0")])
    a = np.arctan2(x - 3.4, 6.2 - z); r = np.hypot(x - 3.4, z - 6.2)
    rayo = .65 * suave(-.05, .45, ruido(a * 8, a * 0, octavas=2, semilla=6)) + .35 * suave(-.1, .5, ruido(a * 21, a * 0, octavas=2, semilla=2))
    return c * (1 + (1.7 * rayo * suave(11, 2.5, r) - .22))[..., None] + (.38 * np.exp(-((x - 2.3)**2 + (z - 2.7)**2) / 3.2))[..., None] * col("#fffbe0")


e = Estudio("tortuga", telon=mar, suelo="#2a8f86", foco=(.1, -.22, .1), apertura=.11, campo=2.65, sol=16.5, relleno=.55, contraluz=5)

# En sus propias medidas: x hacia la cabeza, y a su izquierda, z hacia el lomo.
RUMBO = np.array([.83, -.126, .544]); LOMO = np.array([-.48, -.66, .58]); TAM = 1.12; CENTRO = np.array([-.07, .15, .01])
h = RUMBO / np.linalg.norm(RUMBO); d = LOMO - h * LOMO.dot(h); d /= np.linalg.norm(d); BASE = np.stack([h, np.cross(d, h), d])


AGUA = (-.15, .55)                                                                 # de aquí a allá, hacia el fondo y hacia la cola, el agua se va comiendo el color


def nadar(P): return np.asarray(P, float) @ BASE * TAM + CENTRO


def bajo_el_agua(nombre, color, aspero, relieve=None, carne=.06, humedo=.05):
    """Cuerno o piel dentro del agua: entre agua y cuerno casi no hay salto de índice, así que brilla poco, ancho y suave; un velo turquesa crece con la distancia."""
    m = Mat(nombre); e = {'Base Color': color(m), 'Roughness': aspero(m), 'IOR': 1.17, 'Coat Weight': humedo, 'Coat Roughness': .30, 'Coat IOR': 1.35,
                          'Subsurface Weight': carne, 'Subsurface Radius': col("#ffb58a"), 'Subsurface Scale': .03}
    if relieve is not None: e['Normal'] = m.relieve(m.foto(relieve), TAM)
    x, y, _ = m('SeparateXYZ', {0: m('NewGeometry').outputs['Position']}).outputs; lejos = m('MapRange', {0: m.op('MULTIPLY_ADD', x, -.45, y), 1: AGUA[0], 2: AGUA[1], 3: .016, 4: .19}, interpolation_type='SMOOTHSTEP').outputs[0]
    return m.salir(m.mezcla(lejos, m('BsdfPrincipled', e), m('Emission', {'Color': "#46c4b2", 'Strength': .8})))


(c, alturas), piel_ = T.todo(e.op.salida, e.foto); c, alturas = imagen("concha", c), imagen("concha-alto", alturas, dato=True)
P, k, _ = rejilla(T.concha, 900, 360, v=(.002, 1))
malla("concha", nadar(P), k, P[:, :2] / T.LADO_CONCHA + [.55, .5], bajo_el_agua("concha", lambda m: m.foto(c), lambda m: m.foto(c).outputs['Alpha'], alturas, carne=.03))
PIEL = bajo_el_agua("piel", lambda m: m('Gamma', {'Color': m('Attribute', attribute_name='tinte').outputs['Color'], 'Gamma': 1.14}), lambda m: m('Attribute', attribute_name='tinte').outputs['Alpha'])
for P, k, t in piel_: malla("piel", nadar(P), k, material=PIEL).data.attributes.new('tinte', 'FLOAT_COLOR', 'POINT').data.foreach_set('color', t.ravel())

# ---------- ojos ----------
for lado in (1, -1):
    o, n = T.ojo_centro(lado); mira = nadar(T.de_cabeza(o + n)) - nadar(T.de_cabeza(o))
    globo, cornea = ojo(nadar(T.de_cabeza(o)), T.GLOBO * T.H * TAM, mira, iris=("#050404", "#050404"), pupila=.80, borde=.96, blanco="#050404", nombre=f"ojo{lado}")
    for n in cornea.active_material.node_tree.nodes:  # dentro del agua la córnea casi no refleja: el ojo queda negro
        if n.type == 'MATH' and n.operation == 'MULTIPLY': n.inputs[1].default_value = .8
        if n.type == 'BSDF_GLOSSY': n.inputs['Roughness'].default_value = .20           # el cielo se refleja apagado y de orilla suave: no es una chispa de muñeco
    for n in globo.active_material.node_tree.nodes:
        if n.type == 'BSDF_PRINCIPLED': n.inputs['Specular IOR Level'].default_value = .08
# el brillito húmedo del ojo cercano: una luz que solo él ve, puesta donde el párpado la deja pasar
solo = bpy.data.collections.new("solo-ojo"); solo.objects.link(cornea)
punto, de = T.brillito(BASE @ ((np.array(e.camara.location) - CENTRO) / TAM)); punto = nadar(punto); de = de @ BASE
chispa = e.ventana(punto + 7.5 * de, (3.0, 1.5), 500, "#9fbccf", a=punto); chispa.light_linking.receiver_collection = solo

burbujas([((-.62, -.5, .72), .050), ((-.50, -.2, .90), .030), ((-.74, 0, .93), .022), ((.86, -.4, .56), .034)])
def ondas(x, y):
    """La red de luz que el sol pinta al pasar por las olas."""
    a, b, _ = celdas(x * 3.1 + .7 * ruido(x * 2.6, y * 2.6, semilla=3), y * 3.1 + .7 * ruido(x * 2.6, y * 2.6, semilla=8), semilla=5)
    return np.clip(.46 + .62 * np.exp(-(b - a) / .10), 0, 1)
e.tamiz(ondas, nitidez=.25); e.ventana((-3.5, -5, 2.5), (3, 3), 75, "#f0fff8").visible_glossy = False           # rellena sin dejar otro disco en el ojo
for n in e.esc.world.node_tree.nodes:  # horizonte sin filo: si no, se ve como una raya en el ojo
    if n.type == 'VALTORGB': n.color_ramp.elements[1].position = .25; n.color_ramp.elements[2].position = .70; n.color_ramp.elements[3].position = .82
e.luces_de_fondo(12, ("#f4fff4", "#fff4cf"), fuerza=1.45, zona=((-2.8, 2.8), (3, 10), (-.2, 2.8)), libre=.9, tam=(.013, .10), semilla=7)
e.terminar()
