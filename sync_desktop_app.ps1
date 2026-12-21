param([switch]$CleanAfterSync)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
Set-Location (Join-Path $root 'rust')
$prevRustFlags = $env:RUSTFLAGS
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$remapFlags = "--remap-path-prefix=$root=/src --remap-path-prefix=$cargoHome=/cargo --remap-path-prefix=$env:USERPROFILE=/user"
$env:RUSTFLAGS = if ([string]::IsNullOrWhiteSpace($prevRustFlags)) { $remapFlags } else { "$prevRustFlags $remapFlags" }
try {
    cargo build --release -p mn-door-app
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    $env:RUSTFLAGS = $prevRustFlags
}

$built = Join-Path $root 'rust\target\release\ChinHuei_Door_Studio.exe'
$dist = Join-Path $root 'dist\ChinHuei_Door_Studio.exe'
$localApp = if (Test-Path 'C:\Users\PC\AppData\Local') { 'C:\Users\PC\AppData\Local' } else { $env:LOCALAPPDATA }
$installed = Join-Path $localApp 'Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe'

Get-Process -Name 'ChinHuei_Door_Studio' -ErrorAction SilentlyContinue | ForEach-Object {
    if ($_.MainWindowHandle -ne 0) {
        [void]$_.CloseMainWindow()
        [void]$_.WaitForExit(1500)
    }
    if (!$_.HasExited) {
        Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
        [void]$_.WaitForExit(1500)
    }
}

New-Item -ItemType Directory -Path (Split-Path $dist) -Force | Out-Null
Copy-Item -Force $built $dist

$instDir = Split-Path $installed
if (!(Test-Path $instDir)) { New-Item -ItemType Directory -Path $instDir -Force | Out-Null }

Copy-Item -Force $built $installed

Write-Output "Synced ChinHuei_Door_Studio.exe to $dist and $installed"

if ($CleanAfterSync) {
    & (Join-Path $root 'cleanup_workspace.ps1')
}
