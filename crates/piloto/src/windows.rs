//! Las manos en Windows: UI Automation, la puerta de los lectores de pantalla.
use crate::{
    Tropiezo,
    manos::{Cosa, Manos, Papel, TROZO, Ventana},
};
use std::{
    ffi::OsString,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    process,
    ptr::null_mut,
    sync::Once,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
            IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationGridPattern,
            IUIAutomationInvokePattern, IUIAutomationRangeValuePattern,
            IUIAutomationSelectionItemPattern, IUIAutomationTextPattern,
            TextPatternRangeEndpoint_Start, TextUnit_Character, TreeScope_Children,
            UIA_ButtonControlTypeId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
            UIA_ExpandCollapsePatternId, UIA_GridPatternId, UIA_InvokePatternId,
            UIA_IsEnabledPropertyId, UIA_ListControlTypeId, UIA_ListItemControlTypeId,
            UIA_MenuBarControlTypeId, UIA_MenuItemControlTypeId, UIA_NamePropertyId,
            UIA_ProgressBarControlTypeId, UIA_RangeValuePatternId, UIA_SelectionItemPatternId,
            UIA_SpinnerControlTypeId, UIA_TabControlTypeId, UIA_TabItemControlTypeId,
            UIA_TableControlTypeId, UIA_TextControlTypeId, UIA_TextPatternId,
        },
    },
    core::Result as Com,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, GetLastError, HANDLE, HWND, LPARAM, TRUE, WAIT_TIMEOUT},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{
            Com::CoIncrementMTAUsage,
            Threading::{
                GetCurrentProcess, OpenProcess, OpenProcessToken,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
                WaitForSingleObject,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, IsWindowEnabled, SendInput},
            WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongW,
                GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow,
                WS_EX_TOOLWINDOW,
            },
        },
    },
    core::BOOL,
};

type Mano = IUIAutomationElement;

pub struct DeWindows {
    numero: u32,
    /// Mientras se tenga abierto, Windows no le da su número a otro.
    proceso: OwnedHandle,
    ojos: IUIAutomation2,
    todo: IUIAutomationCondition,
    /// Lo que se trae de cada cosa en la misma pregunta.
    ficha: IUIAutomationCacheRequest,
    puertos: Box<dyn escudo::Origen>,
}

impl Manos for DeWindows {
    type Mano = Mano;

    fn tomar(numero: u32) -> Result<Self, Tropiezo> {
        let proceso = abrir(numero)?;
        // SAFETY: es un valor fijo que quiere decir «este proceso».
        let yo = elevado(unsafe { GetCurrentProcess() });
        // Windows no deja que un programa toque a otro con más permisos.
        if elevado(proceso.as_raw_handle()) != Some(false) && yo != Some(true) {
            return Err(Tropiezo::SinPermiso);
        }
        let listo = pasajero("preparar", preparar());
        let (ojos, todo, ficha) = listo.map_err(|_| Tropiezo::SinPermiso)?;
        Ok(DeWindows {
            numero,
            proceso,
            ojos,
            todo,
            ficha,
            puertos: escudo::del_sistema(),
        })
    }

    fn vive(&mut self) -> bool {
        // SAFETY: el proceso está abierto, y no se espera nada.
        unsafe { WaitForSingleObject(self.proceso.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }

    fn textos(&self) -> Vec<PathBuf> {
        let mut ruta = [0; 1024];
        let mut largo = ruta.len() as u32;
        // SAFETY: el proceso está abierto, y `largo` es lo que cabe en `ruta`.
        let bien = unsafe {
            QueryFullProcessImageNameW(
                self.proceso.as_raw_handle(),
                0,
                ruta.as_mut_ptr(),
                &mut largo,
            )
        };
        let largo = if bien == 0 { 0 } else { largo as usize };
        let programa = PathBuf::from(OsString::from_wide(&ruta[..largo]));
        vec![programa.with_file_name("Languages")]
    }

    fn ventanas(&mut self) -> Result<Vec<Ventana<Mano>>, Tropiezo> {
        let mut ventanas = Vec::new();
        for ventana in a_la_vista(self.numero) {
            // SAFETY: COM está abierto, y a Windows se le puede preguntar por una ventana que ya se cerró.
            let (leida, abierta, activa) = unsafe {
                let esta = windows::Win32::Foundation::HWND(ventana);
                let esta = self.ojos.ElementFromHandleBuildCache(esta, &self.ficha);
                let leida = esta.and_then(|v| Ok((v.CachedClassName()?.to_string(), cosa_de(v)?)));
                (leida, IsWindow(ventana) != 0, IsWindowEnabled(ventana) != 0)
            };
            if leida.is_err() && !abierta {
                continue;
            }
            let (mut clase, mut cosa) = pasajero("ventanas", leida)?;
            // Recién nacida, o con el programa trabado, contesta Windows por ella: con la clase que Qt le pone a todas.
            if clase.starts_with("Qt") {
                clase.clear();
            }
            (cosa.papel, cosa.activa) = (Papel::Ventana, activa);
            ventanas.push(Ventana {
                numero: ventana as u64,
                clase,
                cosa,
            });
        }
        Ok(ventanas)
    }

    fn hijos(&mut self, de: &Mano) -> Result<Vec<Cosa<Mano>>, Tropiezo> {
        // SAFETY: COM está abierto, y la condición y la ficha siguen vivas.
        pasajero("hijos", unsafe {
            match de.FindAllBuildCache(TreeScope_Children, &self.todo, &self.ficha) {
                // Sin nada adentro, a veces no hay ni lista.
                Err(e) if e.code().is_ok() => Ok(Vec::new()),
                Err(e) => Err(e),
                Ok(hijos) => (0..hijos.Length().unwrap_or(0))
                    .map(|i| cosa_de(hijos.GetElement(i)?))
                    .collect(),
            }
        })
    }

    /// Qt solo dice lo que hay en un menú mientras está abierto. Lo que se tome ahí sirve también con el menú cerrado.
    fn opciones(&mut self, menu: &Mano) -> Result<Vec<Cosa<Mano>>, Tropiezo> {
        // SAFETY: COM está abierto y el menú sigue vivo. Igual en las otras dos.
        let persiana: Com<IUIAutomationExpandCollapsePattern> =
            unsafe { menu.GetCurrentPatternAs(UIA_ExpandCollapsePatternId) };
        let persiana = pasajero("menú", persiana)?;
        let abierto = unsafe { persiana.Expand() };
        let mut opciones = Vec::new();
        let desde = Instant::now();
        while abierto.is_ok() && opciones.is_empty() && desde.elapsed() < Duration::from_millis(600)
        {
            sleep(Duration::from_millis(15));
            opciones = self.desplegadas(menu).unwrap_or_default();
        }
        // Se cierra pase lo que pase: abierto, se queda con el teclado de la persona.
        let cerrado = unsafe { persiana.Collapse() };
        pasajero("abrir el menú", abierto)?;
        pasajero("cerrar el menú", cerrado)?;
        Ok(opciones)
    }

    fn celdas(&mut self, tabla: &Mano) -> Result<Vec<[String; 2]>, Tropiezo> {
        // SAFETY: COM está abierto, y si la tabla cambió a la mitad Windows contesta con un error.
        pasajero("celdas", unsafe {
            let leer = || {
                let tabla: IUIAutomationGridPattern =
                    tabla.GetCurrentPatternAs(UIA_GridPatternId)?;
                let dice = |i, j| Com::Ok(tabla.GetItem(i, j)?.CurrentName()?.to_string());
                let renglones = 0..tabla.CurrentRowCount()?.min(64);
                renglones.map(|i| Ok([dice(i, 0)?, dice(i, 1)?])).collect()
            };
            leer()
        })
    }

    fn texto(&mut self, de: &Mano) -> String {
        // SAFETY: COM está abierto, y `trozo` es nuestro.
        let leer = || unsafe {
            let suyo: IUIAutomationTextPattern = de.GetCurrentPatternAs(UIA_TextPatternId)?;
            let trozo = suyo.DocumentRange()?;
            // Su principio se lleva hasta el final, y de ahí se regresa.
            for cuanto in [i32::MAX, -TROZO] {
                trozo.MoveEndpointByUnit(
                    TextPatternRangeEndpoint_Start,
                    TextUnit_Character,
                    cuanto,
                )?;
            }
            Com::Ok(trozo.GetText(TROZO)?.to_string())
        };
        leer().unwrap_or_default()
    }

    fn tocar(&mut self, que: &Mano) -> Result<(), Tropiezo> {
        // SAFETY: COM está abierto.
        pasajero("tocar", unsafe {
            let boton: Com<IUIAutomationInvokePattern> =
                que.GetCurrentPatternAs(UIA_InvokePatternId);
            boton.and_then(|b| b.Invoke())
        })
    }

    fn elegir(&mut self, que: &Mano) -> Result<bool, Tropiezo> {
        // SAFETY: COM está abierto.
        pasajero("elegir", unsafe {
            let suyo: Com<IUIAutomationSelectionItemPattern> =
                que.GetCurrentPatternAs(UIA_SelectionItemPatternId);
            suyo.and_then(|s| {
                s.Select()?;
                Ok(s.CurrentIsSelected()?.as_bool())
            })
        })
    }

    fn poner(&mut self, donde: &Mano, numero: u32) -> Result<bool, Tropiezo> {
        let numero = f64::from(numero);
        // SAFETY: COM está abierto.
        pasajero("poner", unsafe {
            let suyo: Com<IUIAutomationRangeValuePattern> =
                donde.GetCurrentPatternAs(UIA_RangeValuePatternId);
            suyo.and_then(|s| {
                if s.CurrentValue()? != numero {
                    s.SetValue(numero)?;
                }
                Ok(s.CurrentValue()? == numero)
            })
        })
    }

    fn escucha(&mut self, puerto: u16) -> bool {
        let todos = self.puertos.leer().unwrap_or_default();
        let mut ahi = todos.iter().filter(|e| e.udp && e.puerto == puerto);
        ahi.any(|e| e.programa.pid == self.numero)
    }

    fn al_frente(&mut self, ventana: u64) -> bool {
        let quien = del_frente();
        // SAFETY: a Windows se le puede pedir con una ventana que ya se cerró.
        quien == self.numero
            || quien == process::id() && unsafe { SetForegroundWindow(ventana as HWND) } != 0
    }

    fn de_regreso(&mut self) -> bool {
        let quien = del_frente();
        if quien != self.numero {
            return quien == process::id();
        }
        // De adelante hacia atrás. Guardada, es que la persona la quitó de en medio; la otra es la que winit tiene para sus recados.
        let mia = a_la_vista(process::id()).into_iter().find(|v| {
            // SAFETY: igual que arriba.
            let (guardada, estilo) = unsafe { (IsIconic(*v), GetWindowLongW(*v, GWL_EXSTYLE)) };
            guardada == 0 && estilo as u32 & WS_EX_TOOLWINDOW == 0
        });
        let Some(mia) = mia else { return true };
        // Windows solo se lo permite a quien tuvo la última entrada, y pudo ser Dolphin: un ratón que no se mueve cuenta.
        let nada = INPUT {
            r#type: INPUT_MOUSE,
            ..Default::default()
        };
        // SAFETY: `nada` es una entrada completa.
        unsafe {
            SendInput(1, &nada, size_of::<INPUT>() as i32);
            SetForegroundWindow(mia) != 0
        }
    }
}

/// El proceso de la ventana que está al frente. Cero si no hay ninguna.
fn del_frente() -> u32 {
    let mut numero = 0;
    // SAFETY: solo se pregunta, y una ventana que ya no existe deja el cero.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut numero) };
    numero
}

impl DeWindows {
    /// La lista de un menú abierto: según la versión de Qt, dentro del menú o en una ventana aparte.
    fn desplegadas(&mut self, menu: &Mano) -> Result<Vec<Cosa<Mano>>, Tropiezo> {
        for lista in self.hijos(menu)? {
            let opciones = self.hijos(&lista.mano)?;
            if !opciones.is_empty() {
                return Ok(opciones);
            }
        }
        let ventanas = self.ventanas()?;
        match ventanas.iter().find(|v| v.clase == "QMenu") {
            Some(lista) => self.hijos(&lista.cosa.mano),
            None => Ok(Vec::new()),
        }
    }
}

type Listo = (
    IUIAutomation2,
    IUIAutomationCondition,
    IUIAutomationCacheRequest,
);

fn preparar() -> Com<Listo> {
    static UNA: Once = Once::new();
    UNA.call_once(|| {
        let mut cuenta = null_mut();
        // SAFETY: la salida es válida. Con esto COM sirve en cualquier hilo; si falla, lo dice lo que sigue.
        unsafe { CoIncrementMTAUsage(&mut cuenta) };
    });
    let mut veces = 0..20;
    loop {
        match abrir_ojos() {
            // Si otro hilo prepara lo suyo en ese momento, Windows contesta «error no especificado».
            Err(_) if veces.next().is_some() => sleep(Duration::from_millis(50)),
            salio => return salio,
        }
    }
}

fn abrir_ojos() -> Com<Listo> {
    // SAFETY: COM está abierto, y se pide la interfaz de la clase que la tiene.
    unsafe {
        let ojos: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // Tocar un botón no le debe quitar el teclado a lo que la persona esté usando.
        ojos.SetAutoSetFocus(false)?;
        // Abriendo la sala, Dolphin se queda varios segundos sin contestar.
        ojos.SetConnectionTimeout(5_000)?;
        ojos.SetTransactionTimeout(15_000)?;
        let ficha = ojos.CreateCacheRequest()?;
        for dato in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_ClassNamePropertyId,
        ] {
            ficha.AddProperty(dato)?;
        }
        let todo = ojos.CreateTrueCondition()?;
        Ok((ojos, todo, ficha))
    }
}

fn cosa_de(mano: Mano) -> Com<Cosa<Mano>> {
    // SAFETY: COM está abierto, y estos datos ya vinieron con la ficha.
    unsafe {
        #[allow(non_upper_case_globals)]
        let papel = match mano.CachedControlType()? {
            UIA_MenuBarControlTypeId => Papel::Barra,
            UIA_MenuItemControlTypeId => Papel::Menu,
            UIA_ButtonControlTypeId => Papel::Boton,
            UIA_TabControlTypeId => Papel::Pestanas,
            UIA_TabItemControlTypeId => Papel::Pestana,
            UIA_ListControlTypeId => Papel::Lista,
            UIA_ListItemControlTypeId => Papel::Renglon,
            UIA_TableControlTypeId => Papel::Tabla,
            UIA_TextControlTypeId => Papel::Letrero,
            UIA_SpinnerControlTypeId => Papel::Numero,
            UIA_ProgressBarControlTypeId => Papel::Avance,
            _ => Papel::Otro,
        };
        Ok(Cosa {
            papel,
            nombre: mano.CachedName()?.to_string(),
            activa: mano.CachedIsEnabled()?.as_bool(),
            mano,
        })
    }
}

/// Lo que Windows contesta con error se puede volver a intentar: pasa cuando el programa cambia de ventana, o está ocupado.
fn pasajero<T>(que: &str, salio: Com<T>) -> Result<T, Tropiezo> {
    salio.map_err(|e| {
        let error = format!("{que}: 0x{:08X}", e.code().0);
        tracing::debug!("Windows contestó con un error: {error}");
        Tropiezo::Tardo(error)
    })
}

fn abrir(numero: u32) -> Result<OwnedHandle, Tropiezo> {
    let para = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: lo que regresa es nuestro, y se cierra solo.
    unsafe {
        let proceso = OpenProcess(para, 0, numero);
        match proceso.is_null() {
            false => Ok(OwnedHandle::from_raw_handle(proceso)),
            true if GetLastError() == ERROR_ACCESS_DENIED => Err(Tropiezo::SinPermiso),
            true => Err(Tropiezo::SeCerro),
        }
    }
}

/// Si un proceso corre como administrador. `None` si Windows no deja ni preguntarlo.
fn elevado(proceso: HANDLE) -> Option<bool> {
    let mut permisos = null_mut();
    let mut dice = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut largo = 0;
    // SAFETY: las salidas son válidas y del tamaño que se dice; `permisos` es nuestro y se cierra solo.
    unsafe {
        if OpenProcessToken(proceso, TOKEN_QUERY, &mut permisos) == 0 {
            return None;
        }
        let permisos = OwnedHandle::from_raw_handle(permisos);
        let bien = GetTokenInformation(
            permisos.as_raw_handle(),
            TokenElevation,
            (&raw mut dice).cast(),
            size_of_val(&dice) as u32,
            &mut largo,
        );
        (bien != 0).then_some(dice.TokenIsElevated != 0)
    }
}

/// Las ventanas a la vista de un proceso.
fn a_la_vista(proceso: u32) -> Vec<HWND> {
    unsafe extern "system" fn una(ventana: HWND, busca: LPARAM) -> BOOL {
        let mut de = 0;
        // SAFETY: `busca` es la de abajo, que sigue ahí hasta que `EnumWindows` termina.
        unsafe {
            let (proceso, suyas) = &mut *(busca as *mut (u32, Vec<HWND>));
            GetWindowThreadProcessId(ventana, &mut de);
            if de == *proceso && IsWindowVisible(ventana) != 0 {
                suyas.push(ventana);
            }
        }
        TRUE
    }
    let mut busca = (proceso, Vec::new());
    // SAFETY: `una` solo se llama antes de que esto regrese.
    unsafe { EnumWindows(Some(una), &raw mut busca as LPARAM) };
    busca.1
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{
        process::{self, Stdio},
        thread,
    };
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{IDYES, MB_YESNO, MessageBoxW},
        w,
    };

    #[test]
    fn el_que_termino_ya_no_vive() {
        let mut orden = process::Command::new("cmd");
        orden.args(["/c", "pause"]).stdin(Stdio::piped());
        let mut hijo = orden.stdout(Stdio::null()).spawn().unwrap();
        let mut manos = DeWindows::tomar(hijo.id()).unwrap();
        assert!(manos.vive());
        assert!(manos.ventanas().unwrap().is_empty());
        hijo.kill().unwrap();
        hijo.wait().unwrap();
        assert!(!manos.vive());
        // Mientras se tenga abierto, nadie más recibe ese número.
        drop(hijo);
        assert!(!manos.vive());
        assert!(matches!(DeWindows::tomar(0), Err(Tropiezo::SeCerro)));
    }

    /// La de un aviso de Windows, en este mismo proceso.
    #[test]
    fn lee_y_toca_una_ventana_de_verdad() {
        let aviso = thread::spawn(|| {
            // SAFETY: los textos viven siempre, y no cuelga de ninguna ventana.
            unsafe { MessageBoxW(null_mut(), w!("¿Se oye?"), w!("Piloto"), MB_YESNO) }
        });
        let mut manos = DeWindows::tomar(process::id()).unwrap();
        let limite = Instant::now() + Duration::from_secs(20);
        let hijos = loop {
            assert!(Instant::now() < limite, "no salió");
            sleep(Duration::from_millis(20));
            let ventanas = manos.ventanas().unwrap_or_default();
            if let Some(v) = ventanas.iter().find(|v| v.cosa.nombre == "Piloto") {
                assert_eq!(v.clase, "#32770");
                assert!(v.cosa.activa);
                break manos.hijos(&v.cosa.mano).unwrap();
            }
        };
        let letreros = hijos.iter().filter(|c| c.papel == Papel::Letrero);
        let dicen: Vec<&str> = letreros.map(|c| c.nombre.as_str()).collect();
        assert_eq!(dicen, ["¿Se oye?"]);
        let boton = hijos.iter().find(|c| c.papel == Papel::Boton).unwrap();
        // Recién salido, un aviso de Windows a veces pierde el toque.
        while !aviso.is_finished() {
            assert!(Instant::now() < limite, "no se cerró");
            let _ = manos.tocar(&boton.mano);
            sleep(Duration::from_millis(100));
        }
        assert_eq!(aviso.join().unwrap(), IDYES);
    }

    #[test]
    fn sabe_si_un_puerto_es_suyo() {
        let puerto = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let numero = puerto.local_addr().unwrap().port();
        let mut manos = DeWindows::tomar(process::id()).unwrap();
        assert!(manos.escucha(numero));
        drop(puerto);
        assert!(!manos.escucha(numero));
    }
}
