"""Corre un programa con los permisos que tiene cualquiera en una casa. En las máquinas de GitHub todo es de administrador.

    python como_persona.py programa argumentos…
"""
import ctypes, subprocess, sys
from ctypes import wintypes

A, K = (ctypes.WinDLL(nombre, use_last_error=True) for nombre in ("advapi32", "kernel32"))
K.GetCurrentProcess.restype = K.GetStdHandle.restype = wintypes.HANDLE
TOKEN_ALL_ACCESS, LUA_TOKEN, TOKEN_DEFAULT_DACL, TOKEN_INTEGRITY_LEVEL, SE_GROUP_INTEGRITY, STARTF_USESTDHANDLES = 0xF01FF, 4, 6, 25, 0x20, 0x100
INTEGRIDAD_MEDIA = "S-1-16-8192"


class Etiqueta(ctypes.Structure):
    _fields_ = [("sid", ctypes.c_void_p), ("como", wintypes.DWORD)]


class Inicio(ctypes.Structure):
    """STARTUPINFOW"""
    _fields_ = [("cb", wintypes.DWORD), ("nada", ctypes.c_void_p), ("escritorio", wintypes.LPWSTR), ("titulo", wintypes.LPWSTR),
                ("medidas", wintypes.DWORD * 7), ("banderas", wintypes.DWORD), ("ventana", wintypes.WORD), ("cb2", wintypes.WORD),
                ("nada2", ctypes.c_void_p), ("entrada", wintypes.HANDLE), ("salida", wintypes.HANDLE), ("errores", wintypes.HANDLE)]


class Proceso(ctypes.Structure):
    """PROCESS_INFORMATION"""
    _fields_ = [("proceso", wintypes.HANDLE), ("hilo", wintypes.HANDLE), ("numero", wintypes.DWORD), ("numero_del_hilo", wintypes.DWORD)]


def salga(bien):
    if not bien:
        raise ctypes.WinError(ctypes.get_last_error())


def correr(orden):
    todos, pocos, sid = wintypes.HANDLE(), wintypes.HANDLE(), ctypes.c_void_p()
    salga(A.OpenProcessToken(wintypes.HANDLE(K.GetCurrentProcess()), TOKEN_ALL_ACCESS, ctypes.byref(todos)))
    salga(A.CreateRestrictedToken(todos, LUA_TOKEN, 0, None, 0, None, 0, None, ctypes.byref(pocos)))
    salga(A.ConvertStringSidToSidW(INTEGRIDAD_MEDIA, ctypes.byref(sid)))
    media = Etiqueta(sid, SE_GROUP_INTEGRITY)
    salga(A.SetTokenInformation(pocos, TOKEN_INTEGRITY_LEVEL, ctypes.byref(media), ctypes.sizeof(media)))
    # Sin esto, lo que abra sería de los administradores, y ya no podría ni tocarlo.
    lista, dacl, hay = ctypes.c_void_p(), ctypes.c_void_p(), wintypes.BOOL()
    salga(A.ConvertStringSecurityDescriptorToSecurityDescriptorW("D:(A;;GA;;;SY)(A;;GA;;;AU)", 1, ctypes.byref(lista), None))
    salga(A.GetSecurityDescriptorDacl(lista, ctypes.byref(hay), ctypes.byref(dacl), ctypes.byref(hay)))
    salga(A.SetTokenInformation(pocos, TOKEN_DEFAULT_DACL, ctypes.byref(dacl), ctypes.sizeof(dacl)))
    entrada, salida, errores = (K.GetStdHandle(wintypes.DWORD(-n)) for n in (10, 11, 12))
    inicio = Inicio(cb=ctypes.sizeof(Inicio), banderas=STARTF_USESTDHANDLES, entrada=entrada, salida=salida, errores=errores)
    nuevo, codigo = Proceso(), wintypes.DWORD()
    linea = ctypes.create_unicode_buffer(subprocess.list2cmdline(orden))
    salga(A.CreateProcessAsUserW(pocos, None, linea, None, None, True, 0, None, None, ctypes.byref(inicio), ctypes.byref(nuevo)))
    K.WaitForSingleObject(wintypes.HANDLE(nuevo.proceso), -1)
    salga(K.GetExitCodeProcess(wintypes.HANDLE(nuevo.proceso), ctypes.byref(codigo)))
    return codigo.value


if __name__ == "__main__":
    sys.exit(correr(sys.argv[1:]))
