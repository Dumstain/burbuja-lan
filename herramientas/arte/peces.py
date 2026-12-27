"""Los peces que nadan: el pez payaso de los avatares y el pececito plateado, en hojas de cuadros que empalman.

    python herramientas/arte/peces.py                                pagina/src/arte/pez-nado.webp y pececito-nado.webp
    python herramientas/arte/peces.py prueba 320 pez 0 4 8 12        una tira con esos cuadros en <salida>/pruebas
    python herramientas/arte/peces.py forma 1608 pez                 la forma sola, en gris y de perfil puro, para medirla contra una foto
El animal es el de herramientas/avatares/pez.py, que se arma estirado; aquí se le pone el nado, la luz del agua y la cámara.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from comun import *
import pez as payaso
from pez import Columna, TAU, bisagra, campana

HOJAS = {'pez': dict(cuadros=16, columnas=4, ancho=320, alto=240, tope=180, opaca=.92, tela=.80), 'pececito': dict(cuadros=12, columnas=4, ancho=160, alto=80, tope=40, opaca=.86)}
AGUA = "#2f8fc4"   # el azul de la caída, a media altura
estudio.SOL = np.array([.30, -.42, .86]) / np.linalg.norm([.30, -.42, .86])   # bajo el agua la luz viene de arriba


# ---------- la luz del agua ----------
def leer(o):
    P = np.empty(len(o.data.vertices) * 3, np.float32); o.data.vertices.foreach_get('co', P); return P.reshape(-1, 3).astype(float)


def mover_malla(o, P):
    o.data.vertices.foreach_set('co', np.asarray(P, np.float32).ravel()); o.data.update()


def red(x, y, puntos=17, fino=.030, semilla=6):
    """La red de luz de la superficie, que se repite de orilla a orilla (x, y de 0 a 1): empalma al recorrerla."""
    r = np.random.default_rng(semilla).random((puntos, 2)); x = x + .025 * np.sin(TAU * (y * 2 + .1)) + .015 * np.sin(TAU * (y * 3 + x)); y = y + .025 * np.sin(TAU * (x * 2 + .3)) + .015 * np.sin(TAU * (x * 3 - y))
    d = np.sort([np.hypot((x - a + .5) % 1 - .5, (y - b + .5) % 1 - .5) for a, b in r], axis=0)[:3]
    return np.exp(-(d[1] - d[0]) / fino) + .5 * np.exp(-(d[2] - d[0]) / (fino * 1.6))


def bajo_el_agua(s, red_de=.62, nitidez=1.4, sombra=.38, **luz):
    """La luz del mar y, encima, la red del sol que recorre el lomo. red_de: cada cuánto se repite, en L (una vuelta por coletazo: es lo que avanza el pez)."""
    payaso.mar(s, **luz); s._detras(AGUA); s.sol.data.angle = math.radians(nitidez)
    U, V = texeles(512, 512); m = Mat('red'); s.corre = m('Value'); uv = m('SeparateXYZ', {0: m('TexCoord').outputs['UV']}).outputs
    im = m('TexImage', {'Vector': m('CombineXYZ', {0: m.op('ADD', uv[0], s.corre), 1: uv[1]})}); im.image = imagen('red', np.clip(sombra + (1.35 - sombra) * red(U, V), 0, 1.6) / 1.6, dato=True); im.extension = 'REPEAT'
    m.salir(m('BsdfTransparent', {'Color': m.op('MULTIPLY', im, 1.)}))
    S = estudio.SOL; x = np.array([1, 0, 0]) - S * S[0]; x /= np.linalg.norm(x); y = np.cross(S, x); t = red_de * payaso.ESCALA; n = 4   # baldosas a cada lado
    P, k, uv = rejilla(lambda u, v: ((u - .5) * 2 * n * t)[..., None] * x + ((v - .5) * 2 * n * t)[..., None] * y + S * 2.5, 2, 2); o = malla('red', P, k, uv * 2 * n, m, en='luz')
    for k in ('camera', 'diffuse', 'glossy', 'transmission'): setattr(o, 'visible_' + k, False)


# ---------- el pez payaso ----------
POSE, DESDE_ARRIBA, CAMPO = dict(x=2, y=0, z=-16), 6, 1.46   # la cabeza hacia la cámara y ella un poco arriba: de perfil exacto, la onda del cuerpo va hacia el fondo y no se ve


def nadar_payaso(s, cuadros, total):
    bajo_el_agua(s, brilla=True); p = payaso.Pez(); c = payaso.coletazo(); s.sol.data.energy *= 1.5; payaso.luz_de_las_pares(s)   # el sol sí brilla en la piel mojada, roto por las escamas
    for i in cuadros:
        t = i / total * TAU; f = payaso.nado(t, c); s.corre.outputs[0].default_value = i / total
        p.posar(lambda n, P: payaso.en_escena(f(n, P), **POSE)); s.disparar(f'pez-{i:02d}')


def forma_payaso(s):
    p = payaso.Pez(gris=True); p.posar(lambda n, P: payaso.en_escena(P, centro=(-.61, 0, 0))); s.encuadre(0, 60, (0, 0), 1.34 * payaso.ESCALA); s.barro('pez', ((0, 0), (0, 89), (75, 0)))


# ---------- el pececito plateado: un pejerrey ----------
# s, lomo, panza, medio grueso, como en pez.py
HUSO = [(0, .000, -.004, 0), (.010, .013, -.015, .009), (.03, .023, -.026, .017), (.07, .037, -.041, .027), (.13, .051, -.057, .035), (.20, .063, -.071, .040), (.30, .074, -.084, .044), (.42, .079, -.089, .045), (.55, .075, -.083, .041),
        (.68, .063, -.067, .033), (.80, .047, -.048, .023), (.90, .035, -.033, .014), (.96, .031, -.030, .008), (.99, .030, -.029, .0042), (1.02, .024, -.024, .0016), (1.045, .013, -.013, .0006), (1.06, 0, 0, 0)]
OJITO, R_OJITO = np.array([.078, .008]), .0265
H = np.array(HUSO); H[:, 0] = np.sqrt(H[:, 0]); huso = lambda s: np.moveaxis(curva(H, np.sqrt(np.clip(s, 0, 1.06))), -1, 0)


def cuerpo_de_huso(u, v):
    s = 1.06 * v**1.6; a, b, w = huso(s); c, z = np.cos(u * TAU), np.sin(u * TAU)
    y = w * np.sign(c) * np.abs(c)**.92; z = (a + b) / 2 + (a - b) / 2 * np.sign(z) * np.abs(z)**.97; g = s - .215 + .9 * (z + .01)**2; lado = np.sign(y) * suave(0, .012, np.abs(y))
    d = .0022 * suave(-.06, -.002, g) * suave(.004, -.001, g) + .0026 * campana(np.hypot(s - OJITO[0], z - OJITO[1]), .034)                       # borde del opérculo y cuenca del ojo
    return np.stack([-s, y + lado * (d - .0020 * campana(z + .010 + .25 * s, .0022) * suave(.040, .025, s)), z], -1)              # y la raya de la boca


# Dos tomas de cada cuadro, con la misma forma: la plata callada y la plata que devuelve el sol. La hoja las mezcla: cada pez destella una vez por coletazo
PLATA = {'reposo': dict(vientre=("#e9f1f3", "#dfe9ec", "#cfdfe2"), espejo=.80, iris=("#6d8a92", "#b4c8cd"), luz=dict(luz=1.15, pozo="#6aa9c8", costado="#b9dcea", arriba="#ffffff")),
         'destello': dict(vientre=("#e4f0f5", "#f2f8fa", "#e6f0f3"), espejo=.66, iris=("#7f9aa1", "#c3d5d9"), luz=dict(luz=1.75, pozo="#a9d3e6", costado="#e2f2f8", claro="#f4fbfe", arriba="#ffffff"))}
GOLPE = 5   # el cuadro en que más brilla
brillo_de = lambda i, total: .25 + .75 * np.cos(np.pi / 4 * min(abs((i - GOLPE + total / 2) % total - total / 2), 2))**2   # de reposo a reposo, 4 cuadros


def pintar_huso(plata):
    V, U = texeles(1024, 1024); P = cuerpo_de_huso(U, V); s, y, z = -P[..., 0], P[..., 1], P[..., 2]; a, b, _ = huso(s); h = np.clip((2 * z - a - b) / np.maximum(a - b, 1e-3), -1, 1); n = payaso.nubes(s * 14, z * 30, y * 30, octavas=3, semilla=3)
    k = h + .05 * n; c = rampa(k, [*zip((-1, -.2, .20), plata['vientre']), (.34, "#93b4b8"), (.50, "#3f686f"), (.72, "#234a54"), (1, "#16353e")])   # vientre de espejo, lomo verde azul oscuro
    raya = campana(h - .20, .10) * suave(.17, .26, s) * suave(1.02, .95, s); c = mezclar(c, "#f7fcff", .85 * raya); c = mezclar(c, "#2a5a66", .55 * campana(h - .345, .045) * suave(.17, .30, s))   # la franja plateada y su sombra
    alto, tono, *_ = payaso.tejas(s, z, .020, .013); cuero = suave(.21, .25, s); c = c * (1 + cuero * (.10 * (alto - .6) + .16 * (tono - .5)))[..., None]
    c = mezclar(c, "#6f9098", .22 * campana(s - .218 + .9 * (z + .01)**2, .006) * suave(.045, .02, np.abs(z + .01))); c = mezclar(c, "#33474c", .5 * campana(z + .010 + .25 * s, .0022) * suave(.040, .025, s))
    espejo = plata['espejo'] * suave(.55, .22, k) * (1 - .35 * suave(.05, .0, s))
    return np.clip(c, 0, 1), espejo, payaso.ESCALA * cuero * .0004 * alto


def velilla(nombre, base, punta, n, y=lambda u, v: 0 * u, alfa=.34, filo=.25):
    """Aleta de vidrio: casi solo se ven los radios y una orilla apenas gris."""
    f = lambda u, v: (lambda w, q: np.stack([-q[..., 0], y(u, v), q[..., 1]], -1))(v, curva(base, u) * (1 - v[..., None]) + curva(punta, u) * v[..., None])
    U, V = texeles(512, 256); p = np.abs((U * n) % 1 - .5) * 2; rayo = campana(1 - p, .34 * (1 - .4 * V)); a = np.clip(alfa * (.55 + .9 * rayo) + filo * suave(.72, .97, V) + .4 * suave(.18, 0, V), 0, 1)
    c = mezclar(mezclar("#c9dcdf", "#8fb0b6", .5 * rayo), "#4c6f77", .55 * suave(.70, 1, V)); malla(nombre, *rejilla(f, 80, 30), material=petalo(nombre, imagen(nombre, c), .5, alfa=imagen(nombre + '-alfa', a, dato=True), aspero=.35, brillo=.2))


def nadar_pececito(s, cuadros, total, toma):
    plata = PLATA[toma]
    bajo_el_agua(s, **plata['luz'], red_de=.8, nitidez=12, brilla=True)   # el costado de espejo sí devuelve el sol, por destellos, al mecerse
    c, espejo, rel = pintar_huso(plata); P, k, uv = rejilla(cuerpo_de_huso, 220, 320); m = Mat('plata'); h = m.relieve(m.foto(imagen('plata-relieve', rel, dato=True)), 1.)
    m.salir(m('BsdfPrincipled', {'Base Color': m.foto(imagen('plata', c)), 'Metallic': m.foto(imagen('plata-espejo', espejo, dato=True)), 'Roughness': .30, 'Specular IOR Level': .4, 'Normal': h})); malla('cuerpo', P, k, uv[:, ::-1], m)
    velilla('dorsal', [(0, .505, .068), (1, .600, .064)], [(0, .545, .128), (.3, .575, .134), (.7, .610, .104), (1, .640, .080)], 9)
    velilla('anal', [(0, .665, -.064), (1, .800, -.042)], [(0, .700, -.112), (.3, .730, -.108), (.7, .785, -.076), (1, .830, -.056)], 13)
    velilla('cola', [(0, .990, .026), (.5, 1.005, 0), (1, .990, -.026)], [(0, 1.170, .128), (.06, 1.205, .132), (.22, 1.165, .080), (.42, 1.105, .022), (.5, 1.095, 0), (.58, 1.105, -.022), (.78, 1.165, -.080), (.94, 1.205, -.132), (1, 1.170, -.128)], 20, alfa=.50, filo=.30)
    for l in (-1, 1):
        velilla(f'pectoral{l}', [(0, .235, .018), (1, .245, -.006)], [(0, .335, .044), (.5, .365, .020), (1, .325, -.008)], 8, lambda u, v, l=l: l * (.040 + .022 * v))
        velilla(f'pelvica{l}', [(0, .470, -.080), (1, .500, -.081)], [(0, .520, -.122), (1, .555, -.104)], 5, lambda u, v, l=l: l * (.012 + .012 * v))
        U, V = texeles(256, 128); a, r = U * TAU, V; iris = mezclar(*plata['iris'], .5 - .5 * np.sin(a)); iris = mezclar(iris, "#04080a", suave(.72, .58, r)); e = np.array([-OJITO[0], l * .0265, OJITO[1]]); n_ = np.array([.22, l, .10]); n_ /= np.linalg.norm(n_); x = np.cross([0, 0, 1.], n_); x /= np.linalg.norm(x); w = np.cross(n_, x)
        g = lambda u, v: e + R_OJITO * v[..., None] * (np.cos(u * TAU)[..., None] * x + np.sin(u * TAU)[..., None] * w) + .0058 * np.sqrt(np.clip(1 - v**2, 0, 1))[..., None] * n_
        Q, q, uv = rejilla(g, 49, 24); malla(f'ojo{l}', Q, q[:, ::-1], uv, piel(f'ojo{l}', imagen(f'ojo{l}', iris), humedo=.3, aspero=.35, carne=0))
    partes = {o.name: (o, leer(o)) for o in coleccion('sujeto').objects}; col_ = Columna(((0, .022), (.22, .014), (.5, .032), (.8, .058), (1., .080), (1.21, .110), (1.4, .135)), 1.2)
    for i in cuadros:
        t = i / total * TAU; ahora, tarde = col_.en(t), col_.en(t - .30); s.corre.outputs[0].default_value = i / total
        for n, (o, P) in partes.items():
            Q = ahora(P)
            if n == 'cola': k = suave(1.0, 1.18, -P[:, 0])[:, None]; Q = Q + (tarde(P) - Q) * k
            elif n.startswith('pectoral'): l = np.sign(P[:, 1].mean()); raiz = np.array([-.24, l * .041, .006]); Q = ahora(bisagra(P, raiz, (0, .1, 1), -l * (-4 + 10 * np.sin(t + l)) * suave(0, .05, np.linalg.norm(P - raiz, axis=1))))
            mover_malla(o, payaso.en_escena(Q, x=6 + 5 * np.sin(t + 1.), z=-10, centro=(-.605, 0, 0)))
        s.disparar(f'pececito-{toma}-{i:02d}')


# ---------- hojas ----------
VELO = {'pez': .055, 'pececito': .04}   # el agua que hay entre la cámara y el pez


def tomado(nombre, i):
    """El cuadro crudo; el del pececito sale de mezclar sus dos tomas, en luz lineal."""
    if nombre != 'pececito': return crudo(f'{nombre}-{i:02d}')
    a, b = (crudo(f'pececito-{k}-{i:02d}') for k in PLATA); return a + brillo_de(i, HOJAS[nombre]['cuadros']) * (b - a)


def en_la_misma_agua(rgb, a):
    """El payaso, metido en el mismo mar que el banco: menos saturado, más azul la cola, que está más lejos, y el vientre, que mira al fondo; y la orilla suave, como la de algo que se ve a través del agua."""
    h, w = a.shape; x, z = np.meshgrid((np.arange(w) + .5) / w - .5, (h / 2 - np.arange(h) - .5) / w); s, z = .60 - x * CAMPO / math.cos(math.radians(POSE['z'])), z * CAMPO
    gris = (rgb @ [.2126, .7152, .0722])[..., None]; rgb = gris + (rgb - gris) * .91; v = (.04 * suave(.55, 1.1, s) + .07 * suave(-.02, -.24, z))[..., None]; rgb = rgb * (1 - v) + a_srgb(col(AGUA)) * v
    k = w / 640; b = desenfocar((a > .4).astype(float), 1.6 * k)   # b: 1 adentro de la silueta, a medias en su orilla
    m = (suave(.90, .68, a) * suave(.25, .50, rgb[..., 0]) * suave(.90, 1, b))[..., None]; rgb = rgb + (rgb * [1, 1.20, .25] + [.75, 0, 0] * (1 - rgb) - rgb) * m   # la membrana a contraluz se enciende: con el agua que deja pasar, sigue siendo naranja y no café
    p = np.concatenate([rgb * a[..., None], a[..., None]], -1); p = p + (desenfocar(p, .95 * k) - p) * np.clip(4 * b * (1 - b), 0, 1)[..., None]
    return np.clip(p[..., :3] / np.maximum(p[..., 3:], 1e-3), 0, 1), np.clip(p[..., 3], 0, 1)


def revelado(nombre, i):
    """Un cuadro crudo a color de pantalla y su transparencia, con un poco de agua enfrente."""
    c = tomado(nombre, i); a = np.clip(c[..., 3], 0, 1); v = VELO[nombre]
    rgb = np.clip(a_srgb(revelar(c[..., :3] / np.maximum(a, 1e-3)[..., None])), 0, 1) * (1 - v) + a_srgb(col(AGUA)) * v; return en_la_misma_agua(rgb, a) if nombre == 'pez' else (rgb, a)


def cuadro(nombre, i, ancho, alto):
    rgb, a = revelado(nombre, i)
    p = reducir(np.concatenate([rgb * a[..., None], a[..., None]], -1), ancho, alto); return np.clip(p, 0, 1)


def hoja(nombre):
    h = HOJAS[nombre]; k = h['columnas']; c = [cuadro(nombre, i, h['ancho'], h['alto']) for i in range(h['cuadros'])]
    for i, q in enumerate(c):   # nada debe tocar la orilla de su cuadro
        b = max(q[0, :, 3].max(), q[-1, :, 3].max(), q[:, 0, 3].max(), q[:, -1, 3].max())
        if b > .02: print(f'  ojo: {nombre} {i} toca la orilla ({b:.2f})')
    p = np.concatenate([np.concatenate(c[i:i + k], 1) for i in range(0, len(c), k)]); a = p[..., 3]; rgb = np.clip(p[..., :3] / np.maximum(a, 1e-4)[..., None], 0, 1)
    # la tela de las aletas trae grano en la transparencia, y ese grano se come el peso de las escamas: casi opaca, opaca; lo demás, en 24 pasos
    k = h.get('tela', 0); a = np.clip((a - .02) / h['opaca'], 0, 1) if not k else np.where(a < k, np.clip(a - .02, 0, 1) * k / (k - .02), np.clip(k + (a - k) * (1 - k) / (h['opaca'] - k), 0, 1))   # tela: por debajo de eso el agua se ve a través y no se toca
    a = np.round(a * 24) / 24
    escribir(SALIDA / 'maestros' / f'{nombre}-nado.png', np.concatenate([sangrar(rgb, a), a[..., None]], -1)); return guardar(PAGINA / f'{nombre}-nado.webp', rgb, a, h['tope'], 94)


if bpy and __name__ == '__main__':
    que, lado, resto = ordenes(); cual, _, toma = resto[0].partition('-'); h = HOJAS[cual]; cuadros = [int(i) for i in resto[1:]] or range(h['cuadros'])
    if cual == 'pez':
        s = Suelto('pez', h['ancho'], h['alto'] if que != 'forma' else h['ancho'] * .72 / 1.34, AGUA, muestras=(64, 200), apertura=0, sol=4.0, relleno=1., contraluz=4.8)
        if que == 'forma': forma_payaso(s)
        else: s.encuadre(DESDE_ARRIBA, 14, (0, 0), CAMPO * payaso.ESCALA); nadar_payaso(s, cuadros, h['cuadros'])
    else:
        s = Suelto('pececito', h['ancho'], h['alto'], AGUA, muestras=(64, 160), apertura=0, sol=5.0, relleno=1., contraluz=2.0); s.encuadre(0, 14, (0, 0), 1.36 * payaso.ESCALA); nadar_pececito(s, cuadros, h['cuadros'], toma or 'reposo')

elif __name__ == '__main__':
    que, lado, resto = ordenes()
    if que == 'forma': fotografiar_con(__file__, que, lado or 1608, *resto); escribir(SALIDA / 'pruebas' / f'{resto[0]}-forma.png', np.concatenate([a_srgb(revelar(c[..., :3] + (1 - c[..., 3:]) * .02)) for c in (crudo(f'{resto[0]}-forma{i}') for i in range(3))], 0))
    elif que == 'prueba':
        fotografiar_con(__file__, que, lado or 320, *resto); tira(resto[0], [f'{resto[0]}-{int(i):02d}' for i in resto[1:]], AGUA)
    else:
        for n in resto or HOJAS:
            if que != 'entrega':   # al doble o más, y luego se achica: rayos y escamas quedan limpios
                k = lado or 2 * HOJAS[n]['ancho'] * (1 + (n == 'pececito')); todos = range(HOJAS[n]['cuadros'])
                for q in ([f'{n}-{x}' for x in PLATA] if n == 'pececito' else [n]):   # de pocos en pocos: ninguna corrida se alarga
                    for i in range(0, len(todos), 4 if n == 'pez' else 12): fotografiar_con(__file__, 'foto', k, q, *todos[i:i + (4 if n == 'pez' else 12)])
            hoja(n)
