"""Un cúmulo de mediodía con el sol detrás del hombro: bultos de muchos tamaños, un tercio del cuerpo liso y difuso, base gris azulada
y orillas que se espesan poco a poco: bulto y jirón son el mismo vapor.
La forma y la luz se calculan en numpy (bolas que echan bolas, y luego la sombra que cada una le hace a las demás); Blender solo
junta ese vapor con el cielo, el resplandor del sol y las nubes de lejos. Así cada bulto queda nítido y la foto sale sin grano.
«python nube.py CARPETA prueba|foto» calcula el vapor sin Blender y lo guarda junto a las pruebas, así Blender solo toma la foto;
«python nube.py CARPETA .0065» deja una vista rápida en CARPETA/pruebas/nube-trabajo, con puntos de ese tamaño."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from concurrent.futures import ThreadPoolExecutor
from estudio import *
from estudio import _azar

SEMILLA = 11
LUGAR_SOL = np.array([.60, 2.2, .37])
LUZ = np.array([.60, .22, .66]); LUZ /= np.linalg.norm(LUZ)                 # de dónde llega el sol a la nube: arriba, a la derecha y un poco por detrás
HILOS, TAJO = 4, 8                                                           # de a pocas rebanadas: la memoria no crece


def cielo(x, z):
    """Azul de media mañana con velos delgados y el halo tibio del sol."""
    c = rampa(.5 + z / 6.4 + .04 * ruido(x * .4, z * .4, octavas=2, semilla=9), [(0, "#7cc4ee"), (.35, "#3f9fe4"), (.7, "#1f78d2"), (1, "#1259b4")])
    v = suave(.05, .8, ruido(x * .35 + .3 * z, z * 1.1 - .15 * x, octavas=5, semilla=12)) * suave(.9, -1.6, z)
    k = 20 / 11.2; p, q = x - LUGAR_SOL[0] * k, z - LUGAR_SOL[2] * k; d, a = np.hypot(p, q), np.arctan2(q, p)
    rayo = 1 + .22 * ruido(np.cos(a) * 3.2, np.sin(a) * 3.2, octavas=2, semilla=3)
    c = mezclar(mezclar(c, "#ffffff", .5 * v), "#a6dafc", .80 * np.exp(-(d / 2.1 / rayo)**1.6)); return mezclar(c, "#ffe088", .86 * np.exp(-(d / rayo**.35)**1.3))


# bolas grandes puestas a ojo (torre a la izquierda, hombro bajo a la derecha, cola delgada a los lados);
# cada una echa bolas más chicas, y esas otras: el tamaño se reparte, no se repite
BOLAS = [(-.26, .02, .10, .40), (-.34, .03, .42, .29), (-.22, .05, .66, .19), (.14, .04, -.02, .34), (.46, .06, -.10, .27), (.76, .06, -.22, .19), (.97, .06, -.31, .10), (-.72, .04, -.13, .26), (-.99, .05, -.29, .13),
         (-.02, -.20, -.18, .27), (.32, -.20, -.23, .21), (-.44, -.18, -.18, .24)]
A_MANO = [(-.82, -.17, .02, .135), (-.69, -.25, -.03, .12), (-.76, -.15, .13, .11), (-.90, -.10, -.10, .10), (1.02, .03, -.27, .06), (-.31, -.13, .76, .075), (-.03, -.30, .335, .075), (-.64, -.17, .13, .10)]  # rompen un bulto que parecía cara y cierran una muesca


def en_hilos(f, n):
    with ThreadPoolExecutor(HILOS) as h: return list(h.map(f, range(0, n, TAJO)))


def sua(a, b, x):
    """suave(), en la mitad de memoria."""
    t = np.clip((np.asarray(x, np.float32) - np.float32(a)) * np.float32(1 / (b - a)), 0, 1); return t * t * (3 - 2 * t)


RELOJ = [time.time()]


def paso_a(n):
    """Dice cuánto tardó cada paso."""
    print(f'  {n}: {time.time() - RELOJ[0]:.1f} s', flush=True); RELOJ[0] = time.time()


def barrer(D, hacia_, paso, fuerza):
    """Cuánto vapor hay entre cada punto y una luz que está en la dirección hacia_: se recorre la caja capa por capa, de la luz para adentro."""
    L = np.asarray(hacia_, float); L = L / np.linalg.norm(L); e = int(np.argmax(np.abs(L))); o = [k for k in range(3) if k != e]
    A = np.moveaxis(D, e, 0); A = A[::-1] if L[e] > 0 else A; S = np.empty_like(A); t = np.zeros(A.shape[1:], np.float32); q = paso / abs(L[e]) * fuerza
    m = [L[k] / abs(L[e]) for k in o]; ent = [int(np.floor(k)) for k in m]; f = [k - i for k, i in zip(m, ent)]
    def mover(t):
        r = np.zeros_like(t)
        for a in (0, 1):
            for b in (0, 1):
                w = (f[0] if a else 1 - f[0]) * (f[1] if b else 1 - f[1]); i, j = ent[0] + a, ent[1] + b
                if w > 1e-6: r[max(0, -i):t.shape[0] - max(0, i), max(0, -j):t.shape[1] - max(0, j)] += w * t[max(0, i):t.shape[0] + min(0, i), max(0, j):t.shape[1] + min(0, j)]
        return r
    for k in range(len(A)):
        S[k] = t + .5 * q * A[k]; t = mover(t + q * A[k])
    S = S[::-1] if L[e] > 0 else S; return np.moveaxis(S, 0, e)


def ruido_en(X, Y, Z, octavas=4, semilla=1):
    """Lo mismo que ruido(), pero sobre una rejilla recta: cada eje por su lado, cien veces más rápido."""
    total, amp, peso = 0, 1., 0.
    for o in range(octavas):
        W, I = [], []
        for c in (X, Y, Z):
            q = np.asarray(c, float) * 2**o + 17.3 * o; i = np.floor(q).astype(int); f = q - i; f = f * f * f * (f * (6 * f - 15) + 10); a = np.arange(i.min(), i.max() + 2); w = np.zeros((len(q), len(a)), np.float32); f = f.astype(np.float32)
            j = np.arange(len(q)); w[j, i - a[0]] = 1 - f; w[j, i - a[0] + 1] = f; W.append(w); I.append(a)
        R = _azar(*np.meshgrid(*I, indexing='ij'), semilla=semilla + o).astype(np.float32) * 2 - 1
        v = R @ W[2].T; v = np.einsum('jb,abk->ajk', W[1], v, optimize=True); v = (W[0] @ v.reshape(len(I[0]), -1)).reshape(len(X), len(Y), len(Z)); total = total + amp * v; peso += amp; amp *= .5
    return total * np.float32(1 / peso)


def correr(A, pasos):
    """Desliza cada punto a lo alto, tantos pasos como diga el campo."""
    k = np.arange(A.shape[2], dtype=np.float32) + pasos; k = np.clip(k, 0, A.shape[2] - 1.001); i = k.astype(np.int32); f = k - i
    return np.take_along_axis(A, i, 2) * (1 - f) + np.take_along_axis(A, i + 1, 2) * f


def mitad(A):
    n = [k // 2 * 2 for k in A.shape]; A = A[:n[0], :n[1], :n[2]]; return sum(A[i::2, j::2, k::2] for i in (0, 1) for j in (0, 1) for k in (0, 1)) / 8


def doble(A, forma, tajo):
    """Vuelve al tamaño de antes, con pasos suaves; solo las rebanadas de ese tajo."""
    for e in range(3):
        x = np.clip(((np.arange(forma[e]) if e else np.arange(forma[0])[tajo]) - .5) / 2, 0, A.shape[e] - 1); i = np.minimum(x.astype(int), A.shape[e] - 2); f = (x - i).astype(np.float32).reshape([-1 if k == e else 1 for k in range(3)])
        A = np.take(A, i, e) * (1 - f) + np.take(A, i + 1, e) * f
    return A


def calma(ruido_, x, z, abajo):
    """Dónde la nube es lisa y difusa, de 0 a 1: manchas anchas en cerca de un tercio del cuerpo, el costado izquierdo y toda la franja de abajo."""
    return np.clip(sua(.05, .30, ruido_ - .50 * np.exp(-((x - .74) / .26)**2 - ((z + .12) / .20)**2)) + .66 * abajo + .40 * sua(-.45, -.80, x), 0, 1)


def vapor(bolas, semilla, paso, caja, extra=(), fino=1., lejania=0.):
    """Un cuerpo de nube. Devuelve densidad (0 a 1), color ya iluminado de cada punto, esquina de la caja."""
    r = np.random.default_rng(semilla)
    def brotes(padres, n, chico, sale):
        s = []
        for x, y, z, t in padres:
            for _ in range(n):
                d = r.normal(size=3); d[1] = -abs(d[1]) * .8 if r.uniform() < .7 else d[1]; d[2] = abs(d[2]) if r.uniform() < .8 else d[2]; d /= np.linalg.norm(d)
                s.append((*(np.array([x, y, z]) + d * t * sale), t * (chico[0] + (chico[1] - chico[0]) * r.uniform()**2)))
        return s
    corre = 3. * (semilla - SEMILLA)                                                                                    # cada nube, su propio ruido
    calma_de = lambda p: calma(ruido((p[:, 0] + corre) * 1.9 + .7, p[:, 1] * 1.9, p[:, 2] * 1.9, octavas=2, semilla=52), p[:, 0], p[:, 2], sua(-.11, -.31, p[:, 2]))
    B2 = brotes(bolas, 9, (.34, .66), .80); B3 = np.array(brotes(B2, 7, (.24, .50), .84)); quieto = calma_de(B3)
    B3 = B3[r.uniform(size=len(B3)) > 1.15 * quieto]; B3 = [*map(tuple, B3 * np.column_stack([np.ones((len(B3), 3)), .62 + .95 * r.uniform(size=len(B3))**2.2])), *extra]   # revueltos: unos chicos y otros casi del doble
    a, b = np.array(caja[0]), np.array(caja[1]); n = np.ceil((b - a) / paso).astype(int); X, Y, Z = [(np.arange(n[i]) * paso + a[i]).astype(np.float32) for i in range(3)]
    D = np.full(n, .3, np.float32)
    def unir(lista, k, holgura):
        L = np.asarray(lista, float); L = L[:, None] if L.ndim == 1 else L; m = L[:, 3] + holgura; lim = [(np.clip((L[:, e] - m - a[e]) / paso, 0, n[e]).astype(int), np.clip((L[:, e] + m - a[e]) / paso + 1, 0, n[e]).astype(int)) for e in range(3)]
        def rebanada(i0):
            i1 = min(i0 + TAJO, n[0])
            for q in np.nonzero((lim[0][0] < i1) & (lim[0][1] > i0))[0]:
                x, y, z, t = L[q]; i = (slice(max(i0, lim[0][0][q]), min(i1, lim[0][1][q])), slice(lim[1][0][q], lim[1][1][q]), slice(lim[2][0][q], lim[2][1][q]))
                d = np.sqrt((X[i[0]] - x)[:, None, None]**2 + ((Y[i[1]] - y)**2)[None, :, None] + ((Z[i[2]] - z)**2)[None, None]) - np.float32(t); g = D[i]
                h = np.clip(.5 + .5 * (d - g) / k, 0, 1); D[i] = d * (1 - h) + g * h - k * h * (1 - h)
        en_hilos(rebanada, n[0])
    unir(bolas, .05, .29); unir(B2, .020, .22); unir(B3, .012, .20)

    def bultos(i):
        """La coliflor grande, de ruido doblado, y la base casi plana."""
        g = D[i:i + TAJO]; x = X[i:i + TAJO] + corre; g_ = g - .115 * (np.abs(ruido_en(x * 5.2, Y * 5.2, Z * 5.2, 3, 5)) - .20) - .050 * (np.abs(ruido_en(x * 13, Y * 13, Z * 13, 3, 6)) - .20)     # el segundo rompe las bolas
        base = Z - (.022 * ruido(x[:, None] * 2.2, Y[None] * 2.2, octavas=3, semilla=4) - .36)[..., None].astype(np.float32); D[i:i + TAJO] = -union_suave(-g_, base * .55, .10)
    paso_a('bolas'); en_hilos(bultos, n[0]); paso_a('coliflor')
    liso = D.copy()                                                                                                   # la forma sin bultitos: lo que se ve donde la nube es difusa
    # tres tamaños más de bultos, cada uno brotando de la piel que dejó el anterior y hundido en ella: ninguno es una bola. Los chicos, solo arriba y del lado del sol
    for cuantos, chico, grande, sale, solo in ((1500, .026, .070, .13, .35), (5200, .012, .030, .18, .92), (9000, .007, .016, .20, 1.)):
        if grande < 1.3 * paso: break
        piel = np.argwhere(np.abs(D[1:-1, 1:-1, 1:-1]) < paso * .5) + 1; c = piel[r.integers(len(piel), size=int(cuantos * fino * 1.6))]
        N = np.stack([D[tuple((c + e).T)] - D[tuple((c - e).T)] for e in np.eye(3, dtype=int)], -1); N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-9
        p = c * paso + a; viva = sua(-.20, .60, N[:, 2] + .35 * N[:, 0] + .9 * ruido(p[:, 0] * 3.4 + corre, p[:, 1] * 3.4, p[:, 2] * 3.4, octavas=2, semilla=21)); u = r.uniform(size=(2, len(c)))
        viva = viva * (1 - solo * (1 - np.maximum(sua(.22, .50, p[:, 2]), sua(.05, .50, p[:, 0] + .4 * N[:, 0])))); ok = (u[0] < (.05 + .95 * viva**1.5) * (1 - .92 * calma_de(p))) & (N[:, 1] < .55); t = chico + (grande - chico) * u[1]**1.7 * (.45 + .55 * viva); q = p - N * (t * (1 - 2 * sale))[:, None]
        unir(np.column_stack([q, t])[ok], .22 * chico, .5 * chico + 2 * paso)

    paso_a('bultitos')
    def vaho(i):
        """De forma a vapor. La orilla nítida mide un par de puntos; donde el aire seco la muerde, se abre y suelta jirones."""
        g = D[i:i + TAJO]; x = X[i:i + TAJO] + corre; xr = X[i:i + TAJO][:, None, None]
        tuerce = ruido_en(x * 3.1, Y * 3.1, Z * 3.1, 2, 31); abajo = sua(-.23, -.41, Z)[None, None]; izq = sua(-.42, -.98, xr + .10 * tuerce); arriba = sua(-.05, .25, Z)[None, None]
        seca = [np.exp(-(((xr - a) / l)**2 + ((Z - b) / h)**2 + .8 * tuerce)**2) for a, b, l, h, _ in SECO]; mella = sum(k * s[4] for k, s in zip(seca, SECO)); seca = sum(seca)            # donde el aire se la va comiendo: hombro y punta de la torre, y la cola derecha
        muerde = np.clip(1.5 * sua(-.02, .42, tuerce + .34 * abajo * (1 - .8 * sua(-.80, -.50, xr) * sua(1., .7, xr)) + .50 * izq + .55 * seca - .30 * arriba * (1 - seca) - .12), 0, 1)
        blando = np.clip(np.maximum(np.maximum(calma(ruido_en(x * 1.9 + .7, Y * 1.9, Z * 1.9, 2, 52), xr, Z, sua(-.11, -.31, Z)[None, None]), muerde**1.6 * (1 - .65 * sua(.30, .55, xr) * (1 - seca))), .95 * seca), 0, 1)
        f1 = correr(ruido_en(x * 5, Y * 6, Z * 12, 5, 8), (1.5 * xr - 1.6 * tuerce) / 12 / paso); f2 = ruido_en(x * 24, Y * 24, Z * 30, 3, 18)
        g = g * (1 - blando) + liso[i:i + TAJO] * blando + mella * (1 + 1.6 * f1 + .8 * tuerce); g = g - (.055 * (np.abs(ruido_en(x * 10, Y * 10, Z * 10, 3, 29)) - .22) + .020 * (np.abs(ruido_en(x * 31, Y * 31, Z * 31, 3, 28)) - .22)) * sua(.05, .01, g) * (1 - .45 * blando)         # que ningún bulto quede redondo
        pelo = ruido_en(x * 52, Y * 52, Z * 52, 3, 38)                                                                 # la orilla de cada bulto se deshilacha: vapor, no masa
        ancho = .024 * (1 + .9 * (1 - arriba)) * (HONDO / .024)**blando                                                  # de orilla nítida a orilla que se espesa poco a poco: bulto y velo son el mismo vapor
        t = np.clip((-g + .003 + .013 * pelo + blando * (.045 - .060 * seca + (.050 * f1 + .022 * f2) * (1 - .6 * abajo + 1.8 * seca))) / ancho, 0, 1)**(1.3 + .9 * blando)
        jiron = sua(.02, .55, f1 + .22 * f2 + .10) * np.exp(-np.clip(g, 0, 1) / (.022 + .070 * muerde)) * sua(.150, .075, g) * muerde * (.15 + .85 * sua(-.38, -.18, Y))[None, :, None]
        D[i:i + TAJO] = np.maximum(t, .085 * jiron)
    en_hilos(vaho, n[0]); paso_a('vaho')
    for e in range(3): i = [slice(None)] * 3; i[e] = [0, 1, -2, -1]; D[tuple(i)] = 0

    # ---- la luz: sol directo y rebotado, cielo por arriba, mar por abajo
    F = DENSO; tau = barrer(D, LUZ, paso, F)
    sol = .46 * np.exp(-tau) + .34 * np.exp(-.16 * tau) + .28 * np.exp(-.03 * tau); del tau
    tau = barrer(D, (.24, .94, .10), paso, F); cerca = np.exp(-(np.hypot(X[:, None] - LUGAR_SOL[0] * .92, Z[None] - LUGAR_SOL[2] * .92 - .13) / .50)**1.5)[:, None].astype(np.float32)
    canto = (.5 * np.exp(-.30 * tau) + .5 * np.exp(-.025 * tau)) * cerca; del tau                                            # la orilla junto al sol, encendida: luz que se cuela por lo delgado
    paso_a('sol'); M = mitad(D); alto = np.zeros(M.shape, np.float32); hondo = alto.copy()
    for k in range(9): v = np.array([math.cos(k * 2.4) * (1 - (k / 9.5)**2)**.5, math.sin(k * 2.4) * (1 - (k / 9.5)**2)**.5, k / 9.5 + .05]); alto += np.exp(-.16 * barrer(M, v, 2 * paso, F)) / 9
    for k in range(5): v = np.array([math.cos(k * 1.257) * .75, math.sin(k * 1.257) * .75, -.66]); hondo += np.exp(-.16 * barrer(M, v, 2 * paso, F)) / 5
    hueco = np.exp(-.14 * barrer(D, (-.25, -.80, .55), paso, F)); C = np.empty((*D.shape, 3), np.float16)               # hueco: lo que ve el aire de enfrente; hunde las grietas chicas
    def tenir(i):
        q = slice(i, i + TAJO); u, w = doble(alto, D.shape, q), doble(hondo, D.shape, q)
        for e in range(3):
            c = sol[q] * TONOS['sol'][e] + canto[q] * TONOS['canto'][e] + u * (.72 + .28 * hueco[q]) * TONOS['cielo'][e] + w * TONOS['mar'][e] + TONOS['dentro'][e]
            c = c * (1 - (.30, .26, .19)[e] * sua(.30, -.45, X[q])[:, None, None] * sua(.03, .4, D[q]))                                          # el lado que le da la espalda al sol
            c = c * (1 - (.33, .25, .16)[e] * sua(-.12, -.40, Z)[None, None])                                                       # la base, en su propia sombra
            C[q, ..., e] = c * (1 - lejania) + lejania * TONOS['aire'][e]
    en_hilos(tenir, n[0])
    paso_a('color'); return D, C, a


DENSO = 190.                                                                    # vapor por unidad de camino
TONOS = {'sol': col("#fff4e2") * .90, 'canto': col("#fff0c8") * 1.45, 'cielo': col("#bccfee") * .76, 'mar': col("#b4c6de") * .42, 'dentro': col("#9db4da") * .52, 'aire': col("#7fc0ec")}
CAJA = ((-1.34, -.70, -.60), (1.24, .40, 1.04))                            # por detrás se corta: ahí nadie mira
# lejos y abajo, el mar de nubes: dos cuerpos bajos, cada uno con su forma. (bolas, semilla, lugar, tamaño)
SECO = ((.02, .84, .19, .17, .085), (-.62, .44, .17, .22, 0), (1.10, -.27, .17, .17, 0))                                  # (x, z, ancho, alto, cuánto se come) de lo que se deshace
HONDO = .20                                                                     # cuánto tarda en cerrarse la orilla difusa
LEJANAS = (([(-.55, 0, -.16, .27), (-.12, .02, -.10, .33), (.30, .03, -.18, .26), (.66, .02, -.24, .19), (-.90, 0, -.26, .15), (.05, -.18, -.22, .22), (.95, 0, -.31, .10)], 23, (-1.50, 7.4, -2.50), 1.55),
           ([(.62, 0, -.08, .30), (.30, .02, -.20, .25), (-.10, .02, -.24, .21), (-.46, .02, -.27, .17), (.92, 0, -.20, .22), (.50, -.16, -.22, .22), (-.78, 0, -.31, .11)], 37, (1.75, 9.0, -2.52), 1.95))


def la_nube(paso): return vapor(BOLAS, SEMILLA, paso, CAJA, A_MANO)
def lejana(i, paso): return vapor(LEJANAS[i][0], LEJANAS[i][1], paso, ((-1.30, -.60, -.62), (1.34, .60, .50)), fino=.6, lejania=.34)


def revelar(c):
    """El mismo revelado de Blender (Khronos PBR Neutral), para que la vista rápida no engañe."""
    x = c.min(-1); o = np.where(x < .08, x - 6.25 * x * x, .04)[..., None]; c = c - o; p = c.max(-1, keepdims=True); d = 1 - .76; q = 1 - d * d / (p + d - .76)
    s = c * q / np.maximum(p, 1e-6); g = 1 - 1 / (.15 * (p - q) + 1); c = np.where(p < .76, c, s * (1 - g) + q * g); c = np.clip(c, 0, 1)
    return np.where(c <= .0031308, 12.92 * c, 1.055 * c**(1 / 2.4) - .055)


SOL_CAPAS = (("#ffffff", 9., .11, 1.15), ("#fff0ba", .24, .45, 1.25), ("#fff1d2", .12, .95, 1.4))


def vista_rapida(carpeta, paso):
    from PIL import Image
    t0 = time.time(); D, C, a = la_nube(paso); print('vapor', round(time.time() - t0, 1), 's', D.shape)
    c = np.zeros((D.shape[0], D.shape[2], 3)); T = np.ones((D.shape[0], D.shape[2]))
    for k in range(D.shape[1]):
        q = np.exp(-D[:, k] * DENSO * paso); c += (T * (1 - q))[..., None] * C[:, k]; T = T * q
    x, z = np.meshgrid((np.arange(D.shape[0]) * paso + a[0]) * .94, (np.arange(D.shape[2]) * paso + a[2]) * .94 - .12, indexing='ij'); f = cielo(x * 20 / 9, z * 20 / 9)
    f = f + sum(col(k)[None, None] * (g * np.exp(-(np.hypot(x - .60 * 9 / 11.2, z - .37 * 9 / 11.2) * 11.2 / 9 / r)**p))[..., None] for k, g, r, p in SOL_CAPAS)
    im = revelar(c + T[..., None] * f); s = Path(carpeta) / 'pruebas' / 'nube-trabajo'; s.mkdir(parents=True, exist_ok=True)
    Image.fromarray((im.transpose(1, 0, 2)[::-1] * 255 + .5).astype(np.uint8)).save(s / 'rapida.png'); np.savez(s / '_rapida.npz', T=T.astype(np.float32))


# ---------- la foto
def guardar(carpeta, nombre, hacer):
    """Lo ya calculado, junto a las pruebas; se reusa mientras esta forma no cambie. Quita lo que la cámara no alcanza a ver."""
    import hashlib
    clave = hashlib.md5(Path(__file__).read_text('utf8').split("SOL_CAPAS = ")[0].encode()).hexdigest()[:10]; ruta = Path(carpeta) / 'pruebas' / f'_nube-{nombre}-{clave}.npz'
    if not ruta.exists():
        for vieja in ruta.parent.glob(f'_nube-{nombre}-{"?" * 10}.npz'): vieja.unlink(missing_ok=True)
        D, C, a = hacer(); D[np.cumsum(D, 1) > 25] = 0; viva = D > 0
        for e in range(3): viva = viva | np.roll(viva, 1, e) | np.roll(viva, -1, e)
        C[~viva] = 0; ruta.parent.mkdir(parents=True, exist_ok=True); np.savez(ruta, D=D.astype(np.float16), C=C.astype(np.float16), a=a)
    with np.load(ruta) as z: return z['D'].astype(np.float32), z['C'].astype(np.float32), z['a']


def piezas(carpeta, foto):
    fino, lejos = (.0058, .0125) if foto else (.0095, .022); t = '-foto' if foto else ''
    return [(guardar(carpeta, 'cerca' + t, lambda: la_nube(fino)), fino, (0, 0, -.12), .94, 'sujeto')] + [
        (guardar(carpeta, f'lejos{i}{t}', lambda: lejana(i, lejos)), lejos, LEJANAS[i][2], LEJANAS[i][3], 'fondo') for i in (0, 1)]


if __name__ == '__main__' and bpy is None:
    if sys.argv[2] in ('foto', 'prueba'): piezas(sys.argv[1], sys.argv[2] == 'foto')
    else: vista_rapida(sys.argv[1], float(sys.argv[2]))
    sys.exit()

import openvdb
e = Estudio("nube", telon=cielo, foco=(0, -.2, 0), apertura=.09, bruma=.16); archivos = []
c = e.esc.cycles; c.volume_biased = True; c.volume_step_rate = 1.; c.volume_max_steps = 2048
if e.foto and not e.op.muestras: c.samples = 128                                 # la luz ya viene calculada: no hay grano que limpiar
for i, ((D, C, a), paso, lugar, tam, donde_) in enumerate(piezas(e.op.salida, e.foto)):
    g = openvdb.FloatGrid(0.); g.copyFromArray(D, tolerance=1e-4); g.name = 'density'; q = openvdb.Vec3SGrid((0., 0., 0.)); q.copyFromArray(C); q.name = 'color'
    for k in (g, q): k.gridClass = openvdb.GridClass.FOG_VOLUME; k.transform = openvdb.createLinearTransform([[paso, 0, 0, 0], [0, paso, 0, 0], [0, 0, paso, 0], [*a, 1]])
    ruta = Path(e.op.salida).resolve() / 'pruebas' / f'_nube{i}.vdb'; openvdb.write(str(ruta), grids=[g, q]); archivos.append(ruta)
    v = bpy.data.volumes.new('nube'); v.filepath = str(ruta); v.render.precision = 'HALF'; o = bpy.data.objects.new('nube', v); coleccion(donde_).objects.link(o); o.location = lugar; o.scale = (tam,) * 3
    m = Mat('vapor'); den = m.op('MULTIPLY', m('Attribute', attribute_name='density').outputs['Fac'], DENSO / tam)
    v.materials.append(m.salir(None, m.suma(m('VolumeAbsorption', {'Color': (0, 0, 0), 'Density': den}), m('Emission', {'Color': m('Attribute', attribute_name='color').outputs['Color'], 'Strength': den}))).mat)


# el sol: sin orilla. Un centro casi blanco que se deshace en un resplandor ancho; lo tibio está en el resplandor, no en el disco
def resplandor(nombre, lugar, lado, capas):
    """Luz sumada sobre lo que haya detrás, que solo ve la cámara. capas: (color, fuerza, radio, caída)."""
    U, V = texeles(768, 768); d = np.hypot(U - .5, V - .5) * lado; c = sum(col(k)[None, None] * (f * np.exp(-(d / r)**p))[..., None] for k, f, r, p in capas) * suave(.5, .32, d / lado)[..., None]
    p = malla(nombre, *rejilla(lambda u, v: np.stack([(u - .5) * lado, 0 * u, (v - .5) * lado], -1), 2, 2), en='fondo'); m = Mat(nombre)
    p.data.materials.append(m.salir(m.suma(m('BsdfTransparent'), m('Emission', {'Color': m.foto(imagen(nombre, c))}))).mat); p.location = lugar
    for k in ('diffuse', 'glossy', 'volume_scatter', 'shadow'): setattr(p, 'visible_' + k, False)


resplandor("sol", LUGAR_SOL, 4.6, SOL_CAPAS)
k = 7.4 / 11.2; resplandor("velo", (LUGAR_SOL[0] * k, -1.6, LUGAR_SOL[2] * k), 2.6, (("#fff6dc", .26, .22, 1.3), ("#ffe9b8", .08, .62, 1.3)))     # lo que se derrama dentro del lente, por delante de la nube
e.terminar()
for k in archivos: k.unlink(missing_ok=True)
