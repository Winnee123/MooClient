param(
    [switch]$Test,
    [switch]$Production,
    [string]$NativeDll
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$build = Join-Path $root 'build'
$testClasses = Join-Path $build 'test-classes'
$productionClasses = Join-Path $build 'production-classes'
$resources = Join-Path $build 'resources'
$probeManifest = Join-Path $build 'PROBE.MF'
$productionManifest = Join-Path $build 'PRODUCTION.MF'
$probeJar = Join-Path $build 'moo-agent-probe.jar'
$productionJar = Join-Path $build 'moo-agent.jar'

if (-not ($Test -or $Production)) {
    throw 'Choose -Test or -Production.'
}

New-Item -ItemType Directory -Force -Path $build | Out-Null

function Reset-ProductionClasses {
    $buildPath = [IO.Path]::GetFullPath($build).TrimEnd('\', '/')
    $classesPath = [IO.Path]::GetFullPath($productionClasses)
    if (-not $classesPath.StartsWith(
            $buildPath + [IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Production classes path escaped the build directory.'
    }
    if (Test-Path -LiteralPath $productionClasses) {
        $item = Get-Item -LiteralPath $productionClasses -Force
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw 'Production classes directory is a reparse point.'
        }
        Remove-Item -LiteralPath $classesPath -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $classesPath | Out-Null
}

if ($Production) {
    if ([string]::IsNullOrWhiteSpace($NativeDll) -or
        -not (Test-Path -LiteralPath $NativeDll -PathType Leaf)) {
        throw 'Production requires -NativeDll <existing moo_runtime.dll>.'
    }
    $dll = (Get-Item -LiteralPath $NativeDll)
    if ($dll.Length -eq 0 -or $dll.Length -gt 64MB) {
        throw 'Native DLL size is invalid.'
    }

    Reset-ProductionClasses
    $sources = @(Get-ChildItem -LiteralPath (Join-Path $root 'src') -File -Recurse -Filter '*.java' |
        Sort-Object FullName | ForEach-Object { $_.FullName })
    & javac -source 8 -target 8 -encoding UTF-8 -d $productionClasses $sources
    if ($LASTEXITCODE -ne 0) { throw 'Production agent compilation failed' }

    @('Manifest-Version: 1.0', 'Premain-Class: moo.agent.MooAgent', '') |
        Set-Content -LiteralPath $productionManifest -Encoding Ascii
    $nativeDirectory = Join-Path $resources 'native/win64'
    New-Item -ItemType Directory -Force -Path $nativeDirectory | Out-Null
    Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $nativeDirectory 'moo_runtime.dll') -Force

    & jar cfm $productionJar $productionManifest `
        -C $productionClasses moo `
        -C $resources native/win64/moo_runtime.dll
    if ($LASTEXITCODE -ne 0) { throw 'Production agent packaging failed' }
    Write-Output $productionJar
}

if ($Test) {
    $savedLocalAppData = $env:LOCALAPPDATA
    $savedAppData = $env:APPDATA
    $smokeAppData = Join-Path $build 'smoke-appdata'
    New-Item -ItemType Directory -Force -Path $smokeAppData | Out-Null
    try {
    $env:LOCALAPPDATA = $smokeAppData
    $env:APPDATA = $smokeAppData
    New-Item -ItemType Directory -Force -Path $testClasses | Out-Null
    & javac -source 8 -target 8 -encoding UTF-8 -d $testClasses `
        (Join-Path $root 'test/moo/agent/ProbeAgent.java') `
        (Join-Path $root 'test/moo/agent/SmokeMain.java')
    if ($LASTEXITCODE -ne 0) { throw 'Smoke test compilation failed' }

    @('Manifest-Version: 1.0', 'Premain-Class: moo.agent.ProbeAgent', '') |
        Set-Content -LiteralPath $probeManifest -Encoding Ascii
    & jar cfm $probeJar $probeManifest -C $testClasses moo/agent/ProbeAgent.class
    if ($LASTEXITCODE -ne 0) { throw 'Probe agent packaging failed' }

    $marker = Join-Path $build 'premain-marker.txt'
    if (Test-Path -LiteralPath $marker) { Remove-Item -LiteralPath $marker }
    & java "-javaagent:$probeJar=$marker" -cp $testClasses moo.agent.SmokeMain
    if ($LASTEXITCODE -ne 0) { throw 'Smoke JVM failed' }
    if (-not (Test-Path -LiteralPath $marker)) { throw 'Agent did not run premain' }
    if ((Get-Content -LiteralPath $marker -Raw) -ne "premain reached`n") {
        throw 'Unexpected startup marker'
    }
    Write-Output 'Startup agent smoke test passed'

    & javac -source 8 -target 8 -encoding UTF-8 -d $testClasses `
        (Join-Path $root 'src/moo/agent/AgentSettings.java') `
        (Join-Path $root 'src/moo/agent/ModuleOptions.java') `
        (Join-Path $root 'test/moo/agent/AgentSettingsTest.java')
    if ($LASTEXITCODE -ne 0) { throw 'Agent settings test compilation failed' }
    & java -cp $testClasses moo.agent.AgentSettingsTest
    if ($LASTEXITCODE -ne 0) { throw 'Agent settings test failed' }
    Write-Output 'Agent settings test passed'

    if ($Production) {
        & javac -source 8 -target 8 -encoding UTF-8 `
            -cp $productionJar -d $testClasses `
            (Join-Path $root 'test/moo/agent/NativeSmokeMain.java')
        if ($LASTEXITCODE -ne 0) { throw 'Native smoke test compilation failed' }
        $nativeTestClasspath = $productionJar + [IO.Path]::PathSeparator + $testClasses
        & java "-javaagent:$productionJar" -cp $nativeTestClasspath moo.agent.NativeSmokeMain
        if ($LASTEXITCODE -ne 0) { throw 'Production native startup test failed' }
        Write-Output 'Production native startup test passed'
    }
    } finally {
        $env:LOCALAPPDATA = $savedLocalAppData
        $env:APPDATA = $savedAppData
    }
}
