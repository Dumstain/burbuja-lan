"""Lo que comparten el faro, los peces, el control, la cápsula y el candado: objetos sueltos con transparencia, con la luz de los avatares.

Cada guion se corre con Python y él solo llama a Blender, revela y guarda lo que usa la página:

    python herramientas/arte/faro.py                 las copias de la página (pagina/src/arte)
    python herramientas/arte/faro.py prueba 480      una prueba chica en <salida>/pruebas, sobre su fondo
    BURBUJA_BLENDER   con qué se corre Blender (por omisión: blender -b --factory-startup -P)
    BURBUJA_ARTE      dónde quedan crudos, pruebas y maestros (por omisión: salida/arte)

Dentro de Blender la foto se guarda cruda (luz lineal, sin revelar). Afuera se revela sobre el color real que tendrá detrás y se
despega de él: así el vidrio y los resplandores quedan con la transparencia justa y sin halo claro en el recorte.
"""
import os, shlex, subprocess, sys
from pathlib import Path
import numpy as np

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI.parent / 'avatares'))
import estudio
from estudio import *

RAIZ = AQUI.parent.parent
PAGINA = RAIZ / 'pagina' / 'src' / 'arte'
SALIDA = Path(os.environ.get('BURBUJA_ARTE', 'salida/arte')).resolve()


# ---------- revelado: el mismo «Khronos PBR Neutral» de los avatares ----------
def revelar(c):
    """Luz lineal a color de pantalla (lineal)."""
    x = c.min(-1, keepdims=True); c = c - np.where(x < .08, x - 6.25 * x * x, .04)
    pico = np.maximum(c.max(-1, keepdims=True), 1e-9); d = 1 - .76
    nuevo = 1 - d * d / (np.maximum(pico, .76) + d - .76); q = c * nuevo / pico
    g = 1 - 1 / (.15 * (pico - nuevo) + 1)
    return np.where(pico < .76, c, q * (1 - g) + nuevo * g)


def antes_de_revelar(b):
    """Qué luz da exactamente el color b de pantalla (para colores apagados, como los fondos)."""
    b = col(b); m = b.min(); x = np.sqrt(m / 6.25) if m < .04 else m + .04
    return b + (x - m)


a_srgb = lambda c: np.where(c <= .0031308, c * 12.92, 1.055 * np.clip(c, 0, None) ** (1 / 2.4) - .055)


def vecinos(a, r, f):
    """El mayor (np.maximum) o el menor (np.minimum) en un cuadrito de radio r."""
    for eje in (0, 1):
        b = np.pad(a, [(r, r) if k == eje else (0, 0) for k in (0, 1)], mode='edge'); n = a.shape[eje]
        a = f.reduce([np.take(b, np.arange(i, i + n), axis=eje) for i in range(2 * r + 1)])
    return a


def despegar(foto, fondo, cubre, piso=0., saltos=(.012, .05)):
    """Color y transparencia que, puestos sobre el fondo, dan la foto (todo en color de pantalla sRGB, como mezcla el navegador).
    La transparencia mínima sale de cuánto se aparta la foto del fondo; en lo parejo se redondea hacia arriba por cuadritos,
    para que no cueste peso ni salga a escalones, y en las orillas se deja intacta. Lo macizo va opaco.
    piso: transparencia mínima que se pide donde hay vidrio; ahí el dibujo lo lleva el color, que se comprime mucho mejor."""
    d = foto - fondo; d = np.sign(d) * np.clip(np.abs(d) - .006, 0, 1); a = np.where(   # un nivel de diferencia no se ve, y contra un rojo tan bajo pediría mucha transparencia
        d > 0, d / np.maximum(1 - fondo, 1e-6), -d / np.maximum(fondo, 1e-6)).max(-1)
    a = np.clip(np.maximum(a, np.maximum(piso, suave(.55, .95, desenfocar(cubre, 1.2)))), 0, 1)
    h, w = a.shape
    def cuadritos(q, n, f): return np.kron(f(np.pad(q, ((0, -h % n), (0, -w % n)), mode='edge').reshape(-(-h // n), n, -(-w // n), n), axis=(1, 3)), np.ones((n, n)))[:h, :w]
    # donde cambia poco va en cuadritos de 4 o de 2 pixeles: pesa la décima parte, y el color compensa el escalón
    sale = np.where(cuadritos(a, 2, np.min) > .97, 1, a); cambia = vecinos(a, 1, np.maximum) - vecinos(a, 1, np.minimum)
    for n, tope in ((2, saltos[1]), (4, saltos[0])): sale = np.where((cuadritos(cambia, n, np.max) < tope) & (sale < 1), cuadritos(a, n, np.max), sale)
    a = np.where(sale < .008, 0, sale)
    return np.clip((foto - fondo * (1 - a[..., None])) / np.maximum(a, 1e-4)[..., None], 0, 1), a


def desenfocar(c, s):
    """Desenfoque gaussiano separable."""
    r = int(np.ceil(s * 3)); k = np.exp(-.5 * (np.arange(-r, r + 1) / s)**2); k /= k.sum()
    for eje in (0, 1):
        n = c.shape[eje]; f = np.fft.rfft(k, n + 2 * r); forma = [1] * c.ndim; forma[eje] = -1
        c = np.take(np.fft.irfft(np.fft.rfft(c, n + 2 * r, axis=eje) * f.reshape(forma), n + 2 * r, axis=eje), np.arange(r, r + n), axis=eje)
    return c


def resplandor(c, fuerza=.10, tam=.02, umbral=.9):
    """Lo que en los avatares hace la bruma del lente: lo muy claro se derrama un poco."""
    m = np.maximum(c.max(-1, keepdims=True), 1e-6); alto = np.clip(c * np.clip(m - umbral, 0, 6) / m, 0, 6); w = c.shape[1] * tam
    return fuerza * sum(desenfocar(alto, w * k) * p for k, p in ((.25, .5), (1, .3), (3, .2)))


def reducir(c, ancho, alto):
    """A la medida exacta, promediando con color ya multiplicado por su transparencia (así no nacen orillas claras)."""
    from PIL import Image
    return np.stack([np.asarray(Image.fromarray(c[..., i].astype(np.float32)).resize((ancho, alto), Image.LANCZOS)) for i in range(c.shape[-1])], -1)


def sangrar(rgb, a, vueltas=6):
    """Extiende el color hacia lo transparente: al comprimir y al achicar no entra negro ni blanco por la orilla."""
    p = np.where(a > .5, 1., a**2)[..., None]; c, w = rgb * p, p
    base = c.sum((0, 1)) / max(w.sum(), 1e-6); sale = c.copy(); peso = w.copy()
    for i in range(vueltas):
        k = desenfocar(c, 2.**i); q = desenfocar(w, 2.**i); f = np.clip(1 - peso, 0, 1) * np.clip(q * 8, 0, 1)
        sale += f * k / np.maximum(q, 1e-6); peso += f
    sale += np.clip(1 - peso, 0, 1) * base
    return np.clip(np.where(a[..., None] > .02, rgb, sale), 0, 1)


def guardar(ruta, rgb, a, tope, calidad=94):
    """WebP con la mejor calidad que quepa en `tope` KB. La transparencia va sin pérdida: con pérdida, los resplandores salen a escalones."""
    from PIL import Image
    import io
    ruta = Path(ruta); ruta.parent.mkdir(parents=True, exist_ok=True); m = Image.fromarray(np.uint8(np.round(np.concatenate([sangrar(rgb, a), a[..., None]], -1) * 255)))
    def prueba(q, metodo=4): b = io.BytesIO(); m.save(b, 'WEBP', quality=q, method=metodo, alpha_quality=100, exact=True); return b.getvalue()
    lo, hi = 5, calidad
    while lo < hi:   # la calidad más alta que cabe
        q = (lo + hi + 1) // 2; lo, hi = (q, hi) if len(prueba(q)) <= tope * 990 else (lo, q - 1)
    b = prueba(lo)
    while lo <= calidad and len(c := prueba(lo, 6)) <= tope * 1000: b = c; lo += 2   # el método lento aprieta más: se aprovecha en calidad
    lo -= 2; ruta.write_bytes(b); print(f'{ruta.name}: {m.width}x{m.height}, calidad {lo}, {len(b) / 1000:.0f} KB'); return ruta


def sobre(rgb, a, fondo):
    return rgb * a[..., None] + np.broadcast_to(fondo, rgb.shape) * (1 - a[..., None])


def degradado(arriba, abajo, alto, ancho):
    p = lambda c: np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)]) / 255
    t = np.linspace(0, 1, alto)[:, None, None]; return np.broadcast_to(p(arriba) * (1 - t) + p(abajo) * t, (alto, ancho, 3))


def escribir(ruta, c):
    from PIL import Image
    ruta = Path(ruta); ruta.parent.mkdir(parents=True, exist_ok=True); Image.fromarray(np.uint8(np.round(np.clip(c, 0, 1) * 255))).save(ruta); print(ruta)


def crudo(nombre): return np.load(SALIDA / 'crudo' / f'{nombre}.npy').astype(np.float64)


def ordenes():
    """[guion, 'foto' | 'prueba' | 'forma', lado, lo demás...]: lo mismo dentro y fuera de Blender."""
    a = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else sys.argv[1:]
    que, resto = (a[0], a[1:]) if a else ('foto', []); lado = int(resto.pop(0)) if resto and resto[0].isdigit() else None; return que, lado, resto


def fotografiar_con(guion, *argumentos):
    orden = shlex.split(os.environ.get('BURBUJA_BLENDER', 'blender -b --factory-startup -P'))
    subprocess.run([*orden, Path(guion).as_posix(), '--', *map(str, argumentos)], check=True)


# ---------- dentro de Blender ----------
class Suelto(Estudio):
    """Estudio de los avatares sin telón: el objeto queda recortado. detras: color que tendrá detrás en la página (se ve a través del vidrio)."""

    def __init__(s, nombre, ancho, alto, detras="#0b4568", muestras=(64, 400), **k):
        s.que, lado, s.resto = ordenes(); w = lado or ancho
        sys.argv = [nombre, '--', 'foto' if s.que == 'foto' else 'prueba', str(w), '--salida', str(SALIDA), '--muestras', str(muestras[s.que == 'foto'])]
        super().__init__(nombre, bruma=0, **k)
        s.esc.cycles.adaptive_threshold = .015 if s.foto else .03
        r = s.esc.render; r.resolution_x, r.resolution_y = w, round(w * alto / ancho); r.film_transparent = True
        bpy.data.objects.remove(s.telon); s._detras(detras)

    def _detras(s, color):
        w = s.esc.world; m = s.mundo = object.__new__(Mat); m.mat = w; m.a = w.node_tree   # se le agrega al cielo sin borrarlo
        p = m('LightPath').outputs; x = next(n for n in m.a.nodes if n.type == 'OUTPUT_WORLD')
        s.fondo_visto = m('Background', {'Color': antes_de_revelar(color), 'Strength': 1.})
        m.poner(x.inputs[0], m.mezcla(m.op('MAXIMUM', p['Is Camera Ray'], p['Is Transmission Ray']), s.fondo_del_mundo, s.fondo_visto))

    def encuadre(s, elevacion=0., distancia=12., corre=(0., 0.), campo=3.):
        """Cámara a cierta altura (grados) mirando al origen; corre: cuánto se mueve el origen en la foto, en fracción del ancho."""
        a = math.radians(elevacion); s.camara.location = (0, -distancia * math.cos(a), distancia * math.sin(a)); s.apuntar(s.camara)
        d = s.camara.data; d.lens = 36 * distancia / campo; d.shift_x, d.shift_y = -corre[0], -corre[1]; d.sensor_fit = 'HORIZONTAL'
        d.dof.focus_distance = distancia

    def disparar(s, nombre):
        """Guarda la foto cruda (RGBA lineal, multiplicada por su transparencia)."""
        r = s.esc.render; r.image_settings.file_format = 'OPEN_EXR'; r.image_settings.color_mode = 'RGBA'; r.image_settings.color_depth = '32'
        r.use_compositing = False; t = time.time(); d = SALIDA / 'crudo'; d.mkdir(parents=True, exist_ok=True)
        r.filepath = str(d / f'_{nombre}.exr'); bpy.ops.render.render(write_still=True)
        i = bpy.data.images.load(r.filepath); w, h = i.size; a = np.empty(w * h * 4, np.float32); i.pixels.foreach_get(a)
        bpy.data.images.remove(i); os.remove(r.filepath); np.save(d / f'{nombre}.npy', a.reshape(h, w, 4)[::-1].astype(np.float16))
        print(f'{nombre}: {w}x{h}, {s.esc.cycles.samples} muestras, {s.tarjeta}, {time.time() - t:.1f} s')

    def cubierta(s, nombre, muestras=48):
        """Solo lo que tapa: el vidrio cuenta como transparente."""
        c = s.esc.cycles; antes = c.samples, c.use_denoising; c.samples, c.use_denoising = muestras, False
        c.film_transparent_glass = True; s.disparar(nombre + '-cubre'); c.film_transparent_glass = False; c.samples, c.use_denoising = antes

    def barro(s, nombre, lados=((0, 0), (90, 0), (0, 80))):
        """La forma sola, en gris, girando la cámara (grados de lado y de altura)."""
        m = Mat('barro'); m.salir(m('BsdfPrincipled', {'Base Color': (.5, .5, .5), 'Roughness': .45}))
        s.esc.view_layers[0].material_override = m.mat; s.camara.data.dof.use_dof = False; s.esc.cycles.samples = 24
        d = np.linalg.norm(s.camara.location)
        for i, (g, e) in enumerate(lados):
            g, e = math.radians(g), math.radians(e); s.camara.location = (d * math.sin(g) * math.cos(e), -d * math.cos(g) * math.cos(e), d * math.sin(e))
            s.apuntar(s.camara); s.disparar(f'{nombre}-forma{i}')


def cerrada(nombre, puntos, caras, uv=None, material=None, **k):
    """Malla cerrada con las caras hacia afuera (el vidrio lo necesita para saber por dónde entra la luz)."""
    P, C = np.asarray(puntos, float), np.asarray(caras); a, b, c, d = (P[C[:, i]] - P.mean(0) for i in range(4))
    vol = (np.cross(b, c) * a).sum() + (np.cross(c, d) * a).sum()
    return malla(nombre, P, C if vol > 0 else C[:, ::-1], uv, material, **k)


def grupo(luz, quien):
    """Que esa luz solo alumbre (y solo se refleje en) lo que diga quien(objeto)."""
    c = bpy.data.collections.new('alumbra')
    for o in list(coleccion('sujeto').objects):
        if quien(o): c.objects.link(o)
    luz.light_linking.receiver_collection = c


def tira(nombre, crudos, fondo="#0b4568"):
    """Pega varias fotos crudas en una prueba para mirarlas."""
    f = antes_de_revelar(fondo); escribir(SALIDA / 'pruebas' / f'{nombre}.png', np.concatenate([a_srgb(revelar(c[..., :3] + (1 - c[..., 3:]) * f)) for c in map(crudo, crudos)], 1))
