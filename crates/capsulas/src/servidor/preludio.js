// Lo único que ve el servidor de una cápsula. `n` son las puertas a Rust: aquí se quedan, el guion no las alcanza.
// Devuelve la función por la que entra todo lo que ocurre.
(function (n, puertos) {
  "use strict";
  const alUdp = new Map(), alTcp = new Map(), conexiones = new Map(), relojes = new Map(), alGente = [];
  let gente = [], cuenta = 0;

  const funcion = (f, donde) => {
    if (typeof f !== "function") throw new TypeError(`${donde} necesita una función`);
    return f;
  };
  const puerto = (tipo, p) => {
    if (!puertos.includes(`${tipo}/${p}`)) throw new RangeError(`${tipo}/${p} no está en «escucha» de capsula.toml`);
    return p;
  };
  const reloj = (ms, f, repite, donde) => {
    funcion(f, donde);
    if (relojes.size >= 256) throw new RangeError("hay más de 256 relojes en marcha");
    const id = cuenta = (cuenta + 1) >>> 0;
    n.reloj(id, ms, repite);
    relojes.set(id, { f, repite });
    return () => { if (relojes.delete(id)) n.parar(id); };
  };
  const conectar = (id, p, ip, puertoDe) => {
    const c = { recibir: null, cerrar: null };
    conexiones.set(id, c);
    const conexion = Object.freeze({
      de: Object.freeze({ ip, puerto: puertoDe }),
      alRecibir(f) { c.recibir = funcion(f, "conexion.alRecibir"); },
      alCerrar(f) { c.cerrar = funcion(f, "conexion.alCerrar"); },
      mandar(datos) { if (conexiones.has(id)) n.tcp(id, datos); },
      cerrar() { if (conexiones.delete(id)) n.cerrar(id); },
    });
    const f = alTcp.get(p);
    if (f) f(conexion); else conexion.cerrar();
  };

  const poner = (nombre, valor) => Object.defineProperty(globalThis, nombre, { value: Object.freeze(valor), enumerable: true });
  poner("udp", {
    alRecibir(p, f) { alUdp.set(puerto("udp", p), funcion(f, "udp.alRecibir")); },
    mandar(p, a, datos) { n.udp(puerto("udp", p), a.ip, a.puerto, datos); },
  });
  poner("tcp", { alConectar(p, f) { alTcp.set(puerto("tcp", p), funcion(f, "tcp.alConectar")); } });
  poner("sala", {
    gente: () => gente.map(g => ({ ...g })),
    alCambiar(f) { alGente.push(funcion(f, "sala.alCambiar")); },
  });
  poner("texto", { aBytes: s => n.aBytes(String(s)), deBytes: b => n.deBytes(b) });
  poner("cada", (ms, f) => reloj(ms, f, true, "cada"));
  poner("tras", (ms, f) => reloj(ms, f, false, "tras"));
  poner("registro", (...cosas) => n.registro(cosas.map(c => typeof c === "string" ? c : JSON.stringify(c) ?? String(c)).join(" ")));

  return function (que, a, b, c, d) {
    switch (que) {
      case "udp": { const f = alUdp.get(a); if (f) f({ ip: b, puerto: c }, d); break; }
      case "tcp": { const f = conexiones.get(a)?.recibir; if (f) f(b); break; }
      case "conecto": conectar(a, b, c, d); break;
      case "cerro": { const f = conexiones.get(a)?.cerrar; conexiones.delete(a); if (f) f(); break; }
      case "reloj": { const r = relojes.get(a); if (r) { if (!r.repite) relojes.delete(a); r.f(); } break; }
      case "gente":
        gente = [];
        for (let i = 1; i < arguments.length; i += 3) gente.push({ nombre: arguments[i], ip: arguments[i + 1], anfitrion: arguments[i + 2] });
        for (const f of alGente) f(gente.map(g => ({ ...g })));
    }
  };
})
