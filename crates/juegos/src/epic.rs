//! Los juegos instalados de Epic, según los manifiestos `.item` de su lanzador.
use crate::{Abrir, Juego, Origen, abrir::enlace_valido, leer_acotado, nombre};
use serde::Deserialize;
use std::path::{Component, Path, PathBuf};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
struct Manifiesto {
    display_name: String,
    install_location: String,
    launch_executable: String,
    app_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    main_game_app_name: String,
    app_categories: Vec<String>,
    #[serde(rename = "bIsIncompleteInstall")]
    incompleto: bool,
}

/// Solo existe en Windows: en Linux no hay lanzador oficial de Epic.
pub fn carpeta_de_manifiestos() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let datos = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| r"C:\ProgramData".into());
    Some(datos.join(r"Epic\EpicGamesLauncher\Data\Manifests"))
}

pub fn buscar(manifiestos: &Path) -> Vec<Juego> {
    let entradas = std::fs::read_dir(manifiestos)
        .into_iter()
        .flatten()
        .flatten()
        .take(4000);
    entradas
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("item"))
        })
        .filter_map(|e| juego(&e.path()))
        .collect()
}

fn juego(ruta: &Path) -> Option<Juego> {
    let m: Manifiesto = serde_json::from_slice(&leer_acotado(ruta, 1 << 20)?).ok()?;
    // Los añadidos descargables apuntan a otro juego; el motor gráfico y sus piezas no llevan la categoría «games».
    let anadido = !m.main_game_app_name.is_empty() && m.main_game_app_name != m.app_name;
    let es_juego = m.app_categories.is_empty() || m.app_categories.iter().any(|c| c == "games");
    let carpeta = PathBuf::from(&m.install_location);
    if m.incompleto
        || anadido
        || !es_juego
        || !carpeta.is_absolute()
        || !carpeta.is_dir()
        || m.app_name.is_empty()
    {
        return None;
    }
    let quien = if m.catalog_namespace.is_empty() || m.catalog_item_id.is_empty() {
        m.app_name.clone()
    } else {
        format!(
            "{}%3A{}%3A{}",
            m.catalog_namespace, m.catalog_item_id, m.app_name
        )
    };
    let enlace = format!("com.epicgames.launcher://apps/{quien}?action=launch&silent=true");
    if !enlace_valido(&enlace) {
        return None;
    }
    let relativo = Path::new(&m.launch_executable);
    let dentro = relativo
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    let programa = Some(carpeta.join(relativo)).filter(|p| dentro && p.is_file());
    Some(Juego {
        id: format!("epic:{}", m.app_name),
        nombre: nombre::limpio(&m.display_name)?,
        origen: Origen::Epic,
        abrir: Abrir::Enlace(enlace),
        carpeta: Some(carpeta),
        programa,
        steam: None,
        portada: None,
        icono: None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::Carpeta;
    use serde_json::json;

    #[test]
    fn lee_manifiestos_y_descarta_lo_demas() {
        let c = Carpeta::nueva("epic");
        let instalado = c.ruta.join("Juego");
        c.escribir("Juego/bin/juego.exe", b"MZ");
        let base = json!({
            "DisplayName": "Mi Juego", "InstallLocation": instalado, "LaunchExecutable": "bin/juego.exe",
            "AppName": "Codigo", "CatalogNamespace": "ns", "CatalogItemId": "cosa", "MainGameAppName": "Codigo",
            "AppCategories": ["public", "games", "applications"], "bIsIncompleteInstall": false
        });
        let variante = |archivo: &str, cambios: serde_json::Value| {
            let mut m = base.clone();
            m.as_object_mut()
                .unwrap()
                .extend(cambios.as_object().unwrap().clone());
            c.escribir(&format!("m/{archivo}"), m.to_string().as_bytes());
        };
        variante("bueno.item", json!({}));
        variante("añadido.item", json!({"AppName": "Extra"}));
        variante(
            "motor.item",
            json!({"AppName": "UE", "MainGameAppName": "UE", "AppCategories": ["engines"]}),
        );
        variante(
            "a-medias.item",
            json!({"AppName": "B", "MainGameAppName": "B", "bIsIncompleteInstall": true}),
        );
        variante(
            "sin-carpeta.item",
            json!({"AppName": "C", "MainGameAppName": "C", "InstallLocation": "Z:/no/existe"}),
        );
        variante(
            "enlace-raro.item",
            json!({"AppName": "D&x=1", "MainGameAppName": "D&x=1"}),
        );
        variante("tipos-raros.item", json!({"AppName": 7}));
        variante("otro.json", json!({"AppName": "E", "MainGameAppName": "E"}));
        c.escribir("m/basura.item", &crate::apoyo::basura(2, 500));

        let juegos = buscar(&c.ruta.join("m"));
        assert_eq!(juegos.len(), 1);
        let j = &juegos[0];
        assert_eq!(
            (j.id.as_str(), j.nombre.as_str()),
            ("epic:Codigo", "Mi Juego")
        );
        assert_eq!(
            j.abrir,
            Abrir::Enlace(
                "com.epicgames.launcher://apps/ns%3Acosa%3ACodigo?action=launch&silent=true".into()
            )
        );
        assert!(j.programa.as_deref().unwrap().is_file());

        // Un ejecutable que se sale de la carpeta del juego no se toma.
        variante(
            "bueno.item",
            json!({"LaunchExecutable": "../Juego/bin/juego.exe"}),
        );
        assert_eq!(buscar(&c.ruta.join("m"))[0].programa, None);
        assert!(buscar(&c.ruta.join("no-hay")).is_empty());
    }
}
