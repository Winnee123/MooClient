# Compila y prueba el puente Forge antes de incrustar su JAR en el launcher.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$raiz = $PSScriptRoot
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (!(Test-Path -LiteralPath $vswhere)) {
    throw 'Se requieren las herramientas de compilación C++ de Visual Studio.'
}
$instalacion = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$dev = Join-Path $instalacion 'Common7\Tools\VsDevCmd.bat'
if (!(Test-Path -LiteralPath $dev)) {
    throw 'No se encontró VsDevCmd.bat para compilar el launcher.'
}
$variables = & cmd.exe /d /c "call `"$dev`" -arch=x64 -host_arch=x64 >nul && set"
foreach ($linea in $variables) {
    $separador = $linea.IndexOf('=')
    if ($separador -gt 0) {
        [Environment]::SetEnvironmentVariable(
            $linea.Substring(0, $separador), $linea.Substring($separador + 1), 'Process')
    }
}

& (Join-Path $raiz 'moo_forge\build.ps1')
if (!(Test-Path -LiteralPath (Join-Path $raiz 'modules\MooClient-1.8.9.jar'))) {
    throw 'Falta el JAR de MooClient después del build de Forge.'
}

$rustcAnterior = $env:RUSTC
$rustdocAnterior = $env:RUSTDOC
$targetAnterior = $env:CARGO_TARGET_DIR
try {
    $env:RUSTC = (& rustup which rustc).Trim()
    $env:RUSTDOC = (& rustup which rustdoc).Trim()
    & rustup run stable cargo test --manifest-path (Join-Path $raiz 'moo_core\Cargo.toml')
    if ($LASTEXITCODE) { throw 'Fallaron las pruebas de MooCore.' }
    & rustup run stable cargo test --manifest-path (Join-Path $raiz 'moo_runtime\Cargo.toml')
    if ($LASTEXITCODE) { throw 'Fallaron las pruebas del runtime.' }
    $env:CARGO_TARGET_DIR = Join-Path $raiz 'moo_dll_test\target-msvc'
    & rustup run stable cargo test --manifest-path (Join-Path $raiz 'moo_dll_test\Cargo.toml') --bin moo-client
    if ($LASTEXITCODE) { throw 'Fallaron las pruebas del launcher.' }
    & rustup run stable cargo build --manifest-path (Join-Path $raiz 'moo_dll_test\Cargo.toml') --release
    if ($LASTEXITCODE) { throw 'No se pudo compilar el launcher.' }
} finally {
    if ($null -eq $rustcAnterior) { Remove-Item Env:RUSTC -ErrorAction SilentlyContinue }
    else { $env:RUSTC = $rustcAnterior }
    if ($null -eq $rustdocAnterior) { Remove-Item Env:RUSTDOC -ErrorAction SilentlyContinue }
    else { $env:RUSTDOC = $rustdocAnterior }
    if ($null -eq $targetAnterior) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue }
    else { $env:CARGO_TARGET_DIR = $targetAnterior }
}

$ejecutable = Join-Path $raiz 'moo_dll_test\target-msvc\release\moo-client.exe'
Copy-Item -LiteralPath $ejecutable -Destination (Join-Path $raiz 'MooClient.exe') -Force
Write-Host 'MooClient.exe y modules/MooClient-1.8.9.jar listos.'
