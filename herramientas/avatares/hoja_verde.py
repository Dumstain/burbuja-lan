"""Hoja tierna a contraluz: la luz la atraviesa, se le ven las venas y tres gotas hacen de lupa."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rocio import *

e = Estudio("hoja", cielo=("#07361f", "#0d5a2c", "#167235", "#2c8a3a"), suelo="#1c5a2a", halo="#e8ff9a", fuerza_halo=.20, foco=(.02, -.10, 0), apertura=.32, sol=4., contraluz=5.6, relleno=.5)
LARGO, PARES = 2.02, 8


# ---------- la hoja en su plano: t a lo largo (0 pecíolo, 1 punta), k de lado (-1 a 1) ----------
def medio_ancho(t):
    t = np.clip(t, 0, 1); p, q = .74, 1.28; alto = p / (p + q)              # una sola fórmula: sin puntos de paso no hay quiebres
    return .49 * (t / alto)**p * ((1 - t) / (1 - alto))**q


def orilla(t, k):
    """La orilla de una hoja de verdad: ondas de distinto largo, ninguna igual a la otra."""
    lado = np.where(k > 0, 11., 37.); return 1 + (.030 * ruido(t * 5 + lado, octavas=2, semilla=3) + .011 * ruido(t * 26 + lado, octavas=2, semilla=8)) * np.abs(k)**4


def nervio(t, k):
    """Distancia a la vena de lado más cercana y su grosor. Las venas salen del centro y se curvan hacia la punta."""
    w = medio_ancho(t) * np.abs(k); salida = t * LARGO - .62 * w - .30 * w * w; paso = LARGO * .86 / PARES
    lugar = salida / paso + np.where(k > 0, .28, 0.); n = np.round(lugar); n = np.clip(n, 1, PARES)
    return np.abs(lugar - n) * paso * .78, w, lugar


def lamina(U, V):
    """Alturas y máscaras de las venas, para la forma y para las imágenes."""
    t, k = V, (U - .5) * 2; d, w, lugar = nervio(t, k)
    centro = np.exp(-(w / (.017 * (1.15 - t) + .004))**2)
    lado = np.exp(-(d / (.0085 * (1.25 - np.abs(k)) + .001))**2) * (1 - suave(.90, .99, np.abs(k)))
    return t, k, d, w, lugar, centro, lado


def texturas():
    U, V = texeles(2048, 2048); t, k, d, w, lugar, centro, lado = lamina(U, V); x, y = k * medio_ancho(t), t * LARGO
    n1 = ruido(x * 5, y * 5, octavas=4, semilla=2)
    # red fina: celdas alargadas entre vena y vena, y otras más chicas adentro
    a, b, _ = celdas(lugar * 4.2 + np.sign(k) * 40, w * 15 + .5 * n1, semilla=3); red = np.exp(-((b - a) / .10)**2)
    a, b, azar = celdas(x * 58 + n1, y * 58, semilla=6); fina = np.exp(-((b - a) / .16)**2)
    vena = np.clip(np.maximum.reduce([centro, lado * .95, red * .42, fina * .20]), 0, 1)
    borde = suave(.93, 1., np.abs(k))
    c = rampa(.5 + .35 * n1 + .22 * (np.abs(k) - .5), [(0, "#49ad12"), (.5, "#6cc914"), (1, "#93dc22")])
    c = mezclar(c, "#d3f08a", np.clip(centro + .75 * lado + .22 * red, 0, 1)); c = mezclar(c, "#c8ee4a", borde * .5)
    # al trasluz la carne es amarilla y la vena, más clara
    luz = rampa(.5 + .30 * n1 + .10 * (azar - .5) + .30 * (t - .5), [(0, "#7fe000"), (.5, "#b8f800"), (1, "#e2ff30")])
    luz = mezclar(luz, "#4f9a00", .40 * fina * (1 - lado)); luz = mezclar(luz, "#ecffa0", np.clip(.8 * centro + .8 * lado + .42 * red, 0, 1))
    alto = -.007 * red - .0022 * fina + .0012 * ruido(x * 90, y * 90, octavas=2, semilla=9)
    alto = alto * (.25 + .75 * suave(.96, .62, t))                 # la punta va de canto: ahí el relieve se vuelve chispas
    return [imagen(*q) for q in (("hoja", np.clip(c, 0, 1)), ("hoja-luz", np.clip(luz, 0, 1)), ("hoja-alto", alto, True))]


def posar(P):
    P = 1.30 * girar(P - np.array([0, LARGO * .5, 0]), y=-14)            # de canto, para que la luz le entre
    return girar(girar(P, x=62), y=43) + np.array([.05, 0, .06])


def forma(U, V):
    t, k, d, w, lugar, centro, lado = lamina(U, V); m = medio_ancho(t)
    w0 = m * k * orilla(t, k); onda = ruido(t * 6 + np.where(k > 0, 3., 21.), octavas=2, semilla=5) * np.abs(k)**3 * .075 * suave(0, .2, t) * suave(1, .8, t)
    canal = .34 * np.abs(w0) - .30 * w0 * w0                       # doblada por la vena del centro
    bulto = .030 * (1 - np.exp(-(d / .055)**2)) * np.sin(np.pi * np.clip(np.abs(k), 0, 1))**.7   # se abomba entre vena y vena
    largo = .16 * np.sin(np.pi * t) - .03 * np.clip(t - .62, 0, 1)**2 * 2 + .03 * np.sin(t * 5)
    return posar(np.stack([w0 + .34 * (t - .45)**2 - .03, t * LARGO, canal + bulto + onda + largo - .012 * centro], -1))


color, luz, alto = texturas()
hoja = malla("hoja", *rejilla(forma, 500, 700), material=petalo("hoja", color, .66, luz=luz, relieve=alto, aspero=.46, brillo=.32))
for n in hoja.active_material.node_tree.nodes:                     # cera, no barniz: el brillo se reparte ancho entre las venas
    if n.type == 'BSDF_PRINCIPLED': n.inputs['Coat Roughness'].default_value = .36
T = np.linspace(0, 1, 30); eje = forma(np.full(30, .5), T); atras = posar(np.array([[0, 0, -1.]])) - posar(np.array([[0, 0, 0.]])); atras = atras[0]
verde = petalo("tallo", "#a5d83a", .3, luz="#dcff60")
malla("vena", *tubo(eje + atras * .010, .017 * (1.12 - T), 14, 160), material=verde)
filo = petalo("filo", "#d4f27a", .5, luz="#f4ffa8", brillo=.6)          # el grueso de la hoja, que agarra la luz
for k in (0., 1.):
    t = np.linspace(.004, .992, 240); malla("filo", *tubo(forma(np.full(240, k), t), .0066 * np.sin(np.pi * t)**.35, 10, 900), material=filo)
base = eje[0]; malla("tallo", *tubo([eje[1] + atras * .01, base + atras * .015, base + [-.16, .02, -.13], base + [-.42, .12, -.24], base + [-.95, .3, -.34]], [.018, .024, .026, .030, .034], 18, 80), material=verde)

e.ventana((2.2, -3.8, 4.8), (2.6, 1.8), 170)
# ---------- gotas ----------
if e.op.que != 'forma':
    sitios = [((-.15, .21), .205), ((.33, .00), .140), ((-.30, -.36), .112), ((.40, .47), .046), ((.10, .50), .034), ((-.47, .02), .032), ((.03, -.20), .040), ((.19, -.26), .022),
              ((-.50, -.42), .028), ((.50, .24), .024), ((.58, .62), .020), ((.21, .28), .018), ((-.30, .40), .018), ((-.10, -.44), .022)]
    asentar([(p, m, t) for (p, m), (_, t) in zip(donde(e, [s for s, _ in sitios]), sitios)], [hoja], luz="#f4ffc0", sombra=.85)

# ---------- la selva clara de atrás y una hoja encima del foco ----------
r = np.random.default_rng(21)
def otra(u, v):
    k = (u - .5) * 2; w = medio_ancho(v) * k
    return np.stack([w, v * LARGO, .3 * np.abs(w) - .5 * v**2], -1)
for i, (c, l) in enumerate((("#2f9a2a", "#7fe020"), ("#1f7f35", "#4fc030"), ("#6cc52a", "#d0ff50"))):
    m = malla(f"otra{i}", *rejilla(otra, 21, 30), material=petalo(f"otra{i}", c, .55, luz=l), en='fondo')
    lugares = []
    while len(lugares) < 9:
        x, z = r.uniform(-3, 3), r.uniform(-3, 2.2)
        if np.hypot(x, z) > 1.5: lugares.append((x, r.uniform(4, 8), z, r.uniform(0, 6.3), r.uniform(.2, 1.6), r.uniform(.45, .9)))
    repartir(m, lugares)
e.luces_de_fondo(18, ("#d2f53c", "#f2ff62", "#8fe63a"), fuerza=.30, zona=((-2.8, 2.8), (4, 10), (-2.6, 2.8)), tam=(.03, .13), libre=1.)
velar_circulos()
e.terminar()
