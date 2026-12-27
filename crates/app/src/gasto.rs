//! Cuánto trabaja Burbuja: cada cuándo se dibuja y con qué calidad. Lo primero es no estorbarle al juego.
use comun::api::Calidad;
use eframe::{
    egui::Event,
    glow::{self, HasContext as _},
};
use std::{collections::VecDeque, time::Duration};

/// Cómo está la ventana ahora mismo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ventana {
    pub guardada: bool,
    pub al_frente: bool,
    /// El juego de la sala está abierto en esta PC.
    pub jugando: bool,
    /// Nadie ha tocado nada en un rato.
    pub en_calma: bool,
    /// No hay señales de que alguien esté ahí desde hace más de [`REPOSO`].
    pub en_reposo: bool,
}

/// Con audio abierto Windows no deja dormir a la PC. En segundos.
pub const REPOSO: f64 = 180.;

/// Alguien movió el ratón sobre la ventana, tocó o escribió. El ratón que se mueve fuera de ella no cuenta.
pub fn hay_alguien(e: &Event) -> bool {
    !matches!(
        e,
        Event::MouseMoved(_) | Event::PointerGone | Event::WindowFocused(false)
    )
}

/// Lo que se espera entre un cuadro y otro. `None`: no hace falta dibujar.
pub fn pausa(v: Ventana) -> Option<Duration> {
    Some(match v {
        Ventana { guardada: true, .. } => return None,
        // La escena se mueve despacio: en una pantalla de 144 no gana nada con más de 60.
        Ventana {
            al_frente: true,
            en_calma: true,
            ..
        } => Duration::from_millis(15),
        Ventana {
            al_frente: true, ..
        } => Duration::ZERO,
        Ventana { jugando: true, .. } => Duration::from_millis(500),
        _ => Duration::from_millis(66),
    })
}

/// Calidad «Auto»: sube y baja según lo que de verdad tarda la gráfica.
#[derive(Clone, Copy, Debug)]
pub struct Medidor {
    calidad: escena::Calidad,
    suma: f32,
    cuantas: u32,
    /// Después de cambiar se ignoran unas cuantas: la gráfica todavía se está acomodando.
    descansa: u32,
}
impl Default for Medidor {
    fn default() -> Self {
        Medidor {
            calidad: escena::Calidad::Media,
            suma: 0.,
            cuantas: 0,
            descansa: DESCANSO,
        }
    }
}
const DESCANSO: u32 = 30;
const TANDA: u32 = 90;

impl Medidor {
    /// Anota lo que tardó un cuadro, en milisegundos.
    ///
    /// De Media a Alta hay 2.25 veces más píxeles, y de Baja a Media 2.2: los límites dejan aire de sobra para no ir y
    /// venir entre dos calidades.
    pub fn anotar(&mut self, ms: f32) {
        if !ms.is_finite() || ms < 0. {
            return;
        }
        if self.descansa > 0 {
            self.descansa -= 1;
            return;
        }
        // Un tropezón suelto (otro programa abriéndose) no cuenta como veinte cuadros lentos.
        self.suma += ms.min(40.);
        self.cuantas += 1;
        if self.cuantas < TANDA {
            return;
        }
        let media = self.suma / self.cuantas as f32;
        (self.suma, self.cuantas) = (0., 0);
        use escena::Calidad::*;
        let nueva = match self.calidad {
            Alta if media > 6.5 => Media,
            Media if media > 8. => Baja,
            Media if media < 1.8 => Alta,
            Baja if media < 1.8 => Media,
            igual => igual,
        };
        if nueva != self.calidad {
            self.calidad = nueva;
            self.descansa = DESCANSO;
        }
    }

    /// La que toca. Con el juego abierto y la ventana atrás nadie la mira: la más barata.
    pub fn calidad(&self, pedida: Calidad, v: Ventana) -> escena::Calidad {
        match pedida {
            _ if v.jugando && !v.al_frente => escena::Calidad::Baja,
            Calidad::Auto => self.calidad,
            Calidad::Alta => escena::Calidad::Alta,
            Calidad::Media => escena::Calidad::Media,
            Calidad::Baja => escena::Calidad::Baja,
        }
    }
}

/// Mide cuánto tarda la gráfica en un dibujo, sin esperarla: la respuesta se recoge unos cuadros después.
#[derive(Default)]
pub struct Cronometro {
    libres: Vec<glow::Query>,
    en_camino: VecDeque<glow::Query>,
    pub ultima: Option<f32>,
}

impl Cronometro {
    pub fn nuevo(gl: &glow::Context) -> Self {
        let v = gl.version();
        // OpenGL ES no lo trae; sin él la calidad automática se queda en Media.
        let sirve = !v.is_embedded && (v.major, v.minor) >= (3, 3);
        let libres = if sirve {
            // SAFETY: hay un contexto activo; las consultas se borran en `destruir`.
            (0..4)
                .map_while(|_| unsafe { gl.create_query() }.ok())
                .collect()
        } else {
            vec![]
        };
        Cronometro {
            libres,
            ..Default::default()
        }
    }

    pub fn medir(&mut self, gl: &glow::Context, dibuja: impl FnOnce()) {
        // SAFETY: las consultas son de este contexto y solo hay una abierta a la vez.
        unsafe {
            while let Some(q) = self.en_camino.front().copied() {
                if gl.get_query_parameter_u32(q, glow::QUERY_RESULT_AVAILABLE) == 0 {
                    break;
                }
                let ns = gl.get_query_parameter_u32(q, glow::QUERY_RESULT);
                self.ultima = Some(ns as f32 / 1e6);
                self.en_camino.pop_front();
                self.libres.push(q);
            }
            let Some(q) = self.libres.pop() else {
                return dibuja();
            };
            gl.begin_query(glow::TIME_ELAPSED, q);
            dibuja();
            gl.end_query(glow::TIME_ELAPSED);
            self.en_camino.push_back(q);
        }
    }

    pub fn destruir(&mut self, gl: &glow::Context) {
        for q in self.libres.drain(..).chain(self.en_camino.drain(..)) {
            // SAFETY: es de este contexto y nadie más la guarda.
            unsafe { gl.delete_query(q) };
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_ritmo_de_la_especificacion() {
        let v = Ventana::default();
        let ms = |v| pausa(v).map(|p| p.as_millis());
        let frente = Ventana {
            al_frente: true,
            ..v
        };
        assert_eq!(ms(frente), Some(0));
        assert_eq!(
            ms(Ventana {
                en_calma: true,
                ..frente
            }),
            Some(15)
        );
        assert_eq!(ms(v), Some(66), "detrás de otra, 15 por segundo");
        let jugando = Ventana { jugando: true, ..v };
        assert_eq!(
            ms(jugando),
            Some(500),
            "con el juego abierto, 2 por segundo"
        );
        assert_eq!(
            ms(Ventana {
                guardada: true,
                ..jugando
            }),
            None
        );
        // Volver a mirarla con el juego abierto la despierta entera.
        assert_eq!(
            ms(Ventana {
                al_frente: true,
                ..jugando
            }),
            Some(0)
        );
    }

    #[test]
    fn el_raton_en_otra_ventana_no_es_alguien_en_esta() {
        use eframe::egui::{Vec2, pos2};
        for si in [
            Event::PointerMoved(pos2(1., 1.)),
            Event::Text("a".into()),
            Event::WindowFocused(true),
        ] {
            assert!(hay_alguien(&si), "{si:?}");
        }
        for no in [
            Event::MouseMoved(Vec2::X),
            Event::PointerGone,
            Event::WindowFocused(false),
        ] {
            assert!(!hay_alguien(&no), "{no:?}");
        }
    }

    /// Simula una gráfica que tarda `ms` en calidad Alta y deja correr el medidor.
    fn correr(ms: f32) -> (escena::Calidad, u32) {
        let mut m = Medidor::default();
        let (mut antes, mut cambios) = (m.calidad, 0);
        for _ in 0..3000 {
            let k = match m.calidad {
                escena::Calidad::Alta => 1.,
                escena::Calidad::Media => 0.25 / 0.5625,
                escena::Calidad::Baja => 0.1156 / 0.5625,
            };
            m.anotar(ms * k);
            cambios += (m.calidad != antes) as u32;
            antes = m.calidad;
        }
        (m.calidad, cambios)
    }

    #[test]
    fn la_calidad_sigue_a_la_grafica_y_no_baila() {
        for (ms, espera) in [
            (1., escena::Calidad::Alta),
            (8., escena::Calidad::Media),
            (40., escena::Calidad::Baja),
        ] {
            let (c, cambios) = correr(ms);
            assert_eq!(c, espera, "{ms} ms");
            assert!(cambios <= 1, "{ms} ms: cambió {cambios} veces");
        }
        for decimas in 1..600 {
            let (_, cambios) = correr(decimas as f32 / 10.);
            assert!(cambios <= 2, "baila con {} ms", decimas as f32 / 10.);
        }
    }

    #[test]
    fn un_tropezon_no_cambia_nada_y_lo_absurdo_se_ignora() {
        let mut m = Medidor::default();
        for i in 0..2000 {
            m.anotar(match i % 90 {
                0 => 900.,
                1 => f32::NAN,
                _ => 2.5,
            });
        }
        assert_eq!(m.calidad, escena::Calidad::Media);
    }

    #[test]
    fn mientras_se_juega_atras_va_la_barata() {
        let m = Medidor::default();
        let v = Ventana {
            jugando: true,
            ..Default::default()
        };
        assert_eq!(m.calidad(Calidad::Alta, v), escena::Calidad::Baja);
        let frente = Ventana {
            al_frente: true,
            ..v
        };
        assert_eq!(m.calidad(Calidad::Alta, frente), escena::Calidad::Alta);
    }
}
