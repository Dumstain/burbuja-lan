//! Alguien con un programa cambiado: habla el protocolo a mano y hace lo que una Burbuja nunca haría.
use super::*;
use crate::{
    firma::Firma,
    mensajes::{ClaveSala, Como, Ficha, MsjPuerta, MsjSala, PROTOCOLO, Pasa, Tarjeta},
};
use comun::{
    api::{Foto, Idioma},
    enlace,
};
use red::{Cable, Enlace, Hilo, Llave, OpcionesCable, OpcionesPuerta, Puerta, Senas};

pub(super) struct Intruso {
    pub llave: Llave,
    pub puerta: Puerta,
}

impl Intruso {
    pub fn nuevo() -> Self {
        Self::que_conoce(HashSet::new())
    }
    /// De quienes conoce acepta mensajes grandes.
    pub fn que_conoce(quienes: HashSet<Id>) -> Self {
        let llave = Llave::nueva();
        let mut o = OpcionesPuerta::nuevas(llave.clone(), MUNDO.1.clone(), quienes);
        o.anunciar_numero = false;
        let puerta = MUNDO.0.block_on(async {
            let p = Puerta::abrir(o).await.unwrap();
            let lista = |c: &comun::api::Conexion| *c == comun::api::Conexion::Lista;
            p.conexion().wait_for(lista).await.unwrap();
            p
        });
        Intruso { llave, puerta }
    }
    pub fn id(&self) -> Id {
        self.llave.id()
    }
    /// Llama y se presenta.
    pub fn llamar(&self, a: &Nodo) -> Hilo {
        a.espera("con red", |e| e.red == comun::api::Conexion::Lista);
        let desde = Instant::now();
        MUNDO.0.block_on(async {
            loop {
                match self.puerta.llamar(a.id()).await {
                    Ok(h) => {
                        h.mandar(&hola("Zoe", Foto::default())).await.unwrap();
                        return h;
                    }
                    // Su dirección puede tardar un momento en estar en el directorio.
                    Err(e) => assert!(desde.elapsed() < PACIENCIA, "{e:?}"),
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
    }
    /// Pide amistad y `a` le dice que sí.
    pub fn hacerse_amigo(&self, a: &Nodo) -> Hilo {
        let h = self.llamar(a);
        manda(&h, &MsjPuerta::QuieroAgregarte);
        let de = self.id();
        a.espera("la solicitud", |e| e.solicitudes.iter().any(|s| s.de == de));
        a.bien(Orden::ContestarSolicitud { de, acepta: true });
        manda(&h, &MsjPuerta::Estoy(crate::mensajes::EstoyEn::Casa));
        a.espera("verlo", |_| a.presencia(de) == Some(Presencia::Despierto));
        h
    }
    pub fn cable(&self) -> (Cable, Senas) {
        MUNDO.0.block_on(async {
            let o = OpcionesCable {
                puentes: MUNDO.1.clone(),
                ..OpcionesCable::default()
            };
            let c = Cable::abrir(o).await.unwrap();
            let s = c.senas().await.unwrap();
            (c, s)
        })
    }
    /// Entra con el enlace de la burbuja hasta tener el cable unido con quien la abrió.
    pub fn entrar(&self, a: &Nodo, burbuja: &str) -> Dentro {
        self.entrar_con(self.cable(), a, burbuja)
    }
    pub fn entrar_con(&self, suyo: (Cable, Senas), a: &Nodo, burbuja: &str) -> Dentro {
        let hilo = self.llamar(a);
        manda(&hilo, &con_pase(burbuja));
        let pasa = lee(&hilo, |m| match m {
            MsjPuerta::Pasa(p) => Some(*p),
            _ => None,
        });
        let (cable, senas) = suyo;
        pasa.lista
            .gente
            .iter()
            .for_each(|f| cable.permitir(&f.senas));
        let firma = Firma::nueva(&self.llave, &pasa.sala, a.id(), senas.id());
        let sala = pasa.sala;
        manda(&hilo, &MsjPuerta::Aqui { sala, senas, firma });
        // Le llaman todos los que ya estaban, en cualquier orden.
        let suyo = pasa.lista.gente.iter().find(|f| f.id == a.id());
        let suyo = suyo.unwrap().senas.id();
        let mut otros = vec![];
        let enlace = loop {
            let e = MUNDO.0.block_on(cable.contestar()).unwrap();
            if e.id() == suyo {
                break e;
            }
            otros.push(e);
        };
        a.espera("tenerlo sentado", |_| a.miembro(self.id()).is_some());
        Dentro {
            enlace,
            otros: Mutex::new(otros),
            _hilo: hilo,
            cable,
        }
    }
    /// Cómo aparece alguien en una lista escrita por mí. Lo firma `quien`.
    pub fn ficha(&self, quien: &Llave, de: Id, lugar: u8, sala: &ClaveSala, senas: Senas) -> Ficha {
        Ficha {
            id: de,
            nombre: format!("Lugar {lugar}"),
            foto: Foto::default(),
            lugar,
            turno: lugar.into(),
            firma: Firma::nueva(quien, sala, self.id(), senas.id()),
            senas,
            como: Como::default(),
        }
    }
}

/// Lo que hay que tener abierto para seguir en una sala.
pub(super) struct Dentro {
    /// Con quien abrió la burbuja.
    pub enlace: Enlace,
    otros: Mutex<Vec<Enlace>>,
    _hilo: Hilo,
    cable: Cable,
}
impl Dentro {
    /// Con otro invitado que ya estaba.
    pub fn otro_enlace(&self) -> Enlace {
        let ya = self.otros.lock().unwrap().pop();
        ya.unwrap_or_else(|| MUNDO.0.block_on(self.cable.contestar()).unwrap())
    }
}

pub(super) fn hola(nombre: &str, foto: Foto) -> MsjPuerta {
    MsjPuerta::Hola {
        protocolo: PROTOCOLO,
        tarjeta: Tarjeta {
            nombre: nombre.into(),
            foto,
            edicion: 1,
        },
    }
}
pub(super) fn con_pase(burbuja: &str) -> MsjPuerta {
    let Ok(enlace::Enlace::Burbuja { pase, .. }) = enlace::Enlace::leer(burbuja) else {
        panic!("no es el enlace de una burbuja: {burbuja}")
    };
    MsjPuerta::QuieroEntrar {
        pase: Some(pase),
        vuelvo: None,
    }
}
#[track_caller]
pub(super) fn manda(h: &Hilo, m: &MsjPuerta) {
    MUNDO.0.block_on(h.mandar(m)).unwrap();
}
#[track_caller]
pub(super) fn manda_en_sala(e: &Enlace, m: &MsjSala) {
    MUNDO.0.block_on(e.control().mandar(m)).unwrap();
}
/// Lo que dé eso, si es a tiempo.
pub(super) fn a_tiempo<T>(plazo: Duration, que: impl Future<Output = T>) -> Option<T> {
    MUNDO
        .0
        .block_on(async { tokio::time::timeout(plazo, que).await.ok() })
}
/// Lee hasta que llegue lo que se busca.
#[track_caller]
pub(super) fn lee<T>(h: &Hilo, busca: impl Fn(MsjPuerta) -> Option<T>) -> T {
    let r = a_tiempo(PACIENCIA, async {
        loop {
            match h.recibir().await {
                Ok(m) => {
                    if let Some(t) = busca(m) {
                        return Some(t);
                    }
                }
                Err(red::ErrorHilo::Cerrado(_)) => return None,
                Err(_) => {}
            }
        }
    });
    r.expect("nunca llegó").expect("colgó antes de decirlo")
}

/// Una burbuja de mentira, abierta por el intruso.
pub(super) struct SalaFalsa {
    pub clave: ClaveSala,
    pub cable: Cable,
    pub senas: Senas,
    pub hilo: Hilo,
}
impl SalaFalsa {
    /// `n` abre el enlace de la burbuja del intruso, y este le contesta.
    pub fn con_invitado(x: &Intruso, n: &Nodo) -> SalaFalsa {
        let suyo = enlace::de_burbuja(&x.id(), &[7; 16], "Zoe", &Default::default(), Idioma::Es);
        let (cable, senas) = x.cable();
        let desde = Instant::now();
        let hilo = loop {
            n.bien(Orden::AbrirEnlace(suyo.clone()));
            let toco = a_tiempo(Duration::from_secs(3), x.puerta.contestar());
            if let Some(h) = toco.flatten() {
                break h;
            }
            assert!(desde.elapsed() < PACIENCIA, "nunca llamó");
        };
        manda(&hilo, &hola("Zoe", Foto::default()));
        lee(&hilo, |m| {
            matches!(m, MsjPuerta::QuieroEntrar { .. }).then_some(())
        });
        SalaFalsa {
            clave: [9; 16],
            cable,
            senas,
            hilo,
        }
    }
    pub fn pasa(&self, gente: Vec<Ficha>) -> MsjPuerta {
        MsjPuerta::Pasa(Box::new(Pasa {
            sala: self.clave,
            red: 213,
            lugar: 2,
            lista: crate::mensajes::Lista { version: 1, gente },
        }))
    }
}
