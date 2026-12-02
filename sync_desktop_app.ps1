$ErrorActionPreference = 'Stop'
Set-Location 'F:\App_Door\rust'
cargo build --release -p mn-door-app
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$built = 'F:\App_Door\rust\target\release\MN_Door.exe'
$dist = 'F:\App_Door\dist\MN_Door.exe'
$installed = Join-Path $env:LOCALAPPDATA 'Programs\MN_Door\MN_Door.exe'

New-Item -ItemType Directory -Path (Split-Path $dist) -Force | Out-Null
Copy-Item -Force $built $dist

$instDir = Split-Path $installed
if (!(Test-Path $instDir)) { New-Item -ItemType Directory -Path $instDir -Force | Out-Null }

Get-Process -Name 'MN_Door' -ErrorAction SilentlyContinue | ForEach-Object {
    if ($_.MainWindowHandle -ne 0) {
        [void]$_.CloseMainWindow()
        [void]$_.WaitForExit(1500)
    }
    if (!$_.HasExited) {
        Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
        [void]$_.WaitForExit(1500)
    }
}

Copy-Item -Force $built $installed

Write-Output "Synced MN_Door.exe to $dist and $installed"
