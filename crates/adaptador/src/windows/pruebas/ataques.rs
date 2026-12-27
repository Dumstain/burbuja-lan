//! Lo que intentaría otro programa de la misma persona, de un lado y del otro de la tubería.
use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn un_intruso_que_llega_primero_se_queda_fuera() {
    let (cuenta, mut oye) = unbounded_channel();
    let lanzar = move |args: &[&str]| {
        let intruso = tubo::Tubo::conectar(args[0]).unwrap(); // desde este proceso: otro PID
        std::thread::spawn(move || {
            // Hace lo peor que puede: dar por lista una tarjeta que no existe.
            let mut m = intruso.mano(&[]).unwrap();
            let mut b = vec![];
            Noticia::Lista.poner_en(&mut b);
            let _ = m.escribir(&b);
            let _ = cuenta.send(m.leer(&mut [0; 64]).is_err());
        });
        std::thread::sleep(Duration::from_millis(100));
        lanzador(None)(args)
    };
    let t = abrir_con(config(), unbounded_channel().0, lanzar)
        .await
        .unwrap();
    assert_eq!(
        oye.recv().await,
        Some(true),
        "al intruso se le corta sin decirle nada"
    );
    assert_eq!(
        datos(&sale(&t).await),
        b"[224.0.2.60]",
        "contesta el ayudante verdadero"
    );
    t.cerrar().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn el_mismo_programa_en_otra_ruta_no_vale() {
    let copia = std::env::temp_dir().join(format!(
        "burbuja-adaptador-copia-{}.exe",
        std::process::id()
    ));
    fs::copy(std::env::current_exe().unwrap(), &copia).unwrap();
    // El ayudante copiado no reconoce a su app…
    let nombre = tubo::nombre_al_azar().unwrap();
    let servidor = tubo::crear(&nombre).unwrap();
    let p: OwnedHandle = hijo(
        copia.clone(),
        "proceso_ayudante",
        &format!("{nombre} {}", std::process::id()),
        None,
    )
    .into();
    servidor.connect().await.unwrap();
    // …ni la app a él, aunque el PID sea el que lanzó.
    assert!(!quien::es_el_hijo(servidor.as_raw_handle(), &p));
    assert_eq!(
        timeout(Duration::from_secs(10), que_termine(&p)).await,
        Ok(Codigo::AppAjena as u32)
    );
    drop(p);
    fs::remove_file(copia).unwrap();
}

/// El programa suele estar en Descargas, y ahí cualquiera deja una DLL con el nombre de una de Windows. Si se usara la
/// plantada, que no es ni un programa, este ejecutable no abriría.
#[test]
fn no_carga_las_dll_que_le_dejen_al_lado() {
    let c = std::env::temp_dir().join(format!("burbuja-adaptador-dll-{}", std::process::id()));
    fs::create_dir_all(&c).unwrap();
    let copia = c.join("Burbuja-LAN.exe");
    fs::copy(std::env::current_exe().unwrap(), &copia).unwrap();
    for dll in [
        "iphlpapi",
        "VCRUNTIME140",
        "bcryptprimitives",
        "ole32",
        "ntdll",
    ] {
        fs::write(c.join(format!("{dll}.dll")), b"MZ plantada").unwrap();
    }
    let abrio = Command::new(&copia)
        .arg("--list")
        .stdout(Stdio::null())
        .status();
    fs::remove_dir_all(c).unwrap();
    assert!(abrio.unwrap().success(), "cargó una DLL de su carpeta");
}

#[test]
fn sin_enlazar_seguro_no_se_piden_permisos() {
    assert!(quien::enlazado_seguro(), "lo pone build.rs");
}

/// Lo que haría un programa malicioso al ver que Burbuja pide permiso.
#[test]
fn nadie_cambia_el_ejecutable_mientras_se_pide_permiso() {
    let c = std::env::temp_dir().join(format!("burbuja-adaptador-fijo-{}", std::process::id()));
    fs::create_dir_all(&c).unwrap();
    let (copia, otra) = (c.join("Burbuja-LAN.exe"), c.join("vieja.exe"));
    fs::copy(std::env::current_exe().unwrap(), &copia).unwrap();
    let fijo = quien::fijar(&copia).unwrap();
    assert!(fs::rename(&copia, &otra).is_err());
    assert!(fs::write(&copia, b"otro").is_err());
    assert!(fs::remove_file(&copia).is_err());
    assert!(fs::rename(&c, c.with_extension("movida")).is_err());
    // Y así, fijo, Windows sí lo abre. Es el mismo camino que con permisos, sin pedirlos.
    let p = quien::lanzar("open", &copia, &["--list"]).unwrap();
    let limite = Instant::now() + Duration::from_secs(20);
    let codigo = loop {
        match quien::codigo_de_salida(&p) {
            None if Instant::now() < limite => std::thread::sleep(Duration::from_millis(20)),
            c => break c,
        }
    };
    assert_eq!(codigo, Some(0));
    drop(fijo);
    fs::rename(&copia, &otra).unwrap();
    assert!(quien::lanzar("open", &copia, &["--list"]).is_err());
    let _ = fs::remove_dir_all(c);
}

/// La cuenta que da el permiso puede no ser la de la persona.
#[test]
fn un_administrador_puede_ver_a_la_app() {
    use windows_sys::Win32::Security::{
        Authorization::{SE_KERNEL_OBJECT, SetSecurityInfo},
        DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl,
    };
    let mut p = hijo(
        std::env::current_exe().unwrap(),
        "proceso_dormido",
        "",
        None,
    );
    // Como el de una cuenta sin permisos: solo la persona.
    let yo = quien::mi_sid().unwrap();
    let solo_yo = nucleo::Permisos::de(&format!("D:(A;;0x1fffff;;;{yo})")).unwrap();
    let (mut hay, mut lista, mut puesta) = (0, std::ptr::null_mut(), 0);
    // SAFETY: salidas válidas; la lista vive dentro de `solo_yo`.
    unsafe {
        let d = solo_yo.atributos().lpSecurityDescriptor;
        assert_ne!(
            GetSecurityDescriptorDacl(d, &mut hay, &mut lista, &mut puesta),
            0
        );
        let r = SetSecurityInfo(
            p.as_raw_handle(),
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            lista,
            std::ptr::null(),
        );
        assert_eq!(r, 0);
    }
    assert!(!permisos_de(&p).contains(";;;BA)"), "{}", permisos_de(&p));
    for _ in 0..2 {
        quien::dejarse_ver(p.as_raw_handle()).unwrap();
        // Ver y esperar, nada más; y lo de la persona, igual.
        assert_eq!(
            permisos_de(&p),
            normal(&format!("D:(A;;0x101000;;;BA)(A;;0x1fffff;;;{yo})"))
        );
    }
    p.kill().unwrap();
    p.wait().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn la_tuberia_no_le_abre_a_cualquiera() {
    let nombre = tubo::nombre_al_azar().unwrap();
    let s = tubo::crear(&nombre).unwrap();
    assert!(
        tubo::crear(&nombre).is_err(),
        "nadie puede poner otra con el mismo nombre"
    );
    // Leer y escribir, para mí y para los administradores. Nadie más, y sin poder crear otra instancia (0x4).
    let yo = quien::mi_sid().unwrap();
    assert_eq!(
        permisos_de(&s),
        normal(&format!("D:P(A;;0x12019b;;;{yo})(A;;0x12019b;;;BA)"))
    );
    let entra = tubo::Tubo::conectar(&nombre).unwrap();
    s.connect().await.unwrap();
    drop(entra);
    s.disconnect().unwrap();
    let por_la_red = fs::OpenOptions::new()
        .read(true)
        .open(format!(r"\\127.0.0.1\pipe\{nombre}"));
    assert!(por_la_red.is_err());
}
/// Lo que Windows dice de quién puede tocarla.
fn permisos_de(t: &impl AsRawHandle) -> String {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::{Authorization::*, DACL_SECURITY_INFORMATION};
    let mut d = null_mut();
    // SAFETY: salida válida. Lo que reserva Windows se queda hasta que acabe la prueba.
    unsafe {
        assert_eq!(
            GetSecurityInfo(
                t.as_raw_handle(),
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut d
            ),
            0
        );
    }
    escritos(d)
}
/// Los mismos permisos, escritos como los escribe Windows: a algunas cuentas les pone letras (`LA` es el Administrador
/// integrado) en vez de su SID, y comparar textos escritos por dos manos diría que son distintos.
fn normal(sddl: &str) -> String {
    let p = nucleo::Permisos::de(sddl).unwrap();
    escritos(p.atributos().lpSecurityDescriptor)
}
fn escritos(d: windows_sys::Win32::Security::PSECURITY_DESCRIPTOR) -> String {
    use windows_sys::Win32::Security::{Authorization::*, DACL_SECURITY_INFORMATION};
    let (mut texto, mut n) = (std::ptr::null_mut(), 0);
    // SAFETY: `d` lo acaba de dar Windows y sigue vivo; `texto` tiene `n` letras.
    unsafe {
        assert_ne!(
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                d,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut texto,
                &mut n
            ),
            0
        );
        String::from_utf16_lossy(std::slice::from_raw_parts(texto, n as usize))
            .trim_end_matches('\0')
            .to_string()
    }
}

/// Lanza el ayudante y le habla a mano, como lo haría una app tomada por un atacante.
async fn a_mano(pid: u32, d: Option<PathBuf>) -> (NamedPipeServer, OwnedHandle) {
    let nombre = tubo::nombre_al_azar().unwrap();
    let servidor = tubo::crear(&nombre).unwrap();
    let p = hijo(
        std::env::current_exe().unwrap(),
        "proceso_ayudante",
        &format!("{nombre} {pid}"),
        d,
    )
    .into();
    servidor.connect().await.unwrap();
    (servidor, p)
}

#[tokio::test(flavor = "multi_thread")]
async fn el_ayudante_no_cree_un_pid_falso() {
    let (_s, p) = a_mano(4, None).await; // 4 es siempre el sistema
    assert_eq!(
        timeout(Duration::from_secs(10), que_termine(&p)).await,
        Ok(Codigo::AppAjena as u32)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ordenes_malas_cortan_y_limpian() {
    let o = |o: Orden| {
        let mut b = vec![];
        o.poner_en(&mut b);
        b
    };
    let buena = o(Orden::Configurar { ip: YO, mtu: 1400 });
    let mala_red = [2, 6, 0, 10, 0, 0, 1, 0x78, 5].to_vec();
    let casos = [
        ("sin configurar", vec![o(Orden::Grupos(vec![]))], false),
        ("red ajena", vec![mala_red.clone()], false),
        (
            "largo falso",
            vec![buena.clone(), vec![1, 0xff, 0xff, 0, 0]],
            true,
        ),
        (
            "tipo que no existe",
            vec![buena.clone(), vec![77, 0, 0]],
            true,
        ),
        (
            "configurar dos veces",
            vec![buena.clone(), buena.clone()],
            true,
        ),
        ("red ajena después", vec![buena.clone(), mala_red], true),
        (
            "paquete que no es IPv4",
            vec![buena, vec![1, 4, 0, 9, 9, 9, 9]],
            true,
        ),
    ];
    for (i, (caso, tramas, encendio)) in casos.into_iter().enumerate() {
        let d = diario(&format!("malas{i}"));
        let (mut s, p) = a_mano(std::process::id(), Some(d.clone())).await;
        s.write_all(&tramas.concat()).await.unwrap();
        let (mut c, mut fallo) = (Cortador::default(), None);
        while let Ok(n @ 1..) = s.read(c.hueco()).await {
            c.llegaron(n);
            while let Some((t, x)) = c.trama().unwrap() {
                if let Noticia::Fallo(f) = Noticia::leer(t, x).unwrap() {
                    fallo = Some(f);
                }
            }
        }
        assert!(
            matches!(fallo, Some(Fallo::Sistema(_))),
            "{caso}: {fallo:?}"
        );
        assert_eq!(
            timeout(Duration::from_secs(10), que_termine(&p)).await,
            Ok(Codigo::Sistema as u32),
            "{caso}"
        );
        assert_eq!(
            fs::read_to_string(&d).ok().as_deref(),
            encendio.then_some("limpia"),
            "{caso}"
        );
        let _ = fs::remove_file(d);
    }
}

#[test]
fn argumentos_raros() {
    for a in [
        vec![],
        vec!["x"],
        vec!["x", "y", "z"],
        vec![r"\\otra\pipe\x", "4"],
        vec!["burbuja-0123456789abcdef0123456789abcdef", "no"],
    ] {
        let a: Vec<String> = a.into_iter().map(String::from).collect();
        let r = match &a[..] {
            [t, p] => atender(t, p, Eco::abrir), // sin pasar por los ajustes de proceso de `ayudante`
            _ => ayudante(&a),
        };
        assert_eq!(r, Codigo::MalLlamado as i32, "{a:?}");
    }
    let nadie = tubo::nombre_al_azar().unwrap();
    assert_eq!(atender(&nadie, "4", Eco::abrir), Codigo::AppAjena as i32);
}
