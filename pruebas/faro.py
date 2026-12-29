"""Prueba un faro de verdad. Crea máquinas nuevas dentro de esta (QEMU, 1 procesador y 1 GB, como la de Vultr), les pega lo mismo que se
le pega a la de verdad (herramientas/faro) y les hace lo que les va a pasar: el nombre que llega tarde, reinicios, apagones, procesos
que mueren o se traban, el tope del mes y la renovación del certificado.

    sudo python3 pruebas/faro.py maquina --commit <uno ya publicado> --extremos target/release/examples/faro --informe faro.json
    sudo python3 pruebas/faro.py carga   --commit <uno ya publicado> --extremos target/release/examples/faro --informe carga.json

CAMBIA LA RED de la máquina donde corre: es para una desechable (.github/workflows/faro.yml instala lo que hace falta). Los
certificados los da Pebble, el Let's Encrypt de mentira de Let's Encrypt. Solo usa la biblioteca estándar.
"""
import argparse, base64, contextlib, json, os, random, re, socket, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path

from consola import Fallo
from red_real import Informe

RAIZ = Path(__file__).resolve().parent.parent
FARO = RAIZ / "herramientas" / "faro"
NOMBRE = "mx1.faros.burbujalan.com"
GRUPO = "faro.ejemplo.org"
CASA = "10.77.0.1"  # esta máquina, vista desde las de prueba
GENTE = "10.78"  # los jugadores: cada conexión sale de una IP distinta, como en la calle
IMAGENES = {
    "ubuntu": ("https://cloud-images.ubuntu.com/noble/current/", "noble-server-cloudimg-amd64.img", "SHA256SUMS", "sha256sum"),
    "debian": ("https://cloud.debian.org/images/cloud/trixie/latest/", "debian-13-genericcloud-amd64.qcow2", "SHA512SUMS", "sha512sum"),
}
TOPE, CORTE, CABEN = (int(re.search(rf"^{v}=(\d+)", (FARO / "arranque.sh").read_text(encoding="utf-8"), re.M)[1])
                      for v in ("TOPE_GB", "CORTE_GB", "CABEN"))
# Lo que solo existe en la prueba: por dónde mirar dentro sin SSH, confiar en Pebble y el cortafuegos como lo entrega Vultr.
VENDEDOR = """#cloud-config
package_update: true
packages: [qemu-guest-agent]
ca_certs:
  trusted:
    - |
{ca}
write_files:
  - path: /var/lib/cloud/scripts/per-once/prueba.sh
    permissions: "0755"
    content: |
      #!/bin/sh
      systemctl start qemu-guest-agent
      if command -v ufw; then ufw allow 22/tcp; ufw --force enable; fi
"""


def sh(orden, **mas):
    r = subprocess.run(["bash", "-c", "set -e; " + orden], capture_output=True, text=True, **mas)
    if r.returncode:
        raise Fallo(f"{orden[:200]}: {(r.stdout + r.stderr)[-1500:]}")
    return r.stdout


def espera(que, plazo, mira, cada=1.0):
    """Repite `mira` hasta que dé algo cierto. Da eso y los segundos que tardó."""
    t = time.monotonic()
    while True:
        with contextlib.suppress(Fallo, OSError, ValueError):
            if r := mira():
                return r, round(time.monotonic() - t, 1)
        if time.monotonic() - t > plazo:
            raise Fallo(f"no llegó en {plazo} s: {que}")
        time.sleep(cada)


class Escenario:
    """La red de afuera: un cable virtual, quien reparte direcciones y nombres, y quien da certificados."""

    def __init__(self, d):
        self.d, self.procesos, self.maquinas = d, [], []
        sh(f"""
            ip link add faro0 type bridge; ip addr add {CASA}/24 dev faro0; ip link set faro0 up
            sysctl -qw net.ipv4.ip_forward=1 net.netfilter.nf_conntrack_max=1000000
            # Los jugadores salen todos de aquí: que no se les acaben los puertos.
            sysctl -qw net.ipv4.ip_local_port_range='1024 65535' net.ipv4.tcp_tw_reuse=1
            iptables -I FORWARD -i faro0 -j ACCEPT; iptables -I FORWARD -o faro0 -j ACCEPT
            iptables -t nat -A POSTROUTING -s 10.77.0.0/24 ! -o faro0 -j MASQUERADE
            nft -f - << FIN
            table ip cuenta {{
                counter puente {{ }}
                counter directorio {{ }}
                chain llega {{
                    type filter hook prerouting priority -300;
                    iifname faro0 tcp sport 443 counter name puente
                    iifname faro0 udp sport 7842 counter name puente
                    iifname faro0 tcp sport 8443 counter name directorio
                }}
            }}
FIN
        """)
        self.disfraz(True)
        self.abre("dnsmasq", "--keep-in-foreground", "--conf-file=/dev/null", "--interface=faro0", "--bind-interfaces",
                  "--dhcp-range=10.77.0.10,static", *(f"--dhcp-host=52:54:00:77:00:{n:02x},10.77.0.{n}" for n in range(10, 20)))
        # Vale 20 días: menos de los 30 con los que se renueva, así que siempre «ya toca».
        conf = {"listenAddress": f"{CASA}:14000", "managementListenAddress": f"{CASA}:15000", "certificate": f"{d}/acme.pem",
                "privateKey": f"{d}/acme.llave", "httpPort": 80, "tlsPort": 443, "retryAfter": {"authz": 1, "order": 1},
                "profiles": {"default": {"description": "", "validityPeriod": 20 * 86400}}}
        (d / "pebble.json").write_text(json.dumps({"pebble": conf}))
        sh(f"openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 -subj /CN=Pebble "
           f"-addext subjectAltName=IP:{CASA} -keyout {d}/acme.llave -out {d}/acme.pem 2>&1")
        self.abre("pebble-challtestsrv", "-dnsserver", "127.0.0.1:8053", "-management", "127.0.0.1:8055", "-defaultIPv4", "",
                  "-defaultIPv6", "", "-http01", "", "-https01", "", "-doh", "", "-tlsalpn01", "")
        # De fábrica rechaza al azar una de cada 20 peticiones, y el cuidador espera 20 minutos tras un intento fallido.
        self.abre("pebble", "-config", f"{d}/pebble.json", "-dnsserver", "127.0.0.1:8053", PEBBLE_VA_NOSLEEP="1", PEBBLE_AUTHZREUSE="0",
                  PEBBLE_WFE_NONCEREJECT="0")
        espera("Pebble", 20, lambda: sh(f"curl -fsS --cacert {d}/acme.pem https://{CASA}:15000/roots/0 > {d}/raiz.pem"
                                        f" && openssl x509 -in {d}/raiz.pem -outform der -out {d}/raiz.der && echo si"))
        self.confia = {**os.environ, "CURL_CA_BUNDLE": f"{d}/raiz.pem", "SSL_CERT_FILE": f"{d}/raiz.pem", "FARO_CA": f"{d}/raiz.der"}

    def abre(self, *orden, **entorno):
        with open(self.d / f"{Path(orden[0]).name}.log", "w") as f:
            self.procesos.append(subprocess.Popen(orden, stdout=f, stderr=f, env={**os.environ, **entorno}))

    def disfraz(self, puesto):
        """Que cada conexión hacia un faro salga de una IP distinta. Los topes del puente y del directorio son por IP."""
        sh("nft delete table ip gente 2> /dev/null || true")
        if puesto:
            mapa = ", ".join(f"{i} : {GENTE}.{i // 250}.{i % 250 + 1}" for i in range(4000))
            reglas = "".join(f"oifname faro0 {que} snat to numgen inc mod 4000 map {{ {mapa} }}\n"
                             for que in ("tcp dport { 80, 443, 8443 }", "udp dport 7842"))
            sh("nft -f -", input=f"table ip gente {{\nchain sale {{\ntype nat hook postrouting priority 90;\n{reglas}}}\n}}\n")

    def apunta(self, nombre, ip):
        """Ponerle el nombre a la máquina, como en Cloudflare."""
        cuerpo = json.dumps({"host": nombre + ".", "addresses": [ip]}).encode()
        urllib.request.urlopen("http://127.0.0.1:8055/add-a", cuerpo, timeout=10).read()
        with open("/etc/hosts", "a") as f:
            f.write(f"{ip} {nombre}\n")

    def cerrar(self):
        for p in self.procesos:
            p.kill()


class Maquina:
    """Una máquina nueva con `texto` pegado al crearla. Por dentro se mira con el agente de QEMU: no tiene SSH."""

    def __init__(self, esc, sistema, texto, procesador=100):
        n = 10 + len(esc.maquinas)
        self.ip, self.cable = f"10.77.0.{n}", f"faro{n}"
        esc.maquinas.append(self)
        self.d = esc.d / f"m{n}"
        self.d.mkdir()
        ca = "\n".join("      " + r for r in (esc.d / "acme.pem").read_text().splitlines())
        (self.d / "texto").write_bytes(texto.encode())
        (self.d / "vendedor").write_text(VENDEDOR.format(ca=ca))
        (self.d / "meta").write_text(f"instance-id: faro-{n}\nlocal-hostname: faro-{n}\n")
        sh(f"""
            cd {self.d}
            cloud-localds --vendor-data vendedor semilla.iso texto meta
            qemu-img create -q -f qcow2 -b {esc.d}/{sistema}.img -F qcow2 disco.qcow2 25G
            ip tuntap add faro{n} mode tap; ip link set faro{n} master faro0 up
        """)
        self.nace = time.monotonic()
        esc.abre("systemd-run", "--scope", "-q", "-p", f"CPUQuota={procesador}%", "-p", "CPUQuotaPeriodSec=10ms",
                 "qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-smp", "1", "-m", "1024", "-display", "none",
                 "-drive", f"file={self.d}/disco.qcow2,if=virtio", "-drive", f"file={self.d}/semilla.iso,if=virtio,format=raw",
                 "-netdev", f"tap,id=r,ifname=faro{n},script=no,downscript=no,vhost=on",
                 "-device", f"virtio-net-pci,netdev=r,mac=52:54:00:77:00:{n:02x}", "-serial", f"file:{self.d}/consola.log",
                 "-chardev", f"socket,path={self.d}/agente,server=on,wait=off,id=a", "-device", "virtio-serial",
                 "-device", "virtserialport,chardev=a,name=org.qemu.guest_agent.0", "-qmp", f"unix:{self.d}/qmp,server=on,wait=off")

    def _pide(self, zocalo, *ordenes):
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(15)
            s.connect(str(self.d / zocalo))
            f = s.makefile("rw")
            if zocalo == "agente":  # lo que haya quedado de antes no es para nosotros
                yo = random.randrange(1 << 30)
                f.write(json.dumps({"execute": "guest-sync", "arguments": {"id": yo}}) + "\n")
                f.flush()
                while json.loads(f.readline()).get("return") != yo:
                    pass
            for o in ordenes:
                f.write(json.dumps(o) + "\n")
                f.flush()
                r = json.loads(f.readline())
                while "return" not in r and "error" not in r:
                    r = json.loads(f.readline())
                if "error" in r:
                    raise Fallo(str(r["error"]))
            return r["return"]

    def _lanza(self, orden):
        return self._pide("agente", {"execute": "guest-exec", "arguments": {
            "path": "/bin/bash", "arg": ["-c", orden], "capture-output": True}})["pid"]

    def corre(self, orden, plazo=60, vale=False):
        """Corre `orden` dentro, como root, y da lo que escribió. Si sale mal es un Fallo, salvo con `vale`."""
        pid, fin = self._lanza(orden), time.monotonic() + plazo
        while not (r := self._pide("agente", {"execute": "guest-exec-status", "arguments": {"pid": pid}}))["exited"]:
            if time.monotonic() > fin:
                raise Fallo(f"tardó más de {plazo} s: {orden[:100]}")
            time.sleep(0.2)
        sale = "".join(base64.b64decode(r.get(k, "")).decode(errors="replace") for k in ("out-data", "err-data")).strip()
        if r.get("exitcode") and not vale:
            raise Fallo(f"{orden[:100]}: {sale[-1500:]}")
        return sale

    def instalada(self, plazo=900):
        """Espera a que termine lo que se pegó. Da cómo terminó: done o error."""
        def mira():
            r = json.loads(self.corre("cloud-init status --format json", vale=True))
            return r["status"] if r["status"] in ("done", "error") else None
        r, _ = espera("que termine de instalarse", plazo, mira, 5)
        return r

    def reinicia(self, de_golpe=False):
        """Un reinicio normal o, `de_golpe`, se va la luz. Vuelve cuando ya es otro arranque."""
        cual = "cat /proc/sys/kernel/random/boot_id"
        antes = self.corre(cual)
        if de_golpe:
            self._pide("qmp", {"execute": "qmp_capabilities"}, {"execute": "system_reset"})
        else:
            self._lanza("systemctl reboot")
        espera("otro arranque", 180, lambda: self.corre(cual) != antes)


    def cuenta(self):
        """Todo lo que ayuda a entender qué le pasa."""
        return self.corre("""faro; systemctl status --no-pager -l -n 0 faro-puente faro-directorio; ss -Hlntup; free -m
            journalctl -q --no-pager -o short-monotonic -u faro.service -u faro-puente -u faro-directorio | tail -60""", vale=True)


def baja_imagen(d, sistema):
    url, archivo, sumas, programa = IMAGENES[sistema]
    sh(f"""
        cd {d}; curl -fsSL --retry 5 -O {url}{archivo} -o {sumas} {url}{sumas}
        grep -E '[ *]{archivo}$' {sumas} | {programa} --check --status; mv {archivo} {sistema}.img
    """)


def para_pegar(a, *cambios):
    """Los cuatro renglones que se pegan, con los certificados de Pebble."""
    return sh(f"bash {FARO}/para-pegar.sh {a.commit} ACME=https://{CASA}:14000/dir {' '.join(cambios)}")


def codigo(url, esc):
    """El código HTTP que da una dirección, confiando solo en quien firmó los certificados; 0 si no contesta."""
    r = subprocess.run(["curl", "-s", "-m", "8", "-o", "/dev/null", "-w", "%{http_code}", url], env=esc.confia, capture_output=True, text=True)
    return int(r.stdout or 0)


def sana(esc, nombre=NOMBRE):
    return codigo(f"https://{nombre}/healthz", esc) == 200 and codigo(f"https://{nombre}:8443/healthz", esc) == 200


def jugadores(a, esc, *orden, **entorno):
    r = subprocess.run([a.extremos, *orden], env={**esc.confia, **entorno}, capture_output=True, text=True, timeout=180)
    renglones = r.stdout.strip().splitlines()
    if not renglones:
        raise Fallo(f"los jugadores no terminaron: {r.stderr[-1500:]}")
    return json.loads(renglones[-1])


def se_hablan(r):
    return bool(r["conecta"] and r["encuentra"] and r["vueltas"] >= 48 and r["lo_ve_por_udp"])


def puertos(esc, ip, cuales="-"):
    """Los que no están tapados. Sin disfraz: nmap no reconoce una respuesta que va para otra IP."""
    esc.disfraz(False)
    try:
        return sorted(re.findall(r"(\d+)/tcp\s+(open|closed)", sh(f"nmap -Pn -n -p{cuales} --min-rate 4000 --max-retries 2 {ip}")))
    finally:
        esc.disfraz(True)


def serie(puerto):
    """El número de serie del certificado que enseña un puerto."""
    return sh(f"openssl s_client -connect {NOMBRE}:{puerto} -servername {NOMBRE} < /dev/null 2> /dev/null | openssl x509 -noout -serial").strip()


def apunta_gasto(m, gb):
    """Como si ya hubiera mandado `gb` este mes, menos 100 KB: lo que falta para pasarse lo ponen los jugadores."""
    m.corre(f"""systemctl stop faro.timer; while systemctl -q is-active faro.service; do sleep 1; done; cd /var/lib/faro
        awk '{{ $4 = "{gb * 10**9 - 100_000}" }} 1' gasto > g && mv g gasto; systemctl start faro.timer""")


def modo(m):
    return Path(m.corre("readlink /var/lib/faro/puente.toml")).stem


def maquina(a, inf, esc):
    m = Maquina(esc, "ubuntu", para_pegar(a))
    # El archivo entero, con otros finales de renglón, como puede llegar de una página, y un programa que no es el que debe.
    entero = (FARO / "arranque.sh").read_text(encoding="utf-8")
    raro, n = re.subn(r"(?m)^(\s*SUMA_DIRECTORIO=)\S+", r"\g<1>" + "0" * 64, entero, count=1)
    assert n == 1, "arranque.sh ya no dice SUMA_DIRECTORIO"
    mala = Maquina(esc, "ubuntu", raro.replace("\n", "\r\n"))
    grupo = Maquina(esc, "debian", para_pegar(a, f"NOMBRE={GRUPO}", "FICHA=si", "DIRECTORIO=no", "SSH=si"))
    llaves = []

    def habla():
        r = jugadores(a, esc, "habla", NOMBRE)
        llaves.extend(" ".join(r.pop("llaves", [])).split())
        return r

    if not instalar(inf, esc, m):
        return
    # Lo que falle se apunta y la prueba sigue con lo demás.
    for parte in (lambda: por_fuera(inf, esc, m), lambda: golpes(inf, esc, m, habla), lambda: el_mes(inf, esc, m, habla),
                  lambda: renovar(inf, m), lambda: sin_rastro(inf, m, llaves), lambda: suma_mala(a, inf, mala),
                  lambda: de_un_grupo(a, inf, esc, grupo)):
        try:
            parte()
        except (Fallo, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as e:
            inf.paso("Terminar", False, f"{type(e).__name__}: {str(e)[-1500:]}")
            registros(esc)
    print(m.cuenta(), flush=True)


def instalar(inf, esc, m):
    como = m.instalada()
    tardo = round(time.monotonic() - m.nace)
    inf.paso("Se instala sola", como == "done", {"segundos": tardo, "fallan": m.corre("systemctl --failed --plain --no-legend")})
    if como != "done":
        print(m.corre("cat /var/log/cloud-init-output.log")[-6000:], flush=True)
        return False
    intento, _ = espera("el primer intento sin nombre", 150, lambda: m.corre("stat -c %Y /var/lib/faro/certbot.txt"))
    espera("otro intento", 150, lambda: int(m.corre("stat -c %Y /var/lib/faro/certbot.txt")) > int(intento) + 30)
    print(m.corre("faro"), flush=True)
    quieta = m.corre("systemctl is-active faro-puente faro-directorio", vale=True).split() == ["inactive", "inactive"]
    ensaya = m.corre("test ! -e /var/lib/faro/espera && test ! -e /etc/letsencrypt/live && echo si", vale=True) == "si"
    inf.paso("Sin el nombre espera, y no gasta intentos de verdad", quieta and ensaya)
    esc.apunta(NOMBRE, m.ip)
    _, tardo = espera("que se encienda con el nombre", 240, lambda: sana(esc))
    inf.paso("Se enciende sola al ponerle el nombre", True, {"segundos": tardo})
    print(m.corre("faro"), flush=True)
    return True


def por_fuera(inf, esc, m):
    inf.paso("revisar.sh la da por buena", revisa(esc))
    abiertos = puertos(esc, m.ip)
    escucha = m.corre("ss -Hlntu | awk '{ print $1, $5 }' | sort -u").splitlines()
    inf.paso("Solo se ve lo que hace falta", abiertos == [("443", "open"), ("80", "closed"), ("8443", "open")],
             {"desde_fuera": [f"{p} {'abierto' if e == 'open' else 'sin nadie'}" for p, e in abiertos],
              "escuchan": [x for x in escucha if not re.search(r"\s(127\.|\[::1\])", x)]})
    esc.disfraz(False)
    entran, rafaga, t = [], 0, time.monotonic()
    while time.monotonic() - t < 40:
        if z := toca(m.ip):
            entran.append(z)
        else:
            rafaga = rafaga or len(entran)
            time.sleep(0.1)
    for z in entran:
        z.close()
    esc.disfraz(True)
    inf.paso("Una sola dirección no lo llena", 100 <= rafaga <= 130 and len(entran) == 300, {"de_golpe": rafaga, "en_total": len(entran)})


def golpes(inf, esc, m, habla):
    r = habla()
    inf.paso("Dos extremos se encuentran y se hablan", se_hablan(r), r)
    for u in ("faro-puente", "faro-directorio"):
        pid = f"systemctl show -P MainPID {u}"
        antes = m.corre(pid)
        m.corre(f"kill -9 {antes}")
        _, tardo = espera(f"que vuelva {u}", 60, lambda: m.corre(pid) not in ("0", antes) and sana(esc), 0.3)
        inf.paso(f"Si matan a {u}, vuelve", True, {"segundos": tardo})
    m.corre("kill -STOP $(systemctl show -P MainPID faro-puente) $(systemctl show -P MainPID faro-directorio)")
    _, tardo = espera("que se destraben", 420, lambda: sana(esc), 2)
    inf.paso("Si se traban, los reinicia", True, {"segundos": tardo})
    m.corre("touch /run/reboot-required; until unattended-upgrade; do sleep 10; done", 1500)
    _, a_las = m.corre("date -d @$(($(sed -n 's/^USEC=//p' /run/systemd/shutdown/scheduled) / 1000000)) '+%z %H:%M'; shutdown -c 2> /dev/null").split()
    inf.paso("Se actualiza sola y reinicia de madrugada", a_las == "04:30" and sana(esc), {"reinicio": a_las})


def el_mes(inf, esc, m, habla):
    antes = habla()
    apunta_gasto(m, TOPE)
    habla()
    espera("que apriete", 150, lambda: modo(m) == "apretado" and sana(esc), 2)
    m.reinicia()
    _, tardo = espera("que vuelva del reinicio", 180, lambda: sana(esc), 0.3)
    red = m.corre("cd /proc/sys/net/netfilter; cat nf_conntrack_max nf_conntrack_tcp_timeout_time_wait; iptables -S | grep -c tcp-reset").split()
    inf.paso("Tras reiniciar siguen los topes de la red", red == ["131072", "30", "4"], red)
    ahora = habla()
    gb = int(m.corre("cut -d' ' -f4 /var/lib/faro/gasto")) / 1e9
    inf.paso("Al pasar el tope del mes aprieta, y se acuerda aunque se reinicie",
             se_hablan(ahora) and ahora["a_fondo_kb_s"] < 100 and antes["a_fondo_kb_s"] > 500 and modo(m) == "apretado" and gb > TOPE,
             {"antes_kb_s": antes["a_fondo_kb_s"], "ahora_kb_s": ahora["a_fondo_kb_s"], "vuelta_ms": ahora["vuelta_ms"],
              "tras_reiniciar_s": tardo, "van_gb": round(gb, 2)})

    apunta_gasto(m, CORTE)
    habla()
    callan = lambda: codigo(f"https://{NOMBRE}/healthz", esc) == codigo(f"https://{NOMBRE}:8443/healthz", esc) == 0
    espera("que se apaguen", 150, callan, 2)
    time.sleep(10)  # lo que Linux puede tardar en bajar un archivo al disco
    m.reinicia(de_golpe=True)
    time.sleep(75)
    inf.paso("Al llegar al corte se apaga, también tras un apagón", modo(m) == "cerrado" and callan(), {"modo": modo(m)})
    inf.paso("revisar.sh avisa cuando algo no contesta", not revisa(esc))
    m.corre("timedatectl set-ntp false; date -s \"$(date -u -d \"$(date -u +%Y-%m-01) next month\" +%Y-%m-%d) 00:00:20 UTC\"")
    _, tardo = espera("que el día 1 vuelva a lo normal", 180, lambda: modo(m) == "normal" and sana(esc), 2)
    ahora = habla()
    inf.paso("El día 1 vuelve a lo normal", se_hablan(ahora) and ahora["a_fondo_kb_s"] > 500, {"segundos": tardo, "a_fondo_kb_s": ahora["a_fondo_kb_s"]})


def renovar(inf, m):
    viejas = [serie(443), serie(8443)]
    m.corre("systemctl start certbot.service", 600)  # lo que hace su reloj dos veces al día
    nueva, tipo = m.corre(f"openssl x509 -noout -serial -text -in /etc/letsencrypt/live/{NOMBRE}/fullchain.pem | grep -E '^serial|ASN1 OID'").splitlines()
    m.corre("timedatectl set-ntp false; date -s 'tomorrow 03:59:50'")  # de madrugada, que es cuando se cambia
    _, tardo = espera("que enseñen el certificado nuevo", 200, lambda: [serie(443), serie(8443)] == [nueva] * 2, 2)
    inf.paso("Renueva el certificado y los dos lo enseñan", nueva not in viejas and "prime256v1" in tipo, {"segundos": tardo})


def sin_rastro(inf, m, llaves):
    # El directorio, de fábrica, apunta las diez primeras letras de cada llave.
    buscado = "|".join([GENTE.replace(".", "[.]") + "[.]", *llaves, *(ll[:10] for ll in llaves)])
    # qemu-ga apunta las órdenes de esta prueba, incluida ésta.
    apuntes = m.corre(f"(journalctl -q --no-pager; grep -rahE '' /var/log --exclude-dir=journal) | grep -av qemu-ga | grep -aE '{buscado}' | head", 120, vale=True)
    inf.paso("No apunta la IP ni la llave de nadie", not apuntes and len(llaves) > 8, apuntes or None)


def suma_mala(a, inf, m):
    como = m.instalada()
    dice = m.corre("grep -a Faro: /var/log/cloud-init-output.log", vale=True)
    otro = para_pegar(a).replace("grep ^", "grep ^0")
    sigue = "bash arranque" in m.corre(f"bash -x -c '{otro}'", vale=True)
    hay = m.corre("ls -d /usr/local/bin/iroh* /usr/local/sbin/faro /etc/faro /etc/systemd/system/faro*", vale=True)
    inf.paso("Con una suma que no es, no instala nada", como == "error" and "la suma de iroh-dns-server no coincide" in dice
             and not sigue and hay.count("No such file") == 4, {"termina": como, "dice": dice.splitlines()})


def de_un_grupo(a, inf, esc, m):
    esc.apunta(GRUPO, m.ip)
    como = m.instalada()
    espera("el faro del grupo", 240, lambda: codigo(f"https://{GRUPO}/healthz", esc) == 200)
    ficha = re.search(r"https://(\S+)@", m.corre("faro"))[1]
    bien = jugadores(a, esc, "habla", GRUPO, "sin-directorio", FARO_FICHA=ficha)
    sin = jugadores(a, esc, "habla", GRUPO, "sin-directorio", FARO_FICHA="otra-ficha")
    abiertos = [p for p, e in puertos(esc, m.ip, "22,80,443,8080,8443,9090") if e == "open"]
    inf.paso("Para un grupo, en Debian: solo entra quien trae la ficha", como == "done" and bien["conecta"] and bien["vueltas"] >= 48
             and not sin["conecta"] and abiertos == ["22", "443"], {"abiertos": abiertos, "sin_ficha_entra": sin["conecta"]})


def revisa(esc):
    r = subprocess.run(["bash", FARO / "revisar.sh", NOMBRE], env=esc.confia, capture_output=True, text=True)
    print(r.stdout + r.stderr, flush=True)
    return r.returncode == 0


def toca(ip):
    try:
        return socket.create_connection((ip, 443), timeout=2)
    except OSError:
        return None


def mide(m):
    """Lo que lleva gastado la máquina por dentro."""
    r = m.corre("""echo $(($(date +%s%N) / 1000000)); awk '/^cpu /{print $2+$3+$4+$7+$8, $5+$6}' /proc/stat
        awk '/^(MemAvailable|SwapTotal|SwapFree):/{print $2}' /proc/meminfo
        for u in faro-puente faro-directorio; do p=$(systemctl show -P MainPID $u); echo $p; awk '/^VmRSS:/{print $2}' /proc/$p/status
          systemctl show -P CPUUsageNSec $u; ls /proc/$p/fd | wc -l; done
        cat /proc/sys/net/netfilter/nf_conntrack_count /sys/class/net/e*/statistics/tx_bytes; du -sm /var/lib/private/faro-directorio | cut -f1
        iptables -nvxL ufw-before-input | awk '/reject-with tcp-reset/{print $1}'""")
    n = [int(x) for x in r.split()]
    claves = ("ms", "ocupado", "libre", "disponible_kb", "reserva", "reserva_libre", "puente_es", "puente_kb", "puente_ns", "puente_archivos",
              "directorio_es", "directorio_kb", "directorio_ns", "directorio_archivos", "conexiones", "mandado", "disco_mb",
              "no_por_ip_nuevas", "no_por_nuevas", "no_por_ip", "no_caben")
    aqui = [int(x) for x in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:9]]
    return dict(zip(claves, n, strict=True)) | por_puerto() | {"aqui_libre": aqui[3] + aqui[4], "aqui_todo": sum(aqui)}


def por_puerto():
    """Bytes que han mandado el puente y el directorio."""
    lista = json.loads(sh("nft -j list counters table ip cuenta"))["nftables"]
    return {x["counter"]["name"]: x["counter"]["bytes"] for x in lista if "counter" in x}


def carga(a, inf, esc):
    # Las máquinas de GitHub no son todas igual de rápidas: se le da solo la parte de procesador que las deja a todas iguales.
    firmas = float(sh("openssl speed -seconds 2 ecdsap384 2> /dev/null | awk '/nistp384/ { print $(NF-1) }'"))
    procesador = min(100, round(100 * a.firmas / firmas))
    print(sh("lscpu | grep 'Model name'").strip(), f"· {firmas:.0f} firmas P-384 por segundo · se le da el {procesador} %", flush=True)
    m = Maquina(esc, "ubuntu", para_pegar(a, *a.con), procesador)
    sh(f"tc qdisc add dev {m.cable} root netem delay {a.lejos}ms limit 1000000")
    esc.apunta(NOMBRE, m.ip)
    m.instalada()
    espera("que se encienda", 240, lambda: sana(esc))
    antes = mide(m)
    print("vacía:", json.dumps(antes), flush=True)
    p = subprocess.Popen(["prlimit", "--nofile=200000", a.extremos, "carga", NOMBRE, a.quietos, str(a.reposo), a.partidas,
                          str(a.kb_s), str(a.de_mas)], env=esc.confia, stdout=subprocess.PIPE, text=True)
    for renglon in p.stdout:
        r = json.loads(renglon)
        try:
            ahora = mide(m)
        except (Fallo, OSError, ValueError) as e:
            inf.paso(r.pop("etapa"), False, {**r, "por_dentro": str(e)[:300]})
            continue
        ms = ahora["ms"] - antes["ms"]
        todo = ahora["ocupado"] + ahora["libre"] - antes["ocupado"] - antes["libre"]
        r |= {"procesador_pct": round(100 * (ahora["ocupado"] - antes["ocupado"]) / max(todo, 1)),
              "puente_pct": round(max(ahora["puente_ns"] - antes["puente_ns"], 0) / ms / 1e4),
              "directorio_pct": round(max(ahora["directorio_ns"] - antes["directorio_ns"], 0) / ms / 1e4),
              "puente_mb": ahora["puente_kb"] // 1024, "directorio_mb": ahora["directorio_kb"] // 1024,
              "disponible_mb": ahora["disponible_kb"] // 1024, "reserva_usada_mb": (ahora["reserva"] - ahora["reserva_libre"]) // 1024,
              "archivos": ahora["puente_archivos"], "conexiones": ahora["conexiones"], "disco_mb": ahora["disco_mb"],
              "manda_kb_s": round((ahora["mandado"] - antes["mandado"]) / ms, 1),
              "rechaza": {k: ahora[k] - antes[k] for k in ("no_por_ip_nuevas", "no_por_nuevas", "no_por_ip", "no_caben") if ahora[k] > antes[k]},
              "aqui_pct": round(100 - 100 * (ahora["aqui_libre"] - antes["aqui_libre"]) / max(ahora["aqui_todo"] - antes["aqui_todo"], 1))}
        if r["etapa"] == "juegan":  # lo que agrega el puente a la distancia
            r |= {k: round(r[k] - a.lejos, 1) for k in ("tarda_ms", "p95_ms", "p99_ms")}
        if r["etapa"] == "quietos":
            for de in ("puente", "directorio"):
                r[f"{de}_mb_al_mes_por_persona"] = round((ahora[de] - antes[de]) / ms * 2592 / r["gente"])
        caidas = (ahora["puente_es"] != antes["puente_es"]) + (ahora["directorio_es"] != antes["directorio_es"])
        # Lo que se le pide: no se cae ni lo reinician, las primeras partidas llegan bien y, aunque después se sature, al aflojar vuelven todos.
        etapa = r.pop("etapa")
        bien = caidas == (etapa == "vuelven")
        if etapa in ("quietos", "llenan", "vuelven"):
            bien &= r["dentro"] >= 0.99 * min(r["gente"], a.caben)
        if r.get("partidas") == int(a.partidas.split(",")[0]):
            bien &= r.get("llega_pct", 100) > 99
        inf.paso(etapa, bien, {**r, "caidas": caidas})
        antes = ahora
        if etapa == "llenan":
            m.corre("kill -9 $(systemctl show -P MainPID faro-puente)")
    inf.paso("Los jugadores terminaron", p.wait() == 0)


def registros(esc):
    for f in sorted(esc.d.glob("*.log")):
        print(f"---- {f.name} ----\n{f.read_text(errors='replace')[-2500:]}", flush=True)
    for m in esc.maquinas:
        print(f"---- {m.ip} ----", flush=True)
        try:
            print(m.cuenta(), flush=True)
        except (Fallo, OSError, ValueError) as e:
            print(f"no contesta por dentro ({e}). Su consola:\n{(m.d / 'consola.log').read_text(errors='replace')[-3000:]}", flush=True)
    r = subprocess.run(["curl", "-sv", "-m", "8", f"https://{NOMBRE}/healthz", f"https://{NOMBRE}:8443/healthz"],
                       env=esc.confia, capture_output=True, text=True)
    print(f"---- desde fuera ----\n{r.stdout}{r.stderr}", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("que", choices=["maquina", "carga"])
    p.add_argument("--commit", required=True, help="el commit publicado que trae este mismo arranque.sh")
    p.add_argument("--extremos", required=True, help="el ejemplo «faro» de crates/red, compilado")
    p.add_argument("--informe", required=True)
    p.add_argument("--quietos", default="500,2000,5000")
    p.add_argument("--reposo", type=int, default=300, help="segundos con esa gente quieta: lo periódico se repite cada 5 minutos")
    p.add_argument("--partidas", default="25,50,100,200", help="de dos personas cada una")
    p.add_argument("--kb-s", type=int, default=30)
    p.add_argument("--lejos", type=int, default=50, help="ms de ida y vuelta entre los jugadores y el faro")
    p.add_argument("--firmas", type=int, default=800, help="qué tan rápido es el procesador: firmas P-384 por segundo de openssl speed. El de "
                   "Vultr, por lo que tarda en contestar desde fuera (28 de diciembre de 2026), anda entre 550 y 1,100")
    p.add_argument("--de-mas", type=int, default=3000, help="gente que llega al final, cuando ya no cabe")
    p.add_argument("--caben", type=int, default=CABEN, help="cuánta cabe, si se cambia con --con CABEN=N")
    p.add_argument("--con", nargs="*", default=[], metavar="NOMBRE=valor", help="lo que cambia de arranque.sh")
    a = p.parse_args()
    a.extremos = str(Path(a.extremos).resolve())
    inf = Informe("faro")
    with tempfile.TemporaryDirectory(prefix="faro-") as d:
        d = Path(d)
        for sistema in ("ubuntu", "debian") if a.que == "maquina" else ("ubuntu",):
            baja_imagen(d, sistema)
        esc = Escenario(d)
        try:
            (maquina if a.que == "maquina" else carga)(a, inf, esc)
        except Fallo as e:
            inf.paso("Terminar", False, str(e))
            registros(esc)
        finally:
            esc.cerrar()
    sys.exit(0 if inf.guardar(a.informe) else 1)


if __name__ == "__main__":
    main()
