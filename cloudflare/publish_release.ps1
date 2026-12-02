<#
.SYNOPSIS
  Đẩy bản dựng ChinHuei_Door_Studio lên Cloudflare R2 (chinhuei-updates)
  và đăng ký metadata Auto Update vào Cloudflare D1 (chinhuei-db).
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$Version,

    [ValidateSet('stable', 'beta')]
    [string]$Channel = 'stable',

    [string]$Notes = '',

    [switch]$Mandatory
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ExpectedAccountId = 'fb45ceed52285b8cfb4e7b83b44dd45c'
$CfDir = $PSScriptRoot
$RootDir = Split-Path $CfDir -Parent
$EnvFile = Join-Path $CfDir '.env'

if (!(Test-Path $EnvFile)) {
    throw "Chưa có file $EnvFile."
}

Get-Content $EnvFile | ForEach-Object {
    $line = $_.Trim()
    if ([string]::IsNullOrWhiteSpace($line) -or $line.StartsWith('#')) { return }
    $idx = $line.IndexOf('=')
    if ($idx -lt 1) { return }
    $k = $line.Substring(0, $idx).Trim()
    $v = $line.Substring($idx + 1).Trim().Trim('"').Trim("'")
    [Environment]::SetEnvironmentVariable($k, $v, 'Process')
}

if ($env:CLOUDFLARE_ACCOUNT_ID -ne $ExpectedAccountId) {
    throw "SAI TÀI KHOẢN CLOUDFLARE! Yêu cầu '$ExpectedAccountId'."
}
if ([string]::IsNullOrWhiteSpace($env:WORKER_URL)) {
    throw "Chưa cấu hình WORKER_URL trong $EnvFile."
}
if ([string]::IsNullOrWhiteSpace($env:ADMIN_API_KEY)) {
    throw "Chưa cấu hình ADMIN_API_KEY trong $EnvFile."
}

$exePath = Join-Path $RootDir 'dist\ChinHuei_Door_Studio.exe'
$setupPath = Join-Path $RootDir 'dist\ChinHuei_Door_Studio_Setup.exe'
if (!(Test-Path $exePath)) { throw "Không thấy $exePath" }

$exeSha256 = (Get-FileHash -Path $exePath -Algorithm SHA256).Hash.ToLowerInvariant()
$exeSize = (Get-Item $exePath).Length
$r2Bucket = if ($env:R2_BUCKET_UPDATES) { $env:R2_BUCKET_UPDATES } else { 'chinhuei-updates' }

$exeKey = "releases/$Version/ChinHuei_Door_Studio.exe"
$setupKey = ''

Push-Location $CfDir
try {
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    Write-Host ">> Upload $exeKey ($exeSize bytes, SHA256=$exeSha256)..." -ForegroundColor Cyan
    & npx --yes wrangler@latest r2 object put "$r2Bucket/$exeKey" --file="$exePath" --content-type="application/octet-stream" --remote
    $rc1 = $LASTEXITCODE
    if ($rc1 -ne 0) { $ErrorActionPreference = $prevPref; throw "Upload exe lên R2 thất bại (exit $rc1)" }

    if (Test-Path $setupPath) {
        $setupKey = "releases/$Version/ChinHuei_Door_Studio_Setup.exe"
        $setupSize = (Get-Item $setupPath).Length
        Write-Host ">> Upload $setupKey ($setupSize bytes)..." -ForegroundColor Cyan
        & npx --yes wrangler@latest r2 object put "$r2Bucket/$setupKey" --file="$setupPath" --content-type="application/octet-stream" --remote
        $rc2 = $LASTEXITCODE
        if ($rc2 -ne 0) { $ErrorActionPreference = $prevPref; throw "Upload setup lên R2 thất bại (exit $rc2)" }
    }
    $ErrorActionPreference = $prevPref
} finally {
    Pop-Location
}

$payload = @{
    version       = $Version
    channel       = $Channel
    exe_r2_key    = $exeKey
    setup_r2_key  = $setupKey
    sha256        = $exeSha256
    file_size     = $exeSize
    release_notes = $Notes
    is_mandatory  = [bool]$Mandatory
    is_published  = $true
} | ConvertTo-Json -Depth 4

$workerBase = $env:WORKER_URL.TrimEnd('/')
$respJson = $payload | & node -e "
const fs = require('fs');
const body = fs.readFileSync(0, 'utf8');
fetch(process.argv[1] + '/api/v1/admin/releases', {
  method: 'POST',
  headers: { 'X-Admin-Key': process.env.ADMIN_API_KEY, 'Content-Type': 'application/json; charset=utf-8' },
  body
}).then(async r => {
  const t = await r.text();
  if (!r.ok) { console.error(r.status, t); process.exit(1); }
  console.log(t);
}).catch(e => { console.error(e); process.exit(1); });
" $workerBase
if ($LASTEXITCODE -ne 0) { throw "Đăng ký metadata release lên D1 thất bại" }
$resp = $respJson | ConvertFrom-Json

Write-Host "PUBLISH_OK: version=$($resp.version) channel=$($resp.channel)" -ForegroundColor Green
