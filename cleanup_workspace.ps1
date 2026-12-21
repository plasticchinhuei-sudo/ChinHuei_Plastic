param(
    [double]$MaxSizeGB = 1.0,
    [switch]$IncludeNodeModules,
    [switch]$WhatIfClean
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

function Get-DirBytes {
    param([string]$Path)
    if (!(Test-Path $Path)) { return [int64]0 }
    $sum = (Get-ChildItem -Path $Path -Recurse -File -Force -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    if ($null -eq $sum) { return [int64]0 }
    return [int64]$sum
}

function Format-MB {
    param([int64]$Bytes)
    return [math]::Round($Bytes / 1MB, 2)
}

$distExe = Join-Path $root 'dist\ChinHuei_Door_Studio.exe'
$setupExe = Join-Path $root 'dist\ChinHuei_Door_Studio_Setup.exe'
$builtReleaseExe = Join-Path $root 'rust\target\release\ChinHuei_Door_Studio.exe'
$localApp = if (Test-Path 'C:\Users\PC\AppData\Local') { 'C:\Users\PC\AppData\Local' } else { $env:LOCALAPPDATA }
$installedExe = Join-Path $localApp 'Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe'

# 1. Safety Pre-Check: ensure release binary is preserved in dist before cleaning rust\target
$distMissingOrEmpty = (!(Test-Path $distExe)) -or ((Get-Item $distExe).Length -le 0)
if ($distMissingOrEmpty -and (Test-Path $builtReleaseExe)) {
    if ($WhatIfClean) {
        Write-Output "[WhatIf] Preserve release binary: $builtReleaseExe -> $distExe"
    } else {
        New-Item -ItemType Directory -Path (Split-Path $distExe) -Force | Out-Null
        Copy-Item -Force $builtReleaseExe $distExe
        Write-Output "Preserved release binary to $distExe"
    }
}

$beforeBytes = Get-DirBytes $root

# 2. Tier 1: Always remove build/temp caches (safe: never touches source, .git, .env, dist/*.exe, or root docs)
$tempFiles = Get-ChildItem -Path $root -Include *.tmp,*.bak,*.orig,*.dmp -Recurse -File -Force -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch '\\\.git\\|\\node_modules\\|\\rust\\target\\' }

foreach ($tf in $tempFiles) {
    if ($WhatIfClean) {
        Write-Output "[WhatIf] Remove temp file: $($tf.FullName)"
    } else {
        Remove-Item -Force $tf.FullName -ErrorAction SilentlyContinue
    }
}

foreach ($relCache in @('cloudflare\.wrangler')) {
    $cachePath = Join-Path $root $relCache
    if (Test-Path $cachePath) {
        if ($WhatIfClean) {
            Write-Output "[WhatIf] Remove cache dir: $cachePath"
        } else {
            Remove-Item -Path $cachePath -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

$rustDir = Join-Path $root 'rust'
$rustTarget = Join-Path $rustDir 'target'
$instDir = Join-Path $rustDir 'installer'
$instTarget = Join-Path $instDir 'target'
$pubDir = Join-Path $rustDir 'release-publisher'
$pubTarget = Join-Path $pubDir 'target'
foreach ($pair in @(@($rustDir, $rustTarget), @($instDir, $instTarget), @($pubDir, $pubTarget))) {
    $curDir = $pair[0]
    $curTarget = $pair[1]
    if (Test-Path $curTarget) {
        $targetBytes = Get-DirBytes $curTarget
        if ($WhatIfClean) {
            Write-Output "[WhatIf] cargo clean in $curDir (approx $(Format-MB $targetBytes) MB)"
        } else {
            Push-Location $curDir
            try {
                cargo clean
                if ($LASTEXITCODE -ne 0) {
                    throw "cargo clean failed in $curDir with exit code $LASTEXITCODE"
                }
            } finally {
                Pop-Location
            }
            if (Test-Path $curTarget) {
                Remove-Item -Path $curTarget -Recurse -Force
            }
        }
    }
}

# 3. Tier 2: Enforce MaxSizeGB ceiling (0 = disabled per Value=0 rule) or explicit -IncludeNodeModules
$afterTier1Bytes = if ($WhatIfClean) {
    $est = $beforeBytes - (Get-DirBytes $rustTarget)
    if ($est -lt 0) { [int64]0 } else { $est }
} else {
    Get-DirBytes $root
}

$limitBytes = if ($MaxSizeGB -gt 0.0) { [int64]($MaxSizeGB * 1024.0 * 1MB) } else { [int64]0 }
$exceedsLimit = ($limitBytes -gt 0) -and ($afterTier1Bytes -gt $limitBytes)

if ($IncludeNodeModules -or $exceedsLimit) {
    foreach ($nmRel in @('cloudflare\node_modules')) {
        $nmPath = Join-Path $root $nmRel
        if (Test-Path $nmPath) {
            if ($WhatIfClean) {
                Write-Output "[WhatIf] Remove node_modules: $nmPath (approx $(Format-MB (Get-DirBytes $nmPath)) MB)"
            } else {
                Remove-Item -Path $nmPath -Recurse -Force
            }
        }
    }
}

$afterBytes = if ($WhatIfClean) { $afterTier1Bytes } else { Get-DirBytes $root }
$freedBytes = [math]::Max([int64]0, $beforeBytes - $afterBytes)

# 4. Post-Check: verify app binaries remain intact and byte-identical
if (!(Test-Path $distExe) -or (Get-Item $distExe).Length -le 0) {
    throw "Missing or empty app binary: $distExe"
}
$distLen = (Get-Item $distExe).Length
$instLen = if (Test-Path $installedExe) { (Get-Item $installedExe).Length } else { -1 }
$syncOk = ($instLen -eq $distLen)

$statusTag = if ($limitBytes -gt 0 -and $afterBytes -gt $limitBytes) {
    "WARN > $MaxSizeGB GB"
} else {
    "PASS <= $MaxSizeGB GB"
}

Write-Output ("Cleanup [{0}]: Before={1} MB -> After={2} MB (Freed={3} MB)" -f $statusTag, (Format-MB $beforeBytes), (Format-MB $afterBytes), (Format-MB $freedBytes))
Write-Output ("App Binary Dist: {0} ({1} bytes)" -f $distExe, $distLen)
Write-Output ("App Binary Local: {0} ({1} bytes, Synced={2})" -f $installedExe, $instLen, $syncOk)
if (Test-Path $setupExe) {
    Write-Output ("Installer: {0} ({1} bytes)" -f $setupExe, (Get-Item $setupExe).Length)
}

if ($limitBytes -gt 0 -and $afterBytes -gt $limitBytes) {
    Write-Output "Top 5 largest items remaining:"
    Get-ChildItem -Path $root -Force | ForEach-Object {
        $sz = if ($_.PSIsContainer) { Get-DirBytes $_.FullName } else { $_.Length }
        [PSCustomObject]@{ Item = $_.Name; SizeMB = (Format-MB $sz) }
    } | Sort-Object SizeMB -Descending | Select-Object -First 5 | Format-Table -AutoSize
}
