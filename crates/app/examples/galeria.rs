//! Fotos de todas las piezas en todos sus estados: `cargo run -p app --features estudio --example galeria -- CARPETA [filtro]`.
use app::{
    estudio::{Estudio, Video},
    fondo::Fondo,
    iconos::{self, Icono},
    letra::Peso,
    piezas::*,
    tema::{Estilo, letra},
    vidrio::Vidrio,
};
use eframe::egui::{
    Align2, Color32, ColorImage, Context, Id, Key, Rect, TextureHandle, Ui, Vec2, pos2, vec2,
};
use escena::{Poner, YO};
use std::path::{Path, PathBuf};

fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let carpeta = a.next().map(PathBuf::from);
    let carpeta = carpeta.unwrap_or_else(|| std::env::temp_dir().join("burbuja-galeria"));
    let filtro = a.next().unwrap_or_default();
    std::fs::create_dir_all(&carpeta)?;
    if filtro == "video" {
        return filmar(&carpeta.join("hoja.mp4"));
    }
    let paginas: [(&str, Vec2, Dibujo); 8] = [
        ("botones", vec2(1180., 760.), botones),
        ("elegir", vec2(1180., 760.), elegir),
        ("hoja", vec2(1180., 760.), hoja),
        ("iconos", vec2(1180., 560.), iconos_),
        ("letra", vec2(1180., 700.), letras),
        ("minima", vec2(900., 600.), hoja),
        ("partes", vec2(1180., 760.), partes),
        ("partes-minima", vec2(900., 600.), partes),
    ];
    for (nombre, medida, pagina) in paginas {
        for (noche, luz) in [(0., "dia"), (1., "noche")] {
            for densidad in [1., 1.5, 2.] {
                let archivo = format!("{nombre}-{luz}-{densidad:.1}x.png");
                // A 1.5 basta con ver la letra: el resto se comprueba a 1 y a 2.
                if !archivo.contains(&filtro)
                    || (densidad == 1.5 && nombre != "letra" && filtro.is_empty())
                {
                    continue;
                }
                retratar(&carpeta.join(&archivo), medida, densidad, noche, pagina)?;
                println!("{archivo}");
            }
        }
    }
    Ok(())
}

type Dibujo = fn(&mut Ui, &Fondo, &mut Memoria);

#[derive(Default)]
struct Memoria {
    hojas: Hojas<u8>,
    caras: Vec<TextureHandle>,
    texto: String,
    lleno: String,
    cuadro: u32,
}

/// La hoja que se abre, un renglón que se toca y la hoja que se guarda, a 60 cuadros por segundo.
fn filmar(ruta: &Path) -> anyhow::Result<()> {
    let (mut e, mut m) = preparar(vec2(1180., 760.), 1., 0., hoja)?;
    let mut v = Video::nuevo(ruta, 1180, 760, 60)?;
    for k in 0..180 {
        match k {
            70 => e.raton(818., 314.),
            95 => e.boton(818., 314., true),
            103 => e.boton(818., 314., false),
            130 => e.tecla(Key::Escape),
            _ => {}
        }
        e.cuadro(1. / 60., |ui, fondo| {
            m.cuadro += 1;
            hoja(ui, fondo, &mut m);
        });
        v.cuadro(&e.foto())?;
    }
    v.terminar()
}

fn retratar(
    ruta: &Path,
    medida: Vec2,
    densidad: f32,
    noche: f32,
    pagina: Dibujo,
) -> anyhow::Result<()> {
    let (mut e, mut m) = preparar(medida, densidad, noche, pagina)?;
    e.asentar(1.5, |ui, fondo| {
        m.cuadro += 1;
        pagina(ui, fondo, &mut m);
    });
    e.foto().save(ruta)?;
    Ok(())
}

fn preparar(
    medida: Vec2,
    densidad: f32,
    noche: f32,
    pagina: Dibujo,
) -> anyhow::Result<(Estudio, Memoria)> {
    let mut e = Estudio::nuevo(medida, densidad)?;
    e.noche = noche;
    let mut m = Memoria {
        lleno: "Andrea".into(),
        ..Default::default()
    };
    for n in ["gota", "planeta", "pez", "mariposa", "margarita", "globo"] {
        m.caras.push(figura(e.ctx(), n)?);
    }
    // Un cuadro en vacío para que las burbujas existan antes de ponerles cara.
    e.cuadro(0., |ui, fondo| {
        if [hoja as Dibujo, partes].map(|p| std::ptr::fn_addr_eq(pagina, p)) != [false; 2] {
            poblar(fondo);
            fondo.pintar(ui, &Estilo::de(ui.ctx()).c, false, 0.);
        }
    });
    for (k, n) in ["gota", "planeta", "pez", "mariposa"]
        .into_iter()
        .enumerate()
    {
        e.retrato(k as u64, &imagen(n)?);
    }
    Ok((e, m))
}

fn imagen(nombre: &str) -> anyhow::Result<image::RgbaImage> {
    Ok(image::open(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("recursos/figuras/{nombre}.jpg")),
    )?
    .into_rgba8())
}

fn poblar(fondo: &Fondo) {
    for (k, x, y, r, prof, brillo) in [
        (YO, 0., 0.03, 0.12, 8., 1.),
        (1, -0.235, 0.085, 0.062, 10., 1.),
        (2, 0.24, 0.055, 0.062, 10., 1.),
        (3, -0.205, -0.128, 0.033, 13., 0.),
    ] {
        let p = Poner {
            lugar: Some((x, y)),
            radio: Some(r),
            prof: Some(prof),
            brillo: Some(brillo),
            ..Default::default()
        };
        fondo.con(|f| f.poner(k, p));
    }
}

fn figura(ctx: &Context, nombre: &str) -> anyhow::Result<TextureHandle> {
    let i = image::imageops::resize(
        &imagen(nombre)?,
        128,
        128,
        image::imageops::FilterType::Lanczos3,
    );
    Ok(ctx.load_texture(
        nombre,
        ColorImage::from_rgba_unmultiplied([128, 128], i.as_raw()),
        Default::default(),
    ))
}

fn liso(ui: &Ui) {
    let e = Estilo::de(ui.ctx());
    ui.painter()
        .rect_filled(ui.ctx().viewport_rect(), 0., e.c.porcelana);
}
fn mota(ui: &Ui, x: f32, y: f32, texto: &str) {
    let e = Estilo::de(ui.ctx());
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        texto,
        Peso::Normal.id(letra::DETALLE),
        e.c.suave,
    );
}

const ESTADOS: [(&str, Fingir); 4] = [
    ("normal", Fingir::Nada),
    ("encima", Fingir::Encima),
    ("presionado", Fingir::Presionado),
    ("con foco", Fingir::Foco),
];

fn botones(ui: &mut Ui, _: &Fondo, m: &mut Memoria) {
    liso(ui);
    let id = |fila: &str, i: usize| Id::unique((fila.to_owned(), i));
    for (i, (nombre, que)) in ESTADOS.into_iter().enumerate() {
        let x = 30. + 285. * i as f32;
        mota(ui, x + 4., 22., nombre);
        for f in [
            "gel", "chico", "blanco", "peligro", "icono", "gema", "cara", "lado", "redondo",
            "quitar",
        ] {
            fingir(ui.ctx(), id(f, i), que);
        }
        let en = |x: f32, y: f32, an: f32, al: f32| Rect::from_min_size(pos2(x, y), vec2(an, al));
        ui.place(
            en(x, 44., 265., 66.),
            Gel::nuevo("Empezar").ancho(265., 265.).id(id("gel", i)),
        );
        ui.place(
            en(x, 134., 130., 50.),
            Gel::chico("Aceptar").id(id("chico", i)),
        );
        ui.place(
            en(x + 140., 135., 125., 48.),
            Blanco::nuevo("Ahora no").id(id("blanco", i)),
        );
        ui.place(
            en(x - 14., 206., 125., 48.),
            Blanco::nuevo("Quitar").peligro().id(id("peligro", i)),
        );
        ui.place(
            en(x + 100., 206., 165., 48.),
            Blanco::nuevo("Copiar")
                .icono(Icono::Copiar)
                .id(id("icono", i)),
        );
        ui.place(
            en(x, 280., 56., 56.),
            Gema::nueva("Escudo", Adorno::Icono(Icono::Escudo))
                .punto(true)
                .id(id("gema", i)),
        );
        ui.place(
            en(x + 76., 280., 56., 56.),
            Gema::nueva("Tú", Adorno::Cara(Cara::nueva(m.caras[i].id()))).id(id("cara", i)),
        );
        ui.place(
            en(x + 160., 286., 44., 44.),
            Redondo::nuevo("Cerrar", Icono::Cerrar).id(id("redondo", i)),
        );
        ui.place(
            en(x, 430., 265., 28.),
            Blanco::chico("Quitar de esta PC")
                .icono(Icono::Basura)
                .id(id("quitar", i)),
        );
        Lateral::nuevo("Juegos", Adorno::Icono(Icono::Mando))
            .id(id("lado", i))
            .en(ui, pos2(x, 390.), Lado::Izquierda, 260.);
        Lateral::nuevo("Juegos", Adorno::Icono(Icono::Mando))
            .id(id("lado", i).with("d"))
            .en(ui, pos2(x + 262., 390.), Lado::Derecha, 100.);
    }
    mota(ui, 34., 486., "apagados y textos largos");
    ui.place(
        Rect::from_min_size(pos2(30., 504.), vec2(312., 66.)),
        Gel::nuevo("Esperando el juego").activo(false),
    );
    ui.place(
        Rect::from_min_size(pos2(360., 504.), vec2(400., 66.)),
        Gel::nuevo("Abrir Reinos de Arena II: Definitive Edition").ancho(312., 400.),
    );
    ui.place(
        Rect::from_min_size(pos2(780., 512.), vec2(140., 50.)),
        Gel::chico("Agregar").activo(false),
    );
    ui.place(
        Rect::from_min_size(pos2(930., 513.), vec2(120., 48.)),
        Blanco::nuevo("Invitado").activo(false),
    );
    mota(ui, 34., 604., "todas las gemas");
    for (i, ic) in [
        Icono::Puerta,
        Icono::Escudo,
        Icono::Mando,
        Icono::Capsula,
        Icono::Mas,
        Icono::Copiar,
        Icono::Persona,
        Icono::Rayo,
        Icono::Faro,
        Icono::Radar,
        Icono::Luna,
        Icono::Sol,
        Icono::Jugar,
        Icono::Dicho,
    ]
    .into_iter()
    .enumerate()
    {
        ui.place(
            Rect::from_min_size(pos2(30. + 78. * i as f32, 632.), Vec2::splat(56.)),
            Gema::nueva("", Adorno::Icono(ic)),
        );
    }
}

fn elegir(ui: &mut Ui, _: &Fondo, m: &mut Memoria) {
    liso(ui);
    for (i, (nombre, que)) in ESTADOS.into_iter().enumerate() {
        let x = 30. + 285. * i as f32;
        mota(ui, x + 4., 22., nombre);
        for (k, si) in [false, true].into_iter().enumerate() {
            let id = Id::unique(("int", i, k));
            fingir(ui.ctx(), id, que);
            let mut v = si;
            ui.place(
                Rect::from_min_size(pos2(x + 90. * k as f32, 50.), vec2(56., 32.)),
                Interruptor::nuevo(&mut v, "Sonidos").id(id),
            );
        }
        let id = Id::unique(("opc", i));
        fingir(ui.ctx(), id.with(i % 3), que);
        let mut v = i % 3;
        ui.place(
            Rect::from_min_size(pos2(x, 110.), vec2(270., 44.)),
            Opciones::nuevas(&mut v, &["Auto", "Día", "Noche"]).id(id),
        );
        let id = Id::unique(("campo", i));
        fingir(ui.ctx(), id, que);
        let texto = if i % 2 == 0 {
            &mut m.lleno
        } else {
            &mut m.texto
        };
        ui.place(
            Rect::from_min_size(pos2(x, 184.), vec2(265., 56.)),
            Campo::nuevo(texto, "Tu nombre", "Tu nombre").id(id),
        );
    }
    let mut v = true;
    ui.place(
        Rect::from_min_size(pos2(30., 270.), vec2(56., 32.)),
        Interruptor::nuevo(&mut v, "Apagado").activo(false),
    );
    let mut v = 3;
    ui.place(
        Rect::from_min_size(pos2(120., 264.), vec2(400., 44.)),
        Opciones::nuevas(&mut v, &["Auto", "Alta", "Media", "Baja"]),
    );
    let mut v = 0;
    ui.place(
        Rect::from_min_size(pos2(560., 264.), vec2(300., 44.)),
        Opciones::nuevas(&mut v, &["Tus juegos", "Cápsulas"]),
    );
    ui.place(
        Rect::from_min_size(pos2(420., 350.), vec2(340., 60.)),
        Campo::nuevo(&mut m.lleno, "Tu nombre", "Tu nombre").flota(),
    );

    let hueco = Rect::from_min_size(pos2(60., 450.), vec2(520., 300.));
    let mut hijo = ui.new_child(eframe::egui::UiBuilder::new().max_rect(hueco));
    renglones(&mut hijo, m);
    let hueco = Rect::from_min_size(pos2(640., 450.), vec2(500., 300.));
    let mut hijo = ui.new_child(eframe::egui::UiBuilder::new().max_rect(hueco));
    fingir(hijo.ctx(), Id::unique("ju"), Fingir::Encima);
    Renglon::icono(Icono::Mando, "Cometa")
        .detalle("Steam")
        .tocable()
        .id(Id::unique("ju"))
        .ver(&mut hijo);
    Renglon::icono(Icono::Mando, "Nebulosa: Primer Contacto")
        .detalle("Agregado a mano")
        .tocable()
        .ver(&mut hijo);
    Renglon::icono(Icono::Capsula, "Servidor de Isla de Cubos")
        .detalle("Hecha por Lucía, versión 1.2")
        .con(&mut hijo, |ui| {
            ui.add(Redondo::nuevo("Quitar", Icono::Basura).peligro());
        });
}

fn renglones(ui: &mut Ui, m: &mut Memoria) {
    let c = Estilo::de(ui.ctx()).c;
    entrada(ui, 0, |ui| {
        Renglon::persona(Cara::nueva(m.caras[1].id()), "Lucía")
            .detalle_de("Directo, 24 ms", c.bien)
            .con(ui, |ui| {
                ui.add(Blanco::nuevo("Invitar"));
            })
    });
    entrada(ui, 1, |ui| {
        Renglon::persona(
            Cara::nueva(m.caras[2].id()),
            "Maximiliano Fernández de la Torre",
        )
        .detalle("En su burbuja")
        .con(ui, |ui| {
            ui.add(Blanco::nuevo("Pedir entrar"));
        })
    });
    entrada(ui, 2, |ui| {
        Renglon::persona(Cara::nueva(m.caras[3].id()).apagada(true), "Tomás")
            .detalle("Durmiendo")
            .con(ui, |ui| {
                ui.add(Blanco::nuevo("Invitado").activo(false));
            })
    });
}

/// La escena con unos cuantos amigos, el techo y la orilla.
fn casa(ui: &mut Ui, fondo: &Fondo, m: &mut Memoria) {
    let e = Estilo::de(ui.ctx());
    fondo.pintar(ui, &e.c, false, 1. / 60.);
    let y = |k, clase: Rotulo, n: &str, d: Option<&str>| {
        if let Some(l) = fondo.con(|f| f.lugar(k)).flatten() {
            clase.pintar(ui.painter(), pos2(l.x, l.y + l.r), n, d);
        }
    };
    y(YO, Rotulo::Yo, "Andrea", None);
    y(1, Rotulo::Amigo, "Lucía", Some("En su burbuja"));
    y(3, Rotulo::Dormido, "Tomás", None);
    let o = Orilla::nueva(ui);
    o.izquierda(
        ui,
        Lateral::nuevo("Tú", Adorno::Cara(Cara::nueva(m.caras[0].id()))),
    );
    o.centro(ui, Gel::nuevo("Abrir mi burbuja"), None, false, None);
    o.derecha(ui, Lateral::nuevo("Juegos", Adorno::Icono(Icono::Mando)));
}

fn cubrir(ui: &mut Ui) {
    techo(
        ui,
        Techo {
            frase: "2 amigos están aquí.",
            minimizar: "Minimizar",
            agrandar: "Agrandar",
            cerrar: "Cerrar",
            agrandada: false,
        },
    );
}

fn hoja(ui: &mut Ui, fondo: &Fondo, m: &mut Memoria) {
    casa(ui, fondo, m);
    let ctx = ui.ctx().clone();
    if m.cuadro == 4 {
        m.hojas.abrir(
            &ctx,
            0,
            Rect::from_center_size(
                pos2(80., ctx.viewport_rect().bottom() - 45.),
                Vec2::splat(56.),
            ),
        );
    }
    let mut hojas = std::mem::take(&mut m.hojas);
    hojas.mostrar(
        &ctx,
        |_| Pagina {
            titulo: "Invitar".into(),
            cerrar: "Cerrar".into(),
            ..Pagina::default()
        },
        |ui, _, _| {
            lista(ui, |ui| renglones(ui, m));
            let c = Estilo::de(ui.ctx()).c;
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.;
                ui.add(Gel::chico("Copiar invitación"));
                ui.add(Blanco::nuevo("Cambiar enlace"));
            });
            parrafo(
                ui,
                "Quien tenga este enlace entra sin tocar, mientras tu burbuja siga abierta.",
                Peso::Normal,
                letra::DETALLE,
                c.suave,
            );
        },
    );
    m.hojas = hojas;
    cubrir(ui);
}

/// Lo que una hoja puede llevar de más: flecha para volver, botones que no se desplazan, y un final que hay que ver.
fn partes(ui: &mut Ui, fondo: &Fondo, m: &mut Memoria) {
    casa(ui, fondo, m);
    let ctx = ui.ctx().clone();
    match m.cuadro {
        4 => m.hojas.abrir(&ctx, 0, Rect::ZERO),
        5 => m.hojas.preguntar(&ctx, 1),
        _ => {}
    }
    let mut hojas = std::mem::take(&mut m.hojas);
    hojas.mostrar(
        &ctx,
        |_| Pagina {
            titulo: "Invitar".into(),
            cerrar: "Cerrar".into(),
            pie: Some(BOTONES),
            volver: Some("Volver".into()),
            hasta_el_final: Some("Ver a todos".into()),
            ..Pagina::default()
        },
        |ui, _, parte| match parte {
            Parte::Cabeza => {}
            Parte::Cuerpo => {
                lista(ui, |ui| renglones(ui, m));
                lista(ui, |ui| renglones(ui, m));
            }
            Parte::Pie { visto } => {
                ui.add(Gel::chico("Invitar").activo(visto));
                ui.add(Blanco::nuevo("Ahora no"));
            }
        },
    );
    m.hojas = hojas;
    cubrir(ui);
}

fn iconos_(ui: &mut Ui, _: &Fondo, _: &mut Memoria) {
    liso(ui);
    let c = Estilo::de(ui.ctx()).c;
    for (i, &ic) in Icono::TODOS.iter().enumerate() {
        let (x, y) = (60. + 112. * (i % 10) as f32, 60. + 150. * (i / 10) as f32);
        iconos::pintar(ui.painter(), ic, pos2(x, y), 64., iconos::TRAZO, c.honda);
        iconos::pintar(
            ui.painter(),
            ic,
            pos2(x - 16., y + 54.),
            24.,
            iconos::TRAZO,
            c.tinta,
        );
        iconos::pintar(ui.painter(), ic, pos2(x + 16., y + 54.), 20., 2., c.tinta);
        ui.painter().text(
            pos2(x, y + 82.),
            Align2::CENTER_CENTER,
            format!("{ic:?}"),
            Peso::Normal.id(15.),
            c.suave,
        );
    }
}

fn letras(ui: &mut Ui, _: &Fondo, _: &mut Memoria) {
    liso(ui);
    let c = Estilo::de(ui.ctx()).c;
    let entera = "Lucía tiene su burbuja abierta. ¿Agregar un juego? 1234 5678 90";
    let mut y = 36.;
    for (talla, peso) in [
        (15., Peso::Normal),
        (15., Peso::Media),
        (17., Peso::Normal),
        (17., Peso::Media),
        (17., Peso::Fuerte),
        (20., Peso::Normal),
        (20., Peso::Media),
        (26., Peso::Normal),
    ] {
        let muestra = if talla < 20. {
            entera
        } else {
            "Lucía tiene su burbuja abierta. 1234 5678"
        };
        for (x, color) in [(30., c.tinta), (620., c.suave)] {
            ui.painter().text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                muestra,
                peso.id(talla),
                color,
            );
        }
        y += talla * 1.9;
    }
    let mut hijo = ui.new_child(
        eframe::egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(pos2(30., y - 6.), vec2(552., 60.))),
    );
    numero(&mut hijo, "4821093755162048");
    // Centrado: la raya pasa por la mitad de las mayúsculas.
    for (i, talla) in [15., 17., 20., 26., 40.].into_iter().enumerate() {
        let caja = Rect::from_min_size(pos2(30. + 225. * i as f32, y + 90.), vec2(205., 66.));
        Vidrio {
            filo: (1., c.linea),
            ..Vidrio::liso(20., c.bruma)
        }
        .pintar(ui.painter(), &Estilo::de(ui.ctx()).vidriera, caja);
        ui.painter().hline(
            caja.x_range(),
            caja.center().y,
            (1., Color32::from_rgba_unmultiplied(255, 0, 80, 90)),
        );
        let g = renglon_de(ui.painter(), "HaHola", Peso::Normal, talla, c.tinta, 200.);
        poner(
            ui.painter(),
            caja.center(),
            Align2::CENTER_CENTER,
            g,
            talla,
            c.tinta,
        );
    }
    let texto = "Las computadoras se conectan directo: por eso es rápido. Tu dirección de internet (IP) no es pública y Burbuja no la enseña, pero quienes entran contigo podrían averiguarla. Lo delicado de tu PC queda cerrado.";
    let mut hijo = ui.new_child(
        eframe::egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(pos2(30., y + 190.), vec2(552., 200.))),
    );
    parrafo(&mut hijo, texto, Peso::Normal, letra::TEXTO, c.suave);
}
