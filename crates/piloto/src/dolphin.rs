//! El juego en red de Dolphin, el emulador de GameCube y Wii.
use crate::{Parar, Sala, Sistema, Tropiezo, manos::Manos};
use maniobra::{Alto, Maniobra};
use std::{
    mem,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

mod abrir;
mod maniobra;
mod palabras;

pub use abrir::{
    AMBIENTE, Disco, EXTENSIONES, Juegos, apuntar, bufer, compara_bien, disco, para_alojar,
    para_entrar, tarda, version,
};

/// Un Dolphin que Burbuja abrió, listo para que se le toquen los botones.
///
/// Con [`Tropiezo::Pregunta`] le toca a la persona. Cuando conteste se puede pedir lo mismo otra vez, y sigue donde iba. Igual si se detuvo a
/// la mitad.
pub struct Dolphin(Hilo<Sistema>);

impl Dolphin {
    /// Toma el proceso y espera a que salga su ventana.
    pub fn tomar(proceso: u32, parar: &Parar) -> Result<Self, Tropiezo> {
        Ok(Dolphin(Hilo::tomar(proceso, parar)?))
    }

    /// Abre la sala con ese juego: el [`Juegos::nombre`] de la lista con que se abrió. Regresa cuando de verdad escucha en ese puerto.
    pub fn alojar(&mut self, juego: &str, puerto: u16, parar: &Parar) -> Result<(), Tropiezo> {
        let juego = juego.to_string();
        let paso = move |m: &mut Maniobra<_>| m.alojar(&juego, puerto);
        self.0.hacer(90, parar, paso)
    }

    /// Entra a la sala cuya dirección ya se le puso al abrirlo. Regresa cuando ve ahí a quien aloja.
    ///
    /// Es de una sola vez: si ya había entrado y esa ventana sigue abierta contesta [`Tropiezo::SalaDeAntes`], esté viva la sala o no.
    pub fn entrar(&mut self, parar: &Parar) -> Result<(), Tropiezo> {
        self.0.entrar(parar)
    }

    /// Quiénes están y cómo va el juego de cada quien. Rápido: se puede preguntar cada segundo. Mientras Dolphin está ocupado, como al
    /// cargar el juego, puede dar [`Tropiezo::Tardo`]: basta con volver a preguntar.
    ///
    /// `None` si ya no hay sala. A quien entró se le nota enseguida si quien aloja la cierra, y hasta 45 segundos después si se le cae.
    pub fn sala(&mut self, parar: &Parar) -> Result<Option<Sala>, Tropiezo> {
        self.0.hacer(5, parar, Maniobra::sala)
    }

    /// La sala se acabó porque se perdió la conexión con quien aloja, y no porque la haya cerrado.
    pub fn se_corto(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        self.0.hacer(5, parar, |m| Ok(m.se_corto()))
    }

    /// No tiene ninguna ventana de sala. Una que se acabó sigue ahí hasta que la persona la cierra.
    pub fn sin_sala(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        self.0.hacer(5, parar, Maniobra::sin_sala)
    }

    /// Cambia el retraso de la sala que aloja la persona, como lo haría ella en «Búfer». Dolphin lo guarda entre sus ajustes.
    pub fn retraso(&mut self, bufer: u32, parar: &Parar) -> Result<(), Tropiezo> {
        self.0.hacer(10, parar, move |m| m.retraso(bufer))
    }

    /// Empieza la partida cuando todos tienen el juego. Solo quien aloja. `cuantos`: los que la persona vio en la sala, contándola; si
    /// alguien se fue, no empieza sin él. Preguntar por la sala de vez en cuando le ahorra la espera de la revancha.
    pub fn empezar(&mut self, cuantos: usize, parar: &Parar) -> Result<(), Tropiezo> {
        self.0.hacer(60, parar, move |m| m.empezar(cuantos))
    }
}

type Encargo<M> = Box<dyn FnOnce(&mut Option<Maniobra<M>>) + Send>;

/// El hilo de un Dolphin. Si Dolphin se traba, lo que se le pregunta puede tardar quince segundos en contestar: ahí se queda este hilo,
/// y no quien lo pidió.
struct Hilo<M: Manos> {
    manda: mpsc::Sender<Encargo<M>>,
    /// Quien lo pidió ya supo que entró. El hilo no lo puede saber solo: pudo entrar justo cuando tocaban «Detener».
    entro: bool,
}

impl<M: Manos + 'static> Hilo<M> {
    fn nuevo() -> Self {
        let (manda, encargos) = mpsc::channel::<Encargo<M>>();
        thread::spawn(move || {
            let mut maniobra = None;
            encargos.iter().for_each(|encargo| encargo(&mut maniobra));
        });
        let entro = false;
        Hilo { manda, entro }
    }

    fn tomar(proceso: u32, parar: &Parar) -> Result<Self, Tropiezo> {
        let hilo = Self::nuevo();
        hilo.pedir(60, parar, move |maniobra, alto| {
            *maniobra = Some(Maniobra::tomar(proceso, alto)?);
            Ok(())
        })?;
        Ok(hilo)
    }

    fn entrar(&mut self, parar: &Parar) -> Result<(), Tropiezo> {
        let ya = mem::take(&mut self.entro);
        let salio = self.hacer(60, parar, move |m| m.entrar(ya));
        self.entro = salio.is_ok();
        salio
    }

    fn hacer<T: Send + 'static>(
        &self,
        segundos: u64,
        parar: &Parar,
        paso: impl FnOnce(&mut Maniobra<M>) -> Result<T, Tropiezo> + Send + 'static,
    ) -> Result<T, Tropiezo> {
        self.pedir(segundos, parar, |maniobra, alto| {
            let maniobra = maniobra.as_mut().ok_or(Tropiezo::SeCerro)?;
            maniobra.alto = alto;
            paso(maniobra)
        })
    }

    /// Lo hace en el hilo y espera a que termine, a que toquen «Detener» o a que se acaben los segundos. En los dos últimos casos el
    /// hilo ya no toca nada más.
    fn pedir<T: Send + 'static>(
        &self,
        segundos: u64,
        parar: &Parar,
        que: impl FnOnce(&mut Option<Maniobra<M>>, Alto) -> Result<T, Tropiezo> + Send + 'static,
    ) -> Result<T, Tropiezo> {
        let (avisa, espera) = mpsc::channel();
        let nadie_espera = Parar::default();
        let botones = [parar.clone(), nadie_espera.clone()];
        let alto = Box::new(move || botones.iter().any(Parar::pidieron));
        // Si el hilo ya no está, `espera` lo dice.
        let _ = self.manda.send(Box::new(move |maniobra| {
            let _ = avisa.send(que(maniobra, alto));
        }));
        let desde = Instant::now();
        let por = loop {
            match espera.recv_timeout(Duration::from_millis(50)) {
                Ok(salio) => return salio,
                Err(RecvTimeoutError::Disconnected) => {
                    break Tropiezo::NoSeParece("el piloto falló".into());
                }
                Err(_) if parar.pidieron() => break Tropiezo::Detenido,
                Err(_) if desde.elapsed() > Duration::from_secs(segundos) => {
                    break Tropiezo::Tardo("Dolphin no contesta".into());
                }
                Err(_) => {}
            }
        };
        nadie_espera.ya();
        Err(por)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        maniobra::{Manitas, falso},
        *,
    };

    fn dormir(ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }

    #[test]
    fn detener_no_espera_a_un_dolphin_trabado() {
        let hilo = Hilo::<Manitas>::nuevo();
        let parar = Parar::default();
        let boton = parar.clone();
        thread::spawn(move || {
            dormir(100);
            boton.ya();
        });
        let (avisa, espera) = mpsc::channel();
        let desde = Instant::now();
        let salio = hilo.pedir(60, &parar, move |_, alto| {
            dormir(1500);
            avisa.send(alto()).unwrap();
            Ok(())
        });
        assert_eq!(salio, Err(Tropiezo::Detenido));
        assert!(desde.elapsed() < Duration::from_millis(500));
        // Cuando por fin le contestan, el hilo ya sabe que no hay que tocar nada más.
        assert_eq!(espera.recv(), Ok(true));
    }

    #[test]
    fn lo_que_no_contesta_se_deja_y_lo_siguiente_empieza_de_nuevo() {
        let hilo = Hilo::<Manitas>::nuevo();
        let parar = Parar::default();
        let (avisa, espera) = mpsc::channel();
        let salio = hilo.pedir(0, &parar, move |_, alto| {
            dormir(300);
            avisa.send(alto()).unwrap();
            Ok(())
        });
        assert!(matches!(salio, Err(Tropiezo::Tardo(_))), "{salio:?}");
        assert_eq!(espera.recv(), Ok(true));
        assert_eq!(hilo.pedir(60, &parar, |_, alto| Ok(alto())), Ok(false));
    }

    #[test]
    fn si_el_hilo_se_cae_se_dice() {
        let hilo = Hilo::<Manitas>::nuevo();
        let parar = Parar::default();
        for _ in 0..2 {
            let salio = hilo.pedir::<()>(60, &parar, |_, _| panic!("a propósito"));
            assert!(matches!(salio, Err(Tropiezo::NoSeParece(_))), "{salio:?}");
        }
    }

    #[test]
    fn de_principio_a_fin_por_el_hilo() {
        let parar = Parar::default();
        let hilo = Hilo::<Manitas>::tomar(0, &parar).unwrap();
        let alojar = |m: &mut Maniobra<_>| m.alojar("(DBUEBL", 2626);
        hilo.hacer(60, &parar, alojar).unwrap();
        let sala = hilo.hacer(60, &parar, Maniobra::sala).unwrap();
        assert_eq!(sala.unwrap().personas.len(), 1);
        parar.ya();
        let salio = hilo.hacer(60, &parar, |m| m.empezar(1));
        assert_eq!(salio, Err(Tropiezo::Detenido));
    }

    /// Dolphin no cierra la ventana de una sala que se acabó: darla otra vez por buena sería decir que entró a la nueva.
    #[test]
    fn no_se_entra_dos_veces_a_la_misma_ventana() {
        let parar = Parar::default();
        let mut hilo = Hilo::<Manitas>::tomar(0, &parar).unwrap();
        let sin_sala = |hilo: &Hilo<Manitas>| hilo.hacer(60, &Parar::default(), Maniobra::sin_sala);
        assert_eq!(sin_sala(&hilo), Ok(true));
        hilo.entrar(&parar).unwrap();
        for _ in 0..2 {
            assert_eq!(hilo.entrar(&parar), Err(Tropiezo::SalaDeAntes));
        }
        assert_eq!(sin_sala(&hilo), Ok(false));
        let la_cierran = |_: &mut Maniobra<_>| {
            falso(|f| f.sala = false);
            Ok(())
        };
        hilo.hacer(60, &parar, la_cierran).unwrap();
        assert_eq!(sin_sala(&hilo), Ok(true));
        hilo.entrar(&parar).unwrap();
        assert_eq!(hilo.entrar(&parar), Err(Tropiezo::SalaDeAntes));
    }
}
