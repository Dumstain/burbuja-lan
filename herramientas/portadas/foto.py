"""Lo que comparten las portadas: cámara, cielo, aire, dibujo y revelado. Solo Blender y numpy.

    import foto; from foto import *
    f = Foto('valle', lente=32, alto=8.5, aire=Aire("#8fa9cf", 900.))
    ... malla(..., material=M('piedra').salir(...)) ...            M es el Mat del estudio, pero lo lejano se tiñe de aire
    f.sol((rumbo, altura), 4., "#ffb765");  f.terminar()
Opciones: --ancho 200 --muestras 32 --gris --salida CARPETA --nombre archivo.  1 unidad = 1 metro; la cámara mira hacia +Y.
El horizonte queda siempre a dos tercios de la altura y las torres no se caen: se corre el lente, no se inclina la cámara.
"""
import argparse, math, os, sys, tempfile, time
from dataclasses import dataclass
from pathlib import Path

import bpy
import numpy as np
import OpenImageIO as oiio
from mathutils import Vector

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'avatares'))
import estudio
from estudio import Mat, col, coleccion, curva, esfera, girar, hacia, malla, rampa, rejilla, ruido, celdas, suave, tubo

HORIZONTE = 2 / 3
_aire = None


@dataclass
class Aire:
    """lejos: metros en que el aire tapa dos tercios. bruma: (metros, alto) de la niebla pegada al suelo. ojo: dónde está la cámara."""
    color: str
    lejos: float
    bruma: tuple = None
    tinte: str = None
    ojo: tuple = (0, 0, 0)


class M(Mat):
    """El material del estudio con el aire que hay entre la cosa y la cámara."""
    def salir(s, superficie=None, volumen=None, aire=True):
        if _aire and aire and superficie is not None:
            p = s('NewGeometry').outputs['Position']; d = s('VectorMath', {0: p, 1: _aire.ojo}, operation='DISTANCE').outputs['Value']
            f = s.op('SUBTRACT', 1., s.op('EXPONENT', s.op('MULTIPLY', d, -1 / _aire.lejos))); c = col(_aire.color)
            if _aire.bruma:
                z = s('SeparateXYZ', {0: p}).outputs[2]; g = s.op('MULTIPLY', s.op('SUBTRACT', 1., s.op('EXPONENT', s.op('MULTIPLY', d, -1 / _aire.bruma[0]))), s.op('MINIMUM', 1., s.op('EXPONENT', s.op('MULTIPLY', z, -1 / _aire.bruma[1]))))
                c = s.color(g, c, col(_aire.tinte or _aire.color)); f = s.op('MAXIMUM', f, g)
            superficie = s.mezcla(f, superficie, s('Emission', {'Color': c}))
        super().salir(superficie, volumen); s.mat.cycles.emission_sampling = 'NONE' if aire else 'AUTO'; return s


class Foto:
    def __init__(s, nombre, lente, alto, aire=None, cielo=None, fuerza=1., foco=None, diafragma=4., exposicion=1., contraste=0.):
        global _aire
        p = argparse.ArgumentParser(prog=nombre); p.add_argument('--ancho', type=int, default=200); p.add_argument('--muestras', type=int, default=48); p.add_argument('--gris', action='store_true')
        p.add_argument('--salida', default='salida/portadas'); p.add_argument('--cielos', help='carpeta de los cielos; por omisión, la de salida'); p.add_argument('--nombre', default=nombre)
        s.op = p.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []); s.inicio = time.time(); s.exposicion, s.contraste = exposicion, contraste
        s.d = Path(s.op.salida).resolve(); s.d.mkdir(parents=True, exist_ok=True); s.grande = s.op.ancho >= 900; bpy.ops.wm.read_factory_settings(use_empty=True); s.esc = e = bpy.context.scene
        k = bpy.data.cameras.new('camara'); o = bpy.data.objects.new('camara', k); e.collection.objects.link(o); s.camara = e.camera = o; o.location = (0, 0, alto); o.rotation_euler = (math.pi / 2, 0, 0)
        k.lens, k.sensor_width, k.sensor_fit, k.shift_y, k.clip_start, k.clip_end = lente, 36, 'AUTO', HORIZONTE - .5, .02, 3e4
        if foco: k.dof.use_dof = True; k.dof.focus_distance, k.dof.aperture_fstop = foco, diafragma
        _aire = aire
        if aire: aire.ojo = tuple(o.location)
        s._tarjeta(); s._cielo(cielo or nombre, fuerza)

    def _tarjeta(s):
        e = s.esc; e.render.engine = 'CYCLES'; p = bpy.context.preferences.addons['cycles'].preferences
        for tipo in ('OPTIX', 'CUDA', 'HIP', 'ONEAPI', 'METAL'):
            try: p.compute_device_type = tipo; p.get_devices()
            except Exception: continue
            if any(d.type == tipo for d in p.devices):
                for d in p.devices: d.use = d.type == tipo
                e.cycles.device = 'GPU'; break
        c = e.cycles; c.samples = s.op.muestras; c.use_adaptive_sampling = True; c.adaptive_threshold = .012; c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.denoising_use_gpu = True
        c.max_bounces = 7; c.diffuse_bounces = 3; c.glossy_bounces = 4; c.transmission_bounces = 5; c.transparent_max_bounces = 10; c.volume_bounces = 0
        c.caustics_reflective = c.caustics_refractive = False; c.sample_clamp_indirect = 5; c.blur_glossy = .4
        r = e.render; r.resolution_x, r.resolution_y, r.resolution_percentage = s.op.ancho, s.op.ancho * 3 // 2, 100; r.use_compositing = r.use_sequencer = False
        for k in dir(r):
            if k.startswith('use_stamp_'): setattr(r, k, False)
        i = r.image_settings; i.media_type = 'IMAGE'; i.file_format = 'OPEN_EXR'; i.color_mode = 'RGB'; i.color_depth = '16'

    def _cielo(s, cual, fuerza):
        a = np.load(Path(s.op.cielos or s.d) / f'cielo-{cual}.npy').astype(np.float32); w = bpy.data.worlds.new('cielo'); s.esc.world = w; m = Mat('', w)
        x, y, z = [m('SeparateXYZ', {0: m('TexCoord').outputs['Generated']}).outputs[i] for i in range(3)]
        u = m.op('ADD', m.op('DIVIDE', m.op('ARCTAN2', x, y), 2 * math.pi), .5); v = m.op('DIVIDE', m.op('ARCSINE', m.op('MAXIMUM', z, .0005)), math.pi / 2)
        t = m('TexImage', {'Vector': m('CombineXYZ', {0: u, 1: v})}); t.image = estudio.imagen('cielo', a); t.interpolation = 'Cubic'; t.extension = 'EXTEND'
        c = m.color(m('MapRange', {0: z, 1: -.12, 2: 0.}).outputs[0], (.03, .035, .04), t.outputs[0])
        m.poner(m('OutputWorld').inputs[0], m('Background', {'Color': c, 'Strength': fuerza})); w.cycles.sampling_method = 'MANUAL'; w.cycles.sample_map_resolution = 1024

    def sol(s, de, fuerza, color, angulo=1.5):
        a, b = np.radians(de); l = bpy.data.lights.new('sol', 'SUN'); l.energy, l.color, l.angle = fuerza, col(color), math.radians(angulo)
        o = bpy.data.objects.new('sol', l); s.esc.collection.objects.link(o); return hacia(o, (math.sin(a) * math.cos(b), math.cos(a) * math.cos(b), math.sin(b)))

    def foco(s, lugar, fuerza, color, radio=.2, sombra=True):
        l = bpy.data.lights.new('foco', 'POINT'); l.energy, l.color, l.shadow_soft_size, l.use_shadow = fuerza, col(color), radio, sombra
        o = bpy.data.objects.new('foco', l); s.esc.collection.objects.link(o); o.location = lugar; return o

    def terminar(s):
        if s.op.gris: m = Mat('gris'); m.salir(m('BsdfDiffuse', {'Color': (.45, .45, .45)})); s.esc.view_layers[0].material_override = m.mat
        t = time.time()
        with tempfile.TemporaryDirectory() as d:
            s.esc.render.filepath = os.path.join(d, 'foto.exr'); bpy.ops.render.render(write_still=True); f = oiio.ImageBuf(s.esc.render.filepath).get_pixels(oiio.FLOAT)[..., :3]
        if s.op.gris: f = np.repeat(f @ np.array([.2126, .7152, .0722], np.float32)[:, None], 3, -1)
        f = revelar(f * s.exposicion, contraste=s.contraste); b = oiio.ImageBuf(oiio.ImageSpec(f.shape[1], f.shape[0], 3, oiio.UINT8)); b.set_pixels(oiio.ROI.All, np.ascontiguousarray(f)); b.write(str(s.d / f'{s.op.nombre}.png'))
        print(f'{s.op.nombre}.png: {f.shape[1]}x{f.shape[0]}, {s.op.muestras} muestras; armar {t - s.inicio:.0f} s, dibujar {time.time() - t:.0f} s, memoria {memoria():.2f} GB; claro {np.percentile(f, 99):.2f}, medio {np.median(f):.2f}')


def memoria():
    """Lo más que ha usado este proceso, en GB."""
    if os.name != 'nt': import resource; return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 2**20
    import ctypes; k = (ctypes.c_size_t * 10)(); ctypes.windll.kernel32.GetCurrentProcess.restype = ctypes.c_void_p
    ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(ctypes.windll.kernel32.GetCurrentProcess()), ctypes.byref(k), 80); return k[1] / 2**30


# ---------- revelado ----------
def borrosa(f, radio):
    """Desenfoque gaussiano, en chico: lo muy borroso no necesita todos los pixeles."""
    alto, ancho = f.shape[:2]; k = max(1, int(radio / 1.5)); s = radio / k; m = int(3 * s) + 1; f = np.pad(f, ((0, -alto % k), (0, -ancho % k), (0, 0)), 'edge'); h, w = f.shape[0] // k, f.shape[1] // k
    f = f.reshape(h, k, w, k, -1).mean((1, 3)); g = np.exp(-.5 * (np.arange(-m, m + 1) / s)**2); g = (g / g.sum()).astype(np.float32)
    for e in (0, 1):
        q = np.pad(f, [(m, m) if i == e else (0, 0) for i in range(3)], 'edge'); n = f.shape[e]; f = sum(g[i] * np.take(q, np.arange(i, i + n), e) for i in range(2 * m + 1))
    for e, n in ((1, w * k), (0, h * k)):
        q = np.clip((np.arange(n) + .5) / k - .5, 0, f.shape[e] - 1); i = np.minimum(q.astype(int), f.shape[e] - 2); p = (q - i).astype(np.float32).reshape((-1, 1, 1) if e == 0 else (1, -1, 1))
        f = np.take(f, i, e) * (1 - p) + np.take(f, i + 1, e) * p
    return f[:alto, :ancho]


def revelar(f, grano=.005, contraste=0.):
    """Resplandor leve del lente, curva que no quema lo claro y una pizca de grano."""
    e = f.shape[1] / 1200; luz = np.clip(f - .7, 0, 5); f = f + .07 * borrosa(luz, max(1.5, 6 * e)) + .05 * borrosa(luz, 30 * e + 1.5) + .04 * borrosa(luz, 110 * e + 1.5)
    p = np.maximum(f.max(-1, keepdims=True), 1e-6); a, b = .55, .97; n = np.where(p < a, p, b - (b - a)**2 / (p + b - 2 * a)); g = 1 - 1 / (.12 * (p - n) + 1); f = f * n / p * (1 - g) + n * g
    s = np.where(f <= .0031308, 12.92 * f, 1.055 * np.maximum(f, 1e-9)**(1 / 2.4) - .055); r = np.random.default_rng(0).standard_normal(s.shape[:2] + (1,), np.float32) * grano
    s = s + contraste * (s * s * (3 - 2 * s) - s); return np.clip(s + r * (.3 + .7 * np.sqrt(np.clip(4 * s * (1 - s), 0, 1))), 0, 1).astype(np.float32)


# ---------- formas que se repiten ----------
def poner(modelo, lugar, giro=(0, 0, 0), escala=1., en='copias'):
    o = bpy.data.objects.new(modelo.name, modelo.data); coleccion(en).objects.link(o); o.location, o.rotation_euler, o.scale = lugar, giro, (escala,) * 3 if np.isscalar(escala) else escala; return o


def guardado(o):
    """Un modelo que solo sirve para copiarse."""
    for c in list(o.users_collection): c.objects.unlink(o)
    o.use_fake_user = True; return o


def juntar(partes):
    """Varias mallas (puntos, caras, ...) en una."""
    P, C, n = [], [], 0
    for q in partes: P.append(np.asarray(q[0])); C.append(np.asarray(q[1]) + n); n += len(q[0])
    return np.concatenate(P), np.concatenate(C)


def navajas(base, va, largo, ancho, cae=(0, 0, -.3), lado=None, k=4):
    """Muchas hojas angostas de una vez: nacen en base, salen hacia va, se vencen y acaban en punta."""
    n = len(base); s = np.linspace(0, 1, k)[None, :, None]; largo, ancho = [np.broadcast_to(np.asarray(q, float), n)[:, None, None] for q in (largo, ancho)]
    eje = base[:, None] + largo * (va[:, None] * s + np.broadcast_to(np.asarray(cae, float), (n, 3))[:, None] * s**2)
    if lado is None: lado = np.cross(va, (0, 0, 1.)); lado /= np.linalg.norm(lado, axis=1, keepdims=True) + 1e-9
    w = ancho / 2 * np.where(s < 1, (1 - s**2)**.6 * (.55 + .45 * np.minimum(1, s * 4)), .02) * lado[:, None]
    P = np.stack([eje - w, eje + w], 2).reshape(-1, 3); i = (np.arange(n)[:, None] * 2 * k + np.arange(k - 1)[None] * 2).ravel(); return P, np.stack([i, i + 1, i + 3, i + 2], 1)
