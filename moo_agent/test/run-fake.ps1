param(
    [string]$AgentJar,
    [string]$JavaExe = 'java'
)

$ErrorActionPreference = 'Stop'
$agentRoot = Split-Path -Parent $PSScriptRoot
$build = Join-Path $agentRoot 'build'
if (-not $AgentJar) { $AgentJar = Join-Path $build 'moo-agent.jar' }
if (-not (Test-Path -LiteralPath $AgentJar -PathType Leaf)) {
    throw 'Build the production agent JAR first.'
}

$runRoot = Join-Path $build ('fake-run-' + [Guid]::NewGuid().ToString('N'))
$classes = Join-Path $runRoot 'classes'
$data = Join-Path $runRoot 'data'
New-Item -ItemType Directory -Path $classes, $data -Force | Out-Null
$configDir = Join-Path $data 'MooClient'
New-Item -ItemType Directory -Path $configDir -Force | Out-Null
$config = @'
{
  "mod_aim_assist": true,
  "aim_modo": "normal",
  "aim_normal_fov": 90,
  "aim_normal_alcance": 60,
  "aim_normal_yaw": 30,
  "aim_normal_pitch": 20,
  "mod_jump_reset": true,
  "jump_reset_delay_ms": 0,
  "jump_reset_max_wait_ms": 180
}
'@
[IO.File]::WriteAllText((Join-Path $configDir 'config.json'), $config,
    (New-Object System.Text.UTF8Encoding($false)))

$tests = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'moo/agent') -Filter '*Test.java' -File |
    Where-Object { $_.BaseName -notin @('AgentSettingsTest','GameBridgeBindingsTest') })
$testFiles = @($tests.FullName)
& javac -source 8 -target 8 -encoding UTF-8 -cp $AgentJar -d $classes `
    (Join-Path $PSScriptRoot 'fake/FakeGameMain.java') `
    @testFiles
if ($LASTEXITCODE -ne 0) { throw 'Fake game compilation failed' }

$oldAppData = $env:APPDATA
$oldLocalAppData = $env:LOCALAPPDATA
$oldFakeRoot = $env:MOO_FAKE_ROOT
try {
    $env:APPDATA = $data
    $env:LOCALAPPDATA = $data
    $env:MOO_FAKE_ROOT = $data
    $classpath = $AgentJar + [IO.Path]::PathSeparator + $classes
    foreach ($test in $tests) {
        & $JavaExe -cp $classpath ('moo.agent.' + $test.BaseName)
        if ($LASTEXITCODE -ne 0) { throw "$($test.BaseName) failed" }
    }
    & $JavaExe '-XX:+DisableAttachMechanism' "-javaagent:$AgentJar" -cp $classpath FakeGameMain
    if ($LASTEXITCODE -ne 0) { throw 'Synthetic game bridge test failed' }
} finally {
    $env:APPDATA = $oldAppData
    $env:LOCALAPPDATA = $oldLocalAppData
    $env:MOO_FAKE_ROOT = $oldFakeRoot
}
