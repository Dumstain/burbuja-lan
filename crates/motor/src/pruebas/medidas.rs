//! Medidas, no comprobaciones: `cargo test -p motor --release -- --ignored --nocapture --test-threads 1`.
use super::{pc::udp, *};
use crate::reparto::ip_en;

#[test]
#[ignore = "mide; se corre a mano"]
fn retraso_y_paquetes_por_segundo() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    sala_de(&[&ana, &beto]);
    let de = ana.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    let para = ip_en(de, 2);
    let programas = ana.pc.programas();
    // Como un juego: uno cada 5 ms.
    let mut v: Vec<Duration> = (0..1500)
        .filter_map(|_| {
            thread::sleep(Duration::from_millis(5));
            let sale = Instant::now();
            programas.mandar(udp(de, 1, para, PUERTO_JUEGO, &[0; 200]));
            Some(beto.pc.recibir(Duration::from_secs(1))?.0 - sale)
        })
        .collect();
    v.sort();
    eprintln!(
        "tarjeta a tarjeta, {} de 1500: mediana {:?}, 99 % {:?}, peor {:?}",
        v.len(),
        v[v.len() / 2],
        v[v.len() * 99 / 100],
        v[v.len() - 1]
    );

    for largo in [100, 1300] {
        let hasta = Instant::now() + Duration::from_secs(3);
        let mut mandados = 0u32;
        let (cuantos, tardaron) = thread::scope(|s| {
            // Con la hora de llegada de cada uno: lo que quede en las colas al terminar no se cuenta de más.
            let cuenta = s.spawn(|| {
                let (mut n, mut horas) = (0u32, None);
                while let Some((h, _)) = beto.pc.recibir(Duration::from_millis(700)) {
                    n += 1;
                    horas = Some((horas.map_or(h, |x: (Instant, Instant)| x.0), h));
                }
                (n, horas.map_or(Duration::ZERO, |(a, b)| b - a))
            });
            let p = bytes::Bytes::from(udp(de, 1, para, PUERTO_JUEGO, &vec![0; largo]));
            while Instant::now() < hasta {
                if programas.mandar(p.clone()) {
                    mandados += 1;
                } else {
                    thread::yield_now();
                }
            }
            cuenta.join().unwrap()
        });
        eprintln!(
            "{largo} bytes: {:.0} paquetes/s entregados ({mandados} aceptados, {cuantos} llegaron en {tardaron:?})",
            f64::from(cuantos) / tardaron.as_secs_f64()
        );
    }
}

#[cfg(windows)]
fn uso() -> (f64, Duration) {
    use windows_sys::Win32::System::{
        ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
        },
        Threading::{GetCurrentProcess, GetProcessTimes},
    };
    // SAFETY: estructuras de ceros, con su tamaño, sobre este mismo proceso.
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let largo = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(),
            largo,
        );
        let mut t = [std::mem::zeroed(); 4];
        let [a, b, c, d] = &mut t;
        GetProcessTimes(GetCurrentProcess(), a, b, c, d);
        let junto = |f: windows_sys::Win32::Foundation::FILETIME| {
            (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) * 100
        };
        (
            m.PrivateUsage as f64 / 1e6,
            Duration::from_nanos(junto(t[2]) + junto(t[3])),
        )
    }
}

/// Once motores en un proceso, cada uno amigo de los otros diez: lo de uno es la onceava parte, contando de más el puente.
#[test]
#[ignore = "mide; se corre a mano"]
#[cfg(windows)]
fn en_reposo_con_diez_amigos() {
    let _ = &*MUNDO;
    let (antes, _) = uso();
    let todos: Vec<Nodo> = (0..11)
        .map(|i| Nodo::con(&format!("P{i}"), |o| o.tiempos = Tiempos::default()))
        .collect();
    for (i, a) in todos.iter().enumerate() {
        for b in &todos[i + 1..] {
            amigos(a, b);
        }
    }
    thread::sleep(Duration::from_secs(5));
    let ((memoria, t0), desde) = (uso(), Instant::now());
    thread::sleep(Duration::from_secs(30));
    let gasto = (uso().1 - t0).as_secs_f64() / desde.elapsed().as_secs_f64() * 100.0;
    eprintln!(
        "11 motores: {:.1} MB más ({memoria:.1} en total), {gasto:.3} % de un núcleo",
        memoria - antes
    );
    eprintln!(
        "por motor: {:.1} MB, {:.4} % de un núcleo",
        (memoria - antes) / 11.0,
        gasto / 11.0
    );
}

/// Mi burbuja abierta y sin juego elegido: lo que cuesta ver si abro alguno de los que de verdad hay en esta PC.
#[test]
#[ignore = "mide; se corre a mano"]
#[cfg(windows)]
fn en_la_sala_sin_juego() {
    for (que, cada) in [("sin mirar", 3600), ("cada 2 s", 2)] {
        let ana = Nodo::con("Ana", |o| {
            o.tiempos.vigia = Duration::from_secs(cada);
            o.ludoteca = Arc::new(crate::sistema::MisJuegos::default());
        });
        ana.bien(Orden::BuscarJuegos);
        abrir(&ana);
        thread::sleep(Duration::from_secs(5));
        let ((_, t0), desde) = (uso(), Instant::now());
        thread::sleep(Duration::from_secs(60));
        let gasto = (uso().1 - t0).as_secs_f64() / desde.elapsed().as_secs_f64() * 100.0;
        let cuantos = ana.estado().juegos.len();
        eprintln!("{cuantos} juegos, {que}: {gasto:.3} % de un núcleo");
    }
}
