//! Windows: el encierro es una caja de aplicación (AppContainer) sin ninguna capacidad, dentro de un Job.
//!
//! La caja corta la red entera y es de las estrechas (LPAC): tampoco abre lo que Windows les permite a todas las
//! aplicaciones, como el registro. Lo que Windows abre también a las estrechas (leer sus archivos y los de Archivos de
//! programa) no se puede quitar: de ahí salen los DLL. Nada de eso es de la persona, aunque sí dice qué programas tiene.
//!
//! Un token restringido no basta: probado, con el SID nulo y sin integridad se quedaba sin disco pero todavía podía
//! conectarse, porque el controlador de sockets no mira esos permisos. Y sumarle ese token a la caja hacía fallar la
//! carga de los DLL de una aplicación con ventanas.
use super::{Fin, Orden};
use std::{
    ffi::{OsStr, OsString, c_void},
    fs::File,
    io,
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0},
        Security::{
            CreateRestrictedToken, CreateWellKnownSid, DISABLE_MAX_PRIVILEGE, FreeSid,
            GetLengthSid, GetTokenInformation,
            Isolation::DeriveAppContainerSidFromAppContainerName, PSID, SECURITY_CAPABILITIES,
            SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
            TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL,
            TOKEN_QUERY, TOKEN_USER, TokenIntegrityLevel, TokenUser, WELL_KNOWN_SID_TYPE,
            WinBuiltinAdministratorsSid, WinLowLabelSid,
        },
        System::{
            JobObjects::*,
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Threading::{
                BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT,
                CreateProcessAsUserW, CreateProcessW, DETACHED_PROCESS,
                DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
                GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
                LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcessToken,
                PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
                PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
                PROCESS_INFORMATION, PROCESS_MITIGATION_POLICY, ProcessDynamicCodePolicy,
                ProcessExtensionPointDisablePolicy, ProcessFontDisablePolicy,
                ProcessImageLoadPolicy, ProcessSystemCallDisablePolicy, STARTF_USESTDHANDLES,
                STARTUPINFOEXW, SetProcessMitigationPolicy, UpdateProcThreadAttribute,
                WaitForSingleObject,
            },
        },
    },
    core::{BOOL, s, w},
};

const SE_GROUP_INTEGRITY: u32 = 0x20;

fn bien(r: BOOL) -> io::Result<()> {
    if r == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
/// # Safety
/// `h` debe ser un manejador válido y sin otro dueño.
unsafe fn dueno(h: HANDLE) -> OwnedHandle {
    unsafe { OwnedHandle::from_raw_handle(h) }
}

/// Con el Job se mata al proceso y a sus hijos; el último manejador que se cierra también los mata. Así, si Burbuja
/// muere de golpe, Windows cierra el suyo y no queda nadie vivo.
pub struct Control(OwnedHandle);
impl Control {
    pub fn matar(&self) {
        unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
    }
    pub fn procesador(&self) -> Option<Duration> {
        let i: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION =
            preguntar(&self.0, JobObjectBasicAccountingInformation)?;
        let centesimas = i.TotalUserTime.checked_add(i.TotalKernelTime)?;
        Some(Duration::from_nanos(u64::try_from(centesimas).ok()? * 100))
    }
}

/// Lo que Windows sabe de un Job. `T` debe ser la estructura de `cual`.
fn preguntar<T: Default>(job: &OwnedHandle, cual: JOBOBJECTINFOCLASS) -> Option<T> {
    let mut i = T::default();
    let r = unsafe {
        QueryInformationJobObject(
            job.as_raw_handle(),
            cual,
            (&raw mut i).cast(),
            size_of::<T>() as u32,
            null_mut(),
        )
    };
    (r != 0).then_some(i)
}

pub struct Espera {
    proceso: OwnedHandle,
    job: OwnedHandle,
    tope: Option<usize>,
}
impl Espera {
    pub fn esperar(self) -> Fin {
        let mut codigo = 0u32;
        let acabo = unsafe {
            WaitForSingleObject(self.proceso.as_raw_handle(), INFINITE) == WAIT_OBJECT_0
                && GetExitCodeProcess(self.proceso.as_raw_handle(), &mut codigo) != 0
        };
        // Lo que dejó abierto se va con él.
        unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
        // Windows no avisa por qué murió. Un pedido que no cupo no cuenta en el máximo, así que basta con acercarse.
        let sin_memoria = self
            .tope
            .is_some_and(|t| pico_de_memoria(&self.job).is_some_and(|p| p >= t / 10 * 7));
        Fin {
            codigo: acabo.then_some(codigo as i32),
            sin_memoria,
        }
    }
}

fn pico_de_memoria(job: &OwnedHandle) -> Option<usize> {
    preguntar::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(job, JobObjectExtendedLimitInformation)
        .map(|i| i.PeakProcessMemoryUsed)
}

/// Un núcleo, en diezmilésimas de todo el procesador. Un guion no puede usar más, porque tiene un solo hilo; quien
/// rompiera el motor de JavaScript, tampoco.
fn un_nucleo() -> u32 {
    let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    (10_000 / nucleos).max(1)
}

fn nuevo_job(tope: Option<usize>) -> io::Result<OwnedHandle> {
    let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if let Some(tope) = tope {
        limites.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PRIORITY_CLASS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        limites.BasicLimitInformation.ActiveProcessLimit = 1;
        // Primero el juego. Con el límite puesto, el encerrado tampoco puede subírsela.
        limites.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS;
        limites.ProcessMemoryLimit = tope;
    }
    unsafe {
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = dueno(job);
        bien(SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limites).cast(),
            size_of_val(&limites) as u32,
        ))?;
        if tope.is_some() {
            let ventanas = JOBOBJECT_BASIC_UI_RESTRICTIONS {
                UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                    | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                    | JOB_OBJECT_UILIMIT_EXITWINDOWS
                    | JOB_OBJECT_UILIMIT_GLOBALATOMS
                    | JOB_OBJECT_UILIMIT_HANDLES
                    | JOB_OBJECT_UILIMIT_READCLIPBOARD
                    | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                    | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
            };
            bien(SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectBasicUIRestrictions,
                (&raw const ventanas).cast(),
                size_of_val(&ventanas) as u32,
            ))?;
            let procesador = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
                ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE
                    | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
                Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                    CpuRate: un_nucleo(),
                },
            };
            // Windows no lo permite si otro ya reparte el procesador (escritorio remoto, algunos contenedores). Se sigue sin
            // él: quien abusa cae igual por lo que gastó.
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectCpuRateControlInformation,
                (&raw const procesador).cast(),
                size_of_val(&procesador) as u32,
            );
        }
        Ok(job)
    }
}

fn sid_conocido(cual: WELL_KNOWN_SID_TYPE) -> io::Result<[u8; SECURITY_MAX_SID_SIZE as usize]> {
    let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut largo = SECURITY_MAX_SID_SIZE;
    bien(unsafe { CreateWellKnownSid(cual, null_mut(), sid.as_mut_ptr().cast(), &mut largo) })?;
    Ok(sid)
}

fn poner_integridad(token: &OwnedHandle, nivel: WELL_KNOWN_SID_TYPE) -> io::Result<()> {
    let mut sid = sid_conocido(nivel)?;
    let etiqueta = TOKEN_MANDATORY_LABEL {
        Label: SID_AND_ATTRIBUTES {
            Sid: sid.as_mut_ptr().cast(),
            Attributes: SE_GROUP_INTEGRITY,
        },
    };
    unsafe {
        let largo = size_of_val(&etiqueta) as u32 + GetLengthSid(sid.as_mut_ptr().cast());
        bien(SetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            (&raw const etiqueta).cast(),
            largo,
        ))
    }
}

/// Alineado a 8: lo que devuelve Windows empieza con punteros.
fn dato_del_token(token: &OwnedHandle, cual: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut largo = 0;
    unsafe { GetTokenInformation(token.as_raw_handle(), cual, null_mut(), 0, &mut largo) };
    let mut v = vec![0u64; (largo as usize).div_ceil(8).max(8)];
    bien(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            cual,
            v.as_mut_ptr().cast(),
            largo,
            &mut largo,
        )
    })?;
    Ok(v)
}

/// La identidad de la caja. Sale de su nombre con una cuenta: no se registra nada en la PC.
struct Caja(PSID);
impl Caja {
    fn nueva() -> io::Result<Self> {
        let mut sid = null_mut();
        let nombre = ancho(format!("{}.capsula", comun::nombre_de_archivo()).as_ref())?;
        let r = unsafe { DeriveAppContainerSidFromAppContainerName(nombre.as_ptr(), &mut sid) };
        if r < 0 {
            Err(io::Error::from_raw_os_error(r))
        } else {
            Ok(Caja(sid))
        }
    }
    fn capacidades(&self) -> SECURITY_CAPABILITIES {
        SECURITY_CAPABILITIES {
            AppContainerSid: self.0,
            ..Default::default()
        }
    }
    /// El mismo token, dentro de la caja.
    fn meter(&self, token: &OwnedHandle) -> io::Result<OwnedHandle> {
        type CreateAppContainerToken =
            unsafe extern "system" fn(HANDLE, *const SECURITY_CAPABILITIES, *mut HANDLE) -> BOOL;
        // Se busca al usarla: enlazada directamente, un Windows que no la tenga no podría ni abrir Burbuja.
        let f = unsafe {
            GetProcAddress(
                GetModuleHandleW(w!("kernelbase.dll")),
                s!("CreateAppContainerToken"),
            )
        };
        let f: CreateAppContainerToken = match f {
            // Firma de securityappcontainer.h.
            Some(f) => unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateAppContainerToken>(
                    f,
                )
            },
            None => return Err(io::ErrorKind::Unsupported.into()),
        };
        let mut h = null_mut();
        bien(unsafe { f(token.as_raw_handle(), &self.capacidades(), &mut h) })?;
        Ok(unsafe { dueno(h) })
    }
}
impl Drop for Caja {
    fn drop(&mut self) {
        unsafe { FreeSid(self.0) };
    }
}

/// El de la persona, sin sus privilegios, con ella y los administradores solo para negar, integridad baja y en la caja.
fn token_encerrado() -> io::Result<OwnedHandle> {
    let mut h = null_mut();
    bien(unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT,
            &mut h,
        )
    })?;
    let mio = unsafe { dueno(h) };
    let usuario = dato_del_token(&mio, TokenUser)?;
    // Lo acaba de llenar Windows; el SID apunta dentro del mismo vector, que sigue vivo.
    let usuario = unsafe { (*usuario.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut admin = sid_conocido(WinBuiltinAdministratorsSid)?;
    let niega = [usuario, admin.as_mut_ptr().cast()].map(|sid| SID_AND_ATTRIBUTES {
        Sid: sid,
        Attributes: 0,
    });
    bien(unsafe {
        CreateRestrictedToken(
            mio.as_raw_handle(),
            DISABLE_MAX_PRIVILEGE,
            niega.len() as u32,
            niega.as_ptr(),
            0,
            null(),
            0,
            null(),
            &mut h,
        )
    })?;
    let menos = unsafe { dueno(h) };
    poner_integridad(&menos, WinLowLabelSid)?;
    Caja::nueva()?.meter(&menos)
}

/// Lista de atributos para `CreateProcess`. Lo que apunta debe vivir más que ella.
struct Atributos(Vec<u64>);
impl Atributos {
    fn nuevos(cuantos: u32) -> io::Result<Self> {
        let mut largo = 0;
        unsafe { InitializeProcThreadAttributeList(null_mut(), cuantos, 0, &mut largo) };
        let mut a = Atributos(vec![0u64; largo.div_ceil(8)]);
        bien(unsafe { InitializeProcThreadAttributeList(a.lista(), cuantos, 0, &mut largo) })?;
        Ok(a)
    }
    fn lista(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }
    fn poner<T>(&mut self, cual: u32, valor: &[T]) -> io::Result<()> {
        bien(unsafe {
            UpdateProcThreadAttribute(
                self.lista(),
                0,
                cual as usize,
                valor.as_ptr().cast::<c_void>(),
                size_of_val(valor),
                null_mut(),
                null(),
            )
        })
    }
}
impl Drop for Atributos {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.lista()) };
    }
}

pub(super) fn ancho(s: &OsStr) -> io::Result<Vec<u16>> {
    let v: Vec<u16> = s.encode_wide().collect();
    if v.contains(&0) {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "texto con un cero",
        ))
    } else {
        Ok(v.into_iter().chain([0]).collect())
    }
}

/// Una sola línea que `CommandLineToArgvW` y el C de Microsoft vuelven a separar en los mismos argumentos.
fn linea_de_orden(programa: &OsStr, argumentos: &[OsString]) -> io::Result<Vec<u16>> {
    const COMILLA: u16 = b'"' as u16;
    const BARRA: u16 = b'\\' as u16;
    let mut linea = Vec::new();
    for (i, a) in std::iter::once(programa)
        .chain(argumentos.iter().map(OsString::as_os_str))
        .enumerate()
    {
        if i > 0 {
            linea.push(b' ' as u16);
        }
        linea.push(COMILLA);
        let mut barras = 0;
        for c in ancho(a)?.into_iter().take_while(|c| *c != 0) {
            // Las barras solo significan algo si van justo antes de una comilla.
            if c == COMILLA {
                linea.extend(std::iter::repeat_n(BARRA, barras + 1));
            }
            barras = if c == BARRA { barras + 1 } else { 0 };
            linea.push(c);
        }
        linea.extend(std::iter::repeat_n(BARRA, barras));
        linea.push(COMILLA);
    }
    if linea.len() > 32_000 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "orden demasiado larga",
        ));
    }
    linea.push(0);
    Ok(linea)
}

fn bloque_de_ambiente(orden: &Orden) -> io::Result<Vec<u16>> {
    let mut variables: Vec<(OsString, OsString)> = if orden.encierro.is_some() {
        // Windows la necesita para encontrar sus propios DLL. Nada más: el resto dice quién es la persona.
        std::env::vars_os()
            .filter(|(k, _)| k.eq_ignore_ascii_case("SystemRoot"))
            .collect()
    } else {
        std::env::vars_os()
            .filter(|(k, _)| {
                !orden
                    .ambiente
                    .iter()
                    .any(|(n, _)| k.eq_ignore_ascii_case(n))
            })
            .collect()
    };
    if orden.encierro.is_none() {
        variables.extend(
            orden
                .ambiente
                .iter()
                .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        );
    }
    let mut bloque = Vec::new();
    for (k, v) in variables {
        let mut par = k;
        par.push("=");
        par.push(v);
        bloque.extend(ancho(&par)?);
    }
    bloque.push(0);
    if bloque.len() == 1 {
        bloque.push(0);
    }
    Ok(bloque)
}

/// Políticas desde el nacimiento: aleatorizar memoria, morir si se daña el montón, sin DLL ajenos por puntos de
/// extensión, de red o de baja confianza. Las que podrían estorbar al arranque se ponen en [`encerrarse`].
const POLITICAS: u64 = 1 << 12 | 1 << 16 | 1 << 20 | 1 << 32 | 1 << 52 | 1 << 56 | 1 << 60;

/// `PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT`.
const SIN_LO_DE_TODAS: u32 = 1;

pub fn crear(orden: Orden) -> io::Result<(Control, Espera)> {
    let programa = ancho(orden.programa.as_os_str())?;
    let mut linea = linea_de_orden(orden.programa.as_os_str(), &orden.argumentos)?;
    let ambiente = bloque_de_ambiente(&orden)?;
    let carpeta = ancho(orden.carpeta.as_os_str())?;
    let job = nuevo_job(orden.encierro)?;
    let entrada: OwnedHandle = match orden.entrada {
        Some(e) => e.into(),
        None => File::open("NUL")?.into(),
    };
    let salida: OwnedHandle = orden.salida.into();
    let heredados = [entrada.as_raw_handle(), salida.as_raw_handle()];
    let trabajos = [job.as_raw_handle()];
    let mut atributos = Atributos::nuevos(5)?;
    atributos.poner(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &heredados)?;
    atributos.poner(PROC_THREAD_ATTRIBUTE_JOB_LIST, &trabajos)?;
    let (politicas, sin_hijos, estrecha) = ([POLITICAS], [1u32], [SIN_LO_DE_TODAS]);
    let mut inicio = STARTUPINFOEXW::default();
    inicio.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    inicio.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    inicio.StartupInfo.hStdInput = heredados[0];
    inicio.StartupInfo.hStdOutput = heredados[1];
    let mut nuevo = PROCESS_INFORMATION::default();
    let banderas = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT;
    let token = orden.encierro.is_some().then(token_encerrado).transpose()?;
    // Hasta el último momento: mientras se puedan heredar, cualquier otro proceso que abra Burbuja se quedaría con ellas.
    for h in heredados {
        bien(unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) })?;
    }
    let hecho = if let Some(token) = token {
        atributos.poner(PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, &politicas)?;
        atributos.poner(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &sin_hijos)?;
        if !orden.caja_comun {
            atributos.poner(
                PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
                &estrecha,
            )?;
        }
        inicio.lpAttributeList = atributos.lista();
        unsafe {
            CreateProcessAsUserW(
                token.as_raw_handle(),
                programa.as_ptr(),
                linea.as_mut_ptr(),
                null(),
                null(),
                1,
                banderas | DETACHED_PROCESS,
                ambiente.as_ptr().cast(),
                carpeta.as_ptr(),
                &inicio.StartupInfo,
                &mut nuevo,
            )
        }
    } else {
        inicio.StartupInfo.hStdError = heredados[1];
        inicio.lpAttributeList = atributos.lista();
        unsafe {
            CreateProcessW(
                programa.as_ptr(),
                linea.as_mut_ptr(),
                null(),
                null(),
                1,
                banderas | CREATE_NO_WINDOW,
                ambiente.as_ptr().cast(),
                carpeta.as_ptr(),
                &inicio.StartupInfo,
                &mut nuevo,
            )
        }
    };
    let hecho = bien(hecho);
    drop((entrada, salida));
    hecho?;
    let proceso = unsafe {
        drop(dueno(nuevo.hThread));
        dueno(nuevo.hProcess)
    };
    let otro_job = job.try_clone()?;
    Ok((
        Control(job),
        Espera {
            proceso,
            job: otro_job,
            tope: orden.encierro,
        },
    ))
}

/// La carpeta donde arranca el encerrado: una que siempre existe y no dice nada de la persona.
pub fn carpeta_neutra() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

/// Dentro del hijo, cuando ya cargó todo lo que necesita de Windows: cierra lo que durante el arranque habría
/// estorbado. La caja ya venía puesta desde que nació.
pub fn encerrarse() -> io::Result<()> {
    poner_politica(ProcessDynamicCodePolicy, 1)?;
    poner_politica(ProcessExtensionPointDisablePolicy, 1)?;
    poner_politica(ProcessFontDisablePolicy, 1)?;
    poner_politica(ProcessImageLoadPolicy, 0b111)?;
    // Falla si algún DLL ya abrió la puerta de las ventanas; lo demás del encierro sigue en pie.
    let _ = poner_politica(ProcessSystemCallDisablePolicy, 1);
    Ok(())
}
fn poner_politica(cual: PROCESS_MITIGATION_POLICY, banderas: u32) -> io::Result<()> {
    bien(unsafe {
        SetProcessMitigationPolicy(cual, (&raw const banderas).cast(), size_of::<u32>())
    })
}

/// La salida estándar sin el búfer por líneas de la biblioteca: por aquí pasan datos, no texto.
pub fn salida_directa() -> io::Result<File> {
    Ok(File::from(io::stdout().as_handle().try_clone_to_owned()?))
}

#[cfg(test)]
#[path = "windows_pruebas.rs"]
mod pruebas;
