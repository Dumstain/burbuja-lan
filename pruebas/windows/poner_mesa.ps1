# Pone un controlador de gráficos en una máquina desechable de GitHub, que solo trae OpenGL 1.1. Mesa dibuja por software. Entra como controlador del
# sistema, igual que con su systemwidedeploy.cmd, porque Burbuja solo carga bibliotecas de System32.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Esto cambia el sistema: solo corre en una máquina desechable de GitHub.' }
$mesa, $huella = '26.2.8', 'e4d6da116961fc5ab94c0b94ec3717a2f1c6fb93571d39f7544a20bb56c13c53'
$archivo = "$env:RUNNER_TEMP\mesa.7z"
curl.exe -fsSL --retry 3 -o $archivo "https://github.com/pal1000/mesa-dist-win/releases/download/$mesa/mesa3d-$mesa-release-msvc.7z"
if ((Get-FileHash $archivo -Algorithm SHA256).Hash -ne $huella) { throw 'Mesa no es la que se esperaba' }
7z x $archivo "-o$env:RUNNER_TEMP\mesa" 'x64\*.dll' -y | Out-Null
$de, $sistema = "$env:RUNNER_TEMP\mesa\x64", "$env:SystemRoot\System32"
Copy-Item "$de\libgallium_wgl.dll" "$sistema\mesadrv.dll"
foreach ($x in 'libgallium_wgl.dll', 'libglapi.dll', 'dxil.dll') {
  if (Test-Path "$de\$x") { Copy-Item "$de\$x" $sistema; "puesta $x" }
}
$clave = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\OpenGLDrivers\MSOGL'
New-Item $clave -Force | Out-Null
Set-ItemProperty $clave DLL mesadrv.dll
foreach ($x in @{ DriverVersion = 1; Flags = 1; Version = 2 }.GetEnumerator()) { Set-ItemProperty $clave $x.Key $x.Value -Type DWord }
[Environment]::SetEnvironmentVariable('GALLIUM_DRIVER', 'llvmpipe', 'Machine')
'GALLIUM_DRIVER=llvmpipe' >> $env:GITHUB_ENV
