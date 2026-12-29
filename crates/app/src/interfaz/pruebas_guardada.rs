//! Con la ventana guardada solo corre la lógica, y la hora de egui se queda en el último cuadro.
use super::*;

impl Mesa {
    /// Como lo hace eframe: pasa el tiempo, corre la lógica y no se dibuja nada.
    pub fn guardada(&mut self, segundos: f64) {
        self.reloj += segundos;
        let entrada = RawInput {
            time: Some(self.reloj),
            focused: false,
            ..Default::default()
        };
        let (i, reloj) = (&mut self.i, self.reloj);
        let ctx = self.ctx.clone();
        let sale = ctx.run_logic(&entrada, |ctx| i.logica(ctx, reloj));
        assert!(ctx.time() < reloj, "egui ya mueve su reloj");
        let mut pide = sale.viewport_commands.values().flatten();
        self.cerro |= pide.any(|c| *c == ViewportCommand::Close);
    }

    fn se_puede(&self, boton: &str) -> Option<bool> {
        let boton = |n: &&(accesskit::Role, String, Rect, bool)| {
            n.1 == boton && n.0 == accesskit::Role::Button
        };
        self.leido.iter().find(boton).map(|n| n.3)
    }
}

#[test]
fn lo_que_llega_con_la_ventana_guardada_suena_cada_vez() {
    let (mut m, motor) = Mesa::con_titere("sala");
    let de = m.amigo("Marisol");
    m.i.sonidos();
    for n in 0..5 {
        motor.suceden(&[Suceso::Dijo {
            de,
            texto: format!("¿vienes? {n}"),
        }]);
        m.guardada(60.);
        assert!(!m.i.sonidos().is_empty(), "el {n} no sonó");
    }
}

#[test]
fn quitar_tras_guardar_la_ventana_termina_y_cierra() {
    let mut m = Mesa::nueva("sala");
    m.i.abrir(&m.ctx.clone(), Hoja::Quitar);
    m.pasar(1.);
    m.tocar("Quitar");
    assert!(m.motor.estado().sala.is_none() && !m.cerro);
    for _ in 0..4 {
        m.guardada(1.);
    }
    assert!(m.cerro);
}

/// Nació sin que nadie la viera: al volver, el primer toque no la contesta.
#[test]
fn una_pregunta_que_salio_guardada_espera_desde_que_se_ve() {
    let mut m = Mesa::nueva("casa");
    m.i.preguntar_si_se_quita();
    m.guardada(300.);
    assert_eq!(m.hoja(), Some(Hoja::Quitar));
    m.pasar(0.3);
    assert_eq!(m.se_puede("Quitar"), Some(false));
    m.pasar(0.5);
    assert_eq!(m.se_puede("Quitar"), Some(true));
}

/// El segundo clic de un doble clic en «Tú» puede caer sobre el botón de la pregunta que la releva.
#[test]
fn la_pregunta_que_releva_a_tu_tambien_espera() {
    for (boton, hoja, si) in [
        ("Quitar Burbuja de esta PC", Hoja::Quitar, "Quitar"),
        (
            "Borrar mi perfil y mis amigos",
            Hoja::BorrarPerfil,
            "Borrar",
        ),
    ] {
        let mut m = Mesa::nueva("casa");
        m.falsos.sin_instalar.set(hoja == Hoja::BorrarPerfil);
        m.i.abrir(&m.ctx.clone(), Hoja::Tu);
        m.pasar(1.);
        m.tocar("Más ajustes");
        // `tocar` deja pasar medio segundo después del clic.
        m.tocar(boton);
        assert_eq!(m.hoja(), Some(hoja));
        assert_eq!(m.se_puede(si), Some(false), "{si}");
        m.pasar(0.3);
        assert_eq!(m.se_puede(si), Some(true), "{si}");
    }
}

/// Lo que el motor contesta tarde tampoco: su hoja sale, con lo suyo, cuando se cierra la que estaba. Y si son varias, en
/// orden.
#[test]
fn una_respuesta_que_abre_hoja_espera_a_que_se_conteste_la_pregunta() {
    let mut m = Mesa::nueva("casa");
    let ctx = m.ctx.clone();
    let enlace =
        comun::enlace::de_amistad(&Persona([9; 32]), "Ana", &Default::default(), Idioma::Es);
    m.i.enlace_de_fuera(enlace);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
    let capsulas = m.motor.estado().capsulas.clone();
    for (n, capsula) in capsulas.iter().take(2).cloned().enumerate() {
        let asunto = Asunto::MirarCapsula(format!("D:/{n}.burbuja").into());
        let respuesta = Respuesta::Capsula {
            capsula,
            ya_la_tengo: false,
            juegos: vec![],
        };
        m.i.contesto(&ctx, asunto, Ok(respuesta));
    }
    let linea = "x.exe --algo".to_owned();
    let asunto = Asunto::AgregarJuego("D:/x.lnk".into());
    m.i.contesto(&ctx, asunto, Ok(Respuesta::Argumentos { linea }));
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
    for c in capsulas.iter().take(2) {
        m.tecla(Key::Escape);
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
        assert!(m.dice(&format!("¿Instalar {}?", c.nombre)));
    }
    // Lo que se contesta a la pregunta puesta la releva, y la que sigue espera a que haya lugar.
    let ruta = "D:/1.burbuja".into();
    m.i.contesto(&ctx, Asunto::InstalarCapsula(ruta), Ok(Respuesta::Hecho));
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Atajo));
    // La respuesta de una cápsula que ya no está en la pantalla no se lleva a esta.
    let ruta = "D:/0.burbuja".into();
    m.i.contesto(&ctx, Asunto::InstalarCapsula(ruta), Ok(Respuesta::Hecho));
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Atajo));
    m.tecla(Key::Escape);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

/// Lo que nadie pidió no le quita el lugar a ninguna pregunta; a lo demás sí.
#[test]
fn lo_que_llega_de_fuera_no_pisa_una_pregunta() {
    let c = Carpeta::con("pisan", "Rally de Arena.burbuja");
    for hoja in [
        Hoja::InstalarCapsula,
        Hoja::Quitar,
        Hoja::BorrarPerfil,
        Hoja::CerrarBurbuja,
    ] {
        let mut m = Mesa::nueva("sala");
        match hoja {
            Hoja::InstalarCapsula => m.i.soltar(&m.ctx.clone(), c.1.clone()),
            h => m.i.abrir(&m.ctx.clone(), h),
        }
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(hoja));
        let enlace =
            comun::enlace::de_amistad(&Persona([9; 32]), "Ana", &Default::default(), Idioma::Es);
        m.i.enlace_de_fuera(enlace);
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(hoja));
        m.tecla(Key::Escape);
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
    }
}

#[test]
fn lo_mismo_soltado_dos_veces_se_pregunta_una() {
    let (_a, capsula) = Carpeta::con("dos-veces", "Rally de Arena.burbuja");
    let (_b, atajo) = Carpeta::con("dos-veces", &format!("Rally Nocturno.{ACCESO}"));
    for (ruta, hoja) in [(&capsula, Hoja::InstalarCapsula), (&atajo, Hoja::Atajo)] {
        // La segunda llega con la suya ya puesta, a la vez que la primera, o con otra pregunta puesta.
        for (entre, antes) in [(0.5, false), (0., false), (0., true)] {
            let mut m = Mesa::nueva("casa");
            let ctx = m.ctx.clone();
            if antes {
                m.i.abrir(&ctx, Hoja::BorrarPerfil);
                m.pasar(0.5);
            }
            m.i.soltar(&ctx, ruta.clone());
            m.pasar(entre);
            m.i.soltar(&ctx, ruta.clone());
            m.pasar(1.);
            if antes {
                assert_eq!(m.hoja(), Some(Hoja::BorrarPerfil));
                m.tocar("Ahora no");
                m.pasar(0.5);
            }
            assert_eq!(m.hoja(), Some(hoja), "{entre} {antes}");
            m.tocar("Ahora no");
            m.pasar(1.);
            assert_eq!(m.hoja(), None, "{hoja:?} {entre} {antes}");
        }
    }
    // Y al decir que sí, no se pregunta si la reemplaza por ella misma.
    let mut m = Mesa::nueva("casa");
    for _ in 0..2 {
        m.i.soltar(&m.ctx.clone(), capsula.clone());
        m.pasar(0.5);
    }
    m.tocar("Instalar");
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
}
