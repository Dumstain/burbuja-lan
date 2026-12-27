//! Un paquete, una respuesta: cada caso contra una PC recién encendida.
mod ayuda;
use ayuda::*;
use comun::{
    api::Motivo,
    paquete::{UDP, bandera::*},
};
use escudo::Causa::{self, *};

#[test]
fn casos_de_entrada() {
    let ruido = |p| udp(ANA, 40000, YO, p);
    let casos: Vec<(&str, Vec<u8>, Result<(), Causa>)> = vec![
        ("juego por UDP", ruido(50001), Ok(())),
        (
            "juego por TCP escuchando en ::",
            tcp(ANA, 40000, YO, 7777, SYN),
            Ok(()),
        ),
        (
            "juego atado a la IP de la burbuja, escrita como IPv6",
            tcp(ANA, 40000, YO, 9003, SYN),
            Ok(()),
        ),
        (
            "saludo del juego a toda la sala",
            udp(ANA, 50001, TODOS, 50001),
            Ok(()),
        ),
        (
            "saludo al final de la red",
            udp(ANA, 50001, "192.168.213.255", 50001),
            Ok(()),
        ),
        (
            "Minecraft anuncia su partida",
            udp(ANA, 40000, "224.0.2.60", 4445),
            Ok(()),
        ),
        (
            "programa que solo escucha en esta PC",
            tcp(ANA, 40000, YO, 9000, SYN),
            Err(Nadie),
        ),
        (
            "programa atado a la red de la casa",
            tcp(ANA, 40000, YO, 9001, SYN),
            Err(Nadie),
        ),
        (
            "programa que solo escucha en ::1",
            tcp(ANA, 40000, YO, 9002, SYN),
            Err(Nadie),
        ),
        (
            "archivos compartidos, aunque los abra un juego",
            tcp(ANA, 40000, YO, 445, SYN),
            Err(Cerrado),
        ),
        (
            "escritorio remoto",
            tcp(ANA, 40000, YO, 3389, SYN),
            Err(Cerrado),
        ),
        ("SSH", tcp(ANA, 40000, YO, 22, SYN), Err(Cerrado)),
        ("VNC", tcp(ANA, 40000, YO, 5905, SYN), Err(Cerrado)),
        ("DHCP falso", udp(ANA, 67, YO, 68), Err(Cerrado)),
        (
            "mDNS a todos",
            udp(ANA, 5353, "224.0.0.251", 5353),
            Err(Cerrado),
        ),
        (
            "servidor de desarrollo",
            tcp(ANA, 40000, YO, 3000, SYN),
            Err(Programa(Motivo::Trabajo)),
        ),
        (
            "base de datos en ::",
            tcp(ANA, 40000, YO, 5432, SYN),
            Err(Programa(Motivo::Trabajo)),
        ),
        (
            "aviso a un programa de fondo",
            udp(ANA, 17500, TODOS, 17500),
            Err(Programa(Motivo::Trabajo)),
        ),
        (
            "servicio del sistema",
            ruido(5050),
            Err(Programa(Motivo::Sistema)),
        ),
        (
            "programa de otro usuario",
            tcp(ANA, 40000, YO, 8000, SYN),
            Err(Programa(Motivo::Sistema)),
        ),
        (
            "programa que el sistema no deja mirar",
            tcp(ANA, 40000, YO, 8001, SYN),
            Err(Programa(Motivo::Sistema)),
        ),
        (
            "programa que ya corría",
            tcp(ANA, 40000, YO, 34197, SYN),
            Err(Programa(Motivo::Antes)),
        ),
        (
            "aviso a un programa que ya corría",
            udp(ANA, 34197, TODOS, 34197),
            Err(Programa(Motivo::Antes)),
        ),
        ("puerto sin nadie", ruido(1234), Err(Nadie)),
        ("puerto 0", ruido(0), Err(Nadie)),
        (
            "mismo número, otro protocolo",
            tcp(ANA, 40000, YO, 50001, SYN),
            Err(Nadie),
        ),
        (
            "respuesta que nadie pidió",
            tcp(ANA, 7777, YO, 7777, SYN | ACK),
            Err(SinFlujo),
        ),
        (
            "ACK suelto a un puerto abierto",
            tcp(ANA, 41000, YO, 7777, ACK),
            Err(SinFlujo),
        ),
        ("RST suelto", tcp(ANA, 41000, YO, 7777, RST), Err(SinFlujo)),
        (
            "TCP sin banderas",
            tcp(ANA, 41000, YO, 7777, 0),
            Err(SinFlujo),
        ),
        (
            "SYN con FIN",
            tcp(ANA, 40000, YO, 7777, SYN | FIN),
            Err(Raro),
        ),
        (
            "SYN con RST",
            tcp(ANA, 40000, YO, 7777, SYN | RST),
            Err(Raro),
        ),
        (
            "TCP a toda la sala",
            tcp(ANA, 40000, TODOS, 7777, SYN),
            Err(Protocolo),
        ),
        ("dice venir de mí", udp(YO, 40000, YO, 50001), Err(Origen)),
        (
            "dice venir de fuera",
            udp("8.8.8.8", 40000, YO, 50001),
            Err(Origen),
        ),
        (
            "dice venir de toda la red",
            udp("192.168.213.255", 40000, YO, 50001),
            Err(Origen),
        ),
        (
            "dice venir de esta PC por dentro",
            udp("127.0.0.1", 40000, YO, 50001),
            Err(Origen),
        ),
        (
            "va para otra persona",
            udp(ANA, 40000, BETO, 50001),
            Err(Destino),
        ),
        (
            "va para la red de la casa",
            udp(ANA, 40000, "192.168.1.255", 50001),
            Err(Destino),
        ),
        (
            "va para 127.0.0.1",
            udp(ANA, 40000, "127.0.0.1", 50001),
            Err(Destino),
        ),
        (
            "otro protocolo (GRE)",
            ipv4(47, ANA, YO, &[0; 40]),
            Err(Protocolo),
        ),
        (
            "IGMP",
            ipv4(2, ANA, "224.0.0.1", &[0x11, 0, 0, 0, 0, 0, 0, 0]),
            Err(Protocolo),
        ),
        ("eco", icmp(ANA, YO, 8, 1, b"abc"), Ok(())),
        (
            "eco a toda la sala",
            icmp(ANA, TODOS, 8, 1, b"abc"),
            Err(Protocolo),
        ),
        (
            "respuesta de eco que no pedí",
            icmp(ANA, YO, 0, 1, b"abc"),
            Err(SinFlujo),
        ),
        (
            "desvío de ruta",
            icmp(ANA, YO, 5, 0, &udp(YO, 1, ANA, 2)),
            Err(Protocolo),
        ),
        (
            "anuncio de router",
            icmp(ANA, YO, 9, 0, &[0; 8]),
            Err(Protocolo),
        ),
        (
            "trozo suelto",
            trozo(ipv4(UDP, ANA, YO, &[0; 64]), 9, 1480, false),
            Err(Trozo),
        ),
        (
            "TCP partido",
            trozo(tcp(ANA, 40000, YO, 7777, SYN), 9, 0, true),
            Err(Trozo),
        ),
    ];
    for (nombre, p, esperado) in &casos {
        assert_eq!(&pc().entra(p), esperado, "{nombre}");
    }
    let malos = casos.iter().filter(|c| c.2.is_err()).count() as u64;
    let b = pc();
    for (_, p, _) in &casos {
        let _ = b.entra(p);
    }
    assert_eq!(b.escudo.vista().detenidos, malos);
}

#[test]
fn casos_de_salida() {
    let casos: Vec<(&str, Vec<u8>, Result<(), Causa>)> = vec![
        ("juego", udp(YO, 50001, ANA, 50001), Ok(())),
        (
            "juego que busca partidas",
            udp(YO, 50001, TODOS, 50001),
            Ok(()),
        ),
        (
            "programa recién abierto que busca partidas",
            udp(YO, 40123, TODOS, 27015),
            Ok(()),
        ),
        ("conexión nueva", tcp(YO, 40000, ANA, 7777, SYN), Ok(())),
        ("eco", icmp(YO, ANA, 8, 1, b""), Ok(())),
        ("NetBIOS", udp(YO, 137, "192.168.213.255", 137), Err(Ruido)),
        ("SSDP", udp(YO, 50500, "239.255.255.250", 1900), Err(Ruido)),
        ("mDNS", udp(YO, 5353, "224.0.0.251", 5353), Err(Ruido)),
        ("LLMNR", udp(YO, 50500, "224.0.0.252", 5355), Err(Ruido)),
        ("WSD", udp(YO, 50500, "239.255.255.250", 3702), Err(Ruido)),
        ("DHCP", udp(YO, 68, TODOS, 67), Err(Ruido)),
        (
            "respuesta de mDNS a una persona",
            udp(YO, 5353, ANA, 40000),
            Err(Ruido),
        ),
        (
            "Dropbox se anuncia",
            udp(YO, 17500, TODOS, 17500),
            Err(Ruido),
        ),
        (
            "programa que ya corría se anuncia",
            udp(YO, 34197, TODOS, 34197),
            Err(Ruido),
        ),
        (
            "programa que ya corría habla con una persona",
            udp(YO, 34197, ANA, 34197),
            Ok(()),
        ),
        (
            "IGMP",
            ipv4(2, YO, "224.0.0.22", &[0x22, 0, 0, 0, 0, 0, 0, 0]),
            Err(Ruido),
        ),
        ("busca routers", icmp(YO, ANA, 10, 0, b""), Err(Ruido)),
        (
            "archivos compartidos de otra persona",
            tcp(YO, 40000, ANA, 445, SYN),
            Err(Cerrado),
        ),
        (
            "escritorio remoto de otra persona",
            udp(YO, 40000, ANA, 3389),
            Err(Cerrado),
        ),
        (
            "con otro origen",
            udp("192.168.1.50", 40000, ANA, 50001),
            Err(Origen),
        ),
        (
            "hacia internet",
            udp(YO, 40000, "8.8.8.8", 53),
            Err(Destino),
        ),
        ("hacia mí", udp(YO, 40000, YO, 53), Err(Destino)),
        (
            "TCP a medias que nadie empezó",
            tcp(YO, 7777, ANA, 40000, ACK),
            Err(SinFlujo),
        ),
        (
            "trozo suelto",
            trozo(ipv4(UDP, YO, ANA, &[0; 64]), 9, 1480, false),
            Err(Trozo),
        ),
    ];
    for (nombre, p, esperado) in &casos {
        let b = pc();
        assert_eq!(&b.sale(p), esperado, "{nombre}");
        assert_eq!(
            b.escudo.vista().detenidos,
            0,
            "lo que se calla al salir no es un ataque"
        );
    }
}
