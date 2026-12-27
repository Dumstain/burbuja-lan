"""Medusa que alumbra: campana de vidrio rosa con filo de luz, y tentáculos que se dejan llevar en agua honda."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *


def hondo(x, z):
    """Agua honda: negra azulada abajo, con la claridad de la superficie llegando de arriba a la derecha."""
    n = ruido(x * .35, z * .35, octavas=3, semilla=9)
    c = rampa(z / 5.6 + .5 + .10 * n, [(0, "#020722"), (.35, "#04124a"), (.70, "#082a78"), (1, "#1957ab")])
    a = np.arctan2(x - 3.2, 6.4 - z); r = np.hypot(x - 3.2, z - 6.4)
    rayo = suave(-.05, .5, ruido(a * 9, a * 0, octavas=3, semilla=6)) * suave(8.5, 2.5, r)
    return c * (1 + .9 * rayo)[..., None] + (.30 * np.exp(-((x - 2.5)**2 + (z - 2.9)**2) / 3.5))[..., None] * col("#8fd0ff")


e = Estudio("medusa", telon=hondo, suelo="#08123c", foco=(0, -.35, .2), apertura=.26, sol=4, relleno=.22, contraluz=5, bruma=.22)
LOBULOS = 16
AFUERA = [(0, 0, .600), (.18, .20, .575), (.36, .385, .485), (.54, .520, .340), (.72, .605, .160), (.88, .625, .010), (1, .600, -.085)]
ADENTRO = [(0, 0, .430), (.18, .17, .410), (.36, .330, .335), (.54, .455, .215), (.72, .545, .085), (.88, .590, -.020), (1, .597, -.083)]


def posar(P): return girar(np.asarray(P, float) * 1.19 + [0, 0, .24], x=13, y=-17, z=0) + [-.11, 0, .12]


def campana(perfil, u, v):
    q = curva(perfil, v); r, z = q[..., 0], q[..., 1]; t = u * 2 * np.pi; k = suave(.55, 1, v)
    fest = np.abs(np.cos(t * LOBULOS / 2))**.8                                         # lóbulos del borde
    r = r * (1 + .022 * k * np.cos(t * LOBULOS) + .030 * k * np.sin(3 * t + .7)); z = z - .050 * suave(.80, 1, v) * (fest - .5) + .030 * k * np.sin(2 * t + 2.1)
    r = r * (1 - .010 * suave(.15, .5, v) * (1 - k) * np.cos(t * LOBULOS))
    return np.stack([r * np.cos(t), r * np.sin(t), z], -1)


def vena(U, V):
    """Canales que salen del centro y se parten en dos camino al borde."""
    t = U * LOBULOS; d = np.abs((t + .5) % 1 - .5)
    abre = .25 * suave(.45, .80, V); a = np.abs(d - abre); fino = np.minimum(a, np.abs(d - .5 * suave(.62, .95, V)) + .03)
    return fino / LOBULOS * 2 * np.pi * np.maximum(.62 * V, .02)


# ---------- campana ----------
U, V = texeles(4096, 1024); n = ruido(np.cos(U * 2 * np.pi) * 5, np.sin(U * 2 * np.pi) * 5, V * 5, octavas=4, semilla=3)
fibra = ruido(U * 260, V * 5, octavas=3, semilla=8); peca = celdas(U * 150, V * 34, semilla=4)
pintas = (1 - suave(.10, .22, peca[0])) * (peca[2] > .45) * suave(.05, .3, V) * suave(1, .7, V)
borde = suave(.90, .985, V); canal = np.exp(-(vena(U, V) / .0055)**2) * suave(.10, .3, V)
tono = rampa(V + .08 * n, [(0, "#ffd3ec"), (.30, "#ff8fd0"), (.62, "#f05fc4"), (.86, "#b45cf0"), (1, "#ffc4f4")])
tela_afuera = np.concatenate([np.clip(tono * (1 + .25 * fibra)[..., None] + .5 * pintas[..., None], 0, 1), np.clip(.05 + .07 * n + .08 * fibra + .40 * pintas + .35 * borde + .08 * suave(.5, .9, V), .02, .9)[..., None]], -1)
tela_adentro = np.concatenate([np.clip(mezclar(tono, "#fff0fb", canal), 0, 1), np.clip(.05 + .55 * canal + .10 * suave(.35, 0, V) + .5 * borde, 0, 1)[..., None]], -1)


def gelatina(nombre, tela, luz, reflejo):
    """Casi agua: lo que se ve es su canto, lo pintado y la luz que lleva por dentro."""
    m = Mat(nombre); t = m.foto(imagen(nombre, tela)); a = t.outputs['Alpha']
    cuerpo = m.mezcla(.55, m('BsdfPrincipled', {'Base Color': t, 'Roughness': .4, 'Specular IOR Level': .2}), m('BsdfTranslucent', {'Color': t}))
    cuerpo = m.suma(cuerpo, m('Emission', {'Color': t, 'Strength': luz}))
    f = m('LayerWeight', {'Blend': .5}).outputs['Facing']; canto = m.op('POWER', f, 2.6)
    s = m.mezcla(m.op('MINIMUM', m.op('ADD', a, m.op('MULTIPLY', canto, .35)), 1.), m('BsdfTransparent'), cuerpo)
    s = m.suma(s, m('Emission', {'Color': m.rampa(canto, [(0, "#c04bff"), (.35, "#ff56c8"), (1, "#ffc6f2")]), 'Strength': m.op('MULTIPLY', canto, .85 * reflejo)}))
    if reflejo: s = m.mezcla(m.op('MULTIPLY_ADD', m.op('POWER', f, 4.), .45, .045), s, m('BsdfGlossy', {'Roughness': .06}))
    return m.salir(s)


p1, c1, uv1 = rejilla(lambda u, v: posar(campana(AFUERA, u, v)), 600, 220, v=(.0005, 1)); p2, c2, uv2 = rejilla(lambda u, v: posar(campana(ADENTRO, u, v)), 600, 220, v=(.0005, 1))
malla("campana", p1, c1, uv1, gelatina("campana", tela_afuera, .35, 1.)); malla("bajo", p2, c2[:, ::-1], uv2, gelatina("bajo", tela_adentro, .7, 0.))


# ---------- lo de adentro ----------
def encendido(nombre, base, punta, luz, alfa=(1, 1), canto=None):
    """Tejido que alumbra; se apaga y se aclara hacia la punta (v de la malla)."""
    m = Mat(nombre); x = m('SeparateXYZ', {0: m('TexCoord').outputs['UV']}).outputs[0]
    c = m.rampa(x, [(0, base), (1, punta)]); f = m('LayerWeight', {'Blend': .5}).outputs['Facing']
    s = m.mezcla(.5, m('BsdfPrincipled', {'Base Color': c, 'Roughness': .35, 'Coat Weight': .4}), m('BsdfTranslucent', {'Color': c}))
    s = m.suma(s, m('Emission', {'Color': c, 'Strength': m('MapRange', {0: x, 1: 0., 2: 1., 3: luz, 4: luz * .35})}))
    a = m.op('ADD', m('MapRange', {0: x, 1: 0., 2: 1., 3: alfa[0], 4: alfa[1]}), m.op('MULTIPLY', m.op('POWER', f, 2.), .4))
    return m.salir(m.mezcla(m.op('MINIMUM', a, 1.), m('BsdfTransparent'), s))


herradura = encendido("herradura", "#f0128f", "#f0128f", .9, (.9, .9))
for k in range(4):  # cuatro herraduras: el trébol que se le ve a través de la campana
    a0 = k * np.pi / 2 + .5; t = np.linspace(-2.45, 2.45, 26); q = .118 * (1 + .10 * np.cos(9 * t))
    x, y = .205 + q * np.cos(t + np.pi) * 1.0, q * np.sin(t + np.pi); r = np.hypot(x, y); z = curva([(b, c) for _, b, c in ADENTRO], np.clip(r, 0, .59)) - .035 + .012 * np.sin(11 * t)
    g = .030 * np.sqrt(np.clip(1 - (t / 2.46)**8, 0, 1)) * (1 + .25 * np.sin(15 * t))
    malla("herradura", *tubo(posar(np.stack([x * np.cos(a0) - y * np.sin(a0), x * np.sin(a0) + y * np.cos(a0), z], -1)), g, 18, 160), material=herradura)


def corriente(s, x0, y0, z0, largo, fase, vaiven, junta=.30, ritmo=5.4):
    """Camino de un tentáculo: cuelga, se junta un poco y ondula con retraso."""
    z = z0 - largo * s; f = ritmo * s * largo - fase
    x = x0 * (1 - junta * suave(0, .6, s)) + vaiven * s**.8 * np.sin(f) + .16 * s**1.6 + .02 * np.sin(2.3 * f) * suave(0, .15, s)
    y = y0 * (1 - junta * suave(0, .6, s)) + vaiven * .8 * s**.8 * np.cos(f * .9 + 1)
    return np.stack([x, y, z], -1)


r = np.random.default_rng(6); s = np.linspace(0, 1, 40); hilos = [encendido(f"hilo{i}", *c, 1.1, (.85, .34)) for i, c in enumerate((("#ff86d8", "#b58cff"), ("#e58cff", "#8fa8ff"), ("#ffc0ea", "#d79bff")))]
for i in range(50):  # nacen por dentro del borde, que les tapa la raíz
    a = (i + r.uniform(-.38, .38)) / 50; q = campana(ADENTRO, np.array(a), np.array(.90)) * [.975, .975, 1]; largo = r.choice([r.uniform(.45, .70), r.uniform(.75, .95), r.uniform(1., 1.18)], p=[.3, .45, .25])
    P = corriente(s, *q, largo, 2 * np.pi * a + r.uniform(-.7, .7), r.uniform(.04, .10), r.uniform(.08, .34), r.uniform(4., 7.)); h = np.linspace(0, 1, 260)
    g = r.choice([.7, .95, 1.35], p=[.4, .35, .25]) * .0088 * (1 - .86 * h**.8) * np.sqrt(np.clip(h / .05, 0, 1)) * (1 + .16 * ruido(h * largo * 14, h * 0, octavas=2, semilla=40 + i))
    P = curva(np.column_stack([s, posar(P)]), h); g[-1] = 0
    malla("hilo", *tubo(P, g, 10, 260), material=hilos[i % 3])


# brazos: cintas rizadas
U, V = texeles(1024, 1024); q = np.abs(U - .5) * 2; n = ruido(U * 10, V * 26, octavas=4, semilla=5)
encaje = np.clip(.42 + .25 * n + .55 * suave(.72, .97, q) + .5 * np.exp(-(q / .10)**2), 0, 1) * suave(1.0, .86, V)
c = mezclar(rampa(V + .10 * n, [(0, "#e2408f"), (.5, "#f070c6"), (1, "#b088ff")]), "#fff1fb", .80 * suave(.70, 1, q))
c = c * (.72 + .28 * suave(-.25, .35, n))[..., None]
m = Mat("brazo"); t = m.foto(imagen("brazo", np.concatenate([np.clip(c, 0, 1), encaje[..., None]], -1)))
s_ = m.suma(m.mezcla(.5, m('BsdfPrincipled', {'Base Color': t, 'Roughness': .4, 'Coat Weight': .3}), m('BsdfTranslucent', {'Color': t})), m('Emission', {'Color': t, 'Strength': .28}))
brazo = m.salir(m.mezcla(t.outputs['Alpha'], m('BsdfTransparent'), s_))
for k in range(4):
    a = k * np.pi / 2 + .25; largo = (1.02, .90, 1.10, .84)[k]
    def f(u, v):
        C = corriente(v, .10 * np.cos(a), .10 * np.sin(a), .33, largo + .33, 1.4 * k + 1.2, .085); w = (u - .5) * 2
        ancho = .105 * np.sin(np.pi * np.clip(.10 + .90 * v, 0, 1))**.55 * (1 - .45 * v) + .004; g = a + 2.1 * v + .5 * k
        riza = np.abs(w)**1.6 * (.026 * np.sin(v * 58 + 5 * ruido(v * 6 + 9 * k, octavas=2) + 2.2 * np.sign(w)) + .007 * np.sin(v * 118 + 4 * np.sign(w)))
        B, N = np.stack([np.cos(g), np.sin(g), 0 * g], -1), np.stack([-np.sin(g), np.cos(g), 0 * g], -1)
        return posar(C + B * (w * ancho * (1 + .30 * ruido(v * 17 + 5 * k, np.sign(w) * 3, octavas=2, semilla=9)))[..., None] + N * (riza + .05 * w**2 * np.sin(v * 9 + k))[..., None])
    malla("brazo", *rejilla(f, 41, 700), material=brazo)

# una perla de luz en cada muesca del borde
perla = brillo("perla", "#fff0ff", 5.)
for k in range(LOBULOS): esfera("perla", posar(campana(AFUERA, np.array((k + .5) / LOBULOS), np.array(.995))), .0115, perla, n=12)
l = bpy.data.lights.new("lumbre", 'POINT'); l.energy = 5; l.color = col("#ff7fd0"); l.shadow_soft_size = .15
o = bpy.data.objects.new("lumbre", l); e.esc.collection.objects.link(o); o.location = posar([0, 0, .12])

for o in (e.sol, bpy.data.objects['ventana']): o.visible_glossy = False  # su reflejo caía a media campana, como un objeto adentro
e.ventana((-3.5, -4.5, 3.5), (2.6, 2.6), 60, "#cfe6ff").visible_glossy = False
e.luces_de_fondo(15, ("#7fc8ff", "#c9a6ff", "#e8f4ff"), fuerza=1.8, libre=.95, tam=(.006, .05), zona=((-2.6, 2.6), (3, 10), (-2.6, 2.6)))
e.terminar()
