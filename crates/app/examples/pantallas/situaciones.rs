//! Las situaciones que la persona ve de vez en cuando: avisos que esperan respuesta, gente sin nombre, cortes, borrar lo suyo.
use super::*;

pub fn todas() -> Vec<Pantalla> {
    vec![
        foto("90-aviso-escudo", "escudo-pregunta", calma),
        // Recién salido y recién quitada: por un momento no contestan, y se nota.
        foto("90b-aviso-recien", "escudo-pregunta", |t| {
            t.correr(0.4);
            Ok(())
        }),
        foto("90c-capsula-recien-quitada", "casa", |t| {
            hoja(t, Hoja::Juegos);
            t.tocar(Id::unique("pestana-juegos").with(1usize))?;
            t.estudio.raton(5., 400.);
            t.correr(1.);
            let id = capsula(t, ClaseCapsula::Servidor)?;
            t.mentira.mandar(Orden::QuitarCapsula(id));
            t.correr(0.4);
            Ok(())
        }),
        foto("91-aviso-capsula", "falta-capsula", calma),
        foto(
            "91b-falta-la-capsula",
            "falta-capsula",
            abre!(Hoja::ComoJugar),
        ),
        foto("92-entrar-directo", "entrar-directo", calma),
        foto(
            "92b-no-es-el-programa",
            "entrar-directo",
            abre!(Hoja::ComoJugar),
        ),
        foto("92c-dejar-mi-burbuja", "sala", |t| {
            hoja(t, Hoja::Agregar);
            t.tocar(Id::unique("agregar-campo"))?;
            let de = amigo(t, "Valentina")?;
            let enlace = comun::enlace::de_burbuja(
                &de,
                &[7; 16],
                "Valentina",
                &Default::default(),
                comun::api::Idioma::Es,
            );
            t.estudio.escribir(&enlace);
            t.correr(0.1);
            t.estudio.tecla(Key::Enter);
            t.correr(1.);
            Ok(())
        }),
        foto("92d-cerrar-la-mia", "sala", |t| {
            t.correr(1.6);
            t.tocar(Id::unique("orilla-salir"))?;
            t.estudio.raton(5., 400.);
            t.correr(1.2);
            Ok(())
        }),
        con(
            foto("92e-capsula-que-reemplaza", "casa", |t| {
                instalar(t, "Rally de Arena.burbuja")
            }),
            |e| {
                let mut otra = e.capsulas[0].clone();
                (otra.id, otra.nombre) = ("rally-de-arena".into(), "Rally de Arena".into());
                (otra.version, otra.autor) = ("0.9".into(), "Pablo".into());
                e.capsulas.push(otra);
            },
        ),
        foto("92f-capsula-que-ya-tengo", "casa", |t| {
            instalar(t, "Rally de Arena.burbuja")?;
            let ruta = carpeta_de_muestras().join("Rally de Arena.burbuja");
            t.mentira.mandar(Orden::InstalarCapsula(ruta));
            t.estudio.tecla(Key::Escape);
            t.correr(1.);
            instalar(t, "Rally de Arena.burbuja")
        }),
        foto("92g-nacer-asomado", "nacer", |t| {
            t.correr(1.);
            t.tocar(Id::unique(("figura", "pez")))?;
            encima(t, Id::unique(("figura", "medusa")))
        }),
        foto("92h-nacer-camara", "nacer", |t| {
            t.correr(1.);
            t.tocar(Id::unique(("figura", "rana")))?;
            encima(t, Id::unique("nacer-foto"))
        }),
        foto("93-sin-nombre", "sin-nombre", calma),
        foto("93b-persona-sin-nombre", "sin-nombre", |t| {
            let e = t.mentira.estado();
            let sin = e.amigos.iter().find(|a| a.nombre.is_empty());
            hoja(t, Hoja::Persona(sin.context("todos tienen nombre")?.id));
            Ok(())
        }),
        foto("94-sala-sin-nombre", "sala-sin-nombre", calma),
        con(foto("95-abriendo", "juego", calma), |e| {
            portadas(e);
            juego_en_sala(e, |j| (j.en_marcha, j.abriendo) = (true, true));
        }),
        con(foto("95a-abierto-por-fuera", "juego", calma), |e| {
            portadas(e);
            juego_en_sala(e, |j| j.abierto = true);
        }),
        con(foto("95b-a-uno-le-falta-la-red", "sala", calma), sin_red),
        con(
            foto("95c-persona-sin-la-red", "sala", |t| {
                let id = amigo(t, "Diego")?;
                hoja(t, Hoja::Persona(id));
                Ok(())
            }),
            sin_red,
        ),
        con(foto("95d-sala-sin-internet", "sala", calma), |e| {
            portadas(e);
            e.red = comun::api::Conexion::SinInternet;
        }),
        con(foto("95e-restos-y-muchos", "restos", calma), |e| {
            multitud(e);
            e.amigos.retain(|a| a.nombre.len() < 7);
        }),
        foto("95f-version-nueva", "sala", |t| {
            t.correr(1.6);
            t.interfaz.llego_version_nueva();
            t.correr(1.2);
            Ok(())
        }),
        Pantalla {
            instalada: false,
            ..foto("95g-quitar-lo-que-quedo", "casa", abre!(Hoja::Quitar))
        },
        Pantalla {
            instalada: false,
            quedo: false,
            ..foto("96-tu-borrar-perfil", "casa", hasta_abajo_en_tu)
        },
        foto("96b-borrar-perfil", "casa", abre!(Hoja::BorrarPerfil)),
        foto("97-perdido", "perdido", calma),
        foto("98-escudo-cerradas", "escudo-pregunta", |t| {
            hoja(t, Hoja::Escudo);
            t.estudio.raton(590., 400.);
            t.cuadro(1. / 60.);
            rueda(t, -600.);
            t.correr(0.8);
            t.tocar(Id::unique("puertas-cerradas"))?;
            t.estudio.raton(590., 400.);
            t.cuadro(1. / 60.);
            rueda(t, -300.);
            t.correr(0.8);
            Ok(())
        }),
        con(
            foto("98b-digo-algo-largo-dos", "sala-llena", digo_mucho),
            |e| quedan(e, 1),
        ),
        con(
            foto("98c-digo-algo-largo-cinco", "sala-llena", digo_mucho),
            |e| quedan(e, 4),
        ),
        con(
            foto("98d-digo-algo-largo-ocho", "sala-llena", digo_mucho),
            |e| quedan(e, 7),
        ),
        con(
            foto("98e-digo-algo-sin-juego", "sala", digo_mucho),
            portadas,
        ),
        con(
            foto("98g-capsula-con-mucho-que-decir", "sala", |t| {
                hoja(t, Hoja::Juegos);
                t.tocar(Id::unique("pestana-juegos").with(1usize))?;
                t.correr(1.);
                let v = t.estudio.ctx().viewport_rect();
                t.estudio.raton(
                    v.center().x - 100.,
                    v.center().y + 25. - (v.height() - 600.) / 8.,
                );
                t.correr(1.5);
                Ok(())
            }),
            |e| {
                e.capsulas[0].resumen =
                    "Carreras con poderes, por LAN. Sin probar todavía entre dos PC: los pasos \
                     salen de fuentes de la comunidad."
                        .into();
            },
        ),
        foto("98f-enlace-cambiado", "sala", |t| {
            hoja(t, Hoja::Invitar);
            t.tocar(Id::unique("cambiar-enlace"))?;
            t.estudio.raton(5., 400.);
            t.correr(0.5);
            Ok(())
        }),
        con(
            foto("99-ocultar-despues", "sala", |t| {
                hoja(t, Hoja::Tu);
                t.estudio.raton(590., 400.);
                t.cuadro(1. / 60.);
                rueda(t, -600.);
                t.correr(0.8);
                Ok(())
            }),
            |e| {
                portadas(e);
                e.ajustes.ocultar_ip = true;
            },
        ),
    ]
}

fn quedan(e: &mut comun::api::Estado, gente: usize) {
    portadas(e);
    en_sala(e, |s| s.gente.truncate(gente));
}

/// Cuatro renglones, lo más que enseña un globo.
fn digo_mucho(t: &mut Toma) -> anyhow::Result<()> {
    t.correr(1.6);
    let largo = "Espérenme cinco minutos: estoy bajando la actualización del juego, y en cuanto termine \
                 reinicio, abro la burbuja otra vez y les vuelvo a mandar el enlace a todos por el chat.";
    t.mentira.mandar(Orden::Decir(largo.into()));
    t.correr(0.8);
    Ok(())
}

/// Deja el ratón encima, sin tocar.
fn encima(t: &mut Toma, id: Id) -> anyhow::Result<()> {
    let p = t.donde(id).context("no se ve")?;
    t.estudio.raton(p.x, p.y);
    t.correr(1.);
    Ok(())
}
