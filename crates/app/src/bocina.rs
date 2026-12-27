//! Cuándo se oye Burbuja: el altavoz, la tarjeta de sonido que se queda abierta y el mar de fondo.
use crate::gasto::Ventana;
use comun::api::Ajustes;
use sonido::{Altavoz, Ambiente, Sonido};

/// Lo que se le ha dicho al altavoz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oye {
    /// El ajuste «Sonidos».
    sonidos: bool,
    /// La tarjeta de sonido abierta, para que cada toque suene con el dedo.
    tarjeta: bool,
    mar: Option<Ambiente>,
}
impl Oye {
    /// Como nace el altavoz.
    const DE_FABRICA: Oye = Oye {
        sonidos: true,
        tarjeta: false,
        mar: None,
    };
}

/// Un aviso suena siempre que «Sonidos» esté encendido: si la tarjeta no está abierta, se abre para él. Con ella abierta Windows
/// no deja dormir a la PC: sin nadie enfrente se suelta.
pub fn oye(v: Ventana, a: &Ajustes, noche: bool) -> Oye {
    let tarjeta = a.sonido && v.al_frente && !v.guardada && !v.en_reposo;
    // Quien juega ya tiene el sonido de su juego.
    let mar = tarjeta && a.ambiente && !v.jugando;
    Oye {
        sonidos: a.sonido,
        tarjeta,
        mar: mar.then(|| Ambiente {
            noche: f32::from(u8::from(noche)),
            hondo: 0.,
        }),
    }
}

pub struct Bocina {
    altavoz: Altavoz,
    dicho: Oye,
}
impl Bocina {
    pub fn nueva() -> Self {
        Bocina {
            altavoz: Altavoz::nuevo(),
            dicho: Oye::DE_FABRICA,
        }
    }

    pub fn poner(&mut self, toca: Oye) {
        let antes = std::mem::replace(&mut self.dicho, toca);
        if toca.sonidos != antes.sonidos {
            self.altavoz.encender(toca.sonidos);
        }
        if toca.tarjeta != antes.tarjeta {
            self.altavoz.al_frente(toca.tarjeta);
        }
        if toca.mar != antes.mar {
            self.altavoz.ambiente(toca.mar);
        }
    }

    pub fn tocar(&self, sonidos: Vec<(Sonido, f32)>) {
        for (s, lado) in sonidos {
            self.altavoz.tocar_en(s, lado);
        }
    }

    /// Baja en lo que el motor se despide: si no, al cerrar se corta a media onda.
    pub fn callar(&self) {
        self.altavoz.encender(false);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const FRENTE: Ventana = Ventana {
        guardada: false,
        al_frente: true,
        jugando: false,
        en_calma: false,
        en_reposo: false,
    };

    #[test]
    fn la_tarjeta_y_el_mar_solo_con_alguien_enfrente() {
        let todo = Ajustes::default();
        let oyen = |v, a: &Ajustes| {
            let o = oye(v, a, false);
            (o.tarjeta, o.mar.is_some())
        };
        assert_eq!(oyen(FRENTE, &todo), (true, true));
        let jugando = Ventana {
            jugando: true,
            ..FRENTE
        };
        assert_eq!(oyen(jugando, &todo), (true, false), "ya hay un juego");
        let en_calma = Ventana {
            en_calma: true,
            ..FRENTE
        };
        assert_eq!(oyen(en_calma, &todo), (true, true));
        for callada in [
            Ventana::default(),
            Ventana {
                guardada: true,
                ..FRENTE
            },
            Ventana {
                en_reposo: true,
                ..FRENTE
            },
        ] {
            assert_eq!(oyen(callada, &todo), (false, false), "{callada:?}");
            assert!(oye(callada, &todo, false).sonidos, "los avisos sí suenan");
        }
        let sin_mar = Ajustes {
            ambiente: false,
            ..Default::default()
        };
        assert_eq!(oyen(FRENTE, &sin_mar), (true, false));
        let sin_nada = Ajustes {
            sonido: false,
            ..Default::default()
        };
        assert_eq!(oyen(FRENTE, &sin_nada), (false, false));
    }

    /// El altavoz nace encendido: si «Sonidos» estaba apagado de antes, hay que decírselo.
    #[test]
    fn a_quien_los_tenia_apagados_se_le_apagan_al_abrir() {
        let apagados = Ajustes {
            sonido: false,
            ..Default::default()
        };
        assert_ne!(
            oye(FRENTE, &apagados, false).sonidos,
            Oye::DE_FABRICA.sonidos
        );
    }

    #[test]
    fn el_mar_va_con_la_hora() {
        let noche = |si| oye(FRENTE, &Ajustes::default(), si).mar.map(|m| m.noche);
        assert_eq!((noche(false), noche(true)), (Some(0.), Some(1.)));
    }
}
