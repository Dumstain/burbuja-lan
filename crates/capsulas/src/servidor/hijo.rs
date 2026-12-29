//! El proceso encerrado: un hilo con JavaScript y otro que lee lo que manda Burbuja.
use super::mensajes::{
    AlHijo, AlPadre, TOPE_AL_HIJO, TOPE_REGISTRO, TOPE_TCP, TOPE_UDP, escribir, leer,
};
use crate::{Persona, encierro};
use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, Source,
    builtins::promise::{OperationType, Promise, PromiseState},
    context::{ContextBuilder, HostHooks},
    js_string,
    module::IdleModuleLoader,
    object::{
        FunctionObjectBuilder,
        builtins::{AlignedVec, JsArray, JsArrayBuffer, JsPromise, JsUint8Array},
    },
};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs::File,
    io::{self, BufWriter, Write},
    net::Ipv4Addr,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    process,
    rc::Rc,
    sync::mpsc,
    thread,
};

/// Las llamadas de JavaScript a Rust y de vuelta gastan pila de verdad; con la de 1 MB de Windows no alcanza.
const PILA: usize = 16 << 20;

/// Lo que corre `burbuja --capsula`. Habla por la entrada y la salida estándar, y no hace nada si no se lo piden.
pub fn encerrado(argumentos: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    let comprobar = match argumentos {
        [] => None,
        [a, tcp, udp] if a == "--comprobar" => match (tcp.parse::<u16>(), udp.parse::<u16>()) {
            (Ok(tcp), Ok(udp)) => Some((tcp, udp)),
            _ => return 2,
        },
        _ => return 2,
    };
    // Usa la fuente de azar mientras todavía se puede abrir: Windows y Linux la dejan lista para después.
    let _ = HashMap::<u8, u8>::new();
    // Con la biblioteca de red ya preparada, los intentos de después prueban al encierro y no a la biblioteca. La de Rust
    // entra en pánico si Windows no la deja preparar.
    let con_red =
        comprobar.is_some() && catch_unwind(|| std::net::UdpSocket::bind("127.0.0.1:0")).is_ok();
    let Ok(salida) = encierro::salida_directa() else {
        return 3;
    };
    let (listo, ya_esta_listo) = mpsc::channel();
    let (encierra, encerrado) = mpsc::channel();
    let (manda, recibe) = mpsc::channel();
    let hilo = thread::Builder::new().stack_size(PILA).spawn(move || {
        // Un motor de práctica: obliga al sistema a cargar todo lo que el de verdad vaya a pedir.
        let Ok(practica) = nuevo_contexto(1 << 20, Default::default()) else {
            process::exit(4)
        };
        if listo.send(()).is_err() || encerrado.recv().is_err() {
            process::exit(5);
        }
        drop(practica);
        // Un pánico solo tumbaría este hilo, y el proceso se quedaría vivo sin contestar.
        let codigo = catch_unwind(AssertUnwindSafe(|| match comprobar {
            Some((tcp, udp)) => super::comprobar::comprobar(salida, tcp, udp, con_red),
            None => correr(recibe, salida),
        }));
        process::exit(codigo.unwrap_or(101))
    });
    // Encerrarse antes de que el hilo termine de nacer lo mataría a medias: en Linux, la biblioteca del sistema lo da de alta
    // en el núcleo (`rseq`) con una llamada que el filtro no permite, y si no puede, tumba el proceso.
    if hilo.is_err()
        || ya_esta_listo.recv().is_err()
        || encierro::encerrarse().is_err()
        || encierra.send(()).is_err()
    {
        return 6;
    }
    let mut entrada = io::stdin().lock();
    while let Ok(Some(m)) = leer::<AlHijo>(&mut entrada, TOPE_AL_HIJO) {
        if manda.send(m).is_err() {
            break;
        }
    }
    // Burbuja cerró o murió: aquí se acaba, aunque el otro hilo esté dando vueltas.
    process::exit(0)
}

fn correr(recibe: mpsc::Receiver<AlHijo>, salida: File) -> i32 {
    let mut salida = BufWriter::with_capacity(64 << 10, salida);
    if escribir(&mut salida, &AlPadre::Encerrado)
        .and_then(|()| salida.flush())
        .is_err()
    {
        return 0;
    }
    let Ok(AlHijo::Inicio {
        archivo,
        guion,
        ip,
        puertos,
        memoria,
        gente,
    }) = recibe.recv()
    else {
        return 7;
    };
    let puerta = Rc::new(Puerta {
        salida: RefCell::new(salida),
        ip,
    });
    let mut motor = match Motor::nuevo(puerta.clone(), &archivo, &guion, &puertos, memoria, &gente)
    {
        Ok(m) => m,
        Err(e) => {
            puerta.mandar(&AlPadre::NoCarga(corto(&e)));
            puerta.vaciar();
            return 0;
        }
    };
    loop {
        puerta.mandar(&AlPadre::Hecho);
        puerta.vaciar();
        let Ok(m) = recibe.recv() else { return 0 };
        if let Err(e) = motor.entregar(m) {
            puerta.registrar(&format!("error: {}", queja(&e)));
        }
    }
}

/// La salida hacia Burbuja, compartida por todas las funciones que ve el guion.
struct Puerta {
    salida: RefCell<BufWriter<File>>,
    ip: Ipv4Addr,
}
impl Puerta {
    fn mandar(&self, m: &AlPadre) {
        // Si no se puede escribir, Burbuja ya no está.
        if escribir(&mut *self.salida.borrow_mut(), m).is_err() {
            process::exit(0);
        }
    }
    fn vaciar(&self) {
        if self.salida.borrow_mut().flush().is_err() {
            process::exit(0);
        }
    }
    fn registrar(&self, s: &str) {
        self.mandar(&AlPadre::Registro(corto(s)));
        // Enseguida: si la función se queda trabada, esto es lo que dirá dónde iba.
        self.vaciar();
    }
}
/// Qué falló y en qué renglón del guion. Sin los pasos por dentro del preludio, que no son de quien hizo la cápsula, y sin toda la
/// cadena de llamadas: una recursión llenaría el registro.
fn queja(e: &JsError) -> String {
    let e = e.to_string();
    let suyos = e.lines().filter_map(|r| match r.split_once(" (burbuja:") {
        Some((paso, _)) if paso.starts_with("    at ") => None,
        // El mensaje nombra el renglón del preludio que llamó a la función; el del guion viene en el que sigue.
        Some((mensaje, _)) => Some(mensaje),
        None => Some(r),
    });
    suyos.take(3).collect::<Vec<_>>().join("\n")
}
fn corto(s: &str) -> String {
    s.chars().take(TOPE_REGISTRO).collect()
}

/// Promesas que fallaron y que nadie atendió: sin esto, un error dentro de una función `async` sería mudo.
type Rechazos = Rc<RefCell<Vec<JsObject>>>;

struct Ganchos {
    memoria: u64,
    rechazos: Rechazos,
}
impl HostHooks for Ganchos {
    fn promise_rejection_tracker(
        &self,
        promesa: &JsObject<Promise>,
        que: OperationType,
        _: &mut Context,
    ) {
        let promesa = promesa.clone().upcast();
        let mut v = self.rechazos.borrow_mut();
        match que {
            OperationType::Reject if v.len() < 100 => v.push(promesa),
            OperationType::Reject => {}
            OperationType::Handle => v.retain(|p| !JsObject::equals(p, &promesa)),
        }
    }
    /// La zona horaria diría dónde vive la persona, y leerla necesita permisos que ya no hay.
    fn local_timezone_offset_seconds(&self, _: i64) -> i32 {
        0
    }
    fn max_buffer_size(&self, _: &mut Context) -> u64 {
        self.memoria
    }
}

fn nuevo_contexto(memoria: u64, rechazos: Rechazos) -> JsResult<Context> {
    ContextBuilder::new()
        // El de omisión lee archivos: `import("./x.js")` llegaría al disco.
        .module_loader(Rc::new(IdleModuleLoader))
        .host_hooks(Rc::new(Ganchos { memoria, rechazos }))
        .build()
}

struct Motor {
    contexto: Context,
    entrega: JsObject,
    rechazos: Rechazos,
    puerta: Rc<Puerta>,
}

impl Motor {
    fn nuevo(
        puerta: Rc<Puerta>,
        archivo: &str,
        guion: &str,
        puertos: &[String],
        memoria: u64,
        gente: &[Persona],
    ) -> Result<Self, String> {
        let rechazos = Rechazos::default();
        let mut cx = nuevo_contexto(memoria, rechazos.clone()).map_err(|e| e.to_string())?;
        cx.insert_data(puerta.clone());
        let mut preparar = || -> JsResult<JsObject> {
            let n = JsObject::with_null_proto();
            let funciones: [(JsString, NativeFunction); 8] = [
                (js_string!("udp"), NativeFunction::from_fn_ptr(js_udp)),
                (js_string!("tcp"), NativeFunction::from_fn_ptr(js_tcp)),
                (js_string!("cerrar"), NativeFunction::from_fn_ptr(js_cerrar)),
                (js_string!("reloj"), NativeFunction::from_fn_ptr(js_reloj)),
                (js_string!("parar"), NativeFunction::from_fn_ptr(js_parar)),
                (
                    js_string!("registro"),
                    NativeFunction::from_fn_ptr(js_registro),
                ),
                (
                    js_string!("aBytes"),
                    NativeFunction::from_fn_ptr(js_a_bytes),
                ),
                (
                    js_string!("deBytes"),
                    NativeFunction::from_fn_ptr(js_de_bytes),
                ),
            ];
            for (nombre, f) in funciones {
                let f = FunctionObjectBuilder::new(cx.realm(), f).build();
                n.set(nombre, f, true, &mut cx)?;
            }
            let puertos = JsArray::from_iter(
                puertos
                    .iter()
                    .map(|p| JsValue::from(js_string!(p.as_str()))),
                &mut cx,
            );
            let preludio = cx.eval(
                Source::from_bytes(include_bytes!("preludio.js")).with_path(Path::new("burbuja")),
            )?;
            let preludio = preludio
                .as_object()
                .ok_or_else(|| JsNativeError::typ().with_message("preludio"))?;
            let entrega =
                preludio.call(&JsValue::undefined(), &[n.into(), puertos.into()], &mut cx)?;
            Ok(entrega
                .as_object()
                .ok_or_else(|| JsNativeError::typ().with_message("preludio"))?
                .clone())
        };
        let entrega = preparar().map_err(|e| e.to_string())?;
        let mut motor = Motor {
            contexto: cx,
            entrega,
            rechazos,
            puerta,
        };
        motor.gente(gente).map_err(|e| e.to_string())?;
        motor
            .contexto
            .eval(Source::from_bytes(guion).with_path(Path::new(archivo)))
            .map_err(|e| queja(&e))?;
        motor.pendientes().map_err(|e| e.to_string())?;
        Ok(motor)
    }

    fn entregar(&mut self, m: AlHijo) -> JsResult<()> {
        let ip = |ip: Ipv4Addr| JsValue::from(js_string!(ip.to_string()));
        let que = |s: &'static str| JsValue::from(js_string!(s));
        let argumentos = match m {
            AlHijo::Inicio { .. } => return Ok(()),
            AlHijo::Gente(g) => {
                self.gente(&g)?;
                return self.pendientes();
            }
            AlHijo::Udp { puerto, de, datos } => vec![
                que("udp"),
                puerto.into(),
                ip(de.0),
                de.1.into(),
                bytes_a_js(&datos, &mut self.contexto)?,
            ],
            AlHijo::Conecto {
                conexion,
                puerto,
                de,
            } => vec![
                que("conecto"),
                conexion.into(),
                puerto.into(),
                ip(de.0),
                de.1.into(),
            ],
            AlHijo::Tcp { conexion, datos } => vec![
                que("tcp"),
                conexion.into(),
                bytes_a_js(&datos, &mut self.contexto)?,
            ],
            AlHijo::Cerro { conexion } => vec![que("cerro"), conexion.into()],
            AlHijo::Reloj { reloj } => vec![que("reloj"), reloj.into()],
        };
        let r = self
            .entrega
            .call(&JsValue::undefined(), &argumentos, &mut self.contexto);
        // Aunque la función falle, lo que dejó pendiente se atiende.
        self.pendientes()?;
        r.map(|_| ())
    }

    fn gente(&mut self, gente: &[Persona]) -> JsResult<()> {
        let mut argumentos = vec![JsValue::from(js_string!("gente"))];
        for p in gente {
            argumentos.extend([
                js_string!(p.nombre.as_str()).into(),
                js_string!(p.ip.to_string()).into(),
                p.anfitrion.into(),
            ]);
        }
        self.entrega
            .call(&JsValue::undefined(), &argumentos, &mut self.contexto)
            .map(|_| ())
    }

    fn pendientes(&mut self) -> JsResult<()> {
        let r = self.contexto.run_jobs();
        for p in self.rechazos.take() {
            if let Ok(p) = JsPromise::from_object(p)
                && let PromiseState::Rejected(e) = p.state()
            {
                let e = queja(&JsError::from_opaque(e));
                self.puerta.registrar(&format!("error in a promise: {e}"));
            }
        }
        r
    }
}

fn bytes_a_js(datos: &[u8], cx: &mut Context) -> JsResult<JsValue> {
    let bufer = JsArrayBuffer::from_byte_block(AlignedVec::from_slice(0, datos), cx)?;
    Ok(JsUint8Array::from_array_buffer(bufer, cx)?.into())
}

fn puerta(cx: &Context) -> JsResult<Rc<Puerta>> {
    cx.get_data::<Rc<Puerta>>()
        .cloned()
        .ok_or_else(|| JsNativeError::error().with_message("no output").into())
}
fn malo<T>(que: impl Into<String>) -> JsResult<T> {
    Err(JsNativeError::typ().with_message(que.into()).into())
}
fn entero(args: &[JsValue], i: usize, tope: u32, que: &str) -> JsResult<u32> {
    match args.get(i).and_then(JsValue::as_number) {
        Some(n) if n.fract() == 0.0 && (0.0..=f64::from(tope)).contains(&n) => Ok(n as u32),
        _ => malo(format!("{que} must be a whole number from 0 to {tope}")),
    }
}
fn bytes(args: &[JsValue], i: usize, tope: usize, cx: &mut Context) -> JsResult<Vec<u8>> {
    let Some(datos) = args
        .get(i)
        .and_then(JsValue::as_object)
        .and_then(|o| JsUint8Array::from_object(o.clone()).ok())
    else {
        return malo("data must be a Uint8Array; for text, use text.toBytes(\"…\")");
    };
    let datos = datos.to_vec(cx)?;
    if datos.len() > tope {
        malo(format!(
            "data has {} bytes and the limit is {tope}",
            datos.len()
        ))
    } else {
        Ok(datos)
    }
}

fn js_udp(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let puerta = puerta(cx)?;
    let puerto = entero(args, 0, 65535, "port")? as u16;
    let ip = args
        .get(1)
        .and_then(JsValue::as_string)
        .and_then(|s| s.to_std_string_lossy().parse::<Ipv4Addr>().ok());
    let Some(ip) = ip else {
        return malo("to must be an address, like {ip: \"192.168.0.1\", port: 1234}");
    };
    if !super::de_la_burbuja(puerta.ip, ip) {
        return malo("that address is not in the bubble");
    }
    let destino = entero(args, 2, 65535, "to.port")? as u16;
    let datos = bytes(args, 3, TOPE_UDP, cx)?;
    puerta.mandar(&AlPadre::Udp {
        puerto,
        a: (ip, destino),
        datos,
    });
    Ok(JsValue::undefined())
}
fn js_tcp(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let conexion = entero(args, 0, u32::MAX, "the connection")?;
    let datos = bytes(args, 1, TOPE_TCP, cx)?;
    puerta(cx)?.mandar(&AlPadre::Tcp { conexion, datos });
    Ok(JsValue::undefined())
}
fn js_cerrar(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let conexion = entero(args, 0, u32::MAX, "the connection")?;
    puerta(cx)?.mandar(&AlPadre::Cerrar { conexion });
    Ok(JsValue::undefined())
}
fn js_reloj(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let reloj = entero(args, 0, u32::MAX, "the timer")?;
    let ms = match args.get(1).and_then(JsValue::as_number) {
        Some(n) if (0.0..=86_400_000.0).contains(&n) => n as u32,
        _ => return malo("ms must be a number from 0 to 86400000 (one day)"),
    };
    puerta(cx)?.mandar(&AlPadre::Reloj {
        reloj,
        ms,
        repite: args.get(2).is_some_and(JsValue::to_boolean),
    });
    Ok(JsValue::undefined())
}
fn js_parar(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let reloj = entero(args, 0, u32::MAX, "the timer")?;
    puerta(cx)?.mandar(&AlPadre::Parar { reloj });
    Ok(JsValue::undefined())
}
fn js_registro(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let s = args
        .first()
        .and_then(JsValue::as_string)
        .map(|s| s.to_std_string_lossy())
        .unwrap_or_default();
    puerta(cx)?.registrar(&s);
    Ok(JsValue::undefined())
}
fn js_a_bytes(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let s = args
        .first()
        .and_then(JsValue::as_string)
        .map(|s| s.to_std_string_lossy())
        .unwrap_or_default();
    bytes_a_js(s.as_bytes(), cx)
}
fn js_de_bytes(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let datos = bytes(args, 0, usize::MAX, cx)?;
    Ok(js_string!(String::from_utf8_lossy(&datos).as_ref()).into())
}
