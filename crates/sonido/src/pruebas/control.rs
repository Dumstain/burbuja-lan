//! Cuándo se abre y se suelta la tarjeta, qué variante toca y qué se adelanta.
use crate::{
    Ambiente, Sonido,
    altavoz::{APAGA, Control, ENCIMADOS, Mensaje, REINTENTO, REPOSO, Salida},
    mezcla::Onda,
    muestras,
    repertorio::{ADELANTAR, MELODIA, MEMORIA, Repertorio, escalon},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// Poca, para que estas pruebas no se eternicen haciendo sonidos.
const F: u32 = 8_000;
const MAR: Option<Ambiente> = Some(Ambiente {
    noche: 0.0,
    hondo: 0.0,
});

/// Lo que ve [`Control`] en lugar de la tarjeta de sonido.
#[derive(Default)]
struct Mundo {
    abiertas: Cell<u32>,
    vivas: Cell<u32>,
    sin_dispositivo: Cell<bool>,
    rota: Cell<bool>,
    pedidos: RefCell<Vec<(usize, f32)>>,
    mar: Cell<Option<Ambiente>>,
    callado: Cell<bool>,
}
struct DeMentira(Rc<Mundo>);
impl Salida for DeMentira {
    fn frecuencia(&self) -> u32 {
        F
    }
    fn pedir(&self, onda: Onda, lado: f32) {
        self.0.pedidos.borrow_mut().push((onda.len(), lado));
    }
    fn ambiente(&self, donde: Option<Ambiente>) {
        self.0.mar.set(donde);
    }
    fn callar(&self, si: bool) {
        self.0.callado.set(si);
    }
    fn rota(&self) -> bool {
        self.0.rota.get()
    }
}
impl Drop for DeMentira {
    fn drop(&mut self) {
        self.0.vivas.set(self.0.vivas.get() - 1);
    }
}

fn abridor(mundo: &Rc<Mundo>) -> impl FnMut() -> Option<DeMentira> {
    let m = mundo.clone();
    move || {
        m.abiertas.set(m.abiertas.get() + 1);
        if m.sin_dispositivo.get() {
            return None;
        }
        m.vivas.set(m.vivas.get() + 1);
        m.rota.set(false);
        m.callado.set(false);
        Some(DeMentira(m.clone()))
    }
}

fn toca(c: &mut Control<DeMentira, impl FnMut() -> Option<DeMentira>>, sonido: Sonido, t: Instant) {
    c.recibir(Mensaje::Tocar(sonido, 0.0, t), t);
}

#[test]
fn abre_con_el_primer_sonido_y_suelta_tras_30_s_de_silencio() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now() + Duration::from_secs(1);
    c.revisar(t);
    assert_eq!(mundo.abiertas.get(), 0);
    assert!(!c.atenta() && !c.adelantar());

    c.recibir(Mensaje::Tocar(Sonido::Jugar, -0.5, t), t);
    toca(&mut c, Sonido::Gota, t + Duration::from_millis(100));
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (1, 1));
    let largo = |s: Sonido| (s.segundos() * F as f32) as usize;
    assert_eq!(
        *mundo.pedidos.borrow(),
        [(largo(Sonido::Jugar), -0.5), (largo(Sonido::Gota), 0.0)]
    );
    assert!(c.atenta() && c.adelantar());

    // El silencio se cuenta desde que acaba el más largo, no desde que se pidió el último.
    let fin = t + Duration::from_secs_f32(Sonido::Jugar.segundos());
    c.revisar(fin + REPOSO - Duration::from_millis(1));
    assert_eq!(mundo.vivas.get(), 1);
    c.revisar(fin + REPOSO);
    assert_eq!(mundo.vivas.get(), 0);

    toca(&mut c, Sonido::Gota, fin + REPOSO * 2);
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (2, 1));
}

#[test]
fn con_mar_la_tarjeta_no_se_suelta() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    c.recibir(Mensaje::Ambiente(MAR), t);
    c.revisar(t);
    assert_eq!((mundo.vivas.get(), mundo.mar.get()), (1, MAR));
    c.revisar(t + REPOSO * 10);
    assert_eq!(mundo.abiertas.get(), 1);

    // Si se desenchufa, sigue en la siguiente.
    mundo.rota.set(true);
    mundo.mar.set(None);
    c.revisar(t + REPOSO * 10);
    assert_eq!((mundo.abiertas.get(), mundo.mar.get()), (2, MAR));

    // Al quitarlo, se suelta como siempre: después de que acaba de salir.
    c.recibir(Mensaje::Ambiente(None), t + REPOSO * 11);
    assert_eq!(mundo.mar.get(), None);
    c.revisar(t + REPOSO * 12);
    assert_eq!(mundo.vivas.get(), 1);
    c.revisar(t + REPOSO * 13);
    assert_eq!(mundo.vivas.get(), 0);
}

#[test]
fn apagado_no_abre_y_suelta_lo_abierto() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    c.recibir(Mensaje::Encender(false), t);
    toca(&mut c, Sonido::Gota, t);
    c.recibir(Mensaje::Ambiente(MAR), t);
    c.revisar(t);
    assert_eq!(mundo.abiertas.get(), 0);
    assert!(!c.atenta());
    // Al encender, el mar que se había pedido vuelve solo.
    c.recibir(Mensaje::Encender(true), t);
    c.revisar(t);
    assert_eq!((mundo.vivas.get(), mundo.mar.get()), (1, MAR));
    // Al apagar, primero baja el volumen y luego se suelta.
    c.recibir(Mensaje::Encender(false), t);
    c.revisar(t);
    assert_eq!((mundo.vivas.get(), mundo.callado.get()), (1, true));
    c.revisar(t + APAGA);
    assert_eq!(mundo.vivas.get(), 0);
}

#[test]
fn prender_y_apagar_deprisa_abre_una_sola_vez() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    c.recibir(Mensaje::Ambiente(MAR), t);
    for i in 0..20 {
        let ahora = t + Duration::from_millis(i * 20);
        c.recibir(Mensaje::Encender(i % 2 == 1), ahora);
        c.revisar(ahora);
    }
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (1, 1));
    assert!(!mundo.callado.get());
}

#[test]
fn con_la_ventana_al_frente_esta_lista_y_no_se_suelta() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    c.recibir(Mensaje::AlFrente(true), t);
    c.revisar(t);
    assert_eq!(mundo.vivas.get(), 1);
    c.revisar(t + REPOSO * 10);
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (1, 1));

    // Al irse atrás, los 30 s empiezan a contar; al volver a abrir, los sonidos ya hechos siguen ahí.
    while c.adelantar() {}
    c.recibir(Mensaje::AlFrente(false), t + REPOSO * 10);
    c.revisar(t + REPOSO * 11 - Duration::from_millis(1));
    assert_eq!(mundo.vivas.get(), 1);
    c.revisar(t + REPOSO * 11);
    assert_eq!(mundo.vivas.get(), 0);
    c.recibir(Mensaje::AlFrente(true), t + REPOSO * 12);
    c.revisar(t + REPOSO * 12);
    assert_eq!(mundo.vivas.get(), 1);
    assert!(!c.adelantar());
}

#[test]
fn varios_iguales_a_la_vez_suenan_una_vez() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    let suenan = |c: &mut _, sonido, ms: &[u64]| {
        mundo.pedidos.borrow_mut().clear();
        for ms in ms {
            toca(c, sonido, t + Duration::from_millis(*ms));
        }
        mundo.pedidos.borrow().len()
    };
    let justo = ENCIMADOS.as_millis() as u64;
    assert_eq!(suenan(&mut c, Sonido::Salir, &[0, 0, 0, 0]), 1);
    // Se cuenta desde el último que sonó: una fila larga no se queda muda.
    assert_eq!(suenan(&mut c, Sonido::Entrar, &[0, 50, justo, 100]), 2);
    assert_eq!(suenan(&mut c, Sonido::Gota, &[0, 20, 40]), 3);
}

#[test]
fn sin_dispositivo_calla_y_no_insiste_enseguida() {
    let mundo = Rc::new(Mundo::default());
    mundo.sin_dispositivo.set(true);
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    c.recibir(Mensaje::Ambiente(MAR), t);
    for i in 0..50 {
        toca(&mut c, Sonido::Gota, t + Duration::from_millis(i * 10));
        c.revisar(t + Duration::from_millis(i * 10));
    }
    assert_eq!(mundo.abiertas.get(), 1);
    assert!(mundo.pedidos.borrow().is_empty());
    mundo.sin_dispositivo.set(false);
    toca(&mut c, Sonido::Gota, t + REINTENTO);
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (2, 1));
}

#[test]
fn si_el_dispositivo_se_pierde_se_abre_otro() {
    let mundo = Rc::new(Mundo::default());
    let mut c = Control::nuevo(abridor(&mundo));
    let t = Instant::now();
    toca(&mut c, Sonido::Gota, t);
    mundo.rota.set(true);
    c.revisar(t);
    assert_eq!(mundo.vivas.get(), 0);
    toca(&mut c, Sonido::Gota, t);
    mundo.rota.set(true);
    toca(&mut c, Sonido::Gota, t);
    assert_eq!((mundo.abiertas.get(), mundo.vivas.get()), (3, 1));
}

#[test]
fn los_toques_seguidos_suben_y_tras_una_pausa_vuelven_a_empezar() {
    let pasos: Vec<u32> = (0..16).map(escalon).collect();
    assert_eq!(pasos, [0, 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 1, 0, 1]);

    let mut r = Repertorio::nuevo(F);
    let mut t = Instant::now();
    for veces in 0..3 {
        assert_eq!(
            r.tomar(Sonido::Gota, t),
            muestras(Sonido::Gota, veces + 8 * veces, F)
        );
        t += MELODIA - Duration::from_millis(1);
    }
    t += MELODIA;
    assert_eq!(r.tomar(Sonido::Gota, t), muestras(Sonido::Gota, 8 * 3, F));
}

#[test]
fn nunca_suena_dos_veces_igual_seguido() {
    let mut r = Repertorio::nuevo(F);
    let t = Instant::now();
    let mut antes = Onda::new();
    for i in 0..6 {
        if i % 2 == 0 {
            while r.adelantar() {}
        }
        let onda = r.tomar(Sonido::Toque, t);
        assert_ne!(onda, antes);
        antes = onda;
    }
}

#[test]
fn los_adelantados_no_pasan_de_su_memoria() {
    let mut r = Repertorio::nuevo(F);
    let mut hechos = 0;
    while r.adelantar() {
        hechos += 1;
    }
    assert_eq!(hechos, ADELANTAR.len());
    // Lo mismo a 48 kHz: caben todos y sobra.
    let a_48 = r.ocupa() / F as usize * 48_000;
    assert!(a_48 < MEMORIA && MEMORIA < 14_000_000, "{a_48} bytes");
}
