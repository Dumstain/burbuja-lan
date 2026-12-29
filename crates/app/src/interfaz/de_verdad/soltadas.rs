//! Varias cápsulas soltadas de corrido, con el motor de verdad: él solo recuerda la última que miró.
use super::*;
use std::path::{Path, PathBuf};

/// Copias del mismo ejemplo con otro nombre, sin comprimir.
fn copias(carpeta: &Carpeta, cuales: &[&str]) -> Vec<PathBuf> {
    let ejemplo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../capsulas/ejemplos/hello");
    let ficha = std::fs::read_to_string(ejemplo.join("capsule.toml")).unwrap();
    let guion = std::fs::read(ejemplo.join("server.js")).unwrap();
    let copia = |id: &&str| {
        let c = carpeta.ruta().join(format!("{id}.burbuja"));
        std::fs::create_dir_all(&c).unwrap();
        let suya = ficha.replace("\"hello\"", &format!("\"{id}\""));
        std::fs::write(c.join("capsule.toml"), suya).unwrap();
        std::fs::write(c.join("server.js"), &guion).unwrap();
        c
    };
    cuales.iter().map(copia).collect()
}

pub fn tiene(m: &Mesa, id: &str) -> bool {
    m.estado().capsulas.iter().any(|c| c.id == id)
}

impl Mesas {
    /// Sale la pregunta por esa, y se puede contestar.
    #[track_caller]
    fn pregunta_por(&mut self, ruta: &Path) {
        self.espera(ANA, &format!("la pregunta de {ruta:?}"), |m| {
            let puesta = (m.i.memoria.por_instalar.as_ref()).and_then(|p| p.ruta());
            m.hoja() == Some(Hoja::InstalarCapsula) && puesta.is_some_and(|p| p == ruta)
        });
        self.pasar(Duration::from_millis(700));
    }
    /// Recién instalada se abre su hoja, con las demás debajo. Las cierra.
    #[track_caller]
    pub fn dejar_la_instalada(&mut self, i: usize) {
        self.espera(i, "verla de cerca", |m| m.hoja() == Some(Hoja::UnaCapsula));
        self[i].tecla(Key::Escape);
        self.espera(i, "ver las demás", |m| m.hoja() == Some(Hoja::Juegos));
        self.cerrar_hoja(i);
    }
}

#[test]
fn dos_seguidas_se_preguntan_y_se_instalan_las_dos() {
    if lienzo::se_salta() {
        return;
    }
    let (_mundo, mut m) = Mundo::nuevo("dos-capsulas", vec![("Ana", Pc::default())]);
    let carpeta = Carpeta::nueva("dos-capsulas");
    let rutas = copias(&carpeta, &["una", "otra"]);
    let t = m[ANA].t();
    m[ANA].soltar(&rutas[..1]);
    m.pregunta_por(&rutas[0]);
    m[ANA].soltar(&rutas[1..]);
    m.pasar(Duration::from_millis(500));
    // La puesta sigue puesta, y vale.
    m.pregunta_por(&rutas[0]);
    m.tocar(ANA, t.instalar);
    m.pregunta_por(&rutas[1]);
    assert!(tiene(&m[ANA], "una") && !tiene(&m[ANA], "otra"));
    m.tocar(ANA, t.instalar);
    m.espera(ANA, "tener las dos", |m| tiene(m, "otra"));
    m.dejar_la_instalada(ANA);
    m.todo_en_calma("con las dos instaladas");
    m[ANA].motor.apagar();
}

#[test]
fn tres_de_golpe_van_en_orden_y_si_una_ya_no_esta_sigue_la_fila() {
    if lienzo::se_salta() {
        return;
    }
    let (_mundo, mut m) = Mundo::nuevo("tres-capsulas", vec![("Ana", Pc::default())]);
    let carpeta = Carpeta::nueva("tres-capsulas");
    let rutas = copias(&carpeta, &["una", "otra", "la-tercera"]);
    let t = m[ANA].t();
    m[ANA].soltar(&rutas);
    m.pregunta_por(&rutas[0]);
    m.tocar(ANA, t.instalar);
    m.pregunta_por(&rutas[1]);
    m.tocar(ANA, t.ahora_no);
    m.pregunta_por(&rutas[2]);
    assert!(!m[ANA].sonidos.contains(&Sonido::Error));
    assert!(tiene(&m[ANA], "una") && !tiene(&m[ANA], "otra"));

    // Otra vez la segunda y otra más, y a la segunda se le quita su archivo antes de que le toque.
    let mas = copias(&carpeta, &["la-cuarta"]);
    m[ANA].soltar(&[rutas[1].clone(), mas[0].clone()]);
    std::fs::remove_dir_all(&rutas[1]).unwrap();
    m.tocar(ANA, t.instalar);
    m.pregunta_por(&mas[0]);
    assert!(m[ANA].sonidos.contains(&Sonido::Error), "se dice");
    assert!(tiene(&m[ANA], "la-tercera") && !tiene(&m[ANA], "otra"));
    m.tocar(ANA, t.instalar);
    m.espera(ANA, "tener la cuarta", |m| tiene(m, "la-cuarta"));
    m[ANA].motor.apagar();
}
