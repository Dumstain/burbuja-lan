"""Margarita abierta de tres cuartos: pétalos blancos con surcos y rocío, centro de botones dorados."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rocio import *

e = Estudio("margarita", cielo=("#8fd0f2", "#5cb6ee", "#3b9fe6", "#4aa8ea", "#7cc6f3"), suelo="#6f9a4a", foco=(0, -.22, 0), apertura=.22, sol=2.75, relleno=.62, fuerza_halo=.5, campo=2.62)
r = np.random.default_rng(4)
R = np.array(Vector((.27, -.76, .50)).to_track_quat('Z', 'Y').to_matrix()); CENTRO = np.array([.05, 0, .09])
mundo = lambda P: np.asarray(P) @ R.T + CENTRO


# ---------- pétalos ----------
def surcos(k, v):
    """Dos surcos hondos a lo largo y pliegues finos entre ellos."""
    return -np.exp(-((np.abs(k) - .36) / .15)**2) * suave(.02, .25, v) * (1 - .45 * v)


def pieles():
    U, V = texeles(512, 1024); k = np.sin((U - .5) * np.pi); fino = ruido(k * 13, V * 2.2, octavas=3, semilla=3)
    c = mezclar("#dfe9a0", "#fafaf8", suave(-.02, .30, V + .03 * fino)); c = c * (1 + .035 * fino + .13 * surcos(k, V))[..., None]
    luz = mezclar("#e8f0a0", "#f4f6ff", suave(.0, .4, V)) * (1 + .22 * fino)[..., None]
    return petalo("petalo", imagen("petalo", np.clip(c, 0, 1)), .36, luz=imagen("petalo-luz", np.clip(luz, 0, 1)), relieve=imagen("surcos", .0042 * fino, dato=True), brillo=.18, aspero=.5)


tela = pieles(); petalos = []; VUELTAS = ((13, .98, .045, .112, 0.), (13, 1.06, .0, .113, .5))
for cuantos, largo, sube, ancho, corre in VUELTAS:
    for i in range(cuantos):
        a = (i + corre + r.uniform(-.045, .045)) / cuantos * 360 + 7; L = (largo - .18) * r.uniform(.94, 1.04); W = ancho * r.uniform(.92, 1.07)
        alza, cae, canal, tuerce, lado, s = r.uniform(.28, .40), r.uniform(.32, .50), r.uniform(.10, .34), r.uniform(-.20, .20), r.uniform(-.045, .045), 10 * i + cuantos * corre
        if corre and i == 9: cae += .10                                          # uno ya se vence
        def f(u, v):
            k = np.sin((u - .5) * np.pi); w = W * (.42 + .58 * suave(0, .62, v)) * (1 - .10 * suave(.75, 1, v))
            fin = 1 - .115 * (1 - np.sqrt(1 - .985 * k * k)) - .030 * np.exp(-((np.abs(k) - .36) / .10)**2)   # punta redonda con dos muescas
            y = v * (1 + (fin - 1) * suave(.45, 1, v))
            z = L * (alza * y - cae * y * y) + w * canal * k * k + .34 * w * surcos(k, v) + tuerce * k * w * y + .016 * ruido(k * 1.3 + s, v * 3, octavas=2, semilla=6)
            return mundo(girar(np.stack([k * w + lado * L * y * y, .18 + y * L, z + sube - .03], -1), z=a))
        petalos.append(malla("petalo", *rejilla(f, 65, 120), material=tela))

# ---------- centro ----------
ANCHO, ALTO = .285, .165
domo = lambda q: ALTO * (1 - q**2.2)**.8 + .035
malla("fondo-boton", *rejilla(lambda u, v: mundo(np.stack([v * ANCHO * np.cos(u), v * ANCHO * np.sin(u), domo(v) - .015], -1)), 97, 40, (0, 2 * np.pi)), material=piel("miel", "#7d6a08", humedo=0, carne=0))
oro = Mat("oro"); tinte = oro('ObjectInfo').outputs['Color']; punta = oro('SeparateXYZ', {0: oro('TexCoord').outputs['Object']}).outputs[2]
oro.salir(oro('BsdfPrincipled', {'Base Color': oro.color(oro('MapRange', {0: punta, 1: -.2, 2: 1.1}), (1., .52, .0), tinte), 'Roughness': .5, 'Subsurface Weight': .35, 'Subsurface Radius': (1., .45, .08),
                                 'Subsurface Scale': .35, 'Coat Weight': .15, 'Coat Roughness': .3}))


def capullo(u, v):
    """Botón cerrado: cinco gajos que se juntan en la punta."""
    t = v * np.pi; w = np.sin(t)**.85 * (1 + .07 * np.cos(5 * u) * np.cos(t / 2 - .9))
    return np.stack([w * np.cos(u), w * np.sin(u), -1.35 * np.cos(t) - .22 * np.exp(-(np.sin(t) / .25)**2) * (t > 1.6)], -1)


def abierta(u, v):
    """Florecita abierta: campana de labio grueso con cinco lóbulos redondos."""
    a = np.clip(v / .6, 0, 1); b = np.clip((v - .6) / .4, 0, 1); lobulo = 1 + .13 * np.cos(5 * u) * suave(.3, .6, v)
    w = (.46 + .42 * a**1.6 - .17 * (1 - np.cos(np.pi * np.clip(b * 2, 0, 1))) - .3 * np.clip(b * 2 - 1, 0, 1)) * lobulo
    z = -1. + 2. * a + .20 * np.sin(np.pi * np.clip(b * 2, 0, 1)) - .9 * np.clip(b * 2 - 1, 0, 1) + .10 * np.cos(5 * u) * suave(.4, .6, v)
    return np.stack([w * np.cos(u), w * np.sin(u), z], -1)


n = 270; i = np.arange(n); q = np.sqrt((i + .5) / n) * .985; a = i * 2.39996
formas = {k: malla(k, *rejilla(g, 41, 24, (0, 2 * np.pi)), material=oro) for k, g in (("capullo", capullo), ("abierta", abierta))}
formas["pistilo"] = esfera("pistilo", (0, 0, 0), 1., oro, n=10, escala=(.30, .30, .95))
tonos = rampa(q + r.uniform(-.05, .05, n), [(0, "#c9d42a"), (.22, "#f4dc1c"), (.45, "#ffd21a"), (.75, "#ffc81a"), (1, "#ffbe1c")])
for k in range(n):
    p = np.array([np.cos(a[k]) * q[k] * ANCHO, np.sin(a[k]) * q[k] * ANCHO, domo(q[k])]); m = np.array([p[0] * 1.5, p[1] * 1.5, .22]) + r.normal(0, .012, 3)
    lista = [("capullo", 0., .0135 + .003 * q[k])] if q[k] < .66 or r.uniform() < .15 else [("abierta", .006, .0175), ("pistilo", .025, .0165)]
    for cual, sube, t in lista:
        o = bpy.data.objects.new(cual, formas[cual].data); coleccion('sujeto').objects.link(o); o.scale = (t * r.uniform(.92, 1.08),) * 3
        o.location = mundo(p + m / np.linalg.norm(m) * sube); hacia(o, R @ m, r.uniform(0, 6)); o.color = [*np.clip(tonos[k] * r.uniform(.9, 1.1), 0, 1), 1]
for o in formas.values(): o.hide_render = True

# tallo y cáliz
malla("tallo", *tubo([mundo([0, 0, -.02]), mundo([0, -.02, -.25]), (-.02, .42, -.75), (-.10, .55, -1.4), (-.16, .6, -2.2)], [.12, .05, .036, .036, .036], 20, 90), material=petalo("tallo", "#6fae2e", .2))

# ---------- rocío ----------
if e.op.que != 'forma':
    sitios = [((-.52, .32), .060), ((-.66, .02), .036), ((-.30, .60), .034), ((.42, .46), .068), ((.62, .14), .036), ((.34, -.52), .056), ((.08, .74), .040), ((-.30, -.50), .046), ((-.46, -.34), .024),
              ((.58, -.22), .044), ((.02, -.62), .028), ((.30, .62), .022), ((-.70, .22), .020), ((-.44, .20), .018), ((.52, .34), .020), ((.24, -.42), .018)]
    asentar([(p, m, t) for (p, m), (_, t) in zip(donde(e, [s for s, _ in sitios]), sitios)], petalos, agua("rocio", "#a9dcff", 1.6, sombra=1.), alto=.74, foco=.30, sombra=.42)

# ---------- pradera ----------
r = np.random.default_rng(8); pasto = [hoja_de_pasto(f"pasto{i}", c, 2.2, .07, .45) for i, c in enumerate(("#5fae2c", "#8cc63a", "#3f9a34"))]
for h in pasto: repartir(h, [(r.uniform(-3.2, 3.2), r.uniform(2.8, 7), -3.05 + r.uniform(0, .5), r.uniform(0, 6.3), r.uniform(-.28, .28), r.uniform(.7, 1.12)) for _ in range(75)])
# pocos círculos, anchos y apenas más claros que el cielo: chicos y blancos se leen como nieve
for lado in (-1, 1): e.luces_de_fondo(4, ("#cfeaff", "#fff1c8"), fuerza=.13, zona=(sorted((lado * 1.5, lado * 2.9)), (6, 10), (-.4, 2.6)), tam=(.13, .24), semilla=5 + lado)
velar_circulos()
e.terminar()
