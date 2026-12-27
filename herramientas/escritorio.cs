// Corre un programa en un escritorio de Windows aparte: sus ventanas nunca salen en la barra de tareas ni en Alt+Tab de quien usa la computadora.
// Un navegador «sin ventana» sí crea ventanas, y Windows 11 a veces las deja pegadas en Alt+Tab después de cerrarlas.
// Lo compila y lo usa navegador.mjs. Uso: escritorio.exe programa argumentos…  Si este proceso muere, muere también lo que abrió.
using System;
using System.Runtime.InteropServices;

static class Escritorio {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Inicio { public int tamano; public string r1, escritorio, titulo; public int x, y, ancho, alto, columnas, renglones, relleno, banderas; public short ver, r2; public IntPtr r3, entrada, salida, error; }
    [StructLayout(LayoutKind.Sequential)]
    struct Proceso { public IntPtr proceso, hilo; public int pid, tid; }
    [StructLayout(LayoutKind.Sequential)]
    struct Limites { public long t1, t2; public int banderas; public UIntPtr m1, m2; public int activos; public UIntPtr afinidad; public int prioridad, turno; public ulong c1, c2, c3, c4, c5, c6; public UIntPtr p1, p2, p3, p4; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktop(string nombre, IntPtr a, IntPtr b, int banderas, uint permisos, IntPtr seguridad);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateJobObject(IntPtr seguridad, string nombre);
    [DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr grupo, int clase, ref Limites datos, int tamano);
    [DllImport("kernel32.dll")] static extern bool AssignProcessToJobObject(IntPtr grupo, IntPtr proceso);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcess(string programa, string orden, IntPtr s1, IntPtr s2, bool hereda, uint banderas, IntPtr entorno, string carpeta, ref Inicio inicio, out Proceso proceso);
    [DllImport("kernel32.dll")] static extern uint ResumeThread(IntPtr hilo);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] static extern bool SetPriorityClass(IntPtr p, uint clase);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr p, out int codigo);
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int cual);

    static int Main() {
        // La orden de quien se abre va tal cual: es la nuestra sin la primera palabra.
        string orden = Environment.CommandLine; int i = orden[0] == '"' ? orden.IndexOf('"', 1) + 1 : (orden + " ").IndexOf(' '); orden = orden.Substring(Math.Min(i, orden.Length)).TrimStart();
        const string nombre = "burbuja-pruebas";
        if (orden == "" || CreateDesktop(nombre, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000 /* todo */, IntPtr.Zero) == IntPtr.Zero) return 901;
        IntPtr grupo = CreateJobObject(IntPtr.Zero, null); var limites = new Limites { banderas = 0x2000 /* cerrar el grupo cierra a todos */ };
        SetInformationJobObject(grupo, 9, ref limites, Marshal.SizeOf(limites));
        var s = new Inicio { escritorio = nombre, banderas = 0x100 /* con estas entradas y salidas */, entrada = GetStdHandle(-10), salida = GetStdHandle(-11), error = GetStdHandle(-12) }; s.tamano = Marshal.SizeOf(s);
        Proceso p;
        if (!CreateProcess(null, orden, IntPtr.Zero, IntPtr.Zero, true, 0x4 /* detenido */, IntPtr.Zero, null, ref s, out p)) return 902;
        AssignProcessToJobObject(grupo, p.proceso); ResumeThread(p.hilo);
        // Arranca con prioridad normal, para no tardar un minuto en una computadora ocupada; ya abierto, le cede el paso a lo demás.
        if (WaitForSingleObject(p.proceso, 6000) != 0) { SetPriorityClass(p.proceso, 0x4000); WaitForSingleObject(p.proceso, 0xFFFFFFFF); }
        int codigo; GetExitCodeProcess(p.proceso, out codigo); return codigo;
    }
}
