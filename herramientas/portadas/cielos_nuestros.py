"""Los cielos del jardín de pilares y del pantano, con las mismas nubes de cielo.py.

    python cielos_nuestros.py jardin pantano --salida CARPETA [--chico]
"""
import argparse, time
from pathlib import Path
import numpy as np
import cielo

cielo.CIELOS.update({
    'jardin': dict(semilla=23, sol=(80, 12), luz=("#fff4e4", 4.8), arriba=("#7fb2cc", .52), abajo=("#8a9a86", .20), cubre=-.42, corre=(5., 2.),
                   aire=[(0, "#ffe2a0"), (1.6, "#f6e8bc"), (4.5, "#b6e0d6"), (11, "#70c3d0"), (40, "#2f8bb4"), (90, "#1a5a86")], bruma=("#d6e8dc", 26.)),
    'pantano': dict(semilla=31, sol=(-22, 24), luz=("#b4e6da", .55), arriba=("#2a5f66", .14), abajo=("#0c2226", .06), cubre=.06, corre=(1., 6.),
                    aire=[(0, "#357a78"), (6, "#327473"), (14, "#285f64"), (26, "#194550"), (45, "#0d2733"), (90, "#040d14")], bruma=("#1c484a", 9.)),
})

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0]); p.add_argument('cuales', nargs='+', choices=('jardin', 'pantano')); p.add_argument('--salida', default='salida/portadas'); p.add_argument('--chico', action='store_true')
    o = p.parse_args(); d = Path(o.salida); d.mkdir(parents=True, exist_ok=True)
    for n in o.cuales: t = time.time(); np.save(d / f'cielo-{n}.npy', cielo.hacer(n, o.chico).astype(np.float16)); print(f'cielo-{n}.npy: {time.time() - t:.0f} s')
