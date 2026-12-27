"""Globo aerostático rojo con franjas en zigzag: tela tensa entre costuras, canasta de mimbre y el quemador encendido.
Abajo, un mar de cúmulos lejanos hechos con el vapor de nube.py. «python globo.py CARPETA prueba|foto» los calcula antes y los
guarda junto a las pruebas, así Blender solo toma la foto."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from estudio import *

GAJOS = 20
ALTO = 1.9                                     # altura de la cámara por debajo del globo


def taller_de_nubes():
    """Las funciones de nube.py sin su foto, con la luz de este cielo: el sol llega de arriba a la derecha, de este lado."""
    import types
    n = types.ModuleType('taller'); n.__file__ = str(AQUI / 'nube.py'); t = Path(n.__file__).read_text('utf8').split("# ---------- la foto")[0]; exec(compile(t, 'nube.py', 'exec'), n.__dict__)
    n.LUZ = np.array([.44, -.62, .65]); n.LUZ /= np.linalg.norm(n.LUZ); n.LUGAR_SOL = np.array([9., 9., 9.]); n.TONOS['sol'] = n.TONOS['sol'] * 1.14; n.SECO = ((.95, -.20, .30, .22, .02), (-.95, -.22, .30, .22, .02)); return n


# cada cúmulo: bolas (x, y, z, radio), semilla, centro y base en el cuadro (de -1 a 1), qué tan lejos, tamaño, cuánto aire lo tapa
CUMULOS = (
    ([(-.55, 0, -.14, .27), (-.16, .02, .02, .34), (.02, .02, .26, .20), (.30, .03, -.12, .27), (.66, .02, -.22, .19), (-.88, 0, -.26, .14), (.05, -.18, -.20, .22), (.95, 0, -.31, .09)], 23, -.50, -.80, 2.0, .345, .20),
    ([(.44, 0, .00, .30), (.60, .02, .20, .19), (.12, .02, -.12, .27), (-.24, .02, -.20, .22), (-.56, .02, -.26, .16), (.84, 0, -.20, .20), (.34, -.16, -.20, .22), (-.84, 0, -.31, .09)], 37, .64, -.76, 2.4, .30, .24),
    ([(-.40, 0, -.16, .24), (.00, .02, -.08, .28), (.36, .02, -.18, .22), (.66, 0, -.27, .13), (-.72, 0, -.27, .13)], 41, .74, -.25, 3.0, .125, .34),
    ([(-.70, 0, -.16, .25), (-.30, .02, -.06, .30), (.10, .02, -.18, .24), (.46, .02, -.10, .27), (.84, 0, -.24, .17)], 53, -.92, -.95, 3.4, .36, .34),
    ([(-.60, 0, -.20, .20), (-.20, .02, -.14, .26), (.22, .02, -.08, .28), (.60, .02, -.20, .20), (.92, 0, -.29, .10)], 61, .95, -.93, 3.6, .34, .36),
    ([(-.80, 0, -.24, .16), (-.36, .02, -.16, .24), (.06, .02, -.22, .20), (.44, .02, -.14, .25), (.84, 0, -.26, .14)], 71, -.10, -.985, 4.2, .20, .42),
    ([(-.66, 0, -.18, .22), (-.20, .02, -.24, .17), (.24, .02, -.14, .25), (.70, 0, -.24, .16)], 83, .38, -.965, 4.4, .22, .42),
    ([(-.76, 0, -.26, .15), (-.30, .02, -.14, .25), (.16, .02, -.20, .22), (.58, .02, -.26, .16)], 97, -.46, -.965, 4.8, .21, .45))


def cumulos(carpeta, foto):
    """El vapor de cada uno, ya iluminado: se guarda junto a las pruebas y se reusa mientras no cambie su forma."""
    import hashlib
    clave = hashlib.md5(((AQUI / 'nube.py').read_text('utf8') + Path(__file__).read_text('utf8').split("def cumulos")[0].split("def taller")[1]).encode()).hexdigest()[:10]; salen = []; n = None
    for i, (bolas, semilla, *_, tam, aire) in enumerate(CUMULOS):
        nombre = f'_globo-{"foto" if foto else "prueba"}{i}'; ruta = Path(carpeta) / 'pruebas' / f'{nombre}-{clave}.npz'; paso = (.0105 if tam > .2 else .018) if foto else .024
        if not ruta.exists():
            for vieja in ruta.parent.glob(nombre + '-*.npz'): vieja.unlink(missing_ok=True)
            n = n or taller_de_nubes(); D, C, a = n.vapor(bolas, semilla, paso, ((-1.32, -.60, -.62), (1.34, .60, .66)), fino=.6, lejania=aire)
            ruta.parent.mkdir(parents=True, exist_ok=True); np.savez(ruta, D=D.astype(np.float16), C=C.astype(np.float16), a=a)
        with np.load(ruta) as z: salen.append((z['D'].astype(np.float32), z['C'].astype(np.float32), z['a'], paso))
    return salen


if __name__ == '__main__' and bpy is None: cumulos(sys.argv[1], sys.argv[2] == 'foto'); sys.exit()


def cielo(x, z):
    z = z - ALTO * 11 / 9; h = .5 + z / 6.6 + .05 * ruido(x * .35, z * .35, octavas=2, semilla=9)
    c = rampa(h, [(0, "#d3eaf7"), (.20, "#b9e0f6"), (.50, "#79c6f0"), (1, "#2f8fdc")])
    d = np.hypot(x - 2.7, z - 2.8); return mezclar(mezclar(c, "#b4e6ff", .85 * np.exp(-(d / 2.7)**2)), col("#fffcf2") * 1.12, np.exp(-(d / 1.5)**2))


e = Estudio("globo", suelo="#c9b08a", telon=cielo, foco=(0, -.38, .1), apertura=.19, altura=-ALTO, campo=2.47, sol=3.9, relleno=.55, contraluz=2.8)

PERFIL = [(0, .980, 0), (.03, .978, .06), (.10, .955, .20), (.22, .86, .425), (.36, .68, .605), (.50, .45, .690), (.62, .24, .655), (.74, .02, .525), (.85, -.19, .355), (.94, -.36, .205), (1, -.47, .140)]


def pose(P): return girar(np.asarray(P, float), y=-5, z=9) + [.02, 0, .02]


def tela(u, v):
    """Cada gajo se infla entre sus dos costuras; cerca de la boca la tela va más suelta."""
    a = u * 2 * np.pi; z, r = np.moveaxis(curva(PERFIL, v), -1, 0); g = (u * GAJOS) % 1; b = np.abs(np.sin(np.pi * g))
    inflado = .058 * suave(0, .12, v) * (1 - .5 * suave(.7, 1, v))
    r = r * (1 - inflado * (1 - b**.62))
    r = r + .0035 * suave(.55, 1, v) * ruido(u * GAJOS * 2.2, v * 5, octavas=3, semilla=4)
    r = r - .007 * suave(.72, .97, v) * np.abs(ruido(u * GAJOS * 3.1, v * 1.3, octavas=2, semilla=14))      # pliegues que bajan a la boca
    r = r * (1 + .006 * ruido(np.floor(u * GAJOS) * 5.7, v * 7, octavas=2, semilla=15) * b)                   # ningún gajo se infla igual
    return np.stack([r * np.cos(a), r * np.sin(a), z], -1)


# la tela: zigzag de colores sobre rojo, cintas en las costuras y frunces finos junto a ellas
U, V = texeles(6144, 3072); g = (U * GAJOS) % 1; pico = 1 - np.abs(g * 2 - 1)
w = V + .075 * (pico - .5); suelo_ = V + .05 * (pico - .5)
par = np.floor(U * GAJOS) % 2
rojo = mezclar("#e3061f", "#c50020", par)
c = rojo.copy()
def banda(c, a, b, color):
    f = suave(a - .0008, a + .0008, w) * (1 - suave(b - .0008, b + .0008, w)); return mezclar(c, color, f)
for a, b, q in ((.325, .375, "#ff6200"), (.375, .455, "#ffdc00"), (.455, .515, "#f0fbff"), (.515, .575, "#0aa6d6"), (.575, .610, "#f0fbff")): c = banda(c, a, b, q)
c = mezclar(c, "#ffd21a", suave(.955, .957, V)); c = mezclar(c, "#ffd21a", 1 - suave(.060, .062, V))
costura = np.minimum(g, 1 - g) * 2 * np.pi * curva([(q[0], q[2]) for q in PERFIL], V) / GAJOS  # distancia en unidades
paneles = np.abs((V * 16) % 1 - .5); hilo = 1 - suave(.004, .007, costura); linea = 1 - suave(.0, .035, .5 - paneles)
c = c * (1 - .30 * hilo - .10 * linea)[..., None]
lado = np.floor(U * GAJOS + .5)                                      # los dos lados de una costura se fruncen juntos
frunce = np.exp(-costura / .042) * ruido(V * 85 + costura * 60, lado * 3.1, octavas=3, semilla=6) * (.5 + .9 * suave(-.3, .5, ruido(V * 9, lado * 1.7, octavas=2, semilla=16)))
tirante = suave(.66, .96, V) * ruido(U * GAJOS * 3, V * 6, octavas=3, semilla=17) + suave(.20, .06, V) * ruido(U * GAJOS * 3, V * 12, octavas=2, semilla=18)
trama = ruido(U * 300, V * 160, octavas=2, semilla=7)
alto = .0016 * hilo + .0040 * frunce + .0036 * tirante - .0006 * linea + .0045 * ruido(U * GAJOS * 1.2, V * 14, octavas=3, semilla=12) + .00012 * trama
c = mezclar(c, "#ff5a00", .55 * suave(.62, .95, V) * (V < .956))  # y ahí el tinte mismo se entibia
m = Mat("tela"); ci = m.foto(imagen("tela", np.clip(c, 0, 1)))
lumbre = mezclar(c, mezclar("#ff3000", "#ff9408", suave(.66, .97, V)), .9 * suave(.52, .88, V))  # abajo la tela se enciende: el rojo se vuelve naranja
petalo("tela", ci, .25, luz=imagen("lumbre", np.clip(lumbre, 0, 1)), relieve=imagen("frunces", alto, dato=True), aspero=.44, brillo=.18, m=m)
globo = malla("tela", *rejilla(lambda u, v: pose(tela(u, v)), 1201 if not e.foto else 2401, 500), material=m)

# boca: un aro y el faldón que baja
def faldon(u, v):
    a = u * 2 * np.pi; r = .140 - .018 * v + .004 * np.sin(a * GAJOS) * v; return pose(np.stack([r * np.cos(a), r * np.sin(a), -.468 - .07 * v], -1))
malla("faldon", *rejilla(faldon, 400, 20), material=petalo("faldon", "#d80a20", .4))

# canasta: varas verticales y mimbre que pasa por delante y por detrás
CZ, AN, AL = -.90, .172, .215
def planta(a, k=5.):
    """Cuadrado de esquinas redondas."""
    q = (np.abs(np.cos(a))**k + np.abs(np.sin(a))**k)**(-1 / k); return np.stack([q * np.cos(a), q * np.sin(a)], -1)
VARAS, HILERAS = 44, 15
def mimbre(u, v):
    a = u * 2 * np.pi; h = v * HILERAS; i = np.floor(np.clip(h, 0, HILERAS - 1e-6)); f = h - i
    onda = np.cos(u * VARAS * np.pi + np.pi * (i % 2)); bulto = np.sqrt(np.clip(1 - (2 * f - 1)**2, 0, 1))
    r = AN * (.90 + .14 * v) + .0062 * bulto * (.45 + .55 * onda) - .002; return pose(np.concatenate([planta(a) * r[..., None], (CZ - AL / 2 + v * AL)[..., None]], -1))
U, V = texeles(2048, 512); i = np.floor(V * HILERAS); f = V * HILERAS - i
cm = mezclar("#a8661f", "#f0b458", np.clip(.55 + .6 * ruido(U * 60, i * 7.3, octavas=3, semilla=3), 0, 1)) * (.45 + .6 * np.sqrt(np.clip(1 - (2 * f - 1)**2, 0, 1)))[..., None]
malla("canasta", *rejilla(mimbre, 1600, 240), material=piel("mimbre", imagen("mimbre", np.clip(cm, 0, 1)), humedo=.25, aspero=.45, carne=.05))
def aro(z, r, g, color, humedo=.08):
    a = np.linspace(0, 2 * np.pi, 121); p = np.concatenate([planta(a) * r, np.full((121, 1), z)], -1)
    malla("aro", *tubo(pose(p), [g] * 121, 16, 360), material=piel("aro" + color, color, humedo=humedo, aspero=.75, carne=0))
aro(CZ + AL / 2 + .004, AN * 1.045, .017, "#7a3d17"); aro(CZ - AL / 2, AN * .90, .014, "#6a3312")
malla("piso", *rejilla(lambda u, v: pose(np.concatenate([planta(u * 2 * np.pi) * (AN * .9 * v)[..., None], np.full(u.shape + (1,), CZ - AL / 2)], -1)), 80, 6), material=piel("piso", "#6a3312"))

# cuerdas, quemador y llama
cuerda = piel("cuerda", "#f1dcb0", humedo=.1, carne=0); metal = Mat("metal"); metal.salir(metal('BsdfPrincipled', {'Base Color': "#d9dee6", 'Metallic': 1., 'Roughness': .22}))
for k in range(8):
    a = (k + .5) / 8 * 2 * np.pi; q = planta(np.array([a]))[0] * AN * 1.04; b = np.array([np.cos(a), np.sin(a)]) * .126
    malla("cuerda", *tubo(pose([[*q, CZ + AL / 2], [*((q + b) / 2 * .985), (CZ + AL / 2 - .535) / 2], [*b, -.535]]), [.0042] * 3, 8, 12), material=cuerda)
fuego = Mat("llama"); t = fuego('TexCoord').outputs['UV']; t = fuego('SeparateXYZ', {0: t}).outputs[0]
ralo = fuego.op('POWER', fuego.op('SUBTRACT', 1., fuego('LayerWeight', {'Blend': .5}).outputs['Facing']), 1.1)  # el canto se deshace en el aire
color = fuego.color(ralo, "#ff6a10", "#ffe27a"); color = fuego.color(fuego('MapRange', {0: t, 1: .02, 2: .22}).outputs[0], "#4a8cff", color)
fuego.salir(fuego.mezcla(ralo, fuego('BsdfTransparent'), fuego('Emission', {'Color': color, 'Strength': 3.})))
for s in (-.035, .035):
    malla("quemador", *tubo(pose([[s, 0, -.735], [s, 0, -.69], [s, 0, -.655]]), [.020, .024, .018], 20, 20), material=metal)
    v = np.linspace(0, 1, 9); L = np.stack([s + .006 * np.sin(v * 5), 0 * v, -.665 + .30 * v], -1)
    malla("llama", *tubo(pose(L), .040 * np.sin(np.pi * np.clip(.10 + .90 * v, 0, 1))**.9 * (1 - .4 * v), 20, 40), material=fuego)
malla("travesano", *tubo(pose([[-.13, 0, -.735], [0, 0, -.73], [.13, 0, -.735]]), [.008] * 3, 12, 20), material=metal)

def foco(z, fuerza, tam):
    l = bpy.data.lights.new('lumbre', 'POINT'); l.energy = fuerza; l.color = col("#ffc684"); l.shadow_soft_size = tam
    o = bpy.data.objects.new('lumbre', l); e.esc.collection.objects.link(o); o.location = pose([[0, 0, z]])[0]
foco(-.24, 8, .07); foco(.02, 6, .14); foco(.35, 3, .2)

# un mar de cúmulos, lejos y abajo: vapor que ya trae su luz; ni le hace sombra al globo ni se refleja en él
import openvdb
k = e.esc.cycles; k.volume_biased = True; k.volume_step_rate = 2.; k.volume_max_steps = 1024; archivos = []; MEDIO = 2.47 / 2; DENSO = 190.
if e.foto and not e.op.muestras: k.samples = 256
def lejos(x, y, z): return np.array([x * (9 + y) / 9, y, z * (9 + y) / 9 + ALTO * y / 9])  # x, z como se ven en el cuadro
for i, ((D, C, a, paso), (*_, x, base, y, tam, aire)) in enumerate(zip(cumulos(e.op.salida, e.foto), CUMULOS)):
    g = openvdb.FloatGrid(0.); g.copyFromArray(D, tolerance=1e-4); g.name = 'density'; q = openvdb.Vec3SGrid((0., 0., 0.)); q.copyFromArray(C); q.name = 'color'
    for k in (g, q): k.gridClass = openvdb.GridClass.FOG_VOLUME; k.transform = openvdb.createLinearTransform([[paso, 0, 0, 0], [0, paso, 0, 0], [0, 0, paso, 0], [*a, 1]])
    ruta = Path(e.op.salida).resolve() / 'pruebas' / f'_globo{i}.vdb'; openvdb.write(str(ruta), grids=[g, q]); archivos.append(ruta); t = tam * (9 + y) / 9
    v = bpy.data.volumes.new('cumulo'); v.filepath = str(ruta); v.render.precision = 'HALF'; o = bpy.data.objects.new('cumulo', v); coleccion('fondo').objects.link(o); o.location = lejos(x * MEDIO, y, base * MEDIO + .36 * tam); o.scale = (t,) * 3
    for k in ('diffuse', 'glossy', 'transmission', 'shadow'): setattr(o, 'visible_' + k, False)
    m = Mat('vapor'); den = m.op('MULTIPLY', m('Attribute', attribute_name='density').outputs['Fac'], DENSO / t)
    v.materials.append(m.salir(None, m.suma(m('VolumeAbsorption', {'Color': (0, 0, 0), 'Density': den}), m('Emission', {'Color': m('Attribute', attribute_name='color').outputs['Color'], 'Strength': den}))).mat)
e.terminar()
for k in archivos: k.unlink(missing_ok=True)
