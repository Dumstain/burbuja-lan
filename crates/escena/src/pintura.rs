//! El dibujo de un cuadro: el mundo en un lienzo más chico, y encima las burbujas a resolución completa.
use glow::HasContext as _;

use crate::burbuja::{Burbuja, Golpe, MEMBRANA_CHICA};
use crate::camara::{Camara, a_recorte};
use crate::gotas::POR_VERTICE;
use crate::numeros::{V3, mezcla, suave};
use crate::pintor::{MAX_ESFERAS, Pintor};
use crate::tuberia::{Estado, Marco, Usado};
use crate::{Escena, HiloVivo, PROF_MEMBRANA, TOPE_LETREROS, Zona};

/// Lo que está más lejos que esto va detrás de mi burbuja grande.
const PROF_ATRAS: f32 = PROF_MEMBRANA + 1.2;
const TRAMOS_HILO: usize = 28;
/// El reloj de los sombreadores da la vuelta cada cuatro horas: más allá, un `float` ya no mueve parejo el agua.
const VUELTA: f64 = 14_400.;

/// Lo que comparten todas las piezas de un cuadro.
struct Cuadro {
    camara: Camara,
    aspecto: f32,
    /// Dónde empieza y cuánto mide la zona, en píxeles.
    origen: [f32; 2],
    tam: [f32; 2],
    t: f32,
    noche: f32,
    anillo: f32,
    radio_anillo: f32,
    mirada: (f32, f32),
}

pub fn pintar(e: &mut Escena, gl: &glow::Context, zona: Zona) {
    if zona.ancho < 1 || zona.alto < 1 {
        return;
    }
    e.pintor.vaciar_basura(gl);
    // SAFETY: quien llama da el contexto activo con el que se creó la escena; su estado se guarda y se repone.
    unsafe {
        let antes = Estado::guardar(gl);
        Estado::limpio(gl);
        cuadro(e, gl, zona, &antes);
        antes.restaurar(gl);
    }
}

unsafe fn cuadro(e: &mut Escena, gl: &glow::Context, zona: Zona, antes: &Estado) {
    let escala = e.calidad.fondo();
    let menor = [zona.ancho, zona.alto].map(|n| ((n as f32 * escala).round() as i32).max(2));
    let aspecto = zona.ancho as f32 / zona.alto as f32;
    let c = Cuadro {
        camara: Camara::nueva(e.mirada),
        aspecto,
        origen: [zona.x as f32, zona.y as f32],
        tam: [zona.ancho as f32, zona.alto as f32],
        t: (e.t % VUELTA) as f32,
        noche: e.noche.v,
        anillo: e.anillo.v,
        radio_anillo: 0.400 * (aspecto / 1.36).min(1.),
        mirada: e.mirada,
    };
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        if !e.pintor.preparar_fondo(gl, menor) {
            antes.volver_al_destino(gl);
            return;
        }
        let Some(fondo) = &e.pintor.fondo else { return };
        let mut lista: Vec<&Burbuja> = e
            .burbujas
            .values()
            .filter(|b| b.alfa > 0.01 && b.r > 0.001)
            .collect();
        lista.sort_by(|a, b| b.prof.total_cmp(&a.prof));

        mundo(e, gl, &c, fondo, &lista);

        antes.volver_al_destino(gl);
        gl.viewport(zona.x, zona.y, zona.ancho, zona.alto);
        a_la_ventana(e, gl, &c, fondo);

        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        let p = e.pintor.esfera.usar(gl);
        comunes(&e.pintor, &p, &c, c.origen, c.tam);
        p.textura("uMundo", 1, fondo.tex);
        let (atras, adelante) = lista.split_at(lista.partition_point(|b| b.prof >= PROF_ATRAS));
        for b in atras {
            esfera(&e.pintor, &p, &c, b);
        }
        membrana(e, &p, &c);
        hilos(e, gl, &c);
        let p = e.pintor.esfera.usar(gl);
        for b in adelante {
            esfera(&e.pintor, &p, &c, b);
        }
        lluvia(e, gl, &c);
    }
}

unsafe fn comunes(pintor: &Pintor, p: &Usado, c: &Cuadro, origen: [f32; 2], tam: [f32; 2]) {
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        p.dos("uOrigen", origen);
        p.dos("uRes", tam);
        p.uno("uT", c.t);
        p.uno("uNoche", c.noche);
        p.tres("uCam", c.camara.pos);
        p.matriz("uBase", &c.camara.base());
        p.uno("uAnillo", c.anillo);
        p.uno("uRadioAnillo", c.radio_anillo);
        p.textura("uRuido", 0, pintor.ruido);
    }
}

/// Cielo, anillo, islas y mar, en el lienzo chico.
unsafe fn mundo(e: &Escena, gl: &glow::Context, c: &Cuadro, fondo: &Marco, lista: &[&Burbuja]) {
    let mut esferas = [[0f32; 4]; MAX_ESFERAS];
    let mut tintes = [[0f32; 4]; MAX_ESFERAS];
    let mut n = 0;
    if e.abierta.v > 0.02 {
        esferas[0] = esfera_mundo(
            c,
            e.membrana_x(),
            e.centro_y(),
            PROF_MEMBRANA,
            e.radio_abierta() * e.abierta.v,
        );
        tintes[0] = [1., 1., 1., 0.];
        n = 1;
    }
    // Si no caben todas, se quedan las que más se notan.
    let mut radios: Vec<f32> = lista.iter().map(|b| b.r).collect();
    radios.sort_by(|a, b| b.total_cmp(a));
    let minimo = radios.get(MAX_ESFERAS - 1 - n).copied().unwrap_or(0.);
    for b in lista.iter().filter(|b| b.r >= minimo) {
        if n == MAX_ESFERAS {
            break;
        }
        esferas[n] = esfera_mundo(c, b.px, b.py, b.prof, b.r);
        let foto = if b.foto.is_some() {
            b.alfa * mezcla(0.4, 1., b.brillo)
        } else {
            0.
        };
        tintes[n] = [b.tinte[0], b.tinte[1], b.tinte[2], foto];
        n += 1;
    }
    let (ox, oz) = e.origen_ondas(&c.camara);
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        fondo.enlazar(gl);
        let p = e.pintor.mundo.usar(gl);
        comunes(&e.pintor, &p, c, [0., 0.], fondo.tam.map(|v| v as f32));
        p.cuartetos("uEsf", &esferas);
        p.cuartetos("uTinte", &tintes);
        p.entero("uN", n as i32);
        p.cuatro("uOnda", [ox, oz, e.salpica.0, e.salpica.1.min(9.)]);
        e.pintor.cubrir(gl);
        // El cristal solo pide copias un poco borrosas; el velo, una muy borrosa.
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(fondo.tex));
        let niveles = if e.velo.v > 0.001 { 7 } else { 2 };
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, niveles);
        gl.generate_mipmap(glow::TEXTURE_2D);
    }
}

unsafe fn a_la_ventana(e: &Escena, gl: &glow::Context, c: &Cuadro, fondo: &Marco) {
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        let p = e.pintor.paso.usar(gl);
        p.textura("uMundo", 1, fondo.tex);
        p.dos("uOrigen", c.origen);
        p.dos("uRes", c.tam);
        p.uno("uT", c.t);
        p.uno("uVelo", e.velo.v);
        p.tres(
            "uColorVelo",
            [
                mezcla(0.96, 0.03, c.noche),
                mezcla(0.99, 0.10, c.noche),
                mezcla(1., 0.16, c.noche),
            ],
        );
        e.pintor.cubrir(gl);
    }
}

fn esfera_mundo(c: &Cuadro, x: f32, y: f32, prof: f32, r: f32) -> [f32; 4] {
    let [a, b, d] = c.camara.al_mundo(x, y, prof);
    [a, b, d, r.max(1e-4) * prof]
}

/// Un cristal o una membrana, con lo que cambia de una a otra.
struct Cristal<'a> {
    x: f32,
    y: f32,
    prof: f32,
    r: f32,
    /// Cuánto se pinta alrededor del radio.
    margen: f32,
    deforma: [f32; 9],
    alfa: f32,
    aro: V3,
    aro_fuerza: f32,
    golpes: &'a [Golpe],
}

unsafe fn cristal(pintor: &Pintor, p: &Usado, c: &Cuadro, k: &Cristal) {
    let [x, y] = a_recorte(k.x, k.y, c.aspecto);
    let [mx, my] = a_recorte(k.r * k.margen, k.r * k.margen, c.aspecto);
    let mut ondas = [[-1f32; 4]; 4];
    for (o, g) in ondas.iter_mut().zip(k.golpes) {
        *o = [g.desde[0], g.desde[1], g.desde[2], g.edad];
    }
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        p.cuatro("uCaja", [x, y, mx, my]);
        p.cuatro("uP", esfera_mundo(c, k.x, k.y, k.prof, k.r));
        p.matriz("uDef", &k.deforma);
        p.uno("uAlfa", k.alfa);
        p.tres("uAro", k.aro);
        p.uno("uAroFuerza", k.aro_fuerza);
        p.cuartetos("uOndas", &ondas);
        pintor.cubrir(p.gl);
    }
}

unsafe fn esfera(pintor: &Pintor, p: &Usado, c: &Cuadro, b: &Burbuja) {
    let deforma = estirar(&c.camara, b.estira);
    let mucho = b.estira[0].hypot(b.estira[1]);
    let halo = if b.aro_fuerza > 0.01 { 0.4 } else { 0. };
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        if b.membrana > 0.02 {
            p.entero("uModo", 1);
            p.cuatro("uRotura", [0., 1., 0., -1.]);
            let r = b.r * mezcla(0.9, MEMBRANA_CHICA, b.membrana);
            cristal(
                pintor,
                p,
                c,
                &Cristal {
                    x: b.px,
                    y: b.py,
                    prof: b.prof,
                    r,
                    margen: 1.14 + mucho,
                    deforma,
                    alfa: b.alfa * suave(b.membrana * 2.),
                    aro: b.aro,
                    aro_fuerza: 0.,
                    golpes: &[],
                },
            );
        }
        p.entero("uModo", 0);
        p.textura("uFoto", 2, b.foto.unwrap_or(pintor.ruido));
        p.uno("uHayFoto", f32::from(u8::from(b.foto.is_some())));
        p.uno("uBrillo", b.brillo);
        p.uno("uResalte", b.resalte);
        p.uno("uBoya", b.boya);
        p.dos("uMirada", [c.mirada.0, c.mirada.1]);
        cristal(
            pintor,
            p,
            c,
            &Cristal {
                x: b.px,
                y: b.py,
                prof: b.prof,
                r: b.r,
                margen: 1.10 + mucho + halo,
                deforma,
                alfa: b.alfa,
                aro: b.aro,
                aro_fuerza: b.aro_fuerza,
                golpes: &[],
            },
        );
    }
}

/// Estira en la dirección del movimiento sin cambiar de volumen. Es la deformación inversa, por columnas.
fn estirar(camara: &Camara, [ex, ey]: [f32; 2]) -> [f32; 9] {
    let e = ex.hypot(ey);
    let (a, c) = (1. / (1. + e), 1. + e * 0.5);
    let (ux, uy) = if e > 1e-4 { (ex / e, ey / e) } else { (1., 0.) };
    let eje: V3 = std::array::from_fn(|i| camara.der[i] * ux + camara.arr[i] * uy);
    std::array::from_fn(|i| {
        let (columna, fila) = (i / 3, i % 3);
        let igual = if columna == fila { c } else { 0. };
        igual + (a - c) * eje[fila] * eje[columna]
    })
}

unsafe fn membrana(e: &Escena, p: &Usado, c: &Cuadro) {
    let (r, alfa, rotura) = match &e.rotura {
        Some(x) => (
            x.radio,
            suave(x.abierta * 3.),
            [x.desde[0], x.desde[1], x.desde[2], x.frente()],
        ),
        None => (
            e.radio_abierta() * e.abierta.v,
            suave(e.abierta.v * 3.),
            [0., 1., 0., -1.],
        ),
    };
    if r < e.radio_abierta() * 0.02 {
        return;
    }
    let v = (e.vel_abierta * 0.018).clamp(-0.05, 0.05);
    let respira = if e.quieta {
        0.
    } else {
        (c.t * 0.9).sin() * 0.0045
    };
    let deforma = [
        1. / (1. + v + respira),
        0.,
        0.,
        0.,
        1. / (1. - v - respira),
        0.,
        0.,
        0.,
        1.,
    ];
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        p.entero("uModo", 1);
        p.textura("uFoto", 2, e.pintor.ruido);
        p.cuatro("uRotura", rotura);
        cristal(
            &e.pintor,
            p,
            c,
            &Cristal {
                x: e.membrana_x(),
                y: e.centro_y(),
                prof: PROF_MEMBRANA,
                r,
                // Con aviso, el halo de fuera necesita lugar para apagarse sin que se vea el cuadro.
                margen: 1.14 + 0.4 * (e.aviso.v * 3.).clamp(0., 1.),
                deforma,
                alfa,
                aro: e.aviso_color,
                aro_fuerza: e.aviso.v,
                golpes: &e.golpes,
            },
        );
    }
}

unsafe fn hilos(e: &Escena, gl: &glow::Context, c: &Cuadro) {
    if e.hilos.is_empty() {
        return;
    }
    let Some(programa) = &e.pintor.hilo else {
        return;
    };
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        let p = programa.usar(gl);
        p.uno("uT", c.t);
        p.uno("uNoche", c.noche);
        let (cajas, punto) = letreros(e, c);
        p.cuartetos("uLetreros", &cajas);
        p.uno("uPunto", punto);
        for h in e.hilos.values().filter(|h| h.fuerza >= 0.01) {
            let Some(datos) = cinta(e, h, c) else {
                continue;
            };
            e.pintor.cinta.llenar(gl, &datos, glow::DYNAMIC_DRAW);
            p.tres("uColor", h.color);
            p.uno("uFuerza", h.fuerza);
            p.uno("uTrafico", h.trafico);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, (datos.len() / 4) as i32);
        }
    }
}

/// Los letreros en píxeles de donde se pinta (centro y medios lados), y cuántos píxeles mide un punto.
fn letreros(e: &Escena, c: &Cuadro) -> ([[f32; 4]; TOPE_LETREROS], f32) {
    let punto = c.tam[1] / e.ventana.1;
    let mut cajas = [[0.; 4]; TOPE_LETREROS];
    for (caja, l) in cajas.iter_mut().zip(&e.letreros) {
        *caja = [
            c.origen[0] + l.centro.0 * punto,
            c.origen[1] + c.tam[1] - l.centro.1 * punto,
            l.medida.0 / 2. * punto,
            l.medida.1 / 2. * punto,
        ];
    }
    (cajas, punto)
}

/// Una curva de cristal a cristal, un poco levantada, como tira de triángulos: x, y, lado y largo por vértice.
fn cinta(e: &Escena, h: &HiloVivo, c: &Cuadro) -> Option<Vec<f32>> {
    // Lo mismo que separa el ámbar en `hilo.frag`: de día el hilo de agua es más ancho.
    let agua = 1. - ((h.color[0] - h.color[2]) * 2.).clamp(0., 1.);
    let ancho = mezcla(0.0062, 0.0085, agua * (1. - c.noche));
    let (a, b) = (e.burbujas.get(&h.desde)?, e.burbujas.get(&h.hasta)?);
    let (dx, dy) = (b.px - a.px, b.py - a.py);
    let l = dx.hypot(dy);
    if l < (a.r + b.r) * 0.97 {
        return None;
    }
    let (ux, uy) = (dx / l, dy / l);
    let (x0, y0) = (a.px + ux * a.r * 0.97, a.py + uy * a.r * 0.97);
    let (x1, y1) = (b.px - ux * b.r * 0.97, b.py - uy * b.r * 0.97);
    let lado = if dx < 0. { -1. } else { 1. };
    let cx = (x0 + x1) / 2. - dy * 0.10 * lado;
    let cy = (y0 + y1) / 2. + dx.abs() * 0.10;
    let mut datos = Vec::with_capacity((TRAMOS_HILO + 1) * 8);
    for i in 0..=TRAMOS_HILO {
        let t = i as f32 / TRAMOS_HILO as f32;
        let u = 1. - t;
        let (x, y) = (
            u * u * x0 + 2. * u * t * cx + t * t * x1,
            u * u * y0 + 2. * u * t * cy + t * t * y1,
        );
        let (tx, ty) = (u * (cx - x0) + t * (x1 - cx), u * (cy - y0) + t * (y1 - cy));
        let m = tx.hypot(ty).max(1e-6);
        for s in [1., -1.] {
            let [px, py] = a_recorte(x - ty / m * ancho * s, y + tx / m * ancho * s, c.aspecto);
            datos.extend_from_slice(&[px, py, s, t]);
        }
    }
    Some(datos)
}

unsafe fn lluvia(e: &mut Escena, gl: &glow::Context, c: &Cuadro) {
    if !e.gotas.hay() {
        return;
    }
    let Some(programa) = &e.pintor.gota else {
        return;
    };
    let mut vertices = std::mem::take(&mut e.pintor.vertices);
    e.gotas.vertices(&c.camara, c.aspecto, &mut vertices);
    // SAFETY: lo que pide `tuberia`.
    unsafe {
        let p = programa.usar(gl);
        p.entero("uMundo", 1);
        p.uno("uNoche", c.noche);
        e.pintor.lluvia.llenar(gl, &vertices, glow::DYNAMIC_DRAW);
        gl.draw_arrays(glow::TRIANGLES, 0, (vertices.len() / POR_VERTICE) as i32);
    }
    e.pintor.vertices = vertices;
}

impl Escena {
    /// Mi burbuja grande se mueve apenas con el ratón, para que tenga cuerpo.
    fn membrana_x(&self) -> f32 {
        -self.mirada.0 * 0.002
    }
}
