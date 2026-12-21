<#
.SYNOPSIS
  Pipeline dong goi CHIN HUEI Door Studio:
  (optional -WriteVersion + rollback) -> test -> build & harden app -> leak scan -> sync dist/local
  -> build encrypted installer -> self-test SHA-256 -> (optional) publish R2/D1 + live verify -> GitHub backup -> cleanup.
#>
param(
    [string]$Version = '',
    [ValidateSet('stable', 'beta')]
    [string]$Channel = 'stable',
    [string]$Notes = '',
    [string]$NotesFile = '',
    [switch]$WriteVersion,
    [switch]$Mandatory,
    [switch]$PublishCloudflare,
    [switch]$PushGithub,
    [switch]$CleanAfter
)

$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = $PSScriptRoot
$versionFile = Join-Path $root 'VERSION'
if (!(Test-Path $versionFile)) {
    throw "Thieu file $versionFile"
}
$origVersion = ([System.IO.File]::ReadAllText($versionFile)).TrimStart([char]0xFEFF).Trim()
if ([string]::IsNullOrWhiteSpace($Version)) {
    $Version = $origVersion
}
$Version = $Version.Trim()
if ($Version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') {
    throw "Dinh dang phien ban khong hop le: '$Version' (chi chap nhan A.B.C hoac A.B.C.D)"
}

if (![string]::IsNullOrWhiteSpace($NotesFile) -and (Test-Path $NotesFile)) {
    $Notes = ([System.IO.File]::ReadAllText($NotesFile, [System.Text.UTF8Encoding]::new($false))).TrimStart([char]0xFEFF).Trim()
}

$versionChanged = $false
if ($Version -ne $origVersion) {
    if (!$WriteVersion) {
        throw "Version truyen vao ($Version) khong khop file VERSION ($origVersion). Hay cap nhat VERSION hoac truyen -WriteVersion."
    }
    [System.IO.File]::WriteAllText($versionFile, $Version, [System.Text.UTF8Encoding]::new($false))
    $versionChanged = $true
    Write-Host "Updated VERSION: $origVersion -> $Version" -ForegroundColor Yellow
}

$relDir = Join-Path $root "dist\releases\v$Version"
$relDirExistedBefore = Test-Path $relDir
$publishedToCloudflare = $false

try {
    Write-Host "=== [1/6] Running cargo test --workspace (v$Version) ===" -ForegroundColor Cyan
    Push-Location (Join-Path $root 'rust')
    try {
        cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo test --workspace failed (exit $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }

    Write-Host "=== [2/6] Building & syncing hardened ChinHuei_Door_Studio.exe ===" -ForegroundColor Cyan
    & (Join-Path $root 'sync_desktop_app.ps1')
    if ($LASTEXITCODE -ne 0) { throw "sync_desktop_app.ps1 failed" }

    $distExe = Join-Path $root 'dist\ChinHuei_Door_Studio.exe'
    $localApp = if (Test-Path 'C:\Users\PC\AppData\Local') { 'C:\Users\PC\AppData\Local' } else { $env:LOCALAPPDATA }
    $installedExe = Join-Path $localApp 'Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe'
    if (!(Test-Path $distExe)) { throw "Khong thay $distExe" }
    $distSha = (Get-FileHash -Path $distExe -Algorithm SHA256).Hash.ToLowerInvariant()
    $distSize = (Get-Item $distExe).Length
    $instSha = if (Test-Path $installedExe) { (Get-FileHash -Path $installedExe -Algorithm SHA256).Hash.ToLowerInvariant() } else { '' }
    if ($instSha -ne $distSha) {
        throw "Lech SHA-256 giua dist ($distSha) va installed ($instSha)"
    }

    # Anti-leak scan on hardened app binary
    $exeBytes = [System.IO.File]::ReadAllBytes($distExe)
    $exeAscii = [System.Text.Encoding]::ASCII.GetString($exeBytes)
    $forbiddenNeedles = @(
        'F:\ChinHuei_Plastic',
        'F:/ChinHuei_Plastic',
        'chinhuei-api.chinhuei-cloudflare-api.workers.dev',
        'chinhuei-workflow-api.chinhuei-cloudflare-api.workers.dev',
        'CHINHUEI_HWID|',
        'ADMIN_API_KEY'
    )
    foreach ($needle in $forbiddenNeedles) {
        if ($exeAscii.IndexOf($needle, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw "Security leak detected in ChinHuei_Door_Studio.exe: '$needle'"
        }
    }
    Write-Host "App OK: $distSize bytes | SHA256=$distSha | LeakScan=PASS" -ForegroundColor Green

    Write-Host "=== [3/6] Building encrypted & compressed ChinHuei_Door_Studio_Setup.exe ===" -ForegroundColor Cyan
    $prevRustFlags = $env:RUSTFLAGS
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $remapFlags = "--remap-path-prefix=$root=/src --remap-path-prefix=$cargoHome=/cargo --remap-path-prefix=$env:USERPROFILE=/user"
    $env:RUSTFLAGS = if ([string]::IsNullOrWhiteSpace($prevRustFlags)) { $remapFlags } else { "$prevRustFlags $remapFlags" }
    try {
        cargo build --release --manifest-path (Join-Path $root 'rust\installer\Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw "Build installer failed (exit $LASTEXITCODE)" }
    } finally {
        $env:RUSTFLAGS = $prevRustFlags
    }

    $builtSetup = Join-Path $root 'rust\installer\target\release\ChinHuei_Door_Studio_Setup.exe'
    $distSetup = Join-Path $root 'dist\ChinHuei_Door_Studio_Setup.exe'
    Copy-Item -Force $builtSetup $distSetup
    $setupSha = (Get-FileHash -Path $distSetup -Algorithm SHA256).Hash.ToLowerInvariant()
    $setupSize = (Get-Item $distSetup).Length
    Write-Host "Setup OK: $setupSize bytes | SHA256=$setupSha" -ForegroundColor Green

    Write-Host "=== [4/6] Exporting dist\releases\v$Version\ package ===" -ForegroundColor Cyan
    New-Item -ItemType Directory -Path $relDir -Force | Out-Null
    $verSetupName = "ChinHuei_Door_Studio_Setup_v$Version.exe"
    $verSetupPath = Join-Path $relDir $verSetupName
    Copy-Item -Force $distSetup $verSetupPath

    $sumsContent = @"
$distSha  ChinHuei_Door_Studio.exe
$setupSha  $verSetupName
"@
    [System.IO.File]::WriteAllText((Join-Path $relDir 'SHA256SUMS.txt'), $sumsContent.Trim() + "`r`n", (New-Object System.Text.UTF8Encoding($false)))

    $guideContent = @"
HUONG DAN CAI DAT CHIN HUEI DOOR STUDIO v$Version
=================================================

Buoc 1: Chay file cai dat:
  $verSetupName
  (Khong can quyen Administrator)

Buoc 2: Neu Windows Defender SmartScreen hien canh bao xanh:
  (Do ban noi bo khong ky chu ky so thuong mai)
  -> Bam "More info" (Them thong tin)
  -> Bam "Run anyway" (Van chay)

Buoc 3: Trong cua so cai dat:
  -> Kiem tra thu muc mac dinh (%LOCALAPPDATA%\Programs\ChinHuei_Door_Studio)
  -> Bam nut do "CAI DAT NGAY"
  -> Phan mem se tu mo sau khi cai xong. Dang nhap bang tai khoan cong ty.

Luu y nang cap / go cai dat:
  - Khi cai de ban moi, trinh cai dat tu dong dong app cu va bao toan du lieu nguoi dung.
  - Khi da cai app, cac ban moi se hien popup xac nhan tu dong cap nhat trong app.
  - Co the go cai dat trong Settings -> Apps -> CHIN HUEI Door Studio.

Kiem tra toan ven (SHA-256):
  $verSetupName : $setupSha
  ChinHuei_Door_Studio.exe : $distSha
"@
    [System.IO.File]::WriteAllText((Join-Path $relDir 'HUONG_DAN_CAI_DAT.txt'), $guideContent.Trim() + "`r`n", (New-Object System.Text.UTF8Encoding($false)))

    Write-Host "=== [5/6] Self-testing installer (install + SHA-256 + uninstall) ===" -ForegroundColor Cyan
    $tmpTest = Join-Path $env:TEMP ("chinhuei_pkg_verify_" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $tmpTest -Force | Out-Null
    try {
        $instLog = Join-Path $tmpTest 'install.log'
        $uninstLog = Join-Path $tmpTest 'uninstall.log'
        $p1 = Start-Process -FilePath $distSetup -ArgumentList @('--install', '--install-dir', $tmpTest, '--no-shortcuts', '--no-registry', '--report', $instLog) -Wait -PassThru
        if ($p1.ExitCode -ne 0) {
            $msg = if (Test-Path $instLog) { Get-Content $instLog -Raw } else { "no log" }
            throw "Installer self-test install failed (exit $($p1.ExitCode)): $msg"
        }
        $extractedExe = Join-Path $tmpTest 'ChinHuei_Door_Studio.exe'
        if (!(Test-Path $extractedExe)) { throw "Self-test missing extracted exe" }
        $extractedSha = (Get-FileHash -Path $extractedExe -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($extractedSha -ne $distSha) {
            throw "Self-test SHA-256 mismatch: extracted=$extractedSha expected=$distSha"
        }
        $p2 = Start-Process -FilePath $distSetup -ArgumentList @('--uninstall', '--install-dir', $tmpTest, '--no-shortcuts', '--no-registry', '--report', $uninstLog) -Wait -PassThru
        if ($p2.ExitCode -ne 0) {
            $msg = if (Test-Path $uninstLog) { Get-Content $uninstLog -Raw } else { "no log" }
            throw "Installer self-test uninstall failed (exit $($p2.ExitCode)): $msg"
        }
        if (Test-Path $extractedExe) {
            throw "Self-test uninstall did not remove ChinHuei_Door_Studio.exe"
        }
        Write-Host "Installer self-test PASS (SHA-256 100% match & clean uninstall)" -ForegroundColor Green
    } finally {
        if (Test-Path $tmpTest) {
            Remove-Item -Path $tmpTest -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    Write-Host "=== [6/6] Post-package actions ===" -ForegroundColor Cyan
    if ($PublishCloudflare) {
        $pubParams = @{
            Version = $Version
            Channel = $Channel
            Notes   = $Notes
        }
        if ($Mandatory) { $pubParams['Mandatory'] = $true }
        & (Join-Path $root 'cloudflare\publish_release.ps1') @pubParams
        if ($LASTEXITCODE -ne 0) { throw "publish_release.ps1 failed" }
        $publishedToCloudflare = $true

        # Live verify endpoint /api/v1/update/latest
        $envFile = Join-Path $root 'cloudflare\.env'
        $workerBase = ''
        if (Test-Path $envFile) {
            Get-Content $envFile | ForEach-Object {
                $ln = $_.Trim()
                if ($ln -match '^WORKER_URL\s*=\s*(.+)$') {
                    $workerBase = $matches[1].Trim().Trim('"').Trim("'").TrimEnd('/')
                }
            }
        }
        if (![string]::IsNullOrWhiteSpace($workerBase)) {
            $verifyUrl = "$workerBase/api/v1/update/latest?channel=$Channel&current=0.0.0.0"
            $resp = Invoke-RestMethod -Uri $verifyUrl -TimeoutSec 20
            if ($resp.ok -ne $true -or $resp.version -ne $Version -or $resp.sha256.ToLowerInvariant() -ne $distSha) {
                throw "Cloudflare live verify mismatch! ok=$($resp.ok) ver=$($resp.version) sha=$($resp.sha256) expected=($Version, $distSha)"
            }
            Write-Host "CLOUDFLARE_LIVE_VERIFY_OK: v$Version ($distSha)" -ForegroundColor Green
        }
    }

    if ($PushGithub) {
        Push-Location $root
        try {
            git add -A
            $staged = @(git diff --cached --name-only)
            foreach ($f in $staged) {
                if ($f -match '(^|/)\.env($|\.)' -and $f -notmatch '\.env\.example$') {
                    throw "Security block: refusing to commit env file: $f"
                }
                $fp = Join-Path $root $f
                if ((Test-Path $fp) -and ((Get-Item $fp).Length -gt 52428800)) {
                    throw "Size block: refusing to commit file >50MB: $f"
                }
            }
            if ($staged.Count -gt 0) {
                git commit -m "chore(release): package & encrypt ChinHuei Door Studio v$Version"
                if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
            }
            $tagName = "v$Version"
            git tag -f -a $tagName -m "Release $tagName"
            if ($LASTEXITCODE -ne 0) { throw "git tag failed" }
            git push origin main
            if ($LASTEXITCODE -ne 0) { throw "git push origin main failed" }
            git push origin "refs/tags/$tagName" --force
            if ($LASTEXITCODE -ne 0) { throw "git push tag $tagName failed" }
            Write-Host "GitHub backup OK: main + $tagName" -ForegroundColor Green
        } finally {
            Pop-Location
        }
    }

    if ($CleanAfter) {
        & (Join-Path $root 'cleanup_workspace.ps1')
    }

    Write-Host "PACKAGE_RELEASE_OK: v$Version | App=$distSize B | Setup=$setupSize B | Output=$relDir" -ForegroundColor Green
} catch {
    $errMsg = $_.Exception.Message
    if (!$publishedToCloudflare -and $versionChanged) {
        [System.IO.File]::WriteAllText($versionFile, $origVersion, [System.Text.UTF8Encoding]::new($false))
        Write-Host "[ROLLBACK] Da khoi phuc VERSION ve $origVersion" -ForegroundColor Yellow
        if (!$relDirExistedBefore -and (Test-Path $relDir)) {
            Remove-Item -Path $relDir -Recurse -Force -ErrorAction SilentlyContinue
            Write-Host "[ROLLBACK] Da xoa thu muc dang do: $relDir" -ForegroundColor Yellow
        }
    }
    Write-Host "PACKAGE_RELEASE_FAIL: $errMsg" -ForegroundColor Red
    throw
}
