"""La gota que acaba de caer: la corona se abre y una perla queda arriba con el mundo de cabeza adentro."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rocio import *

e = Estudio("gota", suelo="#3fcfd6", foco=(0, -.35, 0), apertura=.25, altura=1.1, sol=4., relleno=.95, campo=2.55)
e.esc.cycles.max_bounces, e.esc.cycles.transmission_bounces = 48, 40   # la pared lleva la luz de rebote en rebote: con pocos sale negra
SEMILLA = 5
AGUA = -.44                                    # altura del agua quieta
r = np.random.default_rng(SEMILLA); DEDOS = 13
paso = 2 * np.pi / DEDOS
angulo = (np.arange(DEDOS) + r.uniform(-.30, .30, DEDOS)) * paso; largo = r.uniform(.05, .31, DEDOS); perla = r.uniform(.040, .060, DEDOS); abre = r.uniform(.35, .75, DEDOS)
corte = np.append(angulo[0] - (angulo[0] + 2 * np.pi - angulo[-1]) / 2, (angulo[1:] + angulo[:-1]) / 2)


def radio_corona(h): return .455 + .20 * np.clip(h, 0, 2)**1.6


def liquido(x, y, z):
    ro, th = np.hypot(x, y), np.arctan2(y, x)
    t = (th - corte[0]) % (2 * np.pi) + corte[0]; k = np.searchsorted(corte, t, 'right') - 1; dif = t - angulo[k]
    bulto = np.exp(-(dif / (.30 * paso))**2)
    # la superficie: hueco adentro con un montecito al centro, ondas que se alejan afuera
    fuera = np.clip(ro - .56, 0, None)
    w = .050 * np.cos(fuera * 2 * np.pi / .27) * np.exp(-fuera / .55) * suave(.45, .62, ro) - .10 * (1 - suave(.16, .50, ro)) + .07 * np.exp(-(ro / .13)**2)
    w = w + (.010 * ruido(x * 2.2, y * 2.2, octavas=2, semilla=4) + .0045 * ruido(x * 7, y * 7, octavas=2, semilla=12)) * suave(.55, 1.1, ro)
    mar = (z - AGUA - w) * .9
    # la pared, delgada y abierta hacia arriba, con costillas que terminan en dedos
    alto = .33 + .075 * bulto + .03 * np.sin(2 * th + 1); h = (z - AGUA) / .36
    R = radio_corona(h) + .016 * bulto * np.clip(h, 0, 1); grueso = .012 + .030 * np.exp(-np.clip(h, 0, 9) * 3) + .008 * bulto
    pared = np.maximum((np.abs(ro - R) - grueso) * .85, z - AGUA - alto)
    borde = np.hypot(ro - radio_corona(alto / .36) - .016 * bulto, z - AGUA - alto) - .026 - .008 * bulto
    corona = union_suave(pared, borde, .03)
    # dedos: cono que se adelgaza y termina en perla
    q, l = ro * np.cos(dif) - radio_corona(alto / .36) - .012, ro * np.sin(dif); zz = z - AGUA - alto; L, a = largo[k], abre[k]
    s = np.clip((q * a + zz) / (a * a + 1) / L, 0, 1); d = np.sqrt((q - a * L * s)**2 + l**2 + (zz - L * s)**2) - (.038 - .018 * s)
    d = union_suave(d, np.sqrt((q - a * L)**2 + l**2 + (zz - L)**2) - perla[k], .022)
    return union_suave(union_suave(corona, d, .035), mar, .085)


p, c, _ = isosuperficie(liquido, ((-1.05, -1.05, AGUA - .20), (1.05, 1.05, .44)), .0075 if e.foto else .012, alcance=9, abierta=True)
def tinte(m):  # la lámina de la corona es delgada: se tiñe por altura para que se recorte contra la luz
    z = m('SeparateXYZ', {0: m('TexCoord').outputs['Object']}).outputs[2]
    return m.rampa(m.op('MULTIPLY', m.op('SUBTRACT', z, AGUA), 2.), [(0, "#f6ffff"), (.10, "#f2ffff"), (.34, "#9deef0"), (.70, "#86e6ec"), (1, "#a6f0f4")])


def canto(m, fuerza, filo, piso):
    """El canto encendido: en la orilla de una gota la luz siempre se dobla hacia el cielo claro."""
    return m('Emission', {'Color': "#c4fcfa", 'Strength': m.op('MULTIPLY', m.op('ADD', m.op('POWER', m('LayerWeight', {'Blend': .5}).outputs['Facing'], filo), piso), fuerza)})


def liquida(nombre, color, fuerza, filo, piso=0.):
    m = Mat(nombre); v = m('BsdfPrincipled', {'Base Color': color(m) if callable(color) else color, 'Transmission Weight': 1., 'Roughness': 0., 'IOR': 1.333})
    f = fuerza(m) if callable(fuerza) else fuerza
    return m.salir(m.mezcla(m.op('MULTIPLY', m('LightPath').outputs['Is Shadow Ray'], .8), m.suma(v, canto(m, f, filo, piso)), m('BsdfTransparent')), m('VolumeAbsorption', {'Color': "#38e4e4", 'Density': .8}) if color is tinte else None)


sobre_el_agua = lambda m: m('MapRange', {0: m('SeparateXYZ', {0: m('TexCoord').outputs['Object']}).outputs[2], 1: AGUA + .04, 2: AGUA + .34, 3: .06, 4: 1.}).outputs[0]
malla("corona", p, c, material=liquida("agua", tinte, sobre_el_agua, 1.9, .03))

# la perla y las gotas que saltaron
perlas = [((.02, 0, .60), .325, 1.03)]
for x, y, z, t in ((-.60, -.12, .40, .050), (.70, -.05, .47, .044), (-.47, .20, .62, .030), (.86, .1, .05, .030), (-.88, -.2, .02, .036), (.50, .1, .72, .022), (-.30, -.1, .95, .022)):
    perlas.append(((x, y, z), t, r.uniform(.95, 1.12)))
suelta = liquida("perla", "#f4ffff", .9, 7.)
for i, (lugar, t, estira) in enumerate(perlas): esfera("perla", lugar, t, suelta, n=80 if i == 0 else 32, escala=(1, 1, estira))

# ---------- el mundo que se ve de cabeza dentro de la perla: bóveda de cielo sin esquinas y estanque que se funde con ella ----------
LEJOS, FONDO, ORILLA = 12., -1.9, "#0f93a8"
def boveda(u, v):
    a, h = np.radians((u - .5) * 230), np.radians(-14 + 104 * v)
    return np.stack([LEJOS * np.sin(a) * np.cos(h), LEJOS * np.cos(a) * np.cos(h), LEJOS * np.sin(h)], -1)
U, V = texeles(2048, 1024); a, h = (U - .5) * 230, -14 + 104 * V; P = boveda(U, V) / LEJOS
c = rampa(h, [(-9, ORILLA), (-3, "#07839b"), (2, "#067795"), (8, "#0784a3"), (13, "#1fa9c4"), (26, "#8adcf2"), (55, "#4fb2ec"), (90, "#2f86d6")])
c = mezclar(c, "#9fecec", .85 * np.exp(-((a - 15)**2 / 90 + (h - 9)**2 / 60)))                       # claridad del lado del sol
n = ruido(P[..., 0] * 2.6, P[..., 1] * 2.6, P[..., 2] * 4.5, octavas=5, semilla=6); c = mezclar(c, "#ffffff", suave(.02, .34, n) * suave(13, 25, h))
malla("boveda", *rejilla(boveda, 90, 45), material=brillo("boveda", imagen("boveda", c), 1.), en='fondo').visible_shadow = False
e.telon.hide_render = True
U, V = texeles(768, 768); x, y = (U - .5) * 24, (V - .5) * 24
a, b, _ = celdas(x * 1.5 + .4 * ruido(x, y, semilla=3), y * 1.5 + .4 * ruido(x, y, semilla=8), semilla=5); ro = np.hypot(x, y - .6)
hondo = rampa(ro / 7, [(0, "#58eeec"), (.20, "#12bfca"), (.45, "#0fa5b6"), (1, "#0f9db0")]) * (.85 + .8 * np.exp(-(b - a) / .12))[..., None] * 1.5
hondo = mezclar(hondo, ORILLA, suave(4.5, 9.5, ro))
malla("estanque", *rejilla(lambda u, v: np.stack([(u - .5) * 24, (v - .5) * 24, 0 * u + FONDO], -1), 2, 2), material=brillo("estanque", imagen("estanque", hondo), 1.), en='fondo')


# ---------- luces de orilla suave: el agua las repite como un espejo y un foco recortado se ve de papel ----------
def pantalla(lugar, tam, fuerza, color):
    m = Mat("pantalla"); d = m('VectorMath', {0: m('TexCoord').outputs['UV'], 1: (.5, .5, 0)}, operation='DISTANCE').outputs['Value']
    k = m('MapRange', {0: d, 1: .5, 2: .05}, interpolation_type='SMOOTHERSTEP').outputs[0]
    m.salir(m.mezcla(k, m('BsdfTransparent'), m('Emission', {'Color': color, 'Strength': fuerza})))
    o = malla("pantalla", *rejilla(lambda u, v: np.stack([(u - .5) * tam[0], (v - .5) * tam[1], 0 * u], -1), 2, 2), material=m, en='luz'); o.location = lugar; e.apuntar(o)
    o.visible_shadow = o.visible_camera = False


bpy.data.objects['ventana'].visible_glossy = False
pantalla((3.6, -5.2, 5.2), (3.8, 3.4), 15, "#fffaf0"); pantalla((-3.6, 5, 4.6), (4.6, 3.6), 14, "#ffffff"); pantalla((3.4, 6, 4.2), (4.2, 3.), 10, "#fff8e6")
for lado in (-1, 1): e.luces_de_fondo(5, ("#c8ffff", "#fff3cc"), fuerza=.35, zona=(sorted((lado * 1.7, lado * 3)), (5, 9), (-.1, 2.2)), tam=(.03, .08), semilla=7 + lado)
velar_circulos()
e.terminar()
