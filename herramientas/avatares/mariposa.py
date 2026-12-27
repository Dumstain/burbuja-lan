"""Morpho posada con las alas abiertas: azul eléctrico sobre una pradera dorada."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *

e = Estudio("mariposa", cielo=("#93ad35", "#e6c94a", "#ffdf75", "#fff6cc"), suelo="#8a7a2a", halo="#fff6d0", foco=(0, -.12, 0), apertura=.30, sol=4.2, relleno=.5)

# contorno del ala derecha en su plano (x hacia afuera, y hacia la cabeza), visto desde su raíz
ALAS = {
    "delantera": dict(raiz=(.03, .06), borde=[(.05, -.03), (.30, -.10), (.56, -.10), (.76, -.05), (.845, .02), (.865, .14), (.895, .28), (.955, .43), (1.0, .56), (.985, .64),
                      (.92, .675), (.78, .655), (.60, .585), (.40, .455), (.20, .285), (.06, .13)], venas=(.13, .25, .36, .46, .56, .66, .76, .86, .94), celda=(.44, .90, .50)),
    "trasera": dict(raiz=(.03, .02), borde=[(.03, -.05), (.055, -.25), (.10, -.45), (.17, -.62), (.27, -.725), (.38, -.735), (.50, -.69), (.60, -.61), (.69, -.50), (.75, -.37),
                    (.775, -.23), (.76, -.09), (.68, .02), (.50, .09), (.28, .10), (.08, .06)], venas=(.10, .22, .33, .43, .52, .61, .70, .79, .89), celda=(.38, .75, .46)),
}


class Ala:
    def __init__(s, raiz, borde, venas, celda):
        s.raiz = np.array(raiz); s.venas, s.celda = np.array(venas), celda
        b = np.array(borde); t = np.linspace(0, 1, len(b)); q = curva(np.column_stack([t, b]), np.linspace(0, 1, 4000)) - s.raiz
        a = np.unwrap(np.arctan2(q[:, 1], q[:, 0])); s.a0, s.a1 = a[0], a[-1]
        s.ang, s.rad = np.maximum.accumulate(a), np.hypot(*q.T)

    def plano(s, u, v):
        """u: abanico de la raíz (0 atrás, 1 adelante); v: de la raíz al borde."""
        a = s.a0 + (s.a1 - s.a0) * u; r = np.interp(a, s.ang, s.rad)
        d = np.min([np.abs(u - k) for k in s.venas], axis=0) / .05
        r = r * (1 - .016 * np.clip(d, 0, 1)**2 * suave(.6, 1, v))                      # festón suave entre venas
        return s.raiz[0] + v * r * np.cos(a), s.raiz[1] + v * r * np.sin(a), (1 - v) * r

    def vena(s, u, v):
        """Distancia (en unidades) a la vena más cercana. Dentro de la celda no hay venas, solo su contorno."""
        a, b, fin = s.celda; r = np.interp(s.a0 + (s.a1 - s.a0) * u, s.ang, s.rad); arco = (s.a1 - s.a0) * r * np.maximum(v, .02)
        w = u + .035 * np.sin(np.pi * v) * (u - .5); cierre = fin + .06 * np.cos((u - a) / (b - a) * 2 * np.pi)
        d = np.full(u.shape, 9.)
        for k in s.venas:
            dentro = (k > a + .02) & (k < b - .02)
            d = np.minimum(d, np.where(dentro & (v < cierre), 9., np.abs(w - k)))
        for k in (a, b): d = np.minimum(d, np.where(v < cierre, np.abs(w - k), 9.))
        d = d * arco
        return np.minimum(d, np.where((u > a) & (u < b), np.abs(v - cierre) * r, 9.))


def texturas(nombre, ala):
    U, V = texeles(2048, 2048); x, y, orilla = ala.plano(U, V); vena = ala.vena(U, V); delante = nombre == "delantera"
    n = ruido(x * 7, y * 7, octavas=4, semilla=2)
    punta = suave(.55, 1.05, np.hypot(x, y)) * suave(.05, .5, y) if delante else suave(.2, -.6, y) * .35
    ancho = .075 + .15 * punta + .020 * n
    delgado = np.exp(-vena / .020)
    borde = 1 - suave(ancho - .028, ancho + .045, orilla - .055 * delgado)                # el negro sube por las venas
    costa = suave(.945, .985, U) if delante else suave(.10, .02, U)
    raiz = suave(.30, .06, np.hypot(x, y)) * .85
    negro = np.clip(np.maximum.reduce([borde, costa, raiz, np.exp(-(vena / .0055)**2) * .85]), 0, 1)
    # dos hileras de puntos claros, uno por espacio entre venas
    k = np.concatenate([[0.02], ala.venas, [.985]]); medio = (k[1:] + k[:-1]) / 2; arco = (ala.a1 - ala.a0) * np.interp(ala.a0 + (ala.a1 - ala.a0) * U, ala.ang, ala.rad)
    claro = np.zeros(U.shape)
    for m in (medio[2:-1] if delante else medio[1:-1]):
        for lejos, tam in ((.030, .0125), (.074 + (.02 * suave(.6, 1, m) if delante else 0), .017 + .006 * (m > .6))):
            d = np.hypot((U - m) * arco, orilla - lejos) + .003 * n
            claro = np.maximum(claro, 1 - suave(tam * .75, tam * 1.15, d))
    if delante:  # mancha blanca de la punta, junto a la costa
        claro = np.maximum(claro, 1 - suave(.020, .030, np.hypot((x - .74) * .6, (y - .575) * 1.3) + .004 * n))
    # escamas en hileras que siguen al ala; el brillo cambia de una a otra
    va, vb = [ruido(x * 5, y * 5, octavas=3, semilla=k) for k in (41, 42)]  # hileras onduladas: parejas parecen tela
    h, tono = escamas(V * np.interp(ala.a0 + (ala.a1 - ala.a0) * U, ala.ang, ala.rad) * 105 + 5. * va, U * 120 + 4. * vb)
    h = h * (.35 + .65 * suave(-.35, .45, ruido(x * 11, y * 11, octavas=2, semilla=43)))
    fibra = ruido(U * 90, V * 6, octavas=3, semilla=7)
    base = mezclar("#050509", "#1c110d", np.clip(.5 + .5 * n, 0, 1)); base = mezclar(base, "#f7f3ea", claro)
    tela = np.concatenate([base, (1 - negro)[..., None] * (1 - claro)[..., None]], -1)
    valor = .5 + .24 * (tono - .5) + .16 * fibra + .10 * n
    return (imagen('ala-' + nombre, np.clip(tela, 0, 1)), imagen('valor-' + nombre, np.clip(valor, 0, 1), dato=True),
            imagen('alto-' + nombre, .0009 * h + .0007 * tono + .006 * np.exp(-(vena / .006)**2), dato=True))


def material(nombre, ala):
    """Azul de estructura: no es un pigmento, es un color que depende de desde dónde se mire."""
    tela, valor, alto = texturas(nombre, ala); m = Mat('ala-' + nombre)
    t = m.foto(tela); v = m.foto(valor); n = m.relieve(m.foto(alto), 1., .8)
    f = m('LayerWeight', {'Blend': .5, 'Normal': n}).outputs['Facing']
    f = m.op('ADD', f, m.op('MULTIPLY_ADD', v, -.30, .15))
    azul = m.rampa(f, [(0, "#25d3ff"), (.14, "#0a9cff"), (.34, "#0452fb"), (.60, "#1a24dc"), (1, "#4a18b8")])
    metal = m('BsdfPrincipled', {'Base Color': azul, 'Metallic': .88, 'Roughness': .30, 'Normal': n, 'Coat Weight': .4, 'Coat Roughness': .22})
    mate = m('BsdfPrincipled', {'Base Color': t, 'Roughness': .6, 'Normal': n, 'Specular IOR Level': .25, 'Sheen Weight': .1, 'Sheen Roughness': .4})
    s = m.mezcla(m.op('MULTIPLY', t.outputs['Alpha'], 1.), mate, metal)
    luz = m('BsdfTranslucent', {'Color': m.color(t.outputs['Alpha'], (.02, .015, .01), "#1f7dff"), 'Normal': n})
    return m.salir(m.mezcla(.14, s, luz))


def posar(P):
    return girar(np.asarray(P, float) * 1.13 + [0, .07, 0], x=58, y=8, z=16)


e.ventana((-.6, -3.2, 5.6), (2.4, 1.6), 130, '#f2f8ff')  # en el espejo de las alas: el barrido de luz sobre el azul
mats = {k: material(k, Ala(**d)) for k, d in ALAS.items()}
for lado in (1, -1):
    for k, d in ALAS.items():
        ala = Ala(**d); delante = k == "delantera"
        def forma(u, v):
            x, y, orilla = ala.plano(u, v); vena = ala.vena(u, v); r = np.hypot(x, y)
            sube = math.radians((25 if delante else 17) if lado > 0 else (11 if delante else 8))
            z = .035 * np.sin(np.pi * np.clip(x, 0, 1)) - .10 * np.clip(x - .45, 0, 1)**2 - (.05 * y**2) + .012 * np.sin(u * 2 * np.pi * 9) * suave(.3, 1, v)
            z = z + .010 * ruido(x * 4, y * 4 + 9 * lado, octavas=2, semilla=5) + (.022 if delante else 0)
            return posar(np.stack([lado * (x * math.cos(sube) - z * math.sin(sube)), y, x * math.sin(sube) + z * math.cos(sube)], -1))
        malla(f"{k}{lado}", *rejilla(forma, 500, 260), material=mats[k])

# cuerpo: abdomen con anillos, tórax con pelusa corta, cabeza con ojos
def lomo(u, v):
    t = u * 2 * np.pi; y, r = np.moveaxis(curva([(0, -.46, 0), (.03, -.455, .022), (.2, -.36, .044), (.45, -.14, .056), (.55, -.03, .050), (.66, .08, .088), (.80, .20, .092), (.90, .28, .052), (.93, .30, .050), (.97, .350, .068), (1, .405, 0)], v), -1, 0)
    r = r * (1 - .10 * suave(.52, .45, v) * np.abs(np.sin(v * np.pi * 18))**6)
    return posar(np.stack([r * np.cos(t), y, r * .95 * np.sin(t) - .05 * suave(-.05, -.46, y)], -1))
malla("cuerpo", *rejilla(lomo, 64, 400), material=piel("cuerpo", "#1a1416", humedo=.25, aspero=.45, carne=0, Sheen_Weight=.5))
r = np.random.default_rng(3); n = 15000; u, v = r.uniform(0, 1, n), np.where(r.uniform(size=n) < .30, r.uniform(.03, .55, n), r.uniform(.53, .97, n))
d = .004; P = lomo(u, v); N = np.cross(lomo(u + d, v) - P, lomo(u, np.minimum(v + d, 1)) - P); N /= -np.linalg.norm(N, axis=1, keepdims=True) - 1e-9
atras = posar([[0, -1, 0]]) - posar([[0, 0, 0]]); torax = suave(.5, .6, v)
pelusa("pelusa", P, N + atras * .7, .018 + .038 * torax, .0012, mezclar("#3a2a26", "#8a6f5e", r.uniform(size=n) * torax), desorden=.25)
for lado in (1, -1):
    c = np.array([lado * .056, .352, .026]); ojo(posar(c), .047, posar(c + [lado * .8, .35, .55]) - posar(c), iris=("#6b4630", "#2a1712"), pupila=.05, borde=.95, nombre=f"ojo{lado}")
    s = np.linspace(0, 1, 9); p = np.stack([lado * (.018 + .30 * s**1.15), .375 + .40 * s - .05 * s**2, .02 + .16 * np.sin(s * 1.9)], -1)
    h = np.linspace(0, 1, 90); q = curva(np.column_stack([s, p]), h); g = .0052 + .0085 * suave(.80, .94, h); g[-4:] *= [.9, .75, .5, 0]
    malla(f"antena{lado}", *tubo(posar(q), g, 14, 220), material=piel(f"antena{lado}", "#1c1210", aspero=.4, carne=0))
    for y, a in ((.20, .20), (.12, .02), (.04, -.16)):
        p = [(lado * .05, y, -.05), (lado * .16, y + a * .6, -.05), (lado * .20, y + a, -.20), (lado * .19, y + a * 1.1, -.24)]
        malla("pata", *tubo(posar(p), [.010, .008, .006, .004], 10, 40), material=piel("pata", "#1c1210", carne=0))

# la flor donde se posó: dos vueltas de pétalos amarillos y un botón
def flor(centro, mira, tam, en, colores=("#ff9d00", "#ffe35c"), petalos=17, semilla=1):
    r = np.random.default_rng(semilla); eje = Vector(mira).to_track_quat('Z', 'Y').to_matrix(); R = np.array(eje)
    U, V = texeles(256, 512); surco = ruido(U * 16, V * 1.5, octavas=2, semilla=3)
    mp = petalo("petalo", imagen("petalo", np.clip(mezclar(colores[0], colores[1], suave(.05, .8, V)) * (1 + .12 * surco)[..., None], 0, 1)), .5, relieve=imagen("surco", .006 * surco, dato=True), brillo=.2)
    for vuelta in (0, 1):
        for i in range(petalos):
            a0 = (i + .5 * vuelta + r.uniform(-.15, .15)) / petalos * 2 * np.pi; L = tam * r.uniform(.86, 1.05) * (1 - .14 * vuelta); cae = r.uniform(-.10, .22) - .16 * vuelta; giro = r.uniform(-.3, .3)
            def f(u, v):
                w = tam * .16 * np.sin(np.pi * np.clip(.10 + .80 * v, 0, 1))**.6 * np.sqrt(np.clip(1 - np.clip((v - .85) / .15, 0, 1)**2, 0, 1)); k = (u - .5) * 2
                P = np.stack([k * w, tam * .18 + v * L, L * (-cae * v**2 + .10 * np.sin(v * 2.4)) + w * (.28 * k**2 + giro * k * v) + .01 * vuelta], -1)
                return girar(P, z=math.degrees(a0)) @ R.T + centro
            malla("petalo", *rejilla(f, 21, 40), material=mp, en=en)
    # botones en espiral
    n = 170; i = np.arange(n); a, q = i * 2.39996, np.sqrt((i + .5) / n); b = esfera("boton", (0, 0, 0), 1., piel("boton", "#e08a00", humedo=.2, aspero=.5), en, 10, (1, 1, 1.5))
    for k in range(n):
        P = np.array([np.cos(a[k]) * q[k], np.sin(a[k]) * q[k], .55 * (1 - q[k]**2)]) * tam * .23
        o = bpy.data.objects.new("boton", b.data); coleccion(en).objects.link(o); o.location = R @ P + centro; o.scale = (tam * .019,) * 3; hacia(o, R @ np.array([P[0], P[1], tam * .16]))
    b.hide_render = True
flor(np.array([.10, .36, -.42]), (.12, -.62, .78), .72, 'sujeto')
malla("tallo", *tubo([(.10, .40, -.46), (.16, .5, -1.1), (.10, .6, -1.9)], [.035, .03, .03], 16, 40), material=petalo("tallo", "#6f9a2a", .2))

# pradera
r = np.random.default_rng(8); hojas = [hoja_de_pasto(f"pasto{i}", c, 2.2, .055, .4) for i, c in enumerate(("#b8b030", "#8fa52a", "#e3c24a"))]
for h in hojas: repartir(h, [(r.uniform(-3, 3), r.uniform(2.6, 7), -3.0 + r.uniform(0, .5), r.uniform(0, 6.3), r.uniform(-.25, .25), r.uniform(.7, 1.15)) for _ in range(70)])
for x, y, z, t, k in ((-1.75, 4.2, -.9, .42, 2), (1.9, 5.0, -.55, .45, 3), (1.05, 6.5, -1.3, .5, 4), (-.75, 7, -1.45, .5, 5), (-2.4, 6, .35, .4, 6)):
    flor(np.array([x, y, z]), (r.uniform(-.4, .4), -.8, .6), t, 'fondo', ("#ffae00", "#fff0a0") if k % 2 else ("#ffd9a0", "#ffffff"), 11, k)
e.luces_de_fondo(30, ("#fff3c0", "#ffe07a", "#ffffff"), fuerza=4.5, zona=((-2.8, 2.8), (4, 10), (-1.2, 2.8)), libre=.8)
# todo junto, un poco más chico y hacia abajo a la derecha: la punta del ala queda lejos del canto de la burbuja
bpy.context.view_layer.update()
for o in coleccion('sujeto').objects: o.matrix_world = Matrix.Translation((.075, 0, -.05)) @ Matrix.Scale(.93, 4) @ o.matrix_world
e.terminar()
