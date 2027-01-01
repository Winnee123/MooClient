# Optional descriptor check for a local 1.8.9 installation. No game or launcher is started.
param(
    [string]$MinecraftDir = (Join-Path $env:APPDATA '.minecraft'),
    [string]$JavaExe = 'java',
    [string]$AgentJar = (Join-Path (Split-Path -Parent $PSScriptRoot) 'build\moo-agent.jar')
)

$ErrorActionPreference = 'Stop'
$vanilla = Join-Path $MinecraftDir 'versions\1.8.9\1.8.9.jar'
$libraries = Join-Path $MinecraftDir 'libraries'
$classes = Join-Path (Split-Path -Parent $PSScriptRoot) 'build\test-classes'
foreach ($required in @($AgentJar, $vanilla, $libraries)) {
    if (-not (Test-Path -LiteralPath $required)) { throw "Missing local input $required" }
}
New-Item -ItemType Directory -Force -Path $classes | Out-Null
& javac -source 8 -target 8 -encoding UTF-8 -cp $AgentJar -d $classes (Join-Path $PSScriptRoot 'moo\agent\GameBridgeBindingsTest.java')
if ($LASTEXITCODE -ne 0) { throw 'Bindings test compilation failed' }
$classpath = $AgentJar + [IO.Path]::PathSeparator + $classes
& $JavaExe -cp $classpath moo.agent.GameBridgeBindingsTest $vanilla $libraries
if ($LASTEXITCODE -ne 0) { throw 'Vanilla 1.8.9 mapping test failed' }
