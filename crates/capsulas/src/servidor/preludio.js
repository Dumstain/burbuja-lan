// Lo único que ve el servidor de una cápsula. `n` son las puertas a Rust: aquí se quedan, el guion no las alcanza.
// Devuelve la función por la que entra todo lo que ocurre. Lo que lee quien hace la cápsula, nombres y errores, va en inglés.
(function (n, puertos) {
  "use strict";
  const alUdp = new Map(), alTcp = new Map(), conexiones = new Map(), relojes = new Map(), alGente = [];
  let gente = [], cuenta = 0;

  const funcion = (f, donde) => {
    if (typeof f !== "function") throw new TypeError(`${donde} needs a function`);
    return f;
  };
  const puerto = (tipo, p) => {
    if (!puertos.includes(`${tipo}/${p}`)) throw new RangeError(`${tipo}/${p} is not in server.listen, in capsule.toml`);
    return p;
  };
  const reloj = (ms, f, repite, donde) => {
    funcion(f, donde);
    if (relojes.size >= 256) throw new RangeError("there are already 256 timers running");
    const id = cuenta = (cuenta + 1) >>> 0;
    n.reloj(id, ms, repite);
    relojes.set(id, { f, repite });
    return () => { if (relojes.delete(id)) n.parar(id); };
  };
  const conectar = (id, p, ip, port) => {
    const c = { recibir: null, cerrar: null };
    conexiones.set(id, c);
    const conn = Object.freeze({
      from: Object.freeze({ ip, port }),
      onData(f) { c.recibir = funcion(f, "conn.onData"); },
      onClose(f) { c.cerrar = funcion(f, "conn.onClose"); },
      send(datos) { if (conexiones.has(id)) n.tcp(id, datos); },
      close() { if (conexiones.delete(id)) n.cerrar(id); },
    });
    const f = alTcp.get(p);
    if (f) f(conn); else conn.close();
  };

  // `configurable` y `writable`, para que el guion pueda llamar `text` o `log` a algo suyo. Sin el segundo, un `var` se ignoraría callado.
  const poner = (nombre, valor) =>
    Object.defineProperty(globalThis, nombre, { value: Object.freeze(valor), enumerable: true, configurable: true, writable: true });
  poner("udp", {
    onMessage(p, f) { alUdp.set(puerto("udp", p), funcion(f, "udp.onMessage")); },
    send(p, a, datos) { n.udp(puerto("udp", p), a.ip, a.port, datos); },
  });
  poner("tcp", { onConnection(p, f) { alTcp.set(puerto("tcp", p), funcion(f, "tcp.onConnection")); } });
  poner("room", {
    people: () => gente.map(g => ({ ...g })),
    onChange(f) { alGente.push(funcion(f, "room.onChange")); },
  });
  poner("text", { toBytes: s => n.aBytes(String(s)), fromBytes: b => n.deBytes(b) });
  poner("every", (ms, f) => reloj(ms, f, true, "every"));
  poner("after", (ms, f) => reloj(ms, f, false, "after"));
  poner("log", (...cosas) => n.registro(cosas.map(c => typeof c === "string" ? c : JSON.stringify(c) ?? String(c)).join(" ")));

  return function (que, a, b, c, d) {
    switch (que) {
      case "udp": { const f = alUdp.get(a); if (f) f({ ip: b, port: c }, d); break; }
      case "tcp": { const f = conexiones.get(a)?.recibir; if (f) f(b); break; }
      case "conecto": conectar(a, b, c, d); break;
      case "cerro": { const f = conexiones.get(a)?.cerrar; conexiones.delete(a); if (f) f(); break; }
      case "reloj": { const r = relojes.get(a); if (r) { if (!r.repite) relojes.delete(a); r.f(); } break; }
      case "gente":
        gente = [];
        for (let i = 1; i < arguments.length; i += 3) gente.push({ name: arguments[i], ip: arguments[i + 1], host: arguments[i + 2] });
        for (const f of alGente) f(gente.map(g => ({ ...g })));
    }
  };
})
