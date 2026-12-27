// Corre en la PC del anfitrión. Aquí no hay fetch, ni archivos, ni módulos: solo lo que se usa en este ejemplo.

// 1. UDP: cada paquete llega suelto. `de` es {ip, puerto} y `datos` es un Uint8Array.
//    Muchos juegos viejos buscan partidas así: gritan una pregunta y el servidor contesta.
udp.alRecibir(47800, (de, datos) => {
  if (texto.deBytes(datos).trim() !== "quien") return; // lo que no entiendas, ignóralo
  const nombres = sala.gente().map(persona => persona.nombre);
  udp.mandar(47800, de, texto.aBytes(nombres.join(", ")));
});

// 2. TCP: una conexión abierta por persona. Este chat repite a todos lo que escribe cada quien.
const conectados = new Set();

tcp.alConectar(47800, conexion => {
  const persona = sala.gente().find(p => p.ip === conexion.de.ip);
  const nombre = persona ? persona.nombre : "alguien";
  let renglon = "";

  conectados.add(conexion);
  decir(`* entró ${nombre}`);

  conexion.alRecibir(datos => {
    // TCP no respeta tus mensajes: pueden llegar pegados o en pedazos. Junta hasta el salto de línea.
    renglon += texto.deBytes(datos);
    if (renglon.length > 2000) return conexion.cerrar(); // nunca guardes sin tope lo que manda otro
    const partes = renglon.split("\n");
    renglon = partes.pop();
    for (const parte of partes) decir(`${nombre}: ${parte.trim()}`);
  });
  conexion.alCerrar(() => {
    conectados.delete(conexion);
    decir(`* salió ${nombre}`);
  });
});

function decir(frase) {
  registro(frase); // se ve en «Cómo jugar», en la PC del anfitrión
  const datos = texto.aBytes(frase + "\n");
  for (const conexion of conectados) conexion.mandar(datos);
}

// 3. Relojes: cada(ms, f) repite y tras(ms, f) corre una vez. Los dos devuelven una función que los detiene.
cada(60_000, () => registro(`${conectados.size} en el chat`));

// 4. La sala avisa cuando alguien entra o sale.
sala.alCambiar(gente => registro(`en la sala: ${gente.map(p => p.nombre).join(", ")}`));
