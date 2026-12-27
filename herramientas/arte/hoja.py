"""Lámina para juzgar todo junto sobre sus fondos reales, y el video corto de los peces.

    python herramientas/arte/hoja.py            <salida>/hoja.png
    python herramientas/arte/hoja.py video      <salida>/peces.mp4, 6 segundos (necesita ffmpeg)
"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from comun import *
from peces import HOJAS
from PIL import Image, ImageDraw

FIGURAS = Path(os.environ.get('BURBUJA_FIGURAS', RAIZ / 'pagina' / 'src' / 'figuras'))
abrir = lambda r: Image.open(r).convert('RGBA')
lienzo = lambda arriba, abajo, w, h: Image.fromarray(np.uint8(np.round(degradado(arriba, abajo, h, w) * 255))).convert('RGBA')
# Lo mismo que dibuja encima la página (pagina/src/componentes/Dibujo.astro)
GENTE = [(292, 362, 54, 'margarita'), (150, 262, 43, 'tortuga'), (292, 148, 43, 'mariposa'), (434, 262, 43, 'pez')]
DIRECTAS = ['M292 308V191', 'M246 334Q196 320 172 299', 'M338 334Q388 320 412 299', 'M176 228Q206 184 252 162', 'M408 228Q378 184 332 162', 'M193 258Q292 222 391 258']
POR_FARO = ['M334 140Q474 78 612 168', 'M476 254Q556 240 614 184', 'M192 274C300 330 500 356 616 188', 'M346 366C470 392 604 352 620 190']


def trazo(d, n=60):
    import re
    p = [(k, [float(v) for v in re.findall(r'-?[\d.]+', q)]) for k, q in re.findall(r'([MQCV])([^MQCV]*)', d)]; x = np.array(p[0][1]); t = np.linspace(0, 1, n)[:, None]; k, v = p[1]
    if k == 'V': return x + (np.array([x[0], v[0]]) - x) * t
    q = [x] + [np.array(v[i:i + 2]) for i in range(0, len(v), 2)]
    return sum(math.comb(len(q) - 1, i) * (1 - t)**(len(q) - 1 - i) * t**i * b for i, b in enumerate(q))


def escena_faro(cual, w=1440, caras=True):
    f = lienzo("#0d4f7a", "#0a3a5c", w, w * 7 // 9); a = abrir(PAGINA / f'faro-{cual}{"" if w > 720 else "-720"}.webp').resize(f.size); f.alpha_composite(a)
    if not caras: return f
    k = 2; e = w / 720; g = Image.new('RGBA', (f.width * k, f.height * k)); p = ImageDraw.Draw(g); hilo = (103, 211, 247, 255) if cual == 'directo' else (255, 198, 90, 255)
    for d in DIRECTAS if cual == 'directo' else POR_FARO:
        q = trazo(d) * e * k; p.line([tuple(v) for v in q], fill=hilo, width=round(3 * e * k), joint='curve')
        for i in (15, 44): r = 4.5 * e * k; p.ellipse([*(q[i] - r), *(q[i] + r)], fill=(235, 252, 255, 255) if cual == 'directo' else (255, 240, 194, 255))
    for x, y, r, n in GENTE:
        c = np.array([x, y]) * e * k; R = r * e * k; p.ellipse([*(c - R), *(c + R)], fill=(232, 248, 254, 255)); ri = .84 * R; o = FIGURAS / f'{n}.webp'
        i = abrir(o).resize((int(2 * ri),) * 2, Image.LANCZOS); m = Image.new('L', i.size); ImageDraw.Draw(m).ellipse([0, 0, *i.size], fill=255); g.paste(i, tuple(int(v) for v in c - ri), m)
    f.alpha_composite(g.resize(f.size, Image.LANCZOS)); return f


def cuadros(nombre):
    h = HOJAS[nombre]; m = abrir(PAGINA / f'{nombre}-nado.webp'); w, a = h['ancho'], h['alto']; return [m.crop((i % h['columnas'] * w, i // h['columnas'] * a, (i % h['columnas'] + 1) * w, (i // h['columnas'] + 1) * a)) for i in range(h['cuadros'])]


def poner(f, i, x, y, w, giro=0., alfa=1.):
    i = i.resize((round(w), round(w * i.height / i.width)), Image.LANCZOS)
    if giro: i = i.rotate(giro, Image.BICUBIC, expand=True)
    if alfa < 1: i.putalpha(i.getchannel('A').point(lambda v: round(v * alfa)))
    x, y = round(x - i.width / 2), round(y - i.height / 2); c = i.crop((max(0, -x), max(0, -y), max(1, min(i.width, f.width - x)), max(1, min(i.height, f.height - y))))
    if x < f.width and y < f.height and x + i.width > 0 and y + i.height > 0: f.alpha_composite(c, (max(x, 0), max(y, 0)))


def lamina():
    W = 2 * 1440 + 60; piezas = []; f = Image.new('RGBA', (W, 1160), "#0b4568")
    for i, c in enumerate(('directo', 'oculto')): f.paste(escena_faro(c), (20 + i * 1460, 20))
    piezas.append(f); f = lienzo("#0d4f7a", "#0a3a5c", W, 600)
    for i, (c, caras) in enumerate((('directo', 0), ('oculto', 0), ('directo', 1), ('oculto', 1))): f.paste(escena_faro(c, 720, caras), (10 + i * 733, 20))
    piezas.append(f); f = lienzo("#7fd3ee", "#4fb4dc", W, 660); r = abrir
    for i, c in enumerate(('control', 'capsula', 'candado')):
        q = r(PAGINA / f'{c}.webp'); f.alpha_composite(q, (60 + i * 620, 90)); s = q.resize((160, 160), Image.LANCZOS); f.alpha_composite(s, (1960 + i * 200, 120)); f.alpha_composite(q.resize((96, 96), Image.LANCZOS), (1992 + i * 200, 360))
    for i, n in enumerate(('pez', 'gota', 'mariposa', 'margarita')): f.paste(abrir(FIGURAS / f'{n}.webp').resize((180, 180), Image.LANCZOS), (2020 + i * 200, 470)) if i < 4 else None
    piezas.append(f)
    for n, alto in (('pez', 1010), ('pececito', 400)):
        f = lienzo("#4fb4dc", "#0d5684", W, alto); h = HOJAS[n]
        for i, q in enumerate(cuadros(n)): c = 8 if n == 'pez' else 6; f.alpha_composite(q.resize((q.width * (1 if n == 'pez' else 2), q.height * (1 if n == 'pez' else 2)), Image.LANCZOS), (20 + (i % c) * (W - 40) // c, 10 + (i // c) * (h['alto'] * (1 if n == 'pez' else 2) + 10)))
        piezas.append(f.crop((0, 0, W, 510 if n == 'pez' else 350)))
    t = Image.new('RGB', (W, sum(p.height for p in piezas))); y = 0
    for p in piezas: t.paste(p.convert('RGB'), (0, y)); y += p.height
    t.save(SALIDA / 'hoja.png'); print(SALIDA / 'hoja.png', t.size)


def video(seg=6, fps=30, W=1280, H=720):
    r = np.random.default_rng(7); n = 34; q = np.sqrt((np.arange(n) + .5) / n); a = np.arange(n) * 2.39996; banco = sorted(zip(r.random(n), q * np.cos(a) * 250, q * np.sin(a) * 110, r.random(n), .9 + .25 * r.random(n)))
    pez, chico = cuadros('pez'), cuadros('pececito'); fondo = lienzo("#4fb9de", "#0f5c8c", W, H)
    o = subprocess.Popen(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', str(fps), '-i', '-', '-c:v', 'libx264', '-crf', '17', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', str(SALIDA / 'peces.mp4')], stdin=subprocess.PIPE)
    camino = lambda x: (H * .42 + 34 * np.sin(x / 210), -np.degrees(np.arctan(34 / 210 * np.cos(x / 210))))
    for k in range(seg * fps):
        t = k / fps; f = fondo.copy(); bx = 560 + 118 * t
        for capa, u, v, fase, ritmo in banco: x = bx + u + 9 * np.sin(t * .7 + fase * 9); y, g = camino(x); poner(f, chico[int((t * 2.2 * ritmo + fase) % 1 * 12)], x, y + v + 5 * np.sin(t + fase * 6), 50 + 50 * capa, g, .5 + .5 * capa)
        x = bx - 400 + 24 * np.sin(t * 2.1); y, g = camino(x); poner(f, pez[int(t * 1.7 % 1 * 16)], x, y + 30, 320, g * .8); o.stdin.write(f.convert('RGB').tobytes())
    o.stdin.close(); assert o.wait() == 0; print(SALIDA / 'peces.mp4')


if __name__ == '__main__': video() if sys.argv[1:] == ['video'] else lamina()
