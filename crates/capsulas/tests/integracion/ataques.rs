//! Lo que intentaría una cápsula hecha para molestar: quedarse con el procesador, inundar la red o no dejarse apagar.
use crate::{
    apoyo::{PLAZO, Prueba, YO},
    procesos::{Probador, TURNO, procesador},
};
use capsulas::Motivo;
use comun::api::EstadoServidor;
use std::{net::Ipv4Addr, time::Duration};
use tokio::{
    net::UdpSocket,
    time::{Instant, timeout},
};

const OTRO: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// Ninguna función pasa de los dos segundos, pero entre todas no descansan. Con la PC llena puede no tocarle ni lo permitido, y entonces
/// está bien que siga vivo y esta prueba no dice nada: que se le apague al pasarse lo prueba, sin depender de la PC,
/// `al_que_no_suelta_el_procesador_se_le_apaga_por_lento`.
#[test]
fn no_se_queda_con_un_nucleo() {
    let _turno = TURNO.blocking_lock();
    let nacio = Instant::now();
    let p = Probador::nuevo(
        "cada(10, () => { const t = Date.now(); while (Date.now() - t < 1500) {} });",
    );
    assert!(p.dice("Listo", PLAZO));
    let listo = Instant::now();
    let hijo = p.hijo();
    let mut murio = false;
    while !murio && listo.elapsed() < PLAZO {
        murio = p.dice("  | usa demasiado procesador", Duration::from_millis(200));
        let Some(usado) = procesador(hijo).filter(|_| !murio) else {
            continue;
        };
        // Contado desde antes de que naciera: Burbuja ya le lleva por lo menos esto.
        let de_mas = usado.as_secs_f64() - 0.3 * nacio.elapsed().as_secs_f64();
        if de_mas > 5. {
            murio = p.dice("  | usa demasiado procesador", PLAZO);
            assert!(murio, "lleva {de_mas:.1} segundos de más y sigue vivo");
        }
    }
    if !murio {
        return println!("sin probar: con la PC tan ocupada no alcanzó a pasarse");
    }
    println!("murió a los {:?}", listo.elapsed());
    assert!(listo.elapsed() > Duration::from_secs(5), "muy pronto");
    assert!(p.dice("Encendiendo (Lento)", PLAZO));
}

/// El tope se cuenta en bytes: con datagramas grandes, pocos mensajes ya son una inundación.
#[tokio::test]
async fn no_inunda_con_mensajes_grandes() {
    let p = Prueba::encender(
        r#"
        const grande = new Uint8Array(8000);
        try { udp.mandar(UDP, { ip: "127.0.0.2", puerto: 9 }, new Uint8Array(60000)); registro("LOGRADO"); }
        catch (e) { registro("no cabe: " + e.message); }
        udp.alRecibir(UDP, de => cada(10, () => { for (let i = 0; i < 40; i++) udp.mandar(UDP, de, grande); }));
        "#,
    )
    .await
    .listo()
    .await;
    p.dice("no cabe").await;
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    s.send_to(b"ya", (YO, p.udp)).await.unwrap();
    let (nacio, mut bytes, mut lugar) = (Instant::now(), 0, vec![0; 65536]);
    while nacio.elapsed() < Duration::from_secs(3) {
        if let Ok(Ok((n, _))) = timeout(Duration::from_millis(500), s.recv_from(&mut lugar)).await {
            bytes += n;
        }
    }
    println!("{} KB en {:?}", bytes >> 10, nacio.elapsed());
    assert!(bytes > 1 << 20, "ni lo permitido: {bytes}");
    assert!(bytes < 11 << 20, "{bytes}");
    p.dice("manda demasiado").await;
}

/// Hablar sin parar no debe tapar ni el reloj que lo mata ni las órdenes de Burbuja: un cambio en la sala, o apagarlo. Que se atiendan antes
/// de que se calle lo cuenta, mensaje por mensaje, `aunque_no_se_calle_se_atiende_a_burbuja`; aquí se ve con un proceso de verdad.
#[tokio::test]
async fn hablar_sin_parar_no_lo_salva() {
    let guion = r#"
        const grande = new Uint8Array(4000);
        const sin_parar = (de, cuanto) => { const t = Date.now(); while (Date.now() - t < cuanto) udp.mandar(UDP, de, grande); };
        let cambio = false;
        sala.alCambiar(() => { cambio = true; });
        udp.alRecibir(UDP, (de, d) => {
          if (d.length === 1) sin_parar(de, Infinity);
          // Entre los cuatro no se calla. Lo repite porque, a quien habla de más, también se le pierden renglones.
          for (let i = 0; i < 4; i++) cada(10, () => { if (cambio) registro("se enteró"); sin_parar(de, 100); });
          registro("empieza");
        });
    "#;
    let mut p = Prueba::encender(guion).await.listo().await;
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    s.send_to(b"1", (YO, p.udp)).await.unwrap();
    p.hasta(EstadoServidor::Encendiendo).await;
    assert_eq!(p.marcha.motivo(), Some(Motivo::Lento));
    p.hasta(EstadoServidor::Listo).await;
    s.send_to(b"ya", (YO, p.udp)).await.unwrap();
    p.dice("empieza").await;
    p.marcha.poner_gente(vec![]);
    p.dice("se enteró").await;
    let Prueba { marcha, .. } = p;
    // Si no oyera la orden, primero se le acabaría el tiempo a la función y estaría encendiendo otra vez.
    let estaba = timeout(PLAZO, marcha.apagar()).await;
    assert_eq!(estaba, Ok(EstadoServidor::Listo), "no se deja apagar");
}

/// Otro proceso que nació en el mismo instante puede haber heredado las tuberías del encerrado. Aunque siga vivo, Burbuja
/// se entera de que el servidor murió.
#[cfg(windows)]
#[test]
fn se_nota_que_murio_aunque_otro_tenga_su_tuberia() {
    use std::{
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr::null_mut,
    };
    use windows_sys::Win32::{
        Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle},
        Storage::FileSystem::{FILE_TYPE_PIPE, GetFileType},
        System::Threading::{
            GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE, PROCESS_TERMINATE, TerminateProcess,
        },
    };
    let _turno = TURNO.blocking_lock();
    let p = Probador::nuevo("registro('ya')");
    assert!(p.dice("Listo", PLAZO));
    let hijo = p.hijo();
    let mut tuberias = Vec::new();
    // SAFETY: cada resultado se comprueba antes de adueñarse de él.
    unsafe {
        let h = OpenProcess(PROCESS_DUP_HANDLE | PROCESS_TERMINATE, 0, hijo);
        assert!(!h.is_null());
        let h = OwnedHandle::from_raw_handle(h);
        for numero in (4..4000usize).step_by(4) {
            let mut copia = null_mut();
            if DuplicateHandle(
                h.as_raw_handle(),
                numero as _,
                GetCurrentProcess(),
                &mut copia,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            ) != 0
            {
                let copia = OwnedHandle::from_raw_handle(copia);
                if GetFileType(copia.as_raw_handle()) == FILE_TYPE_PIPE {
                    tuberias.push(copia);
                }
            }
        }
        assert!(tuberias.len() >= 2, "la entrada y la salida");
        assert_ne!(TerminateProcess(h.as_raw_handle(), 9), 0);
    }
    let se_entero = p.dice("Encendiendo", PLAZO) && p.dice("Listo", PLAZO);
    assert!(se_entero, "sigue creyendo que el servidor funciona");
}
