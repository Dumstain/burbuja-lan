"""La máquina desechable puesta como la PC de una casa, y las cosas de mentira de la prueba: el juego y los enlaces."""
import base64, ctypes, os, shutil, sys, time, winreg
from ctypes import byref, sizeof, wintypes as w
from pathlib import Path

from PIL import Image, ImageDraw

from ventana_comun import esperar

from windows.ojos import mundo
from windows.puesto import HKLM, inventario
from windows.sistema import NoEsta, PV, Proceso, Ventana, abrir_sin_permisos, clave, correr, k32, procesos, ps, u32, ventanas

JUEGO, PUERTO = "Carrera Lunar", 47777
DEL_JUEGO = Path(r"C:\Juegos\Carrera Lunar\CarreraLunar.exe")
# Las llaves públicas de ejemplo del RFC 8032: son válidas y no son de nadie.
LLAVE = lambda n: base64.b32encode(bytes.fromhex([
    "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
    "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"][n])).decode().rstrip("=").lower()
DE_SALA, DE_AMIGO = f"burbuja://u/{LLAVE(0)}.{'a' * 26}", f"burbuja://a/{LLAVE(1)}"


# --- La pantalla ---

class MODO(ctypes.Structure):
    _fields_ = [("_a", w.WCHAR * 32), ("_b", w.WORD * 2), ("mide", w.WORD), ("_c", w.WORD), ("campos", w.DWORD), ("_d", ctypes.c_byte * 16),
                ("_e", ctypes.c_short * 5), ("_f", w.WCHAR * 32), ("_g", w.WORD), ("_h", w.DWORD), ("ancho", w.DWORD), ("alto", w.DWORD), ("_i", w.DWORD * 10)]


def pantalla(ancho=1920, alto=1080):
    """Cambia la resolución. Dice si se pudo."""
    d = MODO()
    d.mide = sizeof(d)
    u32.EnumDisplaySettingsW(None, 0xFFFFFFFF, byref(d))
    antes = f"{d.ancho}×{d.alto}"
    d.ancho, d.alto, d.campos = ancho, alto, 0x180000
    r = u32.ChangeDisplaySettingsExW(None, byref(d), None, 0, None)
    time.sleep(1)
    if u32.GetSystemMetrics(0) != ancho:
        ps(f"Set-DisplayResolution -Width {ancho} -Height {alto} -Force")
        time.sleep(2)
    quedo = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)
    print(f"pantalla: {antes} → {quedo[0]}×{quedo[1]} (código {r})")
    return quedo == (ancho, alto)


ESCALAS = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500]


def escala(pct):
    """Cambia la escala de la pantalla como Configuración, sin cerrar sesión."""
    n, k = w.UINT(), w.UINT()
    u32.GetDisplayConfigBufferSizes(2, byref(n), byref(k))
    caminos, modos = ctypes.create_string_buffer(72 * n.value), ctypes.create_string_buffer(64 * k.value)
    if u32.QueryDisplayConfig(2, byref(n), caminos, byref(k), modos, None) != 0:
        return False
    quien = caminos.raw[:12]  # el adaptador y su salida
    numero = lambda x, largo=4: x.to_bytes(largo, "little", signed=True)
    lee = ctypes.create_string_buffer(numero(-3) + numero(32) + quien + bytes(12), 32)
    if u32.DisplayConfigGetDeviceInfo(lee) != 0:
        return False
    menor, _, mayor = (int.from_bytes(lee.raw[20 + 4 * i:24 + 4 * i], "little", signed=True) for i in range(3))
    pide = ESCALAS.index(pct) + menor
    print(f"escala {pct} %: recomendada {ESCALAS[-menor]} %, hasta {ESCALAS[mayor - menor]} %")
    if not menor <= pide <= mayor:
        return False
    bien = u32.DisplayConfigSetDeviceInfo(ctypes.create_string_buffer(numero(-4) + numero(24) + quien + numero(pide), 24)) == 0
    time.sleep(3)
    return bien


def area_libre():
    """La pantalla sin la barra de tareas."""
    r = w.RECT()
    u32.SystemParametersInfoW(0x30, 0, byref(r), 0)
    return r.left, r.top, r.right, r.bottom


def explorador():
    """El proceso de la barra de tareas."""
    h = u32.FindWindowW("Shell_TrayWnd", None)
    return Proceso(Ventana(h).pid) if h else None


def explorador_de_casa():
    """Aquí el Explorador corre como administrador, y con él todo lo que abre. Lo cambia por uno sin esos permisos, como el de cualquier
    PC. No basta con abrir así solo a Burbuja: Windows no deja que quien no los tiene le hable a quien sí, y se queda sin botón en la barra.
    La primera vez se cierra solo a los dos segundos, así que se abre hasta que se quede. Con él ya no sale Win+R."""
    if (e := explorador()) and e.elevado() is False:
        return
    with winreg.OpenKey(HKLM, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", 0, winreg.KEY_SET_VALUE) as k:
        winreg.SetValueEx(k, "AutoRestartShell", 0, winreg.REG_DWORD, 0)  # que Windows no abra otro con permisos
    for _ in range(4):
        for pid, n in procesos():
            if n.lower() == "explorer.exe":
                Proceso(pid).matar()
        esperar(lambda: not explorador(), 10)
        abrir_sin_permisos(Path(os.environ["SystemRoot"]) / "explorer.exe")
        if esperar(explorador, 20) and not esperar(lambda: not explorador(), 8) and explorador().elevado() is False:
            return
    raise NoEsta("el Explorador no se quedó abierto sin permisos de administrador")


# --- El juego ---

CODIGO = r'''
using System; using System.Drawing; using System.Net; using System.Net.Sockets; using System.Reflection; using System.Windows.Forms;
[assembly: AssemblyTitle("Carrera Lunar")] [assembly: AssemblyProduct("Carrera Lunar")] [assembly: AssemblyVersion("1.0.0.0")]
static class Programa {
  [STAThread] static void Main() {
    var u = new UdpClient(new IPEndPoint(IPAddress.Any, PUERTO));
    var t = new TcpListener(IPAddress.Any, PUERTO); t.Start();
    var f = new Form { Text = "Carrera Lunar", ClientSize = new Size(520, 300), StartPosition = FormStartPosition.CenterScreen, BackColor = Color.MidnightBlue };
    f.Controls.Add(new Label { Text = "Carrera Lunar\nun juego de prueba que no hace nada", ForeColor = Color.White, Dock = DockStyle.Fill,
      TextAlign = ContentAlignment.MiddleCenter, Font = new Font("Segoe UI", 16) });
    Application.Run(f); GC.KeepAlive(u);
  }
}'''


def armar_juego():
    """Un juego que no hace nada: una ventana y un puerto abierto, como una partida de LAN."""
    if DEL_JUEGO.exists():
        return
    DEL_JUEGO.parent.mkdir(parents=True, exist_ok=True)
    fuente, icono = DEL_JUEGO.with_suffix(".cs"), DEL_JUEGO.with_suffix(".ico")
    fuente.write_text(CODIGO.replace("PUERTO", str(PUERTO)), encoding="utf-8")
    dibujo = Image.new("RGBA", (256, 256), (25, 25, 112, 255))
    ImageDraw.Draw(dibujo).ellipse((48, 48, 208, 208), fill=(240, 230, 170, 255))
    dibujo.save(icono, sizes=[(256, 256), (48, 48), (32, 32), (16, 16)])
    c, s = correr([r"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe", "/nologo", "/target:winexe", f"/out:{DEL_JUEGO}", f"/win32icon:{icono}",
                   "/r:System.Windows.Forms.dll", "/r:System.Drawing.dll", fuente])
    if c != 0:
        raise RuntimeError(f"no se pudo armar el juego: {s}")


def firewall_del_juego(accion):
    """Lo que la persona contestó cuando Windows le preguntó por su juego: `allow` o `block`."""
    correr(["netsh", "advfirewall", "firewall", "delete", "rule", f"name={JUEGO}"])
    correr(["netsh", "advfirewall", "firewall", "add", "rule", f"name={JUEGO}", "dir=in", f"action={accion}", f"program={DEL_JUEGO}", "enable=yes"])


def juego_abierto():
    return [v for v in ventanas() if v.titulo == JUEGO and v.programa == DEL_JUEGO.name]


def cerrar_juego():
    for v in juego_abierto():
        u32.PostMessageW(v.hwnd, 0x10, 0, 0)
    esperar(lambda: not [1 for _, n in procesos() if n == DEL_JUEGO.name], 10)


# --- Antes de empezar ---

def descargar(programa, destino):
    """Como la deja un navegador: en Descargas y con la marca de que vino de internet."""
    destino.parent.mkdir(exist_ok=True)
    shutil.copyfile(programa, destino)
    Path(f"{destino}:Zone.Identifier").write_text("[ZoneTransfer]\nZoneId=3\n")


def marca(ruta):
    try:
        return "ZoneId=3" in Path(f"{ruta}:Zone.Identifier").read_text()
    except OSError:
        return False


def preparar(quitar):
    print("Python", sys.version.split()[0], "| Windows", ps("(Get-CimInstance Win32_OperatingSystem).Caption + ' ' + [Environment]::OSVersion.Version"),
          "|", os.cpu_count(), "núcleos | idioma de los menús", hex(k32.GetUserDefaultUILanguage()))
    print("UAC:", clave(HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA"),
          "| SmartScreen:", clave(HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer", "SmartScreenEnabled"),
          "| antivirus en vivo:", ps("try{(Get-MpComputerStatus -ErrorAction Stop).RealTimeProtectionEnabled}catch{'sin Defender'}"))
    # Sin animaciones Burbuja dibuja de otra forma: se dejan como en un Windows de casa.
    u32.SystemParametersInfoW(0x1043, 0, PV(1), 3)
    ps("Set-NetFirewallProfile -All -Enabled True -DefaultInboundAction Block -NotifyOnListen True")
    print("firewall como en casa:", ps("Get-NetFirewallProfile | % { \"$($_.Name): $($_.Enabled), $($_.DefaultInboundAction), $($_.NotifyOnListen)\" }").replace("\n", "; "))
    for v in ventanas():
        if v.clase not in ("Progman", "WorkerW", "Shell_TrayWnd"):
            u32.ShowWindow(v.hwnd, 6)
    armar_juego()
    firewall_del_juego("allow")
    if quitar:
        mundo.antes = inventario()
        print("de antes:", sorted(mundo.antes))
