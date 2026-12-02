<#
.SYNOPSIS
  Runner Wrangler cô lập cho tài khoản Cloudflare riêng của ChinHuei Plastic.
  Khóa cứng Account ID: fb45ceed52285b8cfb4e7b83b44dd45c (KHÔNG liên quan MN).
#>
param(
    [Parameter(Position = 0)]
    [string]$Action = 'whoami',

    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ExtraArgs
)

$ErrorActionPreference = 'Stop'
$ExpectedAccountId = 'fb45ceed52285b8cfb4e7b83b44dd45c'
$CfDir = $PSScriptRoot
$EnvFile = Join-Path $CfDir '.env'

if (!(Test-Path $EnvFile)) {
    throw "Chưa có file $EnvFile. Hãy copy .env.example thành .env và dán CLOUDFLARE_API_TOKEN của tài khoản $ExpectedAccountId."
}

# Load .env chỉ vào phiên PowerShell hiện tại (không ghi global/registry)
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
    throw "SAI TÀI KHOẢN CLOUDFLARE! Yêu cầu '$ExpectedAccountId', đang cấu hình '$($env:CLOUDFLARE_ACCOUNT_ID)'."
}

if ([string]::IsNullOrWhiteSpace($env:CLOUDFLARE_API_TOKEN) -or $env:CLOUDFLARE_API_TOKEN -match 'PASTE_SCOPED_API_TOKEN_HERE') {
    throw "Chưa điền CLOUDFLARE_API_TOKEN hợp lệ trong $EnvFile."
}

# Tắt mọi đường dẫn/token thừa tránh dùng nhầm global wrangler login
$env:CLOUDFLARE_API_TOKEN = $env:CLOUDFLARE_API_TOKEN.Trim()
$env:CLOUDFLARE_ACCOUNT_ID = $ExpectedAccountId

function Invoke-Wrangler {
    param([string[]]$WranglerArgs)
    Push-Location $CfDir
    try {
        & npx --yes wrangler@latest @WranglerArgs
        if ($LASTEXITCODE -ne 0) {
            throw "Wrangler thoát với mã lỗi $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

$dbName = if ($env:D1_DATABASE_NAME) { $env:D1_DATABASE_NAME } else { 'chinhuei-db' }
$r2Name = if ($env:R2_BUCKET_UPDATES) { $env:R2_BUCKET_UPDATES } else { 'chinhuei-updates' }

switch ($Action.ToLowerInvariant()) {
    'whoami' {
        Invoke-Wrangler @('whoami')
    }
    'init-resources' {
        Write-Host ">> Tạo D1 Database: $dbName (Account $ExpectedAccountId)..." -ForegroundColor Cyan
        Invoke-Wrangler @('d1', 'create', $dbName)
        Write-Host ">> Tạo R2 Bucket: $r2Name (Account $ExpectedAccountId)..." -ForegroundColor Cyan
        Invoke-Wrangler @('r2', 'bucket', 'create', $r2Name)
        Write-Host "`nLưu ý: Copy database_id vừa in ra điền vào wrangler.jsonc và .env!" -ForegroundColor Yellow
    }
    'migrate-local' {
        Invoke-Wrangler @('d1', 'execute', $dbName, '--local', '--file=./schema.sql')
    }
    'migrate-remote' {
        Invoke-Wrangler @('d1', 'execute', $dbName, '--remote', '--yes', '--file=./schema.sql')
    }
    'deploy' {
        Invoke-Wrangler @('deploy')
    }
    default {
        $allArgs = @($Action) + $ExtraArgs
        Invoke-Wrangler $allArgs
    }
}
