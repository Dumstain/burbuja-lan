"""La cápsula del programa: vidrio hueco en dos piezas (tapa y vaso), con un dedo de agua en el fondo del vaso. Es el mismo vidrio de los
objetos de la página: sus materiales y su estudio salen de objetos.py y comun.py.

    python -B herramientas/arte/capsula/vidrio.py                         las cuatro, en crates/app/recursos/capsula
    python -B herramientas/arte/capsula/vidrio.py prueba 240 vaso tapa    prueba chica en <salida>/pruebas, sobre la hoja de día y la de noche
    python -B herramientas/arte/capsula/vidrio.py revela 0 vaso           la de entrega otra vez, sin volver a llamar a Blender
    BURBUJA_BLENDER  con qué se corre Blender   BURBUJA_ARTE  dónde quedan crudos y pruebas

Cada pieza se fotografía dos veces, sobre blanco y sobre negro: de la diferencia sale cuánto deja pasar en cada punto. Por eso una
sola imagen sirve encima de una portada, de la hoja clara y de la oscura.

Capas, de atrás hacia adelante: vaso, tapa · lo que va adentro (la portada) · vaso-frente, tapa-frente, estas dos recortadas a la
forma de lo que va adentro. «frente» es solo el vidrio y el agua que quedan delante de la portada.
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from objetos import *

RECURSOS = RAIZ / 'crates' / 'app' / 'recursos' / 'capsula'

L, R = .37, .56                      # medio largo de la parte recta y radio: cerrada mide 1.12 x 1.86
GRUESO_VIDRIO = .046                 # el grueso de la pared
ELEVA = 8.                           # la cámara mira un poco desde arriba: la boca y el agua se ven como un óvalo
NIVEL = -.525                        # hasta dónde llega el agua
COLLAR = .016                        # cuánto sobresale el aro de la boca del vaso
CAMPO = 1.36                         # ancho del cuadro, en las unidades de la cápsula
HOJAS = ("#fbfeff", "#0d2a3e")       # la hoja de día y la de noche


def mitad(nombre, signo, collar):
    """Media cápsula hueca, de torno sobre Z, con la orilla de la boca redonda."""
    g = np.linspace(0, np.pi / 2, 90); r, z = R * np.sin(g), L + R * np.cos(g)
    recto = np.linspace(L, .03, 60)[1:]; orla = np.linspace(0, np.pi, 16); m = R - GRUESO_VIDRIO / 2 + collar / 2; w = GRUESO_VIDRIO / 2 + collar / 2
    ancho = collar * suave(.118, .104, recto)
    r = np.r_[r, R + ancho, m + w * np.cos(orla)]; z = np.r_[z, recto, .028 - .024 * np.sin(orla)]; corte = len(r)
    ri = R - GRUESO_VIDRIO; hondo = .030; gi = g[::-1]      # el fondo es un poco más grueso que las paredes, como en un frasco
    r = np.r_[r, 0 * recto + ri, ri * np.sin(gi)]; z = np.r_[z, recto[::-1], L + (ri - hondo) * np.cos(gi)]; r[[0, -1]] = 0; n = len(r)
    i = lambda v: np.round(v * (n - 1)).astype(int)
    P, C, _ = rejilla(lambda u, v: np.stack([r[i(v)] * np.cos(u * TAU), r[i(v)] * np.sin(u * TAU), signo * z[i(v)]], -1), 181, n)
    canto, dentro = vidrio(.42, 4.6); o = cerrada(nombre, P, C, None, canto); o.data.materials.append(dentro.mat)
    o.data.polygons.foreach_set('material_index', np.tile((np.arange(n - 1) >= corte - 4).astype(np.int32), 180)); return o


def agua_del_fondo():
    """Un dedo de agua con luz adentro: turquesa claro en la superficie y azul abajo, con la red del sol y unas burbujas."""
    ri = R - GRUESO_VIDRIO + .004      # entra un pelo en el vidrio: así el agua moja la pared y no queda una rendija de aire
    def lleno(x, y, z):
        caps = np.sqrt(x * x + y * y + (z - np.clip(z, -L, L))**2) - ri
        ola = NIVEL + .017 * np.sin(x * 6.1 + 1.4 * y + .4) + .008 * np.sin(x * 13 - 6 * y + 1.) + .034 * np.exp(np.clip(caps, -1, 0) / .030)
        a, b = caps, z - ola; k = .022; h = np.clip(.5 + .5 * (a - b) / k, 0, 1); return b * (1 - h) + a * h + k * h * (1 - h)
    P, C, _ = isosuperficie(lleno, ((-.6, -.6, -.98), (.6, .6, NIVEL + .10)), .0068)
    m = Mat('agua viva'); v = m('BsdfPrincipled', {'Base Color': "#c9f7ff", 'Transmission Weight': 1., 'Roughness': 0., 'IOR': 1.333}); g = m('NewGeometry').outputs; z = m('SeparateXYZ', {0: g['Position']}).outputs[2]
    x = m.mezcla(m.op('MULTIPLY', m('LightPath').outputs['Is Shadow Ray'], .9), v, m('BsdfTransparent'))
    w = m('TexVoronoi', {'Vector': m('Mapping', {'Vector': m.color(.20, g['Position'], m('TexNoise', {'Vector': g['Position'], 'Scale': 5.}).outputs[1]), 'Scale': (1., .6, 1.5)}), 'Scale': 6.6}, feature='SMOOTH_F1').outputs[0]
    red = m.op('MULTIPLY', m.op('POWER', m('MapRange', {0: w, 1: .22, 2: .74}).outputs[0], 2.2), m.op('MULTIPLY', .34, m('MapRange', {0: z, 1: -.94, 2: -.54}).outputs[0]))      # la luz del sol, suelta y sin orillas
    tono = m.rampa(m('MapRange', {0: z, 1: -.92, 2: -.50}).outputs[0], [(0, "#0a86c8"), (.40, "#12aee0"), (.80, "#3fd9ee"), (1, "#8cecff")])
    luz = m('Emission', {'Color': tono, 'Strength': m.op('MULTIPLY', m.op('SUBTRACT', 1., g['Backfacing']), m.op('ADD', .36, red))})
    malla('agua', P, C, None, m.salir(m.suma(x, luz), m.suma(m('VolumeAbsorption', {'Color': "#22b6e6", 'Density': tenue(m, 2.1)}), m('Emission', {'Color': "#19c4ee", 'Strength': .05}))))
    burbujitas([((-.10, -.30, -.74), .028), ((-.02, -.33, -.69), .018), ((-.16, -.28, -.66), .015), ((.20, -.24, -.70), .013)])


def brillos():
    """Los reflejos de la serie, delgados: el largo a la izquierda, uno muy fino a la derecha y la ventana en la cúpula."""
    eje = np.array([0, 0, 1.])
    for d, ancho, largo, fuerza in ((np.array([-.66, -.35, .02]), .95, 4.6, 13.), (np.array([.80, -.30, .0]), .38, 3.6, 5.5)):
        lado = np.cross(d, eje)
        reflejo(lambda u, v: d * 5 + (u - .5)[..., None] * largo * eje + (v - .5)[..., None] * ancho * lado, 2, fuerza,
                lambda U, V: suave(0, .22, U) * suave(1, .70, U) * suave(0, .55, V) * suave(1, .55, V))
    l = np.array([-2.7, -2.9, 5.0]); x = np.cross([0, 0, 1.], l); x /= np.linalg.norm(x); y = np.cross(l, x) / np.linalg.norm(l)
    reflejo(lambda u, v: l + (u - .5)[..., None] * 3.4 * x + (v - .5)[..., None] * 1.2 * y, 2, 11., lambda U, V: suave(1., .15, np.hypot(2 * U - 1, 2 * V - 1)))


def cuadro(s, campo, eleva=ELEVA):
    s.encuadre(eleva, 14, (0, 0), campo); c = s.esc.cycles
    c.max_bounces = c.glossy_bounces = c.transmission_bounces = 32
    for o in s.esc.objects:
        if o.type == 'LIGHT': o.hide_render = True


def carton(s):
    """Lo que va adentro, visto como un hueco: con él solo queda lo de adelante, y lo de atrás no cruza por encima de la portada."""
    r = R - GRUESO_VIDRIO - .012; m = Mat('carton'); m.salir(m('Emission', {'Color': s.fondo_visto.outputs[0].node.inputs['Color'].default_value[:3], 'Strength': 1.}))
    g = (np.arange(180) + .5) / 180 * TAU; x, z = r * np.cos(g), r * np.sin(g) + np.where(np.sin(g) >= 0, L, -L)
    P = np.concatenate([[[0, 0, 0]], np.stack([x, 0 * x, z], -1)]); i = np.arange(180); C = np.stack([0 * i, 1 + i, 1 + (i + 1) % 180], -1)
    o = malla('carton', P, C, None, m); s.pinta_carton = next(n for n in m.a.nodes if n.type == 'EMISSION').inputs['Color']
    for k in ('glossy', 'diffuse', 'shadow'): setattr(o, 'visible_' + k, False)


def tapa(s): mitad('arriba', 1, .0); brillos(); cuadro(s, CAMPO)
def vaso(s): mitad('abajo', -1, COLLAR); agua_del_fondo(); brillos(); cuadro(s, CAMPO)
def tapa_frente(s): tapa(s); carton(s)
def vaso_frente(s): vaso(s); carton(s)


PIEZAS = {'tapa': (tapa, 440, 680), 'vaso': (vaso, 440, 680), 'tapa-frente': (tapa_frente, 440, 680), 'vaso-frente': (vaso_frente, 440, 680)}
SOBRE = {'blanco': "#ffffff", 'negro': "#000000"}
TINTE = {'tapa': .22, 'vaso': .22, 'tapa-frente': .06, 'vaso-frente': .06}      # cuánto tiñe el vidrio en medio (1, como sale de Blender): vacío se nota; con algo adentro, casi nada
CANTO = 1.55                                                                    # y cuánto en la pared, vista de canto: ahí es donde el vidrio tiene color
AGUA_TAPA = {'vaso': 1.15, 'vaso-frente': 1.9}      # el agua, un poco más cerrada: debajo de ella la letra chica de la portada no se lee


def capsula_px(alto, ancho):
    """Distancia a la orilla (positiva adentro) y altura de cada pixel, en las unidades de la cápsula."""
    u = ancho / CAMPO; X, Y = np.meshgrid((np.arange(ancho) + .5 - ancho / 2) / u, (np.arange(alto) + .5 - alto / 2) / u); l = L * np.cos(np.radians(ELEVA))
    return R - np.hypot(X, np.clip(np.abs(Y) - l, 0, None)), X, -Y


def suelto(cual):
    """Color y transparencia que, puestos sobre la hoja de día o la de noche, dan lo mismo que la foto."""
    cb, cn = crudo(f'{cual}-blanco'), crudo(f'{cual}-negro'); luz = antes_de_revelar("#ffffff"); cubre = cb[..., 3:]
    pasa = np.clip((cb[..., :3] - cn[..., :3]) / luz / np.maximum(cubre, 1e-3), 1e-4, 1)
    if cual in TINTE:
        d, X, Z = capsula_px(*cubre.shape[:2]); pared = suave(GRUESO_VIDRIO * 2.3, GRUESO_VIDRIO * .8, d)[..., None]; k = TINTE[cual] * (1 - pared) + CANTO * pared
        if cual in AGUA_TAPA:      # bajo la superficie manda el agua
            sen = np.sin(np.radians(ELEVA)); frente = NIVEL * np.cos(np.radians(ELEVA)) - sen * np.sqrt(np.clip((R - GRUESO_VIDRIO)**2 - X**2, 0, None)); moja = suave(.02, -.05, Z - frente)[..., None] * suave(0, GRUESO_VIDRIO, d)[..., None]
            k = k * (1 - moja) + AGUA_TAPA[cual] * moja
        pasa = pasa**k
    pasa = pasa * cubre + 1 - cubre; brilla = revelar(cn[..., :3] + resplandor(cn[..., :3], .08, .016))      # solo se revela el brillo: lo de atrás pasa tal cual
    ve = lambda f: np.clip(a_srgb(brilla + pasa * col(f)), 0, 1); p = lambda c: np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)]) / 255
    claro, oscuro = ve(HOJAS[0]), ve(HOJAS[1]); b, n = p(HOJAS[0]), p(HOJAS[1])
    a = np.maximum(1 - ((claro - oscuro) / (b - n)).mean(-1), (1 - claro / b).max(-1)); a = np.clip(a, 0, 1)      # la segunda: lo que hace falta para poder oscurecer el canal que más tiñe
    suma = np.clip((claro - (1 - a[..., None]) * b) * .7 + (oscuro - (1 - a[..., None]) * n) * .3, 0, 1)      # ya multiplicado
    a = np.maximum(a, suma.max(-1)); a = np.where(a < .008, 0, a)
    return np.clip(suma / np.maximum(a, 1e-4)[..., None], 0, 1), a


if __name__ == '__main__':
    que, lado, resto = ordenes()
    if bpy:
        pedido = list(sys.argv)
        for cual in resto or PIEZAS:
            sys.argv = list(pedido); hacer, ancho, alto = PIEZAS[cual]      # el estudio reescribe los argumentos con la medida de cada pieza
            s = Suelto(cual, ancho, alto, "#ffffff", **(ESTUDIO | dict(muestras=(64, 300)))); hacer(s)
            for nombre, color in SOBRE.items():
                s.fondo_visto.inputs['Color'].default_value = [*antes_de_revelar(color), 1.]
                if hasattr(s, 'pinta_carton'): s.pinta_carton.default_value = [*antes_de_revelar(color), 1.]
                s.disparar(f'{cual}-{nombre}')
    else:
        from PIL import Image
        if que != 'revela': fotografiar_con(__file__, que, *([lado] if lado else [] if que == 'foto' else [240]), *resto)
        for cual in resto or PIEZAS:
            rgb, a = suelto(cual); print(cual, rgb.shape, 'alfa', a.max().round(2), 'en medio', a[a.shape[0] // 2, a.shape[1] // 2].round(2))
            q = lambda c: np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)]) / 255
            escribir(SALIDA / 'pruebas' / f'{cual}.png', np.concatenate([sobre(rgb, a, q(h)) for h in HOJAS], 1))
            Image.fromarray(np.uint8(np.round(np.concatenate([sangrar(rgb, a), a[..., None]], -1) * 255))).save(SALIDA / 'pruebas' / f'{cual}-suelta.png')
            if que != 'prueba':
                f = RECURSOS / f'{cual}.webp'; f.parent.mkdir(exist_ok=True)
                Image.fromarray(np.uint8(np.round(np.concatenate([sangrar(rgb, a), a[..., None]], -1) * 255))).save(f, 'WEBP', quality=86, alpha_quality=100, method=6); print(f.name, rgb.shape[1], 'x', rgb.shape[0], round(f.stat().st_size / 1000), 'KB')
