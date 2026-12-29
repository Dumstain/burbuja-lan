//! Lo que hace falta antes de abrir Dolphin: qué versión es, qué juego se le enseña y con qué argumentos.
use std::{
    ffi::OsStr,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Seek, SeekFrom},
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Los archivos que Dolphin toma por juegos.
pub const EXTENSIONES: [&str; 13] = [
    "iso", "gcm", "rvz", "wia", "gcz", "ciso", "wbfs", "tgc", "nfs", "bin", "wad", "dol", "elf",
];

/// La versión que lleva escrita, como `2612` o `2612-106`. Se lee del archivo, sin abrirlo.
pub fn version(programa: &Path) -> Option<String> {
    const MARCA: &[u8] = b"Dolphin/";
    /// Pesa unos 30 MB; con Qt adentro, el doble.
    const TOPE: u64 = 300 << 20;
    let mut archivo = File::open(programa).ok()?.take(TOPE);
    let mut datos = Vec::new();
    loop {
        // Del trozo de antes se deja el final, por si la marca quedó partida en dos.
        datos.drain(..datos.len().saturating_sub(MARCA.len() + LARGO_VERSION));
        let mut trozo = archivo.by_ref().take(1 << 20);
        if trozo.read_to_end(&mut datos).ok()? == 0 {
            return None;
        }
        let mut marcas = (0..datos.len()).filter(|i| datos[*i..].starts_with(MARCA));
        if let Some(v) = marcas.find_map(|i| texto_de_version(&datos[i + MARCA.len()..])) {
            return Some(v);
        }
    }
}

const LARGO_VERSION: usize = 20;

/// Empieza en número, solo lleva letras, números, puntos y guiones, y el texto se acaba ahí.
fn texto_de_version(datos: &[u8]) -> Option<String> {
    let fin = datos.iter().take(LARGO_VERSION + 1).position(|b| *b == 0)?;
    let v = str::from_utf8(&datos[..fin]).ok()?;
    let vale = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    (v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(vale)).then(|| v.to_string())
}

/// La lista de juegos que ve Dolphin, solo por esa vez.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Juegos {
    pub carpeta: PathBuf,
    /// Con qué se reconoce ahí el juego de la persona.
    pub nombre: String,
}

/// Lo más que puede pesar un programa suelto. A la consola no le cabe tanto en la memoria.
const SUELTO: u64 = 256 << 20;
/// Lo más que mide una ruta en Windows, si no va completa y con «\\?\» adelante.
const RUTA: usize = 259;

/// Prepara la lista con el juego de la persona, y nada más. `carpeta` es de Burbuja: cada juego tiene ahí la suya, con un archivo que le
/// apunta.
///
/// A un programa suelto (`.dol`, `.elf`) no se le puede apuntar así: Dolphin compararía ese archivo en vez del programa, y en Windows
/// les enseñaría a los demás la carpeta de la persona. Ese se copia, siempre con el mismo nombre: Dolphin lo llama como a su archivo, y así
/// lo ven todos en la sala.
pub fn apuntar(juego: &Path, carpeta: &Path) -> io::Result<Juegos> {
    let no = |motivo| io::Error::new(io::ErrorKind::InvalidInput, motivo);
    // Dolphin corta en el «=» lo que se le da por argumento.
    if carpeta.to_str().is_none_or(|c| c.contains('=')) {
        return Err(no("la carpeta lleva un «=»"));
    }
    let archivo = juego.file_name().and_then(OsStr::to_str);
    let Some(archivo) = archivo.filter(|_| juego.is_absolute()) else {
        return Err(no("la ruta del juego no se puede escribir"));
    };
    let (_, tipo) = archivo.rsplit_once('.').unwrap_or_default();
    let tipo = tipo.to_ascii_lowercase();
    if !EXTENSIONES.contains(&tipo.as_str()) {
        return Err(no("no es un juego de GameCube ni de Wii"));
    }
    let ficha = fs::metadata(juego)?;
    if !ficha.is_file() {
        return Err(no("eso es una carpeta"));
    }
    let mut huella = DefaultHasher::new();
    (juego, ficha.len(), ficha.modified().ok()).hash(&mut huella);
    let poner = |archivo, datos: &[u8]| poner(carpeta, huella.finish(), archivo, datos);

    if matches!(tipo.as_str(), "dol" | "elf") {
        if juego.with_file_name("boot.bin").exists() {
            return Err(no("es de un disco sacado a una carpeta"));
        }
        if ficha.len() > SUELTO {
            return Err(no("pesa demasiado para ser un programa"));
        }
        return Ok(Juegos {
            carpeta: poner(&format!("juego.{tipo}"), &fs::read(juego)?)?,
            nombre: format!("juego.{tipo} (ID-juego)"),
        });
    }
    let larga = cfg!(windows) && juego.as_os_str().len() > RUTA;
    let ruta = match larga {
        true => fs::canonicalize(juego)?,
        false => juego.to_path_buf(),
    };
    let ruta = ruta.to_str();
    let titulo = cabeza(juego).as_ref().and_then(titulo);
    let titulo = titulo.unwrap_or_else(|| "Burbuja".into());
    let apunta = serde_json::json!({
        "type": "dolphin-game-mod-descriptor",
        "version": 1,
        "base-file": ruta.ok_or_else(|| no("la ruta del juego no se puede escribir"))?,
        "display-name": titulo,
    });
    Ok(Juegos {
        carpeta: poner("juego.json", apunta.to_string().as_bytes())?,
        nombre: format!("{titulo} ("),
    })
}

/// Deja un archivo en una carpeta para él solo, y dice cuál es. Dolphin recuerda qué había en cada ruta y no la vuelve a mirar: si el juego
/// cambia, le toca otra. Las de hoy y las de ayer se quedan, que puede seguir abierta la sala de alguna.
fn poner(carpeta: &Path, huella: u64, archivo: &str, datos: &[u8]) -> io::Result<PathBuf> {
    let hoy = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let hoy = hoy.unwrap_or_default().as_secs() / 86_400;
    let suya = carpeta.join(format!("juego-{hoy}-{huella:016x}"));
    fs::create_dir_all(&suya)?;
    let listo = suya.join(archivo);
    if !listo.exists() {
        // Dolphin no lo ve hasta que está completo.
        let parte = suya.join("parte");
        fs::write(&parte, datos)?;
        fs::rename(parte, listo)?;
    }
    for otra in fs::read_dir(carpeta)?.flatten() {
        let nombre = otra.file_name();
        let nombre = nombre.to_str().and_then(|n| n.strip_prefix("juego-"));
        let dia = nombre.and_then(|n| n.split_once('-')?.0.parse().ok());
        if dia.is_some_and(|dia: u64| dia + 1 < hoy) {
            // Si algo la tiene ocupada, otro día será.
            let _ = fs::remove_dir_all(otra.path());
        }
    }
    Ok(suya)
}

/// Lo que trae escrito un disco: es igual en cada copia de esa edición.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disco {
    /// Seis letras o números. La cuarta dice la región.
    pub id: String,
    /// Cuál es, si el juego trae varios. El primero es el 0.
    pub numero: u8,
    pub revision: u8,
    /// `None` si no va en letras sencillas.
    pub titulo: Option<String>,
}

/// `None` si es un programa suelto, o de los que van comprimidos y no se pueden leer aquí: es que no se sabe.
pub fn disco(juego: &Path) -> Option<Disco> {
    let cabeza = cabeza(juego)?;
    let id = str::from_utf8(&cabeza[..6]).ok()?;
    let vale = id.chars().all(|c| c.is_ascii_alphanumeric());
    vale.then(|| Disco {
        id: id.into(),
        numero: cabeza[6],
        revision: cabeza[7],
        titulo: titulo(&cabeza),
    })
}

/// Con esa versión se puede creer en [`crate::Juego::Bien`]. Hasta la 2603a, Dolphin lo dice de todos.
pub fn compara_bien(version: &str) -> bool {
    let numero = version.get(..4).and_then(|v| v.parse::<u16>().ok());
    numero.is_some_and(|n| n > 2603)
}

/// Donde empieza el disco, en los archivos que lo llevan sin comprimir.
fn cabeza(juego: &Path) -> Option<[u8; 0x80]> {
    const GAMECUBE: [u8; 4] = [0xc2, 0x33, 0x9f, 0x3d];
    const WII: [u8; 4] = [0x5d, 0x1c, 0x9e, 0xa3];
    let mut archivo = File::open(juego).ok()?;
    // En ISO y GCM, en RVZ y WIA, en WBFS y en CISO.
    [0, 0x58, 0x200, 0x8000].into_iter().find_map(|donde| {
        let mut cabeza = [0; 0x80];
        archivo.seek(SeekFrom::Start(donde)).ok()?;
        archivo.read_exact(&mut cabeza).ok()?;
        (cabeza[0x18..0x1c] == WII || cabeza[0x1c..0x20] == GAMECUBE).then_some(cabeza)
    })
}

/// El título que trae escrito: es lo que todos ven en la sala. El nombre del archivo es cosa de la persona.
fn titulo(cabeza: &[u8; 0x80]) -> Option<String> {
    let letras = cabeza[0x20..].split(|b| *b == 0).next()?;
    let texto = str::from_utf8(letras).ok()?.trim();
    let vale = |c: char| c.is_ascii_graphic() || c == ' ';
    (!texto.is_empty() && texto.chars().all(vale)).then(|| texto.to_string())
}

/// Va en las dos PC. La sala es para la burbuja: que Dolphin no la anuncie en internet ni en Discord, donde pondría la dirección pública,
/// ni abra puertos en el módem. Que no ofrezca actualizarse justo antes de jugar, porque todos necesitan la misma versión, ni
/// pregunte si puede mandar estadísticas. Y que un efecto nuevo no trabe la partida.
const SIEMPRE: [&str; 7] = [
    "Dolphin.NetPlay.TraversalChoice=direct",
    "Dolphin.NetPlay.UseIndex=False",
    "Dolphin.NetPlay.UseUPNP=False",
    "Dolphin.General.UseDiscordPresence=False",
    "Dolphin.Analytics.PermissionAsked=True",
    "Dolphin.AutoUpdate.UpdateTrack=",
    "Graphics.Settings.ShaderCompilationMode=2",
];

/// Lo que hay que agregarle al ambiente con que se abre, en Linux: sin esto Qt no deja leer sus ventanas, salvo que la persona use un
/// lector de pantalla.
pub const AMBIENTE: (&str, &str) = ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1");

/// Con qué se abre el Dolphin de quien aloja. Es solo por esa vez: los ajustes de la persona se quedan como estaban, salvo que en ese Dolphin
/// cambie alguno de estos. Si agrega o quita una carpeta de juegos, su lista de siempre se queda solo con lo que ve ahí; y si cambia algo en
/// la sala, se le quedan también este retraso y este modo de red.
pub fn para_alojar(yo: &str, puerto: u16, bufer: u32, juegos: &Juegos) -> Vec<String> {
    let suyos = [
        format!("Dolphin.NetPlay.HostPort={puerto}"),
        format!("Dolphin.NetPlay.BufferSize={bufer}"),
        "Dolphin.NetPlay.NetworkMode=fixeddelay".into(),
    ];
    argumentos(yo, Some(juegos), suyos)
}

/// Con qué se abre el de quien entra. Sin `juegos`, Dolphin busca el juego en la lista de siempre de la persona.
pub fn para_entrar(
    yo: &str,
    anfitrion: Ipv4Addr,
    puerto: u16,
    juegos: Option<&Juegos>,
) -> Vec<String> {
    let suyos = [
        format!("Dolphin.NetPlay.Address={anfitrion}"),
        format!("Dolphin.NetPlay.ConnectPort={puerto}"),
    ];
    argumentos(yo, juegos, suyos)
}

fn argumentos(
    yo: &str,
    juegos: Option<&Juegos>,
    suyos: impl IntoIterator<Item = String>,
) -> Vec<String> {
    // Un apodo no puede pasar de 30 letras, y Dolphin lo corta en el «=».
    let vale = |c: &char| *c != '=' && !c.is_control();
    let apodo: String = yo.chars().filter(vale).take(30).collect();
    let mut ajustes: Vec<String> = SIEMPRE.map(Into::into).into();
    ajustes.push(format!("Dolphin.NetPlay.Nickname={apodo}"));
    if let Some(j) = juegos {
        ajustes.push("Dolphin.General.ISOPaths=1".into());
        ajustes.push(format!("Dolphin.General.ISOPath0={}", j.carpeta.display()));
    }
    ajustes.extend(suyos);
    ajustes.into_iter().flat_map(|a| ["-C".into(), a]).collect()
}

/// El retraso («Búfer») de la sala, para que a nadie le lleguen tarde los botones de los demás. `ms` es lo que hay de quien aloja a
/// cada invitado. Lo que aprieta un invitado pasa por quien aloja antes de llegarle a otro: si son varios, cuentan juntos los
/// dos que estén más lejos.
pub fn bufer(ms: &[u32]) -> u32 {
    let mut ms: Vec<u32> = ms.iter().map(|m| *m.min(&9_999)).collect();
    ms.sort_unstable();
    let camino: u32 = ms.iter().rev().take(2).sum();
    // Uno por cada 15 ms y uno de margen. Menos de 5 no se nota; más de 99 Dolphin no lo acepta.
    (camino.div_ceil(15) + 1).clamp(5, 99)
}

/// Lo que tarda en verse el botón propio con ese retraso. Medido con la 2612: 8.4 ms por cada número, y 8 más.
pub fn tarda(bufer: u32) -> Duration {
    Duration::from_micros(8_000 + 8_400 * u64::from(bufer))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{Carpeta, basura};

    #[test]
    fn lee_la_version_sin_abrirlo() {
        let c = Carpeta::nueva("version");
        let con = |texto: &[u8]| {
            let relleno = basura(7, 300);
            c.escribir("Dolphin.exe", &[&relleno, texto, &relleno].concat())
        };
        for (dentro, sale) in [
            (&b"Dolphin/2612\0"[..], Some("2612")),
            (b"Dolphin/2612-106\0", Some("2612-106")),
            (b"Dolphin/5.0-21449\0", Some("5.0-21449")),
            (b"Dolphin/2603a\0", Some("2603a")),
            // Otras cosas que empiezan igual no son la versión.
            (
                b"Dolphin/User\0 Dolphin/%s\0Dolphin/1 x\0Dolphin/2609\0",
                Some("2609"),
            ),
            (b"Dolphin/123456789012345678901\0", None),
            (b"Dolphin 2612\0", None),
        ] {
            assert_eq!(version(&con(dentro)).as_deref(), sale);
        }
        assert_eq!(version(&c.ruta.join("no-hay.exe")), None);
        // La marca, partida entre dos trozos de lectura, y otra más allá de los primeros.
        for corrida in [(1 << 20) - 20, (1 << 20) - 9, (1 << 20) - 3, (3 << 20) + 5] {
            let datos = [&vec![b'D'; corrida][..], b"Dolphin/2612\0"].concat();
            let programa = c.escribir("Dolphin.exe", &datos);
            assert_eq!(version(&programa).as_deref(), Some("2612"), "{corrida}");
        }
    }

    /// `DOLPHIN` es la carpeta de uno de verdad, y `VERSION`, cuál es.
    #[test]
    #[ignore = "necesita un Dolphin"]
    fn lee_la_version_de_uno_de_verdad() {
        let carpeta = PathBuf::from(std::env::var_os("DOLPHIN").unwrap());
        let es = std::env::var("VERSION").unwrap();
        assert_eq!(version(&carpeta.join("Dolphin.exe")), Some(es));
    }

    /// Un disco de mentira: solo su cabeza, con la marca de GameCube.
    fn disco_falso(titulo: &[u8], donde: usize) -> Vec<u8> {
        let mut v = vec![0; donde + 0x200];
        v[donde..donde + 6].copy_from_slice(b"DBUEBL");
        v[donde + 0x1c..donde + 0x20].copy_from_slice(&[0xc2, 0x33, 0x9f, 0x3d]);
        v[donde + 0x20..donde + 0x20 + titulo.len()].copy_from_slice(titulo);
        v
    }

    /// Lo que hay en una carpeta, en orden.
    fn hay(carpeta: &Path) -> Vec<String> {
        let dentro = fs::read_dir(carpeta).into_iter().flatten().flatten();
        let mut hay: Vec<String> = dentro
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        hay.sort();
        hay
    }

    fn apunta(juegos: &Juegos) -> serde_json::Value {
        assert_eq!(hay(&juegos.carpeta), ["juego.json"]);
        let datos = fs::read(juegos.carpeta.join("juego.json")).unwrap();
        serde_json::from_slice(&datos).unwrap()
    }

    #[test]
    fn apunta_al_juego_de_la_persona() {
        let c = Carpeta::nueva("apuntar");
        let suya = c.ruta.join("Burbuja/dolphin");
        let uno = c.escribir("Los míos/Prueba ñ.iso", &disco_falso(b"PRUEBA DE RED", 0));
        let juegos = apuntar(&uno, &suya).unwrap();
        assert_eq!(juegos.nombre, "PRUEBA DE RED (");
        assert_eq!(
            apunta(&juegos),
            serde_json::json!({
                "type": "dolphin-game-mod-descriptor", "version": 1,
                "base-file": uno.to_str().unwrap(), "display-name": "PRUEBA DE RED",
            })
        );
        // El mismo juego, la misma carpeta. Otro, u otro adentro del mismo archivo, la suya: Dolphin recuerda lo que había en cada una, y puede
        // seguir abierto con la primera.
        assert_eq!(apuntar(&uno, &suya).unwrap(), juegos);
        let otro = c.escribir("Los míos/otro.rvz", &disco_falso(b"OTRO", 0x58));
        let segundo = apuntar(&otro, &suya).unwrap();
        assert_eq!(segundo.nombre, "OTRO (");
        c.escribir("Los míos/otro.rvz", &disco_falso(b"UN TERCERO", 0x59));
        let tercero = apuntar(&otro, &suya).unwrap();
        assert_eq!(tercero.nombre, "Burbuja (");
        for j in [&juegos, &segundo, &tercero] {
            apunta(j);
        }
        assert_eq!(hay(&suya).len(), 3);
    }

    #[test]
    fn quita_las_carpetas_de_hace_dias() {
        let c = Carpeta::nueva("viejas");
        let suya = c.ruta.join("Burbuja");
        let uno = c.escribir("uno.iso", b"x");
        let juegos = apuntar(&uno, &suya).unwrap();
        let hoy = juegos.carpeta.file_name().unwrap().to_str().unwrap();
        let dia: u64 = hoy.split('-').nth(1).unwrap().parse().unwrap();
        let ayer: &str = &format!("juego-{}-0123456789abcdef", dia - 1);
        let vieja = "juego-1-0123456789abcdef";
        for una in [ayer, vieja, "juego-de-mesa", "notas"] {
            c.escribir(&format!("Burbuja/{una}/juego.json"), b"{}");
        }
        apuntar(&uno, &suya).unwrap();
        assert_eq!(hay(&suya), [ayer, hoy, "juego-de-mesa", "notas"]);
    }

    /// Un antivirus, o quien haga respaldos, puede tenerla abierta.
    #[cfg(windows)]
    #[test]
    fn una_vieja_que_no_se_deja_borrar_no_estorba() {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
        const SOLO_LEER: u32 = 1;
        let c = Carpeta::nueva("ocupada");
        let vieja = c.escribir("Burbuja/juego-1-0123456789abcdef/juego.json", b"{}");
        let mut abrir = OpenOptions::new();
        let abierta = abrir.read(true).share_mode(SOLO_LEER).open(&vieja);
        let juego = c.escribir("uno.iso", b"x");
        apuntar(&juego, &c.ruta.join("Burbuja")).unwrap();
        assert!(vieja.exists());
        drop(abierta.unwrap());
    }

    /// Windows no abre una ruta de más de 259 letras si no se le escribe completa.
    #[cfg(windows)]
    #[test]
    fn apunta_a_una_ruta_larga() {
        let c = Carpeta::nueva("larga");
        let honda = ["muy-honda"; 30].join("/");
        let juego = c.escribir(&format!("{honda}/uno.iso"), &disco_falso(b"UNO", 0));
        let juegos = apuntar(&juego, &c.ruta.join("Burbuja")).unwrap();
        assert_eq!(juegos.nombre, "UNO (");
        let ruta = apunta(&juegos)["base-file"].as_str().unwrap().to_string();
        assert!(ruta.starts_with(r"\\?\"), "{ruta}");
        assert!(ruta.ends_with(r"\muy-honda\uno.iso") && !ruta.contains('/'));
    }

    #[test]
    fn el_titulo_sale_del_disco_y_no_del_archivo() {
        let c = Carpeta::nueva("titulo");
        for (dentro, sale) in [
            (disco_falso(b"Uno", 0), Some("Uno")),
            (disco_falso(b"Dos", 0x58), Some("Dos")),
            (disco_falso(b"Tres", 0x200), Some("Tres")),
            (disco_falso(b"Cuatro", 0x8000), Some("Cuatro")),
            (disco_falso(b"", 0), None),
            (disco_falso(&[0x83, 0x7d, 0x83, 0x8a], 0), None),
            (disco_falso(b"con\nsalto", 0), None),
            (vec![0; 0x9000], None),
            (vec![1; 10], None),
        ] {
            let ruta = c.escribir("Mi nombre completo.iso", &dentro);
            let leido = cabeza(&ruta).as_ref().and_then(titulo);
            assert_eq!(leido.as_deref(), sale);
        }
    }

    #[test]
    fn que_disco_es_sin_abrirlo() {
        let c = Carpeta::nueva("disco");
        for donde in [0, 0x58, 0x200, 0x8000] {
            let mut dentro = disco_falso(b"Uno", donde);
            (dentro[donde + 6], dentro[donde + 7]) = (1, 2);
            let esperado = Disco {
                id: "DBUEBL".into(),
                numero: 1,
                revision: 2,
                titulo: Some("Uno".into()),
            };
            assert_eq!(disco(&c.escribir("a.iso", &dentro)), Some(esperado));
        }
        let mut raro = disco_falso(b"Uno", 0);
        raro[2] = b'\n';
        for nada in [raro, basura(3, 0x9000), vec![]] {
            assert_eq!(disco(&c.escribir("b.gcz", &nada)), None);
        }
        assert_eq!(disco(&c.ruta.join("no-hay.iso")), None);
    }

    #[test]
    fn desde_cual_se_le_cree_a_dolphin() {
        for (version, si) in [
            ("2606a", true),
            ("2612", true),
            ("2612-106", true),
            ("2603a", false),
            ("2603-40", false),
            ("2407", false),
            ("5.0-21449", false),
            ("", false),
            ("ñandú", false),
        ] {
            assert_eq!(compara_bien(version), si, "{version}");
        }
    }

    /// En su lugar no sirve: Dolphin le cambia el nombre si ve un meta.xml al lado, y no se entera si le ponen otro encima.
    #[test]
    fn un_programa_suelto_se_copia() {
        let c = Carpeta::nueva("suelto");
        let suya = c.ruta.join("Burbuja");
        let dol = c.escribir("mods/mi.launcher.DOL", b"uno");
        c.escribir("mods/meta.xml", b"<app/>");
        let juegos = apuntar(&dol, &suya).unwrap();
        // Cómo se llama su archivo no lo ve nadie más.
        assert_eq!(juegos.nombre, "juego.dol (ID-juego)");
        assert_eq!(hay(&juegos.carpeta), ["juego.dol"]);
        assert_eq!(fs::read(juegos.carpeta.join("juego.dol")).unwrap(), b"uno");
        assert_eq!(apuntar(&dol, &suya).unwrap(), juegos);
        c.escribir("mods/mi.launcher.DOL", b"otro");
        let nuevo = apuntar(&dol, &suya).unwrap();
        assert_ne!(nuevo.carpeta, juegos.carpeta);
        assert_eq!(fs::read(nuevo.carpeta.join("juego.dol")).unwrap(), b"otro");
    }

    #[test]
    fn no_apunta_a_lo_que_no_sirve() {
        let c = Carpeta::nueva("apuntar-no");
        let suya = c.ruta.join("Burbuja");
        // El programa de un disco sacado a una carpeta no es nada sin lo demás.
        c.escribir("disco/sys/boot.bin", b"x");
        for malo in [
            c.escribir("fotos.zip", b"x"),
            c.escribir("sin extension", b"x"),
            c.ruta.join("ya-no-esta.iso"),
            PathBuf::from("relativo.iso"),
            c.escribir("disco/sys/main.dol", b"x"),
        ] {
            assert!(apuntar(&malo, &suya).is_err(), "{}", malo.display());
        }
        for bueno in ["a=b/x.iso", "a=b/x.dol"] {
            let bueno = c.escribir(bueno, b"x");
            assert!(apuntar(&bueno, &suya).is_ok(), "esa no es la que se le da");
            assert!(apuntar(&bueno, &c.ruta.join("a=b")).is_err());
        }
    }

    #[test]
    fn los_argumentos_de_cada_lado() {
        let juegos = Juegos {
            carpeta: "dolphin".into(),
            nombre: "X (".into(),
        };
        let aloja = para_alojar("José = Ñandú", 2626, 8, &juegos);
        let entra = para_entrar("Beto", Ipv4Addr::new(10, 77, 1, 2), 2626, None);
        for todos in [&aloja, &entra] {
            assert!(todos.len() <= 64, "más no los pasa `juegos::abrir`");
            for par in todos.chunks(2) {
                assert_eq!(par[0], "-C");
                assert_eq!(par[1].matches('=').count(), 1, "{}", par[1]);
            }
            for siempre in SIEMPRE {
                assert!(todos.iter().any(|a| a == siempre), "{siempre}");
            }
        }
        let tiene = |todos: &[String], cual: &str| todos.iter().any(|a| a == cual);
        assert!(tiene(&aloja, "Dolphin.NetPlay.Nickname=José  Ñandú"));
        assert!(tiene(&aloja, "Dolphin.NetPlay.HostPort=2626"));
        assert!(tiene(&aloja, "Dolphin.NetPlay.BufferSize=8"));
        assert!(tiene(&aloja, "Dolphin.General.ISOPath0=dolphin"));
        assert!(tiene(&entra, "Dolphin.NetPlay.Address=10.77.1.2"));
        assert!(tiene(&entra, "Dolphin.NetPlay.ConnectPort=2626"));
        assert!(!entra.iter().any(|a| a.contains("ISOPath")));
        let largo = para_entrar(&"ñ".repeat(40), Ipv4Addr::LOCALHOST, 1, None);
        let apodo = format!("Dolphin.NetPlay.Nickname={}", "ñ".repeat(30));
        assert!(tiene(&largo, &apodo));
    }

    #[test]
    fn el_retraso_segun_la_distancia() {
        // Los de la tabla de la decisión, y lo que se midió con tres personas.
        for (ms, sale) in [
            (&[][..], 5),
            (&[0], 5),
            (&[20], 5),
            (&[60], 5),
            (&[61], 6),
            (&[100], 8),
            (&[314], 22),
            (&[100, 100], 15),
            (&[60, 150], 15),
            (&[150, 60, 20, 5], 15),
            (&[150, 150], 21),
            (&[u32::MAX, u32::MAX], 99),
        ] {
            assert_eq!(bufer(ms), sale, "{ms:?}");
        }
        // En centésimas de segundo, como se le dice a la persona.
        for (bufer, sale) in [(5, 5), (8, 8), (22, 19)] {
            assert_eq!((tarda(bufer).as_millis() + 5) / 10, sale);
        }
    }
}
