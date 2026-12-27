//! El lugar donde suena todo: un cuarto de vidrio con agua. Ocho líneas que se realimentan mezcladas entre sí, con los
//! agudos apagándose antes que los graves, y primeras reflexiones distintas de cada lado.

/// Largo de cada línea, en milisegundos. Sin múltiplos comunes: si los hubiera, se oiría una nota.
const LINEAS: [f32; 8] = [31.3, 37.1, 41.9, 47.3, 53.1, 59.9, 67.3, 73.7];
/// (milisegundos, fuerza, si viene del otro lado)
const REFLEJOS: [[(f32, f32, bool); 4]; 2] = [
    [
        (11.3, 0.42, false),
        (17.9, 0.34, true),
        (26.3, 0.26, false),
        (37.7, 0.18, true),
    ],
    [
        (13.7, 0.42, false),
        (20.9, 0.34, true),
        (29.9, 0.26, false),
        (34.1, 0.18, true),
    ],
];
const DIFUSORES: [[f32; 2]; 2] = [[4.73, 8.31], [5.39, 7.57]];
/// Segundos que tarda en bajar 60 dB, y hasta dónde llegan los agudos en cada vuelta.
const DURA: f32 = 1.35;
const BRILLO_HZ: f32 = 5_200.0;

/// Con números más chicos que esto el procesador se arrastra: el eco nunca llega a cero del todo.
const NADA: f32 = 1e-18;

struct Linea {
    datos: Vec<f32>,
    pos: usize,
}

impl Linea {
    fn nueva(ms: f32, f: f32) -> Linea {
        Linea {
            datos: vec![0.0; ((ms * f / 1000.0) as usize).max(1)],
            pos: 0,
        }
    }

    /// Lo que entró hace una vuelta entera.
    #[inline(always)]
    fn sale(&self) -> f32 {
        self.datos[self.pos]
    }

    /// Lo que entró hace `atras` muestras.
    #[inline(always)]
    fn hace(&self, atras: usize) -> f32 {
        let i = if self.pos >= atras {
            self.pos - atras
        } else {
            self.pos + self.datos.len() - atras
        };
        self.datos[i]
    }

    #[inline(always)]
    fn entra(&mut self, x: f32) {
        self.datos[self.pos] = x;
        self.pos += 1;
        if self.pos == self.datos.len() {
            self.pos = 0;
        }
    }
}

pub(crate) struct Lugar {
    antes: [Linea; 2],
    reflejos: [[usize; 4]; 2],
    difusores: [[Linea; 2]; 2],
    lineas: [Linea; 8],
    vuelta: [f32; 8],
    brillo: f32,
    sordo: [f32; 8],
    /// Quita el retumbe de lo que entra.
    grave: [f32; 2],
    corte: f32,
}

impl Lugar {
    pub(crate) fn nuevo(f: f32) -> Lugar {
        let paso = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / f).exp();
        Lugar {
            antes: [Linea::nueva(40.0, f), Linea::nueva(40.0, f)],
            reflejos: REFLEJOS.map(|lado| lado.map(|(ms, ..)| (ms * f / 1000.0) as usize)),
            difusores: DIFUSORES.map(|lado| lado.map(|ms| Linea::nueva(ms, f))),
            lineas: LINEAS.map(|ms| Linea::nueva(ms, f)),
            vuelta: LINEAS.map(|ms| 10f32.powf(-3.0 * ms / 1000.0 / DURA)),
            brillo: paso(BRILLO_HZ),
            sordo: [0.0; 8],
            grave: [0.0; 2],
            corte: paso(170.0),
        }
    }

    /// Entra lo que suena y sale solo lo que el lugar devuelve.
    #[inline]
    pub(crate) fn paso(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut limpio = [0.0; 2];
        let mut sale = [0.0; 2];
        for lado in 0..2 {
            let x = x[lado] + NADA;
            self.grave[lado] += self.corte * (x - self.grave[lado]);
            limpio[lado] = x - self.grave[lado] + NADA;
        }
        for lado in 0..2 {
            for (i, &(_, fuerza, cruza)) in REFLEJOS[lado].iter().enumerate() {
                let de = if cruza { 1 - lado } else { lado };
                sale[lado] += fuerza * self.antes[de].hace(self.reflejos[lado][i]);
            }
        }
        let mut entra = [0.0; 2];
        for lado in 0..2 {
            self.antes[lado].entra(limpio[lado]);
            let mut y = limpio[lado];
            for difusor in &mut self.difusores[lado] {
                let viejo = difusor.sale();
                let nuevo = y + 0.62 * viejo;
                difusor.entra(nuevo);
                y = viejo - 0.62 * nuevo;
            }
            entra[lado] = y;
        }
        let mut v = [0.0f32; 8];
        for i in 0..8 {
            self.sordo[i] += self.brillo * (self.lineas[i].sale() - self.sordo[i]);
            v[i] = self.sordo[i] * self.vuelta[i];
        }
        sale[0] += 0.5 * (v[0] - v[2] + v[4] - v[6]) + 0.2 * (v[1] + v[3]);
        sale[1] += 0.5 * (v[1] - v[3] + v[5] - v[7]) + 0.2 * (v[0] + v[2]);
        // Matriz de Hadamard: reparte cada línea entre todas sin ganar ni perder fuerza.
        for salto in [1, 2, 4] {
            for i in 0..8 {
                if i & salto == 0 {
                    (v[i], v[i + salto]) = (v[i] + v[i + salto], v[i] - v[i + salto]);
                }
            }
        }
        for (i, linea) in self.lineas.iter_mut().enumerate() {
            linea.entra(v[i] * std::f32::consts::FRAC_1_SQRT_2 * 0.5 + entra[i % 2] * 0.5);
        }
        sale
    }
}
