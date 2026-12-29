//! Yo y mis ajustes. Cada cambio vale en el momento: no hay botón de guardar.
use super::Hoja;
use crate::{
    iconos::Icono,
    interfaz::{
        escenario::adentro,
        figuras::{self, Reja},
        servicios::Copia,
        vista::{Pedido, Vista, apartado, colores, fila, plegado},
    },
    letra::Peso,
    piezas::{self, Blanco, Campo, Interruptor, Opciones, ajuste, cara, entrada, parrafo},
    tema::letra,
};
use comun::api::{Ajustes, Calidad, Idioma, Luz, Orden};
use eframe::egui::{Id, Key, OpenUrl, Sense, Ui, Vec2, vec2};

#[derive(Default)]
pub struct Memo {
    nombre: Option<String>,
    /// Los ajustes de abajo, a la vista.
    pub mas: bool,
    faro: Option<String>,
    puerto: Option<String>,
}

const NOMBRE_MAXIMO: usize = 24;

/// `quedo`: hay algo de Burbuja en esta PC que solo un administrador puede quitar.
pub fn hoja(ui: &mut Ui, v: &mut Vista, m: &mut Memo, quedo: bool) {
    let t = v.t;
    // En la ventana más baja todo esto se aprieta: debajo tiene que asomarse el primer ajuste, para que se note que hay más.
    let baja = piezas::que_baja(ui.ctx().viewport_rect());
    entrada(ui, 0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            let lado = 80. - 8. * baja;
            let (caja, _) = ui.allocate_exact_size(Vec2::splat(lado + 4.), Sense::hover());
            let retrato = v.cara(&v.e.yo.foto);
            cara(ui.painter(), caja.center(), lado, retrato);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.;
                apartado(ui, t.tu_nombre);
                let mio = m.nombre.get_or_insert_with(|| v.e.yo.nombre.clone());
                let r = ui.add(
                    Campo::nuevo(mio, t.tu_nombre, t.nacer_nombre)
                        .talla(letra::NOMBRE)
                        .tope(NOMBRE_MAXIMO)
                        .id(Id::unique("mi-nombre")),
                );
                if r.lost_focus() {
                    let nuevo = mio.trim().to_owned();
                    if !nuevo.is_empty() && nuevo != v.e.yo.nombre {
                        v.mandar(Orden::PonerNombre(nuevo));
                    }
                    m.nombre = None;
                } else if !r.has_focus() {
                    m.nombre = None;
                }
            });
        });
    });
    ui.add_space(8. - 8. * baja);
    entrada(ui, 1, |ui| {
        let ancho = ui.available_width();
        let (lado, aire) = (68. - 12. * baja, 16. - 8. * baja);
        let reja = Reja {
            inicio: ui.cursor().min + vec2(lado / 2., lado / 2. + 6.),
            paso: vec2((ancho - lado) / 5., lado + aire),
            columnas: 6,
            lado,
        };
        ui.allocate_exact_size(vec2(ancho, 2. * lado + aire + 12.), Sense::hover());
        figuras::elegir(ui, v, reja, true);
        ui.add_space(6. - 6. * baja);
        if ui.add(figuras::usar_foto(v)).clicked() {
            figuras::elegir_foto(v);
        }
    });
    ui.add_space(6. - 6. * baja);
    let mut a = v.e.ajustes.clone();
    entrada(ui, 2, |ui| {
        ajuste(ui, t.sonidos, None, |ui| {
            ui.add(Interruptor::nuevo(&mut a.sonido, t.sonidos))
        });
        let suena = a.sonido;
        ajuste(ui, t.ambiente, None, |ui| {
            ui.add(Interruptor::nuevo(&mut a.ambiente, t.ambiente).activo(suena))
        });
        let luces = [Luz::Auto, Luz::Dia, Luz::Noche];
        elige(ui, t.luz, &mut a.luz, luces, [t.auto, t.dia, t.noche]);
        let idiomas = [Idioma::Auto, Idioma::Es, Idioma::En];
        let nombres = [t.auto, t.nombre_es, t.nombre_en];
        elige(ui, t.idioma, &mut a.idioma, idiomas, nombres);
    });
    entrada(ui, 3, |ui| {
        let mut oculta = a.ocultar_ip;
        elige(
            ui,
            t.conexion,
            &mut oculta,
            [false, true],
            [t.rapida, t.oculta],
        );
        if oculta != a.ocultar_ip {
            a.ocultar_ip = oculta;
            // Para elegirla hubo que leer que a veces es más lenta.
            a.conoce_oculta |= oculta;
        }
        let c = colores(ui);
        let (dice, color) = if oculta {
            (t.oculta_explicada, c.ojo)
        } else {
            (t.rapida_explicada, c.suave)
        };
        parrafo(ui, dice, Peso::Normal, letra::DETALLE, color);
        // El cable de esta sala ya nació de una de las dos formas.
        let sala = v.e.sala.as_ref().filter(|s| adentro(s));
        if sala.is_some_and(|s| s.ocultando_ip != oculta) {
            let dice = if oculta {
                t.ocultar_ip_despues
            } else {
                t.rapida_despues
            };
            parrafo(ui, dice, Peso::Normal, letra::DETALLE, c.ojo);
        }
        ajuste(ui, t.avisar_versiones, None, |ui| {
            ui.add(Interruptor::nuevo(
                &mut a.avisar_versiones,
                t.avisar_versiones,
            ))
        });
        bajo_su_ajuste(ui, |ui| {
            let (dice, c) = (t.avisar_versiones_explicado, colores(ui));
            parrafo(ui, dice, Peso::Normal, letra::DETALLE, c.suave);
        });
    });
    if v.copia != Copia::AlDia {
        ui.add_space(12.);
        entrada(ui, 4, |ui| {
            let (explica, boton) = match v.copia {
                Copia::Vieja => (t.copia_vieja, t.actualizar_copia),
                _ => (t.menu_inicio_explicado, t.menu_inicio),
            };
            if ui.add(Blanco::nuevo(boton).icono(Icono::Mas)).clicked() {
                v.pedir(Pedido::Instalar);
            }
            let c = colores(ui);
            parrafo(ui, explica, Peso::Normal, letra::DETALLE, c.suave);
        });
    }
    ui.add_space(12.);
    entrada(ui, 4, |ui| {
        plegado(ui, t.mas_ajustes, Id::unique("mas-ajustes"), &mut m.mas);
        if m.mas {
            mas(ui, v, m, &mut a, quedo);
        }
    });
    ui.add_space(6.);
    entrada(ui, 5, |ui| {
        let c = colores(ui);
        let version = t.version(env!("CARGO_PKG_VERSION"));
        parrafo(ui, &version, Peso::Normal, letra::DETALLE, c.suave);
        fila(ui, |ui| {
            let codigo = Blanco::nuevo(t.codigo_github).icono(Icono::Enlace);
            if ui.add(codigo).clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(comun::CODIGO));
            }
            if ui
                .add(Blanco::nuevo(t.licencias).icono(Icono::Copiar))
                .clicked()
            {
                v.pedir(Pedido::Licencias);
            }
        });
    });
    if a != v.e.ajustes {
        v.mandar(Orden::Ajustar(a));
    }
}

/// Lo que explica un ajuste no llega hasta debajo de su interruptor.
fn bajo_su_ajuste(ui: &mut Ui, dentro: impl FnOnce(&mut Ui)) {
    let ancho = ui.available_width() - 76.;
    ui.allocate_ui(vec2(ancho, 0.), dentro);
}

fn elige<T: Copy + PartialEq, const N: usize>(
    ui: &mut Ui,
    que: &str,
    valor: &mut T,
    todos: [T; N],
    nombres: [&str; N],
) {
    let mut i = todos.iter().position(|x| x == valor).unwrap_or(0);
    let r = ajuste(ui, que, None, |ui| {
        ui.add(Opciones::nuevas(&mut i, &nombres).id(Id::unique(("elige", que))))
    });
    if r.changed()
        && let Some(x) = todos.get(i)
    {
        *valor = *x;
    }
}

fn mas(ui: &mut Ui, v: &mut Vista, m: &mut Memo, a: &mut Ajustes, quedo: bool) {
    let t = v.t;
    let calidades = [Calidad::Auto, Calidad::Alta, Calidad::Media, Calidad::Baja];
    let nombres = [t.auto, t.alta, t.media, t.baja];
    elige(ui, t.calidad, &mut a.calidad, calidades, nombres);

    let faro = a.puente.clone().unwrap_or_default();
    if let Some(x) = escrito(ui, t.faro_propio, "https://", 300., faro, &mut m.faro) {
        // El motor lo comprueba y, si no contesta, avisa.
        a.puente = Some(x.trim().to_owned()).filter(|x| !x.is_empty());
    }
    let puerto = a.puerto.map(|p| p.to_string()).unwrap_or_default();
    if let Some(x) = escrito(ui, t.puerto_fijo, "", 120., puerto, &mut m.puerto) {
        a.puerto = puerto_de(&x);
    }
    let (dice, hoja) = if quedo || v.servicios.se_puede_quitar() {
        (t.quitar_burbuja, Hoja::Quitar)
    } else {
        (t.borrar_perfil, Hoja::BorrarPerfil)
    };
    ui.add_space(8.);
    let quitar = Blanco::nuevo(dice).peligro().icono(Icono::Basura);
    if ui.add(quitar).clicked() {
        v.pedir(Pedido::Pasar(hoja));
    }
}

/// Un ajuste que se escribe. Devuelve lo escrito al terminar (`Enter` o al salir del campo), solo si cambió.
fn escrito(
    ui: &mut Ui,
    que: &str,
    pista: &str,
    ancho: f32,
    actual: String,
    memo: &mut Option<String>,
) -> Option<String> {
    let texto = memo.get_or_insert_with(|| actual.clone());
    let r = ajuste(ui, que, None, |ui| {
        ui.add(
            Campo::nuevo(texto, que, pista)
                .talla(letra::TEXTO)
                .ancho(ancho)
                .tope(200)
                .id(Id::unique(("escrito", que))),
        )
    });
    if r.has_focus() && !ui.input(|i| i.key_pressed(Key::Enter)) {
        return None;
    }
    memo.take().filter(|x| r.lost_focus() && x.trim() != actual)
}

/// Los de abajo de 1024 son del sistema y no sirven; lo que no sea un número deja el puerto libre.
fn puerto_de(texto: &str) -> Option<u16> {
    texto.trim().parse().ok().filter(|p| *p >= 1024)
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn un_puerto_que_no_sirve_deja_el_automatico() {
        for (x, sale) in [
            ("41000", Some(41000)),
            (" 1024 ", Some(1024)),
            ("80", None),
            ("70000", None),
            ("-1", None),
            ("hola", None),
            ("", None),
        ] {
            assert_eq!(super::puerto_de(x), sale, "{x}");
        }
    }
}
