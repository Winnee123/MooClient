# Builds the independent JVM startup agent and embeds it into MooClient.exe.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$toolchain = 'stable-x86_64-pc-windows-msvc'
$target = 'x86_64-pc-windows-msvc'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) {
    throw 'Se requieren las herramientas C++ de Visual Studio.'
}
$installation = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$dev = Join-Path $installation 'Common7\Tools\VsDevCmd.bat'
if (-not (Test-Path -LiteralPath $dev)) {
    throw 'No se encontró VsDevCmd.bat.'
}
$variables = & cmd.exe /d /c "call `"$dev`" -arch=x64 -host_arch=x64 >nul && set"
if ($LASTEXITCODE -ne 0) { throw 'No se pudo preparar el entorno de Visual Studio.' }
foreach ($line in $variables) {
    $separator = $line.IndexOf('=')
    if ($separator -gt 0) {
        [Environment]::SetEnvironmentVariable(
            $line.Substring(0, $separator), $line.Substring($separator + 1), 'Process')
    }
}

$cargo = (& rustup which cargo --toolchain $toolchain).Trim()
$rustc = (& rustup which rustc --toolchain $toolchain).Trim()
$rustdoc = (& rustup which rustdoc --toolchain $toolchain).Trim()
foreach ($tool in @($cargo, $rustc, $rustdoc)) {
    if (-not (Test-Path -LiteralPath $tool -PathType Leaf)) {
        throw "Falta una herramienta MSVC de Rust: $tool"
    }
}

$previousRustc = $env:RUSTC
$previousRustdoc = $env:RUSTDOC
$previousAgentJar = $env:MOO_AGENT_JAR
$previousHudClasses = $env:MOO_HUD_CLASSES
try {
    $env:RUSTC = $rustc
    $env:RUSTDOC = $rustdoc

    $runtimeManifest = Join-Path $root 'moo_runtime\Cargo.toml'
    $runtimeTarget = Join-Path $root 'moo_runtime\target-msvc'
    & $cargo test --locked --manifest-path (Join-Path $root 'moo_core\Cargo.toml') --target $target --target-dir $runtimeTarget
    if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas de MooCore.' }
    & $cargo test --locked --manifest-path $runtimeManifest --target $target --target-dir $runtimeTarget
    if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas del runtime.' }
    & $cargo build --locked --manifest-path $runtimeManifest --release --target $target --target-dir $runtimeTarget
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo compilar moo_runtime.dll.' }

    $dll = Join-Path $runtimeTarget "$target\release\moo_runtime.dll"
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) {
        throw 'No se generó moo_runtime.dll.'
    }
    & (Join-Path $root 'moo_agent\build.ps1') -Production -Test -NativeDll $dll
    if ($LASTEXITCODE -ne 0) { throw 'Falló el agente Java.' }
    $env:MOO_AGENT_JAR = Join-Path $root 'moo_agent\build\moo-agent.jar'
    if (-not (Test-Path -LiteralPath $env:MOO_AGENT_JAR -PathType Leaf)) {
        throw 'No se generó moo-agent.jar.'
    }
    & (Join-Path $root 'moo_agent\test\run-fake.ps1') -AgentJar $env:MOO_AGENT_JAR
    if ($LASTEXITCODE -ne 0) { throw 'Falló la prueba del puente en el juego simulado.' }

    # Exercise the packaged DLL, shared frame and real desktop renderer together.
    $env:MOO_HUD_CLASSES = Join-Path $root 'moo_agent\build\test-classes'
    & javac -source 8 -target 8 -encoding UTF-8 -cp $env:MOO_AGENT_JAR -d $env:MOO_HUD_CLASSES `
        (Join-Path $root 'moo_agent\test\moo\agent\VisibleHudTest.java') `
        (Join-Path $root 'moo_agent\test\moo\agent\HudIpcFixture.java')
    if ($LASTEXITCODE -ne 0) { throw 'Falló la compilación de la prueba visual.' }
    & $cargo test --locked --manifest-path (Join-Path $root 'moo_core\Cargo.toml') --target $target --target-dir $runtimeTarget --lib visible::ipc_test::java_hud_ipc -- --ignored --exact
    if ($LASTEXITCODE -ne 0) { throw 'Falló el flujo de marcadores de Java al HUD.' }

    $launcherManifest = Join-Path $root 'moo_dll_test\Cargo.toml'
    $launcherTarget = Join-Path $root 'moo_dll_test\target-msvc'
    & $cargo test --locked --manifest-path $launcherManifest --bin moo-client --target $target --target-dir $launcherTarget
    if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas del launcher.' }
    & $cargo build --locked --manifest-path $launcherManifest --release --target $target --target-dir $launcherTarget
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo compilar MooClient.exe.' }

    $source = Join-Path $launcherTarget "$target\release\moo-client.exe"
    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $destination = Join-Path $dist 'MooClient.exe'
    Copy-Item -LiteralPath $source -Destination $destination -Force
    Write-Output $destination
} finally {
    if ($null -eq $previousRustc) { Remove-Item Env:RUSTC -ErrorAction SilentlyContinue }
    else { $env:RUSTC = $previousRustc }
    if ($null -eq $previousRustdoc) { Remove-Item Env:RUSTDOC -ErrorAction SilentlyContinue }
    else { $env:RUSTDOC = $previousRustdoc }
    if ($null -eq $previousHudClasses) { Remove-Item Env:MOO_HUD_CLASSES -ErrorAction SilentlyContinue }
    else { $env:MOO_HUD_CLASSES = $previousHudClasses }
    if ($null -eq $previousAgentJar) { Remove-Item Env:MOO_AGENT_JAR -ErrorAction SilentlyContinue }
    else { $env:MOO_AGENT_JAR = $previousAgentJar }
}
