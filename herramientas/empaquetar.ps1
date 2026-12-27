# Arma salida\Burbuja-LAN.exe para publicarlo, con sus licencias. Sirve en Windows PowerShell 5.1 y en PowerShell 7.
#   powershell -ExecutionPolicy Bypass -File herramientas\empaquetar.ps1
# No pide administrador ni cambia nada del sistema. Necesita Python y el Rust del proyecto.
$ErrorActionPreference = 'Stop'
$destino = 'x86_64-pc-windows-msvc'
$raiz = Split-Path -Parent $PSScriptRoot
$salida = Join-Path $raiz 'salida'

$antes = @{}
foreach ($v in 'CARGO_HOME', 'RUSTUP_HOME', 'CARGO_TARGET_DIR', 'CARGO_ENCODED_RUSTFLAGS', 'BURBUJA_LICENCIAS', 'PATH') {
    $antes[$v] = [Environment]::GetEnvironmentVariable($v)
}
$proceso = Get-Process -Id $PID
$prioridad = $proceso.PriorityClass

# Sin parámetros con nombre: PowerShell tomaría el -p de cargo como abreviatura de uno.
function Invoke-Paso {
    $programa, $resto = $args
    & $programa @resto
    if ($LASTEXITCODE -ne 0) { throw "$programa terminó con $LASTEXITCODE" }
}

try {
    # Los procesos hijos heredan la prioridad baja: la computadora sigue respondiendo.
    $proceso.PriorityClass = 'BelowNormal'

    # El «taller» de una PC de trabajo (ver herramientas\entorno.sh). En GitHub no existe y se usa el Rust de la máquina.
    $cargoLocal = Join-Path $raiz '.herramientas\cargo'
    if (Test-Path $cargoLocal) {
        $apunte = Join-Path $raiz '.taller'
        if (Test-Path $apunte) { $taller = (Get-Content $apunte -TotalCount 1).Trim() } else { $taller = Join-Path $raiz '.herramientas' }
        $env:CARGO_HOME = $cargoLocal
        $env:RUSTUP_HOME = Join-Path $taller 'rustup'
        # Carpeta aparte: compilar para publicar no estorba a quien está probando en la de siempre.
        if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $taller 'compilado-paquete' }
        $env:PATH = "$cargoLocal\bin;$env:PATH"
    }
    if (-not $env:CARGO_HOME) { $env:CARGO_HOME = Join-Path $env:USERPROFILE '.cargo' }
    if (-not $env:RUSTUP_HOME) { $env:RUSTUP_HOME = Join-Path $env:USERPROFILE '.rustup' }
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $raiz 'target' }
    foreach ($v in 'CARGO_HOME', 'RUSTUP_HOME', 'CARGO_TARGET_DIR') {
        [Environment]::SetEnvironmentVariable($v, [IO.Path]::GetFullPath([Environment]::GetEnvironmentVariable($v)))
    }

    # Las rutas de esta PC se cambian por nombres neutros (gana la última que coincida). El CRT va dentro del .exe.
    $banderas = @(
        '-C', 'target-feature=+crt-static',
        '-C', 'link-arg=/PDBALTPATH:%_PDB%',
        "--remap-path-prefix=$env:USERPROFILE=/usuario",
        "--remap-path-prefix=$raiz=/burbuja",
        "--remap-path-prefix=$env:CARGO_HOME=/cargo",
        "--remap-path-prefix=$env:RUSTUP_HOME=/rustup",
        "--remap-path-prefix=$env:CARGO_TARGET_DIR=/compilado"
    )
    $env:CARGO_ENCODED_RUSTFLAGS = $banderas -join [string][char]31

    Push-Location $raiz
    $dentro = $true
    New-Item -ItemType Directory -Force $salida | Out-Null
    Set-Content -Path (Join-Path $salida '.gitignore') -Value '*' -Encoding Ascii
    # Primero las licencias: van dentro del ejecutable.
    $licencias = Join-Path $salida 'LICENCIAS.txt'
    Invoke-Paso python (Join-Path $PSScriptRoot 'licencias.py') --target $destino --salida $licencias
    $env:BURBUJA_LICENCIAS = $licencias

    # Con --target las banderas solo tocan lo que se entrega, no los guiones de compilación.
    Invoke-Paso cargo build --release --locked -p app --target $destino

    $exe = Join-Path $salida 'Burbuja-LAN.exe'
    Copy-Item (Join-Path $env:CARGO_TARGET_DIR "$destino\release\burbuja.exe") $exe -Force
    Invoke-Paso python (Join-Path $PSScriptRoot 'revisar_binario.py') $exe --windows

    # Que abre: contesta su versión y sale, sin ventana.
    $dicho = Join-Path $salida 'version.tmp'
    $p = Start-Process $exe -ArgumentList '--version' -RedirectStandardOutput $dicho -PassThru -WindowStyle Hidden
    $null = $p.Handle
    if (-not $p.WaitForExit(30000)) { $p.Kill(); throw 'Burbuja-LAN.exe --version no contestó en 30 s' }
    $version = (Get-Content $dicho -Raw)
    Remove-Item $dicho
    $enCargo = [regex]::Match((Get-Content (Join-Path $raiz 'Cargo.toml') -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
    if ($p.ExitCode -ne 0 -or "$version".Trim() -ne "Burbuja LAN $enCargo") {
        throw "Burbuja-LAN.exe --version dijo '$version' (código $($p.ExitCode)) y se esperaba 'Burbuja LAN $enCargo'"
    }

    $huella = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
    Write-Host "Burbuja-LAN.exe $enCargo"
    Write-Host "  bytes:  $((Get-Item $exe).Length)"
    Write-Host "  sha256: $huella"
}
finally {
    if ($dentro) { Pop-Location }
    foreach ($v in $antes.Keys) { [Environment]::SetEnvironmentVariable($v, $antes[$v]) }
    $proceso.PriorityClass = $prioridad
}
