use super::*;
use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

#[test]
fn el_encerrado_va_despues_del_juego_y_usa_un_nucleo() {
    let job = nuevo_job(Some(32 << 20)).unwrap();
    let limites: JOBOBJECT_EXTENDED_LIMIT_INFORMATION =
        preguntar(&job, JobObjectExtendedLimitInformation).unwrap();
    let basicos = limites.BasicLimitInformation;
    assert_ne!(basicos.LimitFlags & JOB_OBJECT_LIMIT_PRIORITY_CLASS, 0);
    assert_eq!(basicos.PriorityClass, BELOW_NORMAL_PRIORITY_CLASS);
    let procesador: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION =
        preguntar(&job, JobObjectCpuRateControlInformation).unwrap();
    // Con escritorio remoto Windows puede no haberlo puesto.
    if procesador.ControlFlags != 0 {
        assert_eq!(unsafe { procesador.Anonymous.CpuRate }, un_nucleo());
    }
    println!(
        "tope de procesador puesto: {}",
        procesador.ControlFlags != 0
    );
    // El programa de la persona es suyo: solo muere con la sala.
    let suyo: JOBOBJECT_EXTENDED_LIMIT_INFORMATION =
        preguntar(&nuevo_job(None).unwrap(), JobObjectExtendedLimitInformation).unwrap();
    assert_eq!(
        suyo.BasicLimitInformation.LimitFlags,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    );
}

#[test]
fn la_linea_se_vuelve_a_separar_igual() {
    let casos: [&[&str]; 6] = [
        &[],
        &["", "a b", "c\"d"],
        &[r"C:\ruta con espacio\", "x"],
        &[r#"\\\"fin\\"#],
        &["%PATH%", "&calc", "^", "|"],
        &["ñ 日本", "\t"],
    ];
    for argumentos in casos {
        let v: Vec<OsString> = argumentos.iter().map(OsString::from).collect();
        let linea = linea_de_orden(OsStr::new(r"C:\Mis juegos\servidor.exe"), &v).unwrap();
        let mut n = 0;
        let separados: Vec<String> = unsafe {
            let p = CommandLineToArgvW(linea.as_ptr(), &mut n);
            (0..n as usize)
                .map(|i| {
                    let s = *p.add(i);
                    let largo = (0..).take_while(|j| *s.add(*j) != 0).count();
                    String::from_utf16(std::slice::from_raw_parts(s, largo)).unwrap()
                })
                .collect()
        };
        assert_eq!(separados[0], r"C:\Mis juegos\servidor.exe");
        assert_eq!(&separados[1..], argumentos);
    }
    assert!(linea_de_orden(OsStr::new("a\0b"), &[]).is_err());
}
