# Forge 1.8.9 (2318), MCP stable 22. Uso: .\build.ps1 [-PrepareOnly]
# El juego local sirve exclusivamente como dependencia de compilacion.
[CmdletBinding()]
param(
    [switch] $PrepareOnly,
    [switch] $CompileOnly,
    [string] $NativeDll,
    [string] $Minecraft = (Join-Path $env:APPDATA '.minecraft')
)

$ErrorActionPreference = 'Stop'
$build = Join-Path $PSScriptRoot 'build'
$tools = Join-Path $build 'tools'
New-Item -ItemType Directory -Path $tools -Force | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$utf8 = [Text.UTF8Encoding]::new($false)

function Get-BuildDependency([string] $file, [string] $url, [string] $sha256) {
    $path = Join-Path $tools $file
    if (!(Test-Path -LiteralPath $path)) {
        Write-Host "Descargando $file"
        Invoke-WebRequest -Uri $url -OutFile "$path.part" -UseBasicParsing
        if ((Get-FileHash -LiteralPath "$path.part").Hash -ne $sha256) {
            throw "No coincide el SHA-256 de $file"
        }
        Move-Item -LiteralPath "$path.part" -Destination $path
    } elseif ((Get-FileHash -LiteralPath $path).Hash -ne $sha256) {
        throw "No coincide el SHA-256 de $path"
    }
    return $path
}

function Read-ArchiveText([string] $zip, [string] $file) {
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $reader = [IO.StreamReader]::new($archive.GetEntry($file).Open())
        try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $archive.Dispose() }
}

function Write-NameMaps {
    # Los dos primeros campos del CSV son identificadores. El resto no se usa.
    $names = @{}
    foreach ($csv in 'fields.csv','methods.csv') {
        foreach ($row in (Read-ArchiveText $mcp $csv).Split("`n")) {
            $columns = $row.Split(',')
            if ($columns.Length -ge 2) { $names[$columns[0]] = $columns[1] }
        }
    }

    $toMcp = [Text.StringBuilder]::new()
    $toSrg = [Text.StringBuilder]::new()
    foreach ($line in (Read-ArchiveText $srg 'joined.srg').Split("`n")) {
        $line = $line.Trim()
        if (!$line) { continue }
        $parts = $line.Split(' ')
        # FD: antiguo clase/SRG | MD: antiguo firma clase/SRG firma
        if ($parts[0] -eq 'FD:') { $index = 2 }
        elseif ($parts[0] -eq 'MD:') { $index = 3 }
        else { [void]$toMcp.AppendLine($line); continue }
        $member = $parts[$index]
        $offset = $member.LastIndexOf('/') + 1
        $newName = $names[$member.Substring($offset)]
        if ($newName) {
            $parts[$index] = $member.Substring(0, $offset) + $newName
            $signature = if ($index -eq 3) { ' ' + $parts[4] } else { '' }
            [void]$toSrg.AppendLine("$($parts[0]) $($parts[$index])$signature $member$signature")
        }
        [void]$toMcp.AppendLine(($parts -join ' '))
    }
    [IO.File]::WriteAllText($devMap, $toMcp.ToString(), $utf8)
    [IO.File]::WriteAllText($prodMap, $toSrg.ToString(), $utf8)
}

$javac = (Get-Command javac.exe).Source
$bin = Split-Path -Parent $javac
$java = Join-Path $bin 'java.exe'
$jar = Join-Path $bin 'jar.exe'
# JDK 8 escribe la version por stderr, incluso si la consulta tiene exito.
$javacVersion = & { $ErrorActionPreference = 'Continue'; & $javac -version 2>&1 | Out-String }
if ($javacVersion -notmatch 'javac 1\.8\.') {
    throw 'Se necesita javac del JDK 8 en PATH.'
}
$game = Join-Path $Minecraft 'versions\1.8.9\1.8.9.jar'
if ((Get-FileHash -LiteralPath $game).Hash -ne '14F0D96D1A56FB4F5C3B2233D00699525893FE5CE3DCF181E7DE59120595D298') {
    throw 'Se necesita el JAR original de Minecraft 1.8.9.'
}
$repo = 'https://maven.minecraftforge.net'
$forge = Get-BuildDependency 'forge.jar' "$repo/net/minecraftforge/forge/1.8.9-11.15.1.2318-1.8.9/forge-1.8.9-11.15.1.2318-1.8.9-universal.jar" '596512AD5F12F95D8A3170321543D4455D23B8FE649C68580C5F828FE74F6668'
$srg = Get-BuildDependency 'srg.zip' "$repo/de/oceanlabs/mcp/mcp/1.8.9/mcp-1.8.9-srg.zip" 'EA6FDD37E68569A378FD149B0AB7CFEDE1DE7FA3E794F4ED81F9018366FBDC51'
$mcp = Get-BuildDependency 'mcp.zip' "$repo/de/oceanlabs/mcp/mcp_stable/22-1.8.9/mcp_stable-22-1.8.9.zip" 'AEED0AABA9D159B7CE60A21E2DCC36ADB249FADE65CE2F76C730DD0EC7270763'
$remapper = Get-BuildDependency 'specialsource.jar' 'https://repo.maven.apache.org/maven2/net/md-5/SpecialSource/1.11.4/SpecialSource-1.11.4-shaded.jar' 'E2CAB24B1C12400AD73B15972BB21E4273A0DC7081C8B3C136DDFDD824C78518'

$devMap = Join-Path $tools 'obf-mcp.srg'
$prodMap = Join-Path $tools 'mcp-srg.srg'
$devJar = Join-Path $tools 'classpath-1.8.9-2318-mcp22.jar'
if (!(Test-Path $devJar) -or !(Test-Path $prodMap)) {
    Write-Host 'Preparando classpath de desarrollo local'
    Write-NameMaps
    & $java -jar $remapper --kill-lvt -q -i $game -i $forge -m $devMap -o "$devJar.part"
    if ($LASTEXITCODE) { throw 'No se pudo preparar el classpath.' }
    Move-Item -LiteralPath "$devJar.part" -Destination $devJar -Force
}
$version = Get-Content -Raw -LiteralPath (Join-Path $Minecraft 'versions\1.8.9\1.8.9.json') | ConvertFrom-Json
$libraries = foreach ($lib in $version.libraries) {
    if ($lib.downloads.artifact.path) {
        $dependency = Join-Path "$Minecraft\libraries" $lib.downloads.artifact.path
        if (Test-Path -LiteralPath $dependency) { $dependency }
    }
}
$classpath = (@($devJar) + $libraries) -join ';'
[IO.File]::WriteAllText((Join-Path $build 'classpath.txt'), $classpath, $utf8)
if ($PrepareOnly) { return }

function Build-JavaClasses([string] $source, [string] $destination, [string] $cp) {
    $sources = @(Get-ChildItem -LiteralPath $source -Filter '*.java' -Recurse -File | Sort-Object FullName)
    if (!$sources.Count) { throw "No hay fuentes Java en $source" }
    $target = New-Item -ItemType Directory -Force -Path $destination
    # Evita que sobrevivan clases borradas o renombradas entre compilaciones.
    foreach ($old in Get-ChildItem -LiteralPath $target.FullName -Filter '*.class' -File -Recurse) {
        Remove-Item -LiteralPath $old.FullName -Force
    }
    & $javac -encoding UTF-8 -source 8 -target 8 -proc:none -classpath $cp -d $destination $sources.FullName
    if ($LASTEXITCODE) { throw "Fallo la compilacion de $source" }
}

$classes = Join-Path $build 'classes'
$tests = Join-Path $build 'test-classes'
Build-JavaClasses "$PSScriptRoot\src\moo" $classes $classpath
$testSources = Join-Path $PSScriptRoot 'test\moo'
if ((Test-Path -LiteralPath $testSources) -and (Get-ChildItem -LiteralPath $testSources -Filter '*.java' -File -Recurse)) {
    Build-JavaClasses $testSources $tests "$classes;$classpath"
    [IO.File]::WriteAllText((Join-Path $build 'test-classpath.txt'), "$tests;$classes;$classpath", $utf8)
    foreach ($test in 'moo.MooSettingsTest', 'moo.MooClientFlagsTest', 'moo.MooHudHeartbeatTest') {
        & $java -cp "$tests;$classes;$classpath" $test
        if ($LASTEXITCODE) { throw "Falló la prueba $test" }
    }
}

if ($CompileOnly) { return }

# La DLL de MooClient forma parte del JAR para que el mod sea instalable como
# un solo archivo. El propio mod verifica el hash antes de cargarla por JNI.
if (!$NativeDll) {
    $runtimeManifest = Join-Path $PSScriptRoot '..\moo_runtime\Cargo.toml'
    $runtimeTarget = Join-Path $PSScriptRoot '..\moo_runtime\target-msvc'
    $previousRustc = $env:RUSTC
    try {
        $env:RUSTC = (& rustup which rustc --toolchain stable)
        & rustup run stable cargo build --manifest-path $runtimeManifest --release --target x86_64-pc-windows-msvc --target-dir $runtimeTarget
        if ($LASTEXITCODE) { throw 'No se pudo compilar moo_runtime.' }
    } finally {
        if ($null -eq $previousRustc) {
            Remove-Item Env:RUSTC -ErrorAction SilentlyContinue
        } else {
            $env:RUSTC = $previousRustc
        }
    }
    $NativeDll = Join-Path $runtimeTarget 'x86_64-pc-windows-msvc\release\moo_runtime.dll'
}
if (!(Test-Path -LiteralPath $NativeDll)) {
    throw "No se encontró moo_runtime.dll: $NativeDll"
}
$nativeDir = New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot 'resources\native\win64') -Force
Copy-Item -LiteralPath $NativeDll -Destination (Join-Path $nativeDir.FullName 'moo_runtime.dll') -Force

# Solo se empaqueta el codigo de MooClient. El classpath MCP se usa para leer
# la jerarquia de tipos y resolver los miembros heredados durante el remapeo.
$modMcp = Join-Path $build 'MooClient-dev.jar'
$modSrg = Join-Path $build 'MooClient-1.8.9.jar'
$entries = @('-C', $classes, 'moo', '-C', (Join-Path $PSScriptRoot 'resources'), 'native')
foreach ($dir in "$PSScriptRoot\resources", "$PSScriptRoot\src") {
    if (Test-Path -LiteralPath "$dir\mcmod.info") {
        $entries += @('-C', $dir, 'mcmod.info')
        break
    }
}
& $jar cMf $modMcp @entries
if ($LASTEXITCODE) { throw 'No se pudo empaquetar el mod.' }
& $java -cp "$remapper;$devJar" net.md_5.specialsource.SpecialSource --live --stable -q -i $modMcp -m $prodMap -o "$modSrg.part"
if ($LASTEXITCODE) { throw 'No se pudo convertir el mod de MCP a SRG.' }
Move-Item -LiteralPath "$modSrg.part" -Destination $modSrg -Force
& $java -cp "$tests;$modSrg;$classpath" moo.MooNativeIntegrationTest
if ($LASTEXITCODE) { throw 'Falló la prueba de integración JNI del JAR final.' }
if (Test-Path -LiteralPath "$PSScriptRoot\..\moo_core\Cargo.toml") {
    $modules = New-Item -ItemType Directory -Force -Path "$PSScriptRoot\..\modules"
    Copy-Item -LiteralPath $modSrg -Destination (Join-Path $modules.FullName 'MooClient-1.8.9.jar')
}
Write-Host "Compilado: $modSrg"
